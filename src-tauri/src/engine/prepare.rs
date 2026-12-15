use super::*;

impl Queue {
    pub(super) fn cached_source(&self, m: &Media) -> Option<Arc<Vec<u8>>> {
        let url = &m.request.url;
        self.preview.cached(url).or_else(|| {
            if m.request.private {
                None
            } else {
                self.prepared.cached(url)
            }
        })
    }

    #[cfg(any(windows, test))]
    pub(super) fn upcoming(&self) -> Vec<String> {
        let tasks = self.tasks.lock().unwrap();
        let mut waiting: Vec<_> = tasks
            .iter()
            .filter(|t| {
                !t.removed
                    && t.running.is_none()
                    && t.media.state == Status::Active
                    && !t.media.request.private
                    && !t.media.request.url.contains("/playlist?")
            })
            .collect();
        waiting.sort_by_key(|t| !t.media.priority);
        waiting
            .into_iter()
            .take(2)
            .map(|t| t.media.request.url.clone())
            .collect()
    }

    #[cfg(windows)]
    pub(super) fn prepare_next(&self) {
        // Tests provide local file fixtures. Never start network jobs on their behalf.
        if cfg!(test) || self.stopping.load(Ordering::Acquire) {
            return;
        }
        let mut preparing = self.preparing.lock().unwrap();
        let upcoming = self.upcoming();
        if let Some(current) = preparing.as_ref() {
            if !upcoming.contains(current) {
                self.prepared.cancel();
            }
            return;
        }
        if upcoming.is_empty() {
            return;
        }
        *preparing = Some(upcoming[0].clone());
        drop(preparing);
        let q = self.clone();
        thread::spawn(move || {
            let mut attempted = std::collections::HashSet::new();
            loop {
                let mut current = q.preparing.lock().unwrap();
                let next = q.upcoming().into_iter().find(|url| {
                    !attempted.contains(url)
                        && q.preview.cached(url).is_none()
                        && q.prepared.cached(url).is_none()
                });
                if q.stopping.load(Ordering::Acquire) || next.is_none() {
                    *current = None;
                    break;
                }
                let url = next.unwrap();
                *current = Some(url.clone());
                drop(current);
                // Recheck the queue after each lookup. A failed lookup never blocks a download.
                let _ = q.prepared.inspect(&q.tools, &url);
                attempted.insert(url);
            }
        });
    }
}
