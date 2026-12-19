use super::*;
use crate::preview::{Origin, Probe, Source};
use std::collections::HashSet;
use std::time::Instant;

#[cfg(test)]
pub(super) type Lookup = Arc<dyn Fn(&Probe, &str) -> Result<(), String> + Send + Sync>;

// Signals affect metadata order only. They are never written to queue.json.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Interest {
    Dwell,
    Marked,
    Edited,
    Menu,
    Details,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub url: String,
    pub interest: Option<Interest>,
}
struct Plan {
    url: String,
    origin: Origin,
    allowed: bool,
}
struct Job {
    origin: Origin,
    url: String,
    probe: Arc<Probe>,
    start: Instant,
    canceled: bool,
    timeout: bool,
}

#[derive(Default)]
pub(super) struct Pool {
    jobs: Vec<Job>,
    revision: u64,
    review: Vec<Candidate>,
    tried: HashSet<String>,
    backoff: Option<Instant>,
    timer: bool,
}

impl Pool {
    #[cfg(any(windows, test))]
    pub(super) fn idle(&self) -> bool {
        self.jobs.is_empty()
    }
    pub(super) fn apply_interests(&self, tasks: &mut [Task]) {
        for t in tasks.iter_mut().filter(|t| !t.media.request.private) {
            if let Some(signal) = self
                .review
                .iter()
                .find(|c| c.url == t.media.request.url)
                .and_then(|c| c.interest)
            {
                t.interest = Some((signal, Instant::now()));
            }
        }
    }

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
    pub fn prepare_batch(
        &self,
        revision: u64,
        mut candidates: Vec<Candidate>,
    ) -> Result<(), String> {
        if candidates.len() > 6 {
            return Err("Seleção muito grande para preparação.".into());
        }
        let mut seen = HashSet::new();
        for c in &mut candidates {
            c.url = crate::media::youtube(&c.url)
                .filter(|url| !url.contains("/playlist?"))
                .ok_or("A preparação requer um vídeo do YouTube.")?;
            if !seen.insert(c.url.clone()) {
                return Err("Vídeo duplicado.".into());
            }
        }
        {
            let mut p = self.preparing.lock().unwrap();
            if revision <= p.revision || self.stopping.load(Ordering::Acquire) {
                return Ok(());
            }
            p.revision = revision;
            p.tried.retain(|url| seen.contains(url));
            p.review = candidates;
        }
        self.pump();
        Ok(())
    }

    pub fn hint_download(&self, id: u64, interest: Interest) {
        {
            let mut tasks = self.tasks.lock().unwrap();
            let Some(t) = tasks.iter_mut().find(|t| {
                t.media.id == id && t.eligible() && !t.media.request.private && !t.media.priority
            }) else {
                return;
            };
            if t.interest.is_some_and(|(old, since)| {
                old > interest && since.elapsed() < Duration::from_secs(90)
            }) {
                return;
            }
            t.interest = Some((interest, Instant::now()));
        }
        self.pump();
    }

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
        let now = Instant::now();
        let cooling = pool.backoff.is_some_and(|until| now < until);
        let limit = if parallel >= 3 && !cooling { 2 } else { 1 };
        let soon = tasks
            .iter()
            .any(|t| t.running.is_some() && t.media.eta.is_some_and(|eta| eta <= 15));
        // Also exclude downloads about to take a free slot in this pump.
        // A stale review update must not race a direct invocation of yt-dlp.
        let committed: HashSet<_> = tasks
            .iter()
            .filter(|t| !t.media.request.private && !t.removed && t.media.state == Status::Active)
            .map(|t| t.media.request.url.clone())
            .collect();
        let mut order: Vec<_> = tasks.iter_mut().filter(|t| t.eligible()).collect();
        order.sort_by_key(|t| !t.media.priority);
        let mut targets = Vec::new();
        for (pos, t) in order.into_iter().enumerate() {
            t.held = false;
            t.media.phase = "Na fila".into();
            if t.media.request.private || t.media.request.url.contains("/playlist?") {
                continue;
            }
            if pos < free && !pool.running(&t.media.request.url) && !t.media.priority {
                continue;
            }
            if t.interest
                .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(90))
            {
                t.interest = None;
            }
            targets.push(t);
        }
        // Never displace the next two sequential lookups, or the next wave
        // when a transfer is close to finishing. Reserve two extra predictions.
        let protected = if soon { parallel.max(2) } else { 2 };
        let head = protected.min(targets.len());
        let mut signals: Vec<_> = targets
            .iter()
            .enumerate()
            .skip(head)
            .filter_map(|(i, t)| t.interest.map(|signal| (signal, i)))
            .collect();
        signals.sort_by_key(|(signal, _)| std::cmp::Reverse(*signal));
        let predicted: Vec<_> = signals.into_iter().take(2).map(|(_, i)| i).collect();
        let mut plan = Vec::new();
        let capacity = (parallel * 2).min(6);
        let ranks = (0..head)
            .chain(predicted.iter().copied())
            .chain((head..capacity.min(targets.len())).filter(|i| !predicted.contains(i)));
        for rank in ranks {
            let t = &targets[rank];
            let source = self.cached_source(&t.media);
            let cold = source.is_none();
            let renew = rank < 2 && source.is_some_and(|s| s.refresh);
            let origin = if t.media.priority {
                Origin::Priority
            } else if predicted.contains(&rank) {
                Origin::Interest
            } else {
                Origin::Sequence
            };
            plan.push(Plan {
                url: t.media.request.url.clone(),
                origin,
                allowed: t.media.priority && cold
                    || (!cooling && t.attempts < 2 && (cold || renew)),
            });
        }
        for c in &pool.review {
            if committed.contains(&c.url) || plan.iter().any(|d| d.url == c.url) {
                continue;
            }
            let allowed = !cooling
                && !pool.tried.contains(&c.url)
                && self.prepared.cached(&c.url).is_none()
                && self.preview.cached(&c.url).is_none();
            plan.push(Plan {
                url: c.url.clone(),
                origin: Origin::Review,
                allowed,
            });
            if plan.len() >= 10 {
                break;
            }
        }
        for j in &mut pool.jobs {
            // Retain shared work during the transition from review to queue.
            if !plan.iter().any(|d| d.url == j.url)
                && !targets.iter().any(|t| t.media.request.url == j.url)
            {
                j.canceled = true;
                j.probe.stop();
            } else if j.start.elapsed() >= Duration::from_secs(45) {
                j.timeout = true;
                j.probe.stop();
            }
        }
        if let Some(urgent) = plan
            .first()
            .filter(|d| matches!(d.origin, Origin::Priority) && d.allowed)
        {
            if !pool.running(&urgent.url)
                && pool.jobs.len() >= limit
                && !pool.jobs.iter().any(|j| j.canceled)
            {
                if let Some(j) = pool.jobs.last_mut() {
                    j.canceled = true;
                    j.probe.stop();
                }
            }
        }
        for d in plan {
            if pool.jobs.len() >= limit {
                break;
            }
            if !d.allowed || pool.running(&d.url) {
                continue;
            }
            let probe = Arc::new(Probe::default());
            pool.jobs.push(Job {
                url: d.url.clone(),
                origin: d.origin,
                probe: probe.clone(),
                start: now,
                canceled: false,
                timeout: false,
            });
            let q = self.clone();
            thread::spawn(move || q.lookup_worker(&d.url, probe));
        }
        for t in &mut targets {
            let ready = self.cached_source(&t.media).is_some();
            t.held = !ready && (pool.running(&t.media.request.url) || t.media.priority);
            t.media.phase = if ready {
                "Preparado"
            } else if t.held {
                "Consultando YouTube"
            } else {
                "Na fila"
            }
            .into();
        }
        if (!targets.is_empty() || !pool.jobs.is_empty()) && !pool.timer {
            pool.timer = true;
            let q = self.clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(4));
                {
                    let tasks = q.tasks.lock().unwrap();
                    let mut pool = q.preparing.lock().unwrap();
                    if q.stopping.load(Ordering::Acquire)
                        || (pool.jobs.is_empty() && !tasks.iter().any(Task::eligible))
                    {
                        pool.timer = false;
                        break;
                    }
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

        let mut tasks = self.tasks.lock().unwrap();
        let mut pool = self.preparing.lock().unwrap();
        let index = pool
            .jobs
            .iter()
            .position(|j| Arc::ptr_eq(&j.probe, &probe))
            .unwrap();
        let job = pool.jobs.remove(index);
        let valid = !job.canceled && !self.stopping.load(Ordering::Acquire);
        let adopted = valid && result.is_ok() && self.prepared.adopt(&probe, job.origin);
        if valid {
            if pool.review.iter().any(|c| c.url == url) {
                pool.tried.insert(url.to_string());
            }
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
                    t.media.finished_at = statistics::now();
                    t.media.state = Status::Error;
                    t.media.priority = false;
                    t.media.error = Some(crate::media::diagnostic(&if job.timeout {
                        "A consulta excedeu 45 s. Tente novamente.".into()
                    } else {
                        result
                            .clone()
                            .err()
                            .unwrap_or_else(|| "A análise expirou. Tente novamente.".into())
                    }));
                    t.media.timing.get_or_insert_default().lookup_ms =
                        Some(elapsed.as_millis() as u64);
                }
            }
        }
        drop(pool);
        drop(tasks);
        self.pump();
        if valid && !adopted {
            self.schedule_save();
        }
    }
}
