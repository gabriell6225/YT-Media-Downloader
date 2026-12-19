//! Recoverable staging for private jobs. The application's own profile is the
//! only recovery namespace: never scan a user's destination or delete an
//! unmarked directory. No URL, title, chosen destination or queue ID is stored.
use super::library::linked;
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const OWNER: &str = "owner-v1";
const MAGIC: &[u8] = b"YTMD private scratch v1\n";
const PAYLOAD: &str = "work";
const PREFIX: &str = "task-";
const RANDOM: usize = 16;

pub(super) struct PrivateWork {
    root: PathBuf,
    // An OS lease also covers other running copies. The OS releases it on crash.
    active: HashMap<PathBuf, File>,
    pending: bool,
}
fn plain_dir(path: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(path)?;
    if m.is_dir() && !linked(&m) {
        Ok(())
    } else {
        Err(io::Error::other("Invalid private directory"))
    }
}
fn valid_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|v| v.to_str())
        .and_then(|s| s.strip_prefix(PREFIX))
        .is_some_and(|s| s.len() == RANDOM && s.bytes().all(|c| c.is_ascii_alphanumeric()))
}
impl PrivateWork {
    pub(super) fn new(profile: &Path) -> Self {
        Self {
            root: profile.join("private-work-v1"),
            active: HashMap::new(),
            pending: false,
        }
    }
    pub(super) fn create(&mut self) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.root)?;
        plain_dir(&self.root)?;
        let task = tempfile::Builder::new()
            .prefix(PREFIX)
            .rand_bytes(RANDOM)
            .tempdir_in(&self.root)?;
        let mut lease = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(task.path().join(OWNER))?;
        lease.try_lock()?;
        lease.write_all(MAGIC)?;
        lease.sync_all()?;
        fs::create_dir(task.path().join(PAYLOAD))?;
        let work = task.keep().join(PAYLOAD);
        self.active.insert(work.clone(), lease);
        Ok(work)
    }
    pub(super) fn release(&mut self, work: &Path) {
        // Only release a lease we created. A duplicate worker/close callback
        // must not touch unowned paths or files already moved to the destination.
        if self.active.remove(work).is_some() {
            if let Some(task) = work.parent() {
                if self.clean(task).is_err() {
                    self.pending = true;
                }
            }
        }
    }
    fn clean(&self, task: &Path) -> io::Result<()> {
        if task.parent() != Some(self.root.as_path())
            || !valid_name(task)
            || self.active.contains_key(&task.join(PAYLOAD))
        {
            return Ok(());
        }
        plain_dir(&self.root)?;
        let meta = match fs::symlink_metadata(task) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        if !meta.is_dir() || linked(&meta) {
            return Ok(());
        }
        let marker = task.join(OWNER);
        let meta = match fs::symlink_metadata(&marker) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        if !meta.is_file() || linked(&meta) || meta.len() != MAGIC.len() as u64 {
            return Ok(());
        }
        let mut lease = OpenOptions::new().read(true).write(true).open(&marker)?;
        match lease.try_lock() {
            Ok(()) => {}
            // Another instance is using this task; it is not abandoned.
            Err(std::fs::TryLockError::WouldBlock) => return Ok(()),
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
        let mut magic = [0; MAGIC.len()];
        lease.read_exact(&mut magic)?;
        if magic != MAGIC {
            return Ok(());
        }
        let work = task.join(PAYLOAD);
        match fs::symlink_metadata(&work) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Ok(m) if m.is_dir() && !linked(&m) => fs::remove_dir_all(work)?,
            Ok(_) => return Err(io::Error::other("Invalid private payload")),
            Err(e) => return Err(e),
        }
        // A locked partial above leaves the marker intact for the next retry.
        // Do not delete unrelated siblings even inside a correctly marked task.
        drop(lease);
        fs::remove_file(marker)?;
        let _ = fs::remove_dir(task);
        Ok(())
    }
    pub(super) fn recover(&mut self) -> bool {
        let mut pending = false;
        match plain_dir(&self.root) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => pending = true,
            Ok(()) => match fs::read_dir(&self.root) {
                Ok(entries) => {
                    for entry in entries {
                        match entry {
                            Ok(entry) => pending |= self.clean(&entry.path()).is_err(),
                            Err(_) => pending = true,
                        }
                    }
                }
                Err(_) => pending = true,
            },
        }
        self.pending = pending;
        pending
    }
    pub(super) fn retry(&mut self) -> bool {
        self.pending && self.recover()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(profile: &Path) -> (PrivateWork, PathBuf) {
        let mut pool = PrivateWork::new(profile);
        let work = pool.create().unwrap();
        fs::write(work.join("fixture-title-and-id.mp4.part"), b"partial").unwrap();
        (pool, work)
    }
    #[test]
    fn only_marked_abandoned_work_is_removed() {
        let temp = tempfile::tempdir().unwrap();
        let (mut owner, work) = sample(temp.path());
        let root = owner.root.clone();
        let buffer = root.join("task-zzzzzzzzzzzzzzzz");
        fs::create_dir(&buffer).unwrap();
        let stranger = buffer.join("innocent.part");
        fs::write(&stranger, b"keep").unwrap();
        let completed = temp.path().join("finished.mp4");
        let ordinary = temp.path().join(".yt-media-111-99");
        fs::create_dir(&ordinary).unwrap();
        fs::write(ordinary.join("normal.part"), b"resume").unwrap();
        fs::write(&completed, b"done").unwrap();
        let sidecar = work.parent().unwrap().join("user-note");
        fs::write(&sidecar, b"leave").unwrap();
        assert_eq!(MAGIC, fs::read(work.parent().unwrap().join(OWNER)).unwrap());
        assert!(!owner.recover());
        let mut other = PrivateWork::new(temp.path());
        assert!(!other.recover());
        assert!(work.join("fixture-title-and-id.mp4.part").is_file());
        drop(owner); // no clean shutdown
        assert!(!other.recover());
        assert!(!work.exists());
        for keep in [stranger, completed, ordinary.join("normal.part"), sidecar] {
            assert!(keep.is_file());
        }
    }
    #[test]
    fn normal_close_releases_immediately() {
        let t = tempfile::tempdir().unwrap();
        let (mut owner, work) = sample(t.path());
        owner.release(&work);
        assert!(!work.parent().unwrap().exists());
        assert!(!owner.retry());
    }
    #[test]
    fn crash_fixture_child() {
        let Some(base) = std::env::var_os("YTMD_PRIVATE_FIXTURE_BASE") else {
            return;
        };
        let base = PathBuf::from(base);
        let (_owner, work) = sample(&base);
        fs::write(
            base.join("ready"),
            work.as_os_str().to_string_lossy().as_bytes(),
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(40));
    }
    #[test]
    fn process_termination_releases_lease_and_reopens_even_without_queue_json() {
        use std::{
            process::{Command, Stdio},
            thread,
            time::{Duration, Instant},
        };
        let t = tempfile::tempdir().unwrap();
        let ready = t.path().join("ready");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "engine::private_work::tests::crash_fixture_child",
                "--nocapture",
            ])
            .env("YTMD_PRIVATE_FIXTURE_BASE", t.path())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(15);
        while !ready.is_file() && Instant::now() < until {
            thread::sleep(Duration::from_millis(60));
        }
        let ready_seen = ready.is_file();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(ready_seen);
        let work = PathBuf::from(fs::read_to_string(ready).unwrap());
        assert!(work.join("fixture-title-and-id.mp4.part").is_file());
        let q = super::super::Queue::restore(
            PathBuf::new(),
            t.path().join("downloads"),
            t.path().into(),
        )
        .unwrap();
        assert!(q.list().is_empty() && !work.exists());
        assert!(!q.retry_private_cleanup());
    }
    #[cfg(windows)]
    #[test]
    fn locked_partial_signals_pending_at_reopen_and_retries_after_unlock() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = tempfile::tempdir().unwrap();
        let (mut owner, work) = sample(t.path());
        let partial = work.join("fixture-title-and-id.mp4.part");
        let held = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&partial)
            .unwrap();
        owner.release(&work);
        assert!(owner.retry());
        drop(owner);
        let q = super::super::Queue::restore(
            PathBuf::new(),
            t.path().join("downloads"),
            t.path().into(),
        )
        .unwrap();
        assert!(q.list().is_empty());
        assert!(q.retry_private_cleanup());
        assert!(partial.is_file());
        drop(held);
        assert!(!q.retry_private_cleanup());
        assert!(!work.parent().unwrap().exists());
    }
}
