use super::*;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub(super) fn validate(at: Option<u64>) -> Result<(), String> {
    if at.is_some_and(|v| v <= now_ms() || v > 253402300799999) {
        return Err("Escolha uma data e hora futuras.".into());
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Power {
    armed: bool,
    countdown: Option<(Instant, Instant)>,
}

#[derive(serde::Serialize)]
pub struct PowerStatus {
    pub armed: bool,
    pub remaining: Option<u64>,
    pub simulated: bool,
    pub finished: bool,
}

impl Queue {
    #[cfg(windows)]
    pub fn start_scheduler(&self) {
        let q = self.clone();
        thread::spawn(move || {
            while !q.stopping.load(Ordering::Acquire) {
                q.release_due(now_ms());
                q.retry_if_due(Instant::now());
                thread::sleep(Duration::from_secs(1));
            }
        });
    }
    pub(super) fn release_due(&self, now: u64) {
        let due = |t: &Task| {
            !t.removed
                && t.media.state == Status::Scheduled
                && t.media.scheduled_at.is_some_and(|at| at <= now)
        };
        if !self.tasks.lock().unwrap().iter().any(due) {
            return;
        }
        let writer = self.disk.lock().unwrap();
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let activate = |task: &mut Task| {
            task.media.scheduled_at = None;
            task.media.state = Status::Active;
            task.media.phase = "Na fila".into();
        };
        // Consume the public schedules together before any pump can see
        // runnable tasks. A failed write leaves them due for the next tick.
        let mut snapshot = self.tasks.lock().unwrap().clone();
        let mut durable = false;
        for task in snapshot
            .iter_mut()
            .filter(|t| due(t) && !t.media.request.private)
        {
            activate(task);
            durable = true;
        }
        let saved = !durable || self.save(&snapshot).is_ok();
        // A worker may have progressed during I/O. Apply only the scheduled
        // transitions. Private transfers never depend on queue.json.
        let mut tasks = self.tasks.lock().unwrap();
        let mut released = false;
        for task in tasks
            .iter_mut()
            .filter(|t| due(t) && (saved || t.media.request.private))
        {
            activate(task);
            released = true;
        }
        drop(tasks);
        drop(writer);
        if released {
            self.pump();
        }
    }
    // Removing a schedule leaves the item paused. Only an explicit start releases it.
    pub fn reschedule(&self, id: u64, at: Option<u64>, start_now: bool) -> Result<(), String> {
        let writer = self.disk.lock().unwrap();
        if self.stopping.load(Ordering::Acquire) {
            return Err("Aplicativo encerrando.".into());
        }
        validate(at)?;
        let mut snapshot = self.tasks.lock().unwrap().clone();
        let t = snapshot
            .iter_mut()
            .find(|t| !t.removed && t.media.id == id && t.running.is_none())
            .ok_or("Item indisponível. Aguarde a pausa terminar.")?;
        if !(t.media.state == Status::Scheduled
            || (t.media.state == Status::Paused && at.is_some()))
            || (at.is_some() && start_now)
        {
            return Err("Agendamento indisponível.".into());
        }
        let m = &mut t.media;
        m.scheduled_at = at;
        m.state = if at.is_some() {
            Status::Scheduled
        } else if start_now {
            Status::Active
        } else {
            Status::Paused
        };
        m.phase = "Na fila".into();
        let updated = m.clone();
        self.save(&snapshot)?;
        self.tasks
            .lock()
            .unwrap()
            .iter_mut()
            .find(|t| t.media.id == id)
            .unwrap()
            .media = updated;
        if at.is_none() && !start_now {
            self.disarm()
        }
        drop(writer);
        self.pump();
        Ok(())
    }
    pub(super) fn disarm(&self) {
        *self.power.lock().unwrap() = Power::default();
    }
    pub fn session_power(
        &self,
        enabled: Option<bool>,
        visible: bool,
    ) -> Result<PowerStatus, String> {
        self.power_tick(enabled, visible, Instant::now())
    }
    // Serialize the final check with submissions. No OS countdown is left behind.
    fn power_tick(
        &self,
        enabled: Option<bool>,
        visible: bool,
        now: Instant,
    ) -> Result<PowerStatus, String> {
        let _writer = self.disk.lock().unwrap();
        let tasks = self.tasks.lock().unwrap();
        let mut p = self.power.lock().unwrap();
        let blocked = self.stopping.load(Ordering::Acquire)
            || tasks.is_empty()
            || tasks
                .iter()
                .any(|t| t.removed || matches!(t.media.state, Status::Paused | Status::Error));
        let complete = tasks
            .iter()
            .all(|t| t.running.is_none() && t.media.state == Status::Done);
        let simulated = cfg!(test) || std::env::var_os("YTM_SIMULATE_SHUTDOWN").is_some();
        let mut status = PowerStatus {
            armed: false,
            remaining: None,
            simulated,
            finished: false,
        };
        if blocked || enabled == Some(false) {
            *p = Power::default();
            if enabled == Some(true) {
                return Err("Inicie uma tarefa e resolva pausas e falhas antes de ativar.".into());
            }
            return Ok(status);
        }
        if enabled == Some(true) {
            if complete {
                return Err("Não há downloads pendentes.".into());
            }
            p.armed = true;
        }
        if p.armed && complete {
            let (start, last) = p.countdown.get_or_insert((now, now));
            // Never expire an invisible or stale countdown after sleep or a WebView stall.
            if !visible || now.duration_since(*last) > Duration::from_secs(5) {
                *start = now
            }
            *last = now;
            let remaining = 60_u64.saturating_sub(now.duration_since(*start).as_secs());
            status.remaining = Some(remaining);
            if remaining == 0 {
                *p = Power::default();
                status.finished = true;
                status.remaining = None;
                drop(tasks);
                if !simulated {
                    power_off()?
                }
            }
        }
        status.armed = p.armed;
        Ok(status)
    }
}

fn power_off() -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").ok_or("Windows indisponível.")?;
        let result =
            std::process::Command::new(PathBuf::from(root).join("System32").join("shutdown.exe"))
                .args(["/s", "/t", "0"])
                .creation_flags(0x08000000)
                .status();
        if result.is_ok_and(|s| s.success()) {
            return Ok(());
        }
    }
    Err("O Windows não aceitou o pedido de desligamento.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires media tools"]
    fn countdown_requires_heartbeat_and_success() {
        let root = super::super::tests::temp();
        let q = Queue::new(super::super::tests::tools(), root.clone());
        let now = Instant::now();
        let tick = |s| {
            q.power_tick(None, true, now + Duration::from_secs(s))
                .unwrap()
        };
        assert!(q.session_power(Some(true), true).is_err());
        q.enqueue(
            vec![BatchItem::single(super::super::tests::request())],
            false,
            Conflict::Ask,
            Some(now_ms() + 60000),
        )
        .unwrap();
        assert!(!tick(0).armed);
        q.session_power(Some(true), true).unwrap();
        assert_eq!(tick(1).remaining, None);
        let state = |state| q.tasks.lock().unwrap()[0].media.state = state;
        for blocked in [Status::Error, Status::Paused] {
            state(blocked);
            assert!(!tick(2).armed);
            state(Status::Active);
            q.session_power(Some(true), true).unwrap();
        }
        state(Status::Done);
        assert_eq!(tick(3).remaining, Some(60));
        assert_eq!(tick(90).remaining, Some(60));
        for s in 91..150 {
            assert!(!tick(s).finished)
        }
        assert!(tick(150).finished);
        assert!(!tick(151).armed);
        fs::remove_dir_all(root).unwrap();
    }
}
