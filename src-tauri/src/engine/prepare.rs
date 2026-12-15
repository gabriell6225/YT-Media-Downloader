use super::*;
use crate::preview::{Probe, Source};
use std::time::Instant;

#[cfg(test)]
pub(super) type Lookup = Arc<dyn Fn(&Probe, &str) -> Result<(), String> + Send + Sync>;

struct Job {
    url: String,
    probe: Arc<Probe>,
    start: Instant,
    canceled: bool,
    timeout: bool,
}

#[derive(Default)]
pub(super) struct Pool {
    jobs: Vec<Job>,
    backoff: Option<Instant>,
    timer: bool,
}

impl Pool {
    pub(super) fn stop(&mut self) {
        for job in &mut self.jobs {
            job.canceled = true;
            job.probe.stop();
        }
    }
    fn running(&self, url: &str) -> bool {
        self.jobs.iter().any(|job| job.url == url)
    }
}

impl Task {
    fn eligible(&self) -> bool {
        !self.removed && self.running.is_none() && self.media.state == Status::Active
    }
}

impl Queue {
    pub(super) fn cached_source(&self, m: &Media) -> Option<Source> {
        let url = &m.request.url;
        let preview = self.preview.cached(url);
        if m.request.private {
            return preview;
        }
        match (preview, self.prepared.cached(url)) {
            (Some(a), Some(b)) => Some(if a.age_ms <= b.age_ms { a } else { b }),
            (a, b) => a.or(b),
        }
    }

    // Called under the queue lock. Only reserve jobs here, run all I/O outside the lock.
    pub(super) fn prepare(&self, tasks: &mut [Task], parallel: usize, free: usize) {
        #[cfg(test)]
        if self.lookup.is_none() {
            return;
        }
        let mut pool = self.preparing.lock().unwrap();
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let mut order: Vec<_> = tasks.iter_mut().filter(|t| t.eligible()).collect();
        order.sort_by_key(|t| !t.media.priority);
        let mut window = Vec::new();
        for (pos, t) in order.into_iter().enumerate() {
            let url = &t.media.request.url;
            t.held = false;
            t.media.phase = "Na fila".into();
            if t.media.request.private || url.contains("/playlist?") {
                continue;
            }
            // A free slot can start normally, unless a lookup is already in flight.
            if pos < free && !pool.running(url) && !t.media.priority {
                continue;
            }
            if window.len() < (parallel * 2).min(6) {
                window.push(t);
            }
        }
        let now = Instant::now();
        let cooling = pool.backoff.is_some_and(|until| now < until);
        let limit = if parallel >= 3 && !cooling { 2 } else { 1 };
        let urgent = window
            .first()
            .filter(|t| t.media.priority && self.cached_source(&t.media).is_none())
            .map(|t| t.media.request.url.clone());
        for j in &mut pool.jobs {
            if !window.iter().any(|t| t.media.request.url == j.url) {
                j.canceled = true;
                j.probe.stop();
            } else if j.start.elapsed() >= Duration::from_secs(45) {
                j.timeout = true;
                j.probe.stop();
            }
        }
        // Free a lookup slot for the promoted URL without touching a download.
        if let Some(url) = urgent {
            if !pool.running(&url)
                && pool.jobs.len() >= limit
                && !pool.jobs.iter().any(|j| j.canceled)
            {
                if let Some(j) = pool.jobs.last_mut() {
                    j.canceled = true;
                    j.probe.stop();
                }
            }
        }
        for (rank, t) in window.iter_mut().enumerate() {
            let url = &t.media.request.url;
            let source = self.cached_source(&t.media);
            let ready = source.is_some();
            // Only renew the first two. Never poll the entire queue indefinitely.
            let renew = rank < 2 && source.as_ref().is_some_and(|s| s.refresh);
            let allowed =
                t.media.priority && !ready || (!cooling && t.attempts < 2 && (renew || !ready));
            if allowed && !pool.running(url) && pool.jobs.len() < limit {
                let probe = Arc::new(Probe::default());
                pool.jobs.push(Job {
                    url: url.clone(),
                    probe: probe.clone(),
                    start: now,
                    canceled: false,
                    timeout: false,
                });
                let q = self.clone();
                let url = url.clone();
                thread::spawn(move || q.lookup_worker(&url, probe));
            }
            t.held = !ready && (pool.running(url) || t.media.priority);
            t.media.phase = if ready {
                "Preparado"
            } else if t.held {
                "Consultando YouTube"
            } else {
                "Na fila"
            }
            .into();
        }
        if !window.is_empty() && !pool.timer {
            pool.timer = true;
            let q = self.clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(4));
                let active = q.tasks.lock().unwrap().iter().any(Task::eligible);
                if !active || q.stopping.load(Ordering::Acquire) {
                    q.preparing.lock().unwrap().timer = false;
                    // Recheck to close a race with a newly enqueued batch.
                    if !q.stopping.load(Ordering::Acquire)
                        && q.tasks.lock().unwrap().iter().any(Task::eligible)
                    {
                        q.pump();
                    }
                    break;
                }
                q.pump();
            });
        }
    }

    fn lookup_worker(&self, url: &str, probe: Arc<Probe>) {
        #[cfg(test)]
        let result = self.lookup.as_ref().unwrap()(&probe, url);
        #[cfg(all(windows, not(test)))]
        let result = probe.inspect(&self.tools, url).map(|_| ());
        #[cfg(all(not(windows), not(test)))]
        let result: Result<(), String> = Err("Requer Windows.".into());

        let adopted = result.is_ok() && self.prepared.adopt(&probe);
        let mut tasks = self.tasks.lock().unwrap();
        let mut pool = self.preparing.lock().unwrap();
        let index = pool
            .jobs
            .iter()
            .position(|j| Arc::ptr_eq(&j.probe, &probe))
            .unwrap();
        let job = pool.jobs.remove(index);
        if !job.canceled && !self.stopping.load(Ordering::Acquire) {
            let elapsed = job.start.elapsed();
            if !adopted || elapsed > Duration::from_secs(15) {
                pool.backoff = Some(Instant::now() + Duration::from_secs(60));
            }
            for t in tasks
                .iter_mut()
                .filter(|t| t.eligible() && !t.media.request.private && t.media.request.url == url)
            {
                t.attempts = t.attempts.saturating_add(1);
                if !adopted && t.media.priority && self.cached_source(&t.media).is_none() {
                    // No valid media URL. Leave every healthy transfer alone.
                    t.media.state = Status::Error;
                    t.media.priority = false;
                    t.media.error = Some(if job.timeout {
                        "A consulta excedeu 45 s. Tente novamente.".into()
                    } else {
                        result
                            .clone()
                            .err()
                            .unwrap_or_else(|| "A análise expirou. Tente novamente.".into())
                    });
                    t.media.timing.get_or_insert_default().lookup_ms =
                        Some(elapsed.as_millis() as u64);
                }
            }
        }
        drop(pool);
        drop(tasks);
        self.pump();
        if !adopted {
            self.schedule_save();
        }
    }
}
