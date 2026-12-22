//! AUD-02. Test the public control path with disposable state and real I/O errors.
//! No network, installed tools or changes to the user's profile.
use super::{test_support::Point, *};

const PART: &[u8] = b"resumable bytes";
struct Profile {
    root: tempfile::TempDir,
    q: Queue,
}

impl Profile {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let mut q = Self::open(root.path());
        Arc::get_mut(&mut q.hooks).unwrap().simulate_transfer = true;
        Self { root, q }
    }

    fn open(root: &std::path::Path) -> Queue {
        Queue::restore(
            root.join("no-tools"),
            root.join("media"),
            root.join("state"),
        )
        .unwrap()
    }

    fn seed(&self, state: Status, private: bool) -> (u64, PathBuf) {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut r = tests::request();
        r.private = private;
        r.url = format!("https://youtu.be/{id:011}");
        let mut media = Media::new(id, r.validate().unwrap());
        media.state = state;
        media.destination = self.q.default_folder.clone();
        fs::create_dir_all(&media.destination).unwrap();
        if state == Status::Error {
            media.error = Some("original error".into());
        }
        let work = if private {
            self.q.private_work.lock().unwrap().create().unwrap()
        } else {
            let path = media.destination.join(format!(".yt-media-{id}"));
            fs::create_dir(&path).unwrap();
            path
        };
        let part = work.join("download.part");
        fs::write(&part, PART).unwrap();
        self.q.tasks.lock().unwrap().push(Task {
            media,
            work,
            running: None,
            worker: None,
            publishing: false,
            cleanup_marker: None,
            publication: None,
            removed: false,
            held: false,
            attempts: 0,
            interest: None,
            promoted: None,
        });
        let snapshot = self.q.tasks.lock().unwrap().clone();
        self.q.save(&snapshot).unwrap();
        (id, part)
    }

    fn json(&self) -> Vec<u8> {
        let data = fs::read(self.q.store.as_ref().unwrap()).unwrap();
        serde_json::from_slice::<Vec<Task>>(&data).unwrap();
        data
    }

    fn reopened(&self) -> Vec<Media> {
        Self::open(self.root.path()).list()
    }

    // A directory at the temporary file path causes fs::write to fail on
    // Windows and Unix even under elevated privileges. Only this profile is affected.
    fn block_writes(&self) -> PathBuf {
        let tmp = self.q.store.as_ref().unwrap().with_extension("tmp");
        fs::create_dir(&tmp).unwrap();
        tmp
    }

    fn start(&self, id: u64) -> test_support::Gate {
        let started = self.q.hooks.hold(Point::Transferring(id));
        let exit = self.q.hooks.hold(Point::WorkerFinished(id));
        self.q.control(Some(id), Action::Resume).unwrap();
        started.wait();
        assert!(self
            .q
            .tasks
            .lock()
            .unwrap()
            .iter()
            .any(|t| t.media.id == id && t.running.is_some()));
        exit
    }

    fn reservations(&self) -> usize {
        self.q.hooks.reservations.load(Ordering::Relaxed)
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        // A failed assertion may leave a synthetic transfer parked.
        self.q.shutdown();
    }
}

fn failed_resume(initial: Status, all: bool) {
    let p = Profile::new();
    let (id, part) = p.seed(initial, false);
    if all {
        p.seed(initial, false);
    }
    let before = p.json();
    p.block_writes();
    let result = p.q.control((!all).then_some(id), Action::Resume);
    assert!(result.is_err());
    assert_eq!(p.json(), before);
    assert_eq!(fs::read(part).unwrap(), PART);
    assert_eq!(p.reservations(), 0, "failed resume dispatched a worker");
    let rows = p.q.list();
    assert_eq!(rows.len(), if all { 2 } else { 1 });
    assert!(rows.iter().all(|m| m.state == initial && m.received == 0.));
    if initial == Status::Error {
        assert_eq!(rows[0].error.as_deref(), Some("original error"));
    }
    assert!(p
        .reopened()
        .iter()
        .any(|m| m.id == id && m.state == initial));
}

#[test]
fn persist_01_failed_resume_stays_paused() {
    failed_resume(Status::Paused, false)
}
#[test]
fn persist_02_failed_resume_all_dispatches_nothing() {
    failed_resume(Status::Paused, true)
}
#[test]
fn persist_03_failed_retry_preserves_error() {
    failed_resume(Status::Error, false)
}

#[test]
fn persist_04_failed_remove_keeps_partial() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let before = p.json();
    p.block_writes();
    assert!(p.q.control(Some(id), Action::Remove).is_err());
    assert_eq!(p.json(), before);
    assert_eq!(
        fs::read(part).expect("failed removal destroyed the partial"),
        PART
    );
    assert!(p
        .q
        .list()
        .iter()
        .any(|m| m.id == id && m.state == Status::Paused));
}

#[test]
fn persist_05_failed_active_remove_does_not_clean_up() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let exit = p.start(id);
    let before = p.json();
    p.block_writes();
    assert!(p.q.control(Some(id), Action::Remove).is_err());
    // A rejected removal may leave the worker running. Stop it before
    // checking the worker's own cleanup path, not just the control call.
    assert_eq!(p.q.list()[0].state, Status::Active);
    let cancel = p.q.tasks.lock().unwrap()[0].running.clone().unwrap();
    assert!(!cancel.load(Ordering::Acquire));
    p.q.shutdown();
    exit.wait();
    assert_eq!(p.json(), before);
    assert_eq!(
        fs::read(part).expect("worker discarded a recoverable partial"),
        PART
    );
    assert!(p
        .reopened()
        .iter()
        .any(|m| m.id == id && m.state == Status::Paused));
}

fn emergency_pause(all: bool) {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let other = all.then(|| p.seed(Status::Paused, false));
    let exit = p.start(id);
    let second_exit = other.as_ref().map(|(id, _)| p.start(*id));
    let before = p.json();
    p.block_writes();
    assert!(p.q.control((!all).then_some(id), Action::Pause).is_err());
    exit.wait();
    if let Some(other_exit) = second_exit {
        other_exit.wait();
    }
    assert_eq!(p.json(), before);
    assert_eq!(fs::read(part).unwrap(), PART);
    if let Some((_, second_part)) = other {
        assert_eq!(fs::read(second_part).unwrap(), PART);
    }
    let rows = p.q.list();
    assert_eq!(rows.len(), if all { 2 } else { 1 });
    assert!(rows
        .iter()
        .all(|m| m.state == Status::Paused && !m.transferring));
    assert!(p
        .q
        .tasks
        .lock()
        .unwrap()
        .iter()
        .all(|t| t.running.is_none()));
}

#[test]
fn persist_06_pause_stops_worker_despite_write_failure() {
    emergency_pause(false)
}
#[test]
fn persist_07_pause_all_stops_both_workers_despite_write_failure() {
    emergency_pause(true)
}

#[test]
fn persist_08_shutdown_with_blocked_disk_restores_as_paused() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let exit = p.start(id);
    let before = p.json();
    p.block_writes();
    p.q.shutdown();
    exit.wait();
    assert_eq!(p.json(), before);
    let rows = p.reopened();
    assert_eq!(
        (rows.len(), rows[0].id, rows[0].state),
        (1, id, Status::Paused)
    );
    assert_eq!(fs::read(part).unwrap(), PART);
}

#[test]
fn persist_09_next_successful_action_saves_pending_pause() {
    let p = Profile::new();
    let (id, _) = p.seed(Status::Paused, false);
    let (other, _) = p.seed(Status::Paused, false);
    let exit = p.start(id);
    let block = p.block_writes();
    assert!(p.q.control(Some(id), Action::Pause).is_err());
    exit.wait();
    fs::remove_dir(block).unwrap();
    p.q.control(Some(other), Action::Remove).unwrap();
    // Inspect raw state: restore() itself converts active to paused.
    let stored: Vec<Task> = serde_json::from_slice(&p.json()).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(
        (stored[0].media.id, stored[0].media.state),
        (id, Status::Paused)
    );
}

#[cfg(windows)]
#[test]
fn persist_10_windows_denied_replacement_keeps_previous_json() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = Profile::new();
    let (id, _) = p.seed(Status::Paused, false);
    let before = p.json();
    let file = p.q.store.as_ref().unwrap();
    // FILE_SHARE_READ | FILE_SHARE_WRITE, deliberately omit FILE_SHARE_DELETE.
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(file)
        .unwrap();
    assert!(p.q.control(Some(id), Action::Remove).is_err());
    assert_eq!(p.json(), before);
    drop(lock);
    assert_eq!(p.reopened()[0].id, id);
}

#[cfg(windows)]
#[test]
fn persist_10_windows_locked_staging_file_blocks_write() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let before = p.json();
    let staging = p.q.store.as_ref().unwrap().with_extension("tmp");
    fs::write(&staging, b"locked").unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&staging)
        .unwrap();
    let result = p.q.reschedule(id, Some(4102444800000), false);
    drop(lock);
    assert!(result.is_err());
    assert_eq!(fs::read(staging).unwrap(), b"locked");
    assert_eq!(p.json(), before);
    assert_eq!(p.q.list()[0].state, Status::Paused);
    assert_eq!(fs::read(part).unwrap(), PART);
}

#[test]
fn persist_11_concurrent_resume_and_pause_serialize_one_worker() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let held = p.q.hooks.hold(Point::BeforeSave);
    let exit = p.q.hooks.hold(Point::WorkerFinished(id));
    let q = p.q.clone();
    let resume = thread::spawn(move || q.control(Some(id), Action::Resume));
    held.wait();
    let q = p.q.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let pause = thread::spawn(move || {
        tx.send(()).unwrap();
        q.control(Some(id), Action::Pause)
    });
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    drop(held);
    resume.join().unwrap().unwrap();
    pause.join().unwrap().unwrap();
    let starts = p.reservations();
    assert!(starts <= 1);
    if starts == 1 {
        exit.wait();
    }
    assert_eq!(p.q.list()[0].state, Status::Paused);
    assert_eq!(p.reopened()[0].state, Status::Paused);
    assert_eq!(fs::read(part).unwrap(), PART);
}

#[test]
fn persist_12_reopen_after_failed_remove_preserves_resumable_work() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let blocked = p.block_writes();
    assert!(p.q.control(Some(id), Action::Remove).is_err());
    p.q.shutdown();
    fs::remove_dir(blocked).unwrap();
    let reopened = Profile::open(p.root.path());
    let rows = reopened.list();
    assert_eq!(
        (rows.len(), rows[0].id, rows[0].state),
        (1, id, Status::Paused)
    );
    assert_eq!(
        fs::read(part).expect("restored task points at missing data"),
        PART
    );
}

#[test]
fn persist_13_private_pause_never_writes_private_state() {
    let p = Profile::new();
    let (normal, _) = p.seed(Status::Paused, false);
    let (private, part) = p.seed(Status::Paused, true);
    let exit = p.start(private);
    let block = p.block_writes();
    // Persistence errors may be irrelevant for an in-memory private task.
    let _ = p.q.control(Some(private), Action::Pause);
    exit.wait();
    assert!(p
        .q
        .list()
        .iter()
        .any(|m| m.id == private && m.state == Status::Paused));
    assert_eq!(fs::read(&part).unwrap(), PART);
    fs::remove_dir(block).unwrap();
    p.q.shutdown();
    assert!(!part.exists());
    let rows: Vec<Task> = serde_json::from_slice(&p.json()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].media.id, normal);
    assert!(p.q.statistics(false).unwrap().is_empty());
}

// PERSIST-14 exercises the actual frontend control/refresh functions in Node.
#[test]
fn persist_15_saving_one_task_preserves_another_completion() {
    let p = Profile::new();
    let (a, _) = p.seed(Status::Paused, false);
    let (b, _) = p.seed(Status::Active, false);
    let held = p.q.hooks.hold(Point::BeforeSave);
    let q = p.q.clone();
    let remove = thread::spawn(move || q.control(Some(a), Action::Remove));
    held.wait();
    // Reproduce the completion section of the other worker after the snapshot
    // was taken but before the writer commits. Its save follows the first one.
    let file = p.q.default_folder.join("complete.mp4");
    fs::write(&file, PART).unwrap();
    {
        let mut tasks = p.q.tasks.try_lock().expect("I/O held the queue lock");
        let m = &mut tasks.iter_mut().find(|t| t.media.id == b).unwrap().media;
        m.finish_file(file.to_string_lossy().into_owned(), PART.len() as u64);
        m.state = Status::Done;
        m.percent = 100.;
        m.finished_at = statistics::now();
    }
    drop(held);
    remove.join().unwrap().unwrap();
    p.q.persist_latest();
    for rows in [p.q.list(), p.reopened()] {
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].id, rows[0].state, rows[0].completed),
            (b, Status::Done, 1)
        );
        assert_eq!(rows[0].percent, 100.);
        assert_eq!(fs::read(rows[0].file.as_ref().unwrap()).unwrap(), PART);
    }
    assert_eq!(p.q.statistics(false).unwrap().len(), 1);
}

#[test]
fn resume_is_invisible_to_the_scheduler_until_saved() {
    let p = Profile::new();
    let (id, _) = p.seed(Status::Paused, false);
    p.block_writes();
    let held = p.q.hooks.hold(Point::BeforeSave);
    let q = p.q.clone();
    let resume = thread::spawn(move || q.control(Some(id), Action::Resume));
    held.wait();
    p.q.pump();
    let during = (p.q.list()[0].state, p.reservations());
    drop(held);
    assert!(resume.join().unwrap().is_err());
    assert_eq!(during, (Status::Paused, 0));
    assert!(p.q.retry_at.lock().unwrap().is_none());
}

#[test]
fn active_removal_cancels_only_after_save_and_cleans_up_on_exit() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let exit = p.start(id);
    let cancel = p.q.tasks.lock().unwrap()[0].running.clone().unwrap();
    let held = p.q.hooks.hold(Point::BeforeSave);
    let cleanup = p.q.hooks.hold(Point::BeforeCleanup(id));
    let q = p.q.clone();
    let remove = thread::spawn(move || q.control(Some(id), Action::Remove));
    held.wait();
    assert!(!cancel.load(Ordering::Acquire));
    assert_eq!(p.q.list()[0].state, Status::Active);
    assert_eq!(fs::read(&part).unwrap(), PART);
    drop(held);
    remove.join().unwrap().unwrap();
    cleanup.wait();
    assert!(cancel.load(Ordering::Acquire));
    assert_eq!(p.json(), b"[]");
    assert!(p.q.list().is_empty());
    assert!(part.exists());
    drop(cleanup);
    exit.wait();
    assert!(!part.exists());
}

#[test]
fn failed_pause_retries_once_when_the_writer_is_free() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, false);
    let exit = p.start(id);
    let block = p.block_writes();
    let before = p.json();
    assert!(p.q.control(Some(id), Action::Pause).is_err());
    exit.wait();
    fs::remove_dir(block).unwrap();
    let due = p.q.retry_at.lock().unwrap().unwrap();
    p.q.retry_if_due(due - Duration::from_millis(1));
    assert_eq!(p.json(), before);
    let writer = p.q.disk.lock().unwrap();
    p.q.retry_if_due(due);
    assert_eq!(p.json(), before);
    drop(writer);
    p.q.retry_if_due(due);
    let rows: Vec<Task> = serde_json::from_slice(&p.json()).unwrap();
    assert_eq!(rows[0].media.state, Status::Paused);
    assert!(p.q.retry_at.lock().unwrap().is_none());
    assert_eq!(fs::read(part).unwrap(), PART);
}

#[test]
fn persistent_write_failure_does_not_loop_or_prevent_final_save() {
    let p = Profile::new();
    let (id, _) = p.seed(Status::Active, false);
    let block = p.block_writes();
    let before = p.json();
    assert!(p.q.control(Some(id), Action::Pause).is_err());
    let due = p.q.retry_at.lock().unwrap().unwrap();
    p.q.retry_if_due(due);
    fs::remove_dir(block).unwrap();
    p.q.retry_if_due(due + Duration::from_secs(60));
    assert_eq!(p.json(), before);
    p.q.shutdown();
    let rows: Vec<Task> = serde_json::from_slice(&p.json()).unwrap();
    assert_eq!(rows[0].media.state, Status::Paused);
}

#[test]
fn private_controls_do_not_depend_on_queue_storage() {
    let p = Profile::new();
    let (id, part) = p.seed(Status::Paused, true);
    let block = p.block_writes();
    let exit = p.start(id);
    p.q.control(Some(id), Action::Pause).unwrap();
    exit.wait();
    p.q.control(Some(id), Action::Remove).unwrap();
    assert!(!part.exists());
    assert!(p.q.list().is_empty());
    assert_eq!(p.json(), b"[]");
    fs::remove_dir(block).unwrap();
}

// REV-06: a due public job is runnable only after its schedule is consumed
// on disk. Use a fixed future timestamp and drive the scheduler explicitly.
const DUE: u64 = 4_102_444_800_000;

fn scheduled(p: &Profile, private: bool, at: u64) -> (u64, PathBuf) {
    let (id, part) = p.seed(Status::Paused, private);
    p.q.reschedule(id, Some(at), false).unwrap();
    (id, part)
}

#[test]
fn persist_23_failed_release_stays_scheduled_and_retries_once_when_writable() {
    let p = Profile::new();
    let (id, part) = scheduled(&p, false, DUE);
    let (future, _) = scheduled(&p, false, DUE + 1);
    let before = p.json();
    let block = p.block_writes();
    p.q.release_due(DUE);
    assert_eq!(p.reservations(), 0);
    assert_eq!(p.json(), before);
    for list in [p.q.list(), p.reopened()] {
        let item = list.iter().find(|m| m.id == id).unwrap();
        assert_eq!(
            (item.state, item.scheduled_at),
            (Status::Scheduled, Some(DUE))
        );
    }
    assert_eq!(fs::read(part).unwrap(), PART);
    fs::remove_dir(block).unwrap();
    let exit = p.q.hooks.hold(Point::WorkerFinished(id));
    p.q.release_due(DUE);
    p.q.release_due(DUE);
    assert_eq!(p.reservations(), 1);
    let rows: Vec<Task> = serde_json::from_slice(&p.json()).unwrap();
    assert_eq!(rows[0].media.state, Status::Active);
    assert_eq!(rows[0].media.scheduled_at, None);
    assert_eq!(rows[1].media.id, future);
    assert_eq!(rows[1].media.scheduled_at, Some(DUE + 1));
    let reopened = Profile::open(p.root.path());
    reopened.release_due(DUE);
    assert_eq!(reopened.hooks.reservations.load(Ordering::Relaxed), 0);
    assert!(reopened
        .list()
        .iter()
        .any(|m| m.id == id && m.state == Status::Paused));
    p.q.control(Some(id), Action::Pause).unwrap();
    exit.wait();
}

#[test]
fn persist_23_pending_save_hides_the_whole_batch_from_other_dispatches() {
    let p = Profile::new();
    scheduled(&p, false, DUE);
    scheduled(&p, false, DUE);
    let held = p.q.hooks.hold(Point::BeforeSave);
    let q = p.q.clone();
    let release = thread::spawn(move || q.release_due(DUE));
    held.wait();
    let states: Vec<_> =
        p.q.tasks
            .try_lock()
            .expect("I/O held the queue lock")
            .iter()
            .map(|task| task.media.state)
            .collect();
    p.q.pump();
    let early = p.reservations();
    drop(held);
    release.join().unwrap();
    assert_eq!(states, [Status::Scheduled; 2]);
    assert_eq!(early, 0);
    assert_eq!(p.reservations(), 2);
    p.q.shutdown();
}

#[test]
fn persist_23_private_schedule_is_independent_of_failed_public_storage() {
    let p = Profile::new();
    let (normal, _) = scheduled(&p, false, DUE);
    let (private, _) = scheduled(&p, true, DUE);
    let block = p.block_writes();
    let exit = p.q.hooks.hold(Point::WorkerFinished(private));
    p.q.release_due(DUE);
    assert_eq!(p.reservations(), 1);
    assert!(p
        .q
        .list()
        .iter()
        .any(|m| m.id == private && m.state == Status::Active));
    let rows: Vec<Task> = serde_json::from_slice(&p.json()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].media.id, normal);
    assert_eq!(rows[0].media.state, Status::Scheduled);
    p.q.control(Some(private), Action::Pause).unwrap();
    exit.wait();
    fs::remove_dir(block).unwrap();
}

// Model a completed worker whose process did not run destructors.
fn abandoned(state: Status) -> (Profile, PathBuf, PathBuf, PathBuf, fs::File) {
    let p = Profile::new();
    let (_, part) = p.seed(state, false);
    let work = part.parent().unwrap();
    let output = p.q.default_folder.join("published.mp4");
    fs::hard_link(&part, &output).unwrap();
    let (lease, marker) = published_work::prepare(work).unwrap().keep().unwrap();
    {
        let mut tasks = p.q.tasks.lock().unwrap();
        let t = &mut tasks[0];
        t.media
            .finish_file(output.to_string_lossy().into_owned(), PART.len() as u64);
        t.cleanup_marker = Some(marker.file_name().unwrap().to_str().unwrap().into());
    }
    p.q.persist_latest();
    (p, part, output, marker, lease)
}

#[test]
fn cleanup_requires_a_released_lease_and_preserves_hard_links() {
    let (p, part, output, marker, lease) = abandoned(Status::Done);
    p.reopened();
    assert!(part.exists() && marker.exists());
    drop(lease);
    p.reopened();
    assert!(!part.parent().unwrap().exists());
    assert_eq!(fs::read(output).unwrap(), PART);
}

#[test]
fn cleanup_never_discards_resumable_or_unverified_work() {
    for state in [
        Status::Paused,
        Status::Active,
        Status::Error,
        Status::Scheduled,
    ] {
        let (p, part, _, _, lease) = abandoned(state);
        drop(lease);
        p.reopened();
        assert_eq!(fs::read(part).unwrap(), PART);
    }
    let (p, part, output, marker, lease) = abandoned(Status::Done);
    drop(lease);
    let bytes = fs::read(&marker).unwrap();
    fs::write(&marker, b"invalid").unwrap();
    p.reopened();
    assert_eq!(fs::read(&part).unwrap(), PART);
    fs::write(&marker, bytes).unwrap();
    fs::remove_file(output).unwrap();
    p.reopened();
    assert_eq!(fs::read(&part).unwrap(), PART);
    fs::remove_file(marker).unwrap();
    p.reopened();
    assert_eq!(fs::read(part).unwrap(), PART);
}

#[test]
fn cleanup_skips_unrelated_files_and_directories() {
    let (p, part, output, _, lease) = abandoned(Status::Done);
    drop(lease);
    let work = part.parent().unwrap();
    let extra = work.join("user.txt");
    let nested = work.join("nested");
    fs::write(&extra, b"personal").unwrap();
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("keep"), b"nested").unwrap();
    p.reopened();
    assert!(!part.exists());
    assert_eq!(fs::read(output).unwrap(), PART);
    assert_eq!(fs::read(extra).unwrap(), b"personal");
    assert_eq!(fs::read(nested.join("keep")).unwrap(), b"nested");
}

#[cfg(windows)]
#[test]
fn cleanup_retries_after_windows_unlocks_the_partial() {
    use std::os::windows::fs::OpenOptionsExt;
    let (p, part, output, marker, lease) = abandoned(Status::Done);
    drop(lease);
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(&part)
        .unwrap();
    p.reopened();
    assert!(part.exists() && marker.exists());
    drop(lock);
    p.reopened();
    assert!(!part.parent().unwrap().exists());
    assert_eq!(fs::read(output).unwrap(), PART);
}

#[test]
fn cleanup_portable_rebases_before_removing_files() {
    let (p, part, output, marker, lease) = abandoned(Status::Done);
    drop(lease);
    let copy = tempfile::tempdir_in(p.root.path().parent().unwrap()).unwrap();
    let data = copy.path().join("Data");
    let local =
        |path: &std::path::Path| copy.path().join(path.strip_prefix(p.root.path()).unwrap());
    let new_part = local(&part);
    fs::create_dir_all(new_part.parent().unwrap()).unwrap();
    fs::create_dir(&data).unwrap();
    fs::write(data.join("queue.json"), p.json()).unwrap();
    fs::write(
        data.join("location.json"),
        serde_json::to_vec(p.root.path()).unwrap(),
    )
    .unwrap();
    fs::hard_link(&part, &new_part).unwrap();
    fs::hard_link(&output, local(&output)).unwrap();
    fs::copy(&marker, local(&marker)).unwrap();
    let moved = Queue::portable(PathBuf::new(), copy.path()).unwrap();
    assert_eq!(moved.list()[0].state, Status::Done);
    assert!(!new_part.parent().unwrap().exists());
    assert_eq!(fs::read(local(&output)).unwrap(), PART);
    assert!(marker.is_file());
    assert_eq!(fs::read(part).unwrap(), PART);
}

#[test]
fn cleanup_leaves_replaced_scratch_files_untouched() {
    let (p, part, output, _, lease) = abandoned(Status::Done);
    drop(lease);
    fs::remove_file(&part).unwrap();
    fs::write(&part, b"new user data").unwrap();
    p.reopened();
    assert_eq!(fs::read(part).unwrap(), b"new user data");
    assert_eq!(fs::read(output).unwrap(), PART);
}

#[test]
fn persist_21_recovery_requires_matching_output_and_active_state() {
    for case in ["missing", "replaced", "paused", "intact"] {
        let state = if case == "paused" {
            Status::Paused
        } else {
            Status::Active
        };
        let (p, part, output, _, lease) = abandoned(state);
        p.q.tasks.lock().unwrap()[0].publication = published_work::Receipt::capture(&output);
        p.q.persist_latest();
        drop(lease);
        if matches!(case, "missing" | "replaced") {
            fs::remove_file(&output).unwrap();
            if case == "replaced" {
                fs::write(&output, b"other").unwrap();
            }
        }
        let item = &p.reopened()[0];
        if case == "intact" {
            assert_eq!(item.state, Status::Done);
            assert!(!part.exists());
            assert_eq!(fs::read(output).unwrap(), PART);
        } else {
            assert_eq!(item.state, Status::Paused);
            assert_eq!(fs::read(part).unwrap(), PART);
            if case == "replaced" {
                assert!(item.files.is_empty() && item.file.is_none());
                assert_eq!(fs::read(output).unwrap(), b"other");
            }
        }
    }
}
