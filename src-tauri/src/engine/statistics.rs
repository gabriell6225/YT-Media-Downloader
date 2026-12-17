use super::*;
use std::{collections::BTreeMap, path::Path};
#[derive(Deserialize, serde::Serialize, PartialEq)]
pub struct Outcome {
    at: u64,
    done: bool,
    bytes: u64,
}
#[derive(Default, Deserialize, serde::Serialize)]
struct Ledger {
    reset_at: u64,
    items: BTreeMap<String, Outcome>,
}
pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
// Caller owns the disk lock. The stable work stamp outlives restarts and retries.
pub(super) fn record(path: &Path, tasks: &[Task], reset: bool) -> std::io::Result<Vec<Outcome>> {
    let file = path.with_file_name("statistics.json");
    let mut ledger: Ledger = if reset {
        Ledger {
            reset_at: now(),
            ..Default::default()
        }
    } else if file.try_exists()? {
        serde_json::from_slice(&fs::read(&file)?)?
    } else {
        Ledger::default()
    };
    let mut changed = reset;
    for task in tasks {
        let m = &task.media;
        if m.request.private
            || m.finished_at <= ledger.reset_at
            || !matches!(m.state, Status::Done | Status::Error)
        {
            continue;
        }
        let Some(key) = task
            .work
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix(".yt-media-"))
        else {
            continue;
        };
        let done = m.state == Status::Done;
        let outcome = Outcome {
            at: m.finished_at,
            done,
            bytes: if done { (m.mb * 1e6).round() as u64 } else { 0 },
        };
        if ledger.items.get(key) != Some(&outcome) {
            ledger.items.insert(key.to_owned(), outcome);
            changed = true;
        }
    }
    if changed {
        storage::write(&file, &serde_json::to_vec(&ledger)?)?
    }
    Ok(ledger.items.into_values().collect())
}
impl Queue {
    pub fn statistics(&self, reset: bool) -> Result<Vec<Outcome>, String> {
        let _disk = self.disk.lock().unwrap();
        let tasks = self.tasks.lock().unwrap().clone();
        record(
            self.store.as_ref().ok_or("Sem armazenamento local")?,
            &tasks,
            reset,
        )
        .map_err(|_| "Não foi possível acessar as estatísticas.".into())
    }
}
