//! AUD-01. Exercise the real worker with local media. Never race a sleep
//! against the downloader: install both checkpoints before releasing the job.
use super::*;
use crate::engine::test_support::{Gate, Point};
use serde_json::json;

struct Job {
    q: Queue,
    root: PathBuf,
    work: PathBuf,
    id: u64,
}

impl Job {
    fn new(private: bool, captions: bool) -> Self {
        let root = fixture(false).folder.clone();
        let q = Queue::restore(tools(), root.clone(), root.join("state")).unwrap();
        q.settings.lock().unwrap().pattern = "{titulo}".into();
        let mut r = request();
        r.format = "MP4".into();
        r.quality = "720p".into();
        r.private = private;
        if captions {
            let path = root.join("fixture.json");
            let mut data: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let sub = root.join("source.vtt");
            fs::write(&sub, "WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nTeste\n").unwrap();
            data["subtitles"] =
                json!({"en":[{"ext":"vtt","url":url::Url::from_file_path(sub).unwrap().as_str()}]});
            fs::write(path, data.to_string()).unwrap();
            r.captions = Some(
                serde_json::from_value(json!({"format":"srt","manual":["en"],"automatic":[]}))
                    .unwrap(),
            );
        }
        // A scheduled job gives us its actual id without starting the worker.
        let id = q
            .enqueue(
                vec![BatchItem::single(r)],
                false,
                Conflict::Copy,
                Some(4102444800000),
            )
            .unwrap()[0];
        let work = q.tasks.lock().unwrap()[0].work.clone();
        Self { q, root, work, id }
    }

    fn start(&self, at: fn(u64) -> Point) -> (Gate, Gate) {
        let gate = self.q.hooks.hold(at(self.id));
        let exit = self.q.hooks.hold(Point::WorkerFinished(self.id));
        self.q.reschedule(self.id, None, true).unwrap();
        gate.wait();
        (gate, exit)
    }

    fn reopen(&self) -> Queue {
        Queue::restore(tools(), self.root.clone(), self.root.join("state")).unwrap()
    }

    // Inspect the actual destination independently of the queue's file list.
    fn outputs(&self) -> Vec<String> {
        let mut paths = fs::read_dir(&self.root)
            .unwrap()
            .map(Result::unwrap)
            .filter(|e| e.file_type().unwrap().is_file())
            .map(|e| e.file_name().into_string().unwrap())
            .filter(|s| s != "fixture.json" && !s.starts_with("source."))
            .collect::<Vec<_>>();
        paths.sort();
        paths
    }

    fn assert_done(&self, q: &Queue) {
        let rows = q.list();
        assert_eq!(rows.len(), 1);
        let m = &rows[0];
        assert_eq!((m.id, m.state, m.completed), (self.id, Status::Done, 1));
        let file = self.root.join("Teste.mp4");
        assert_eq!(m.file.as_deref(), file.to_str());
        assert!(file.metadata().unwrap().len() > 0);
        assert_eq!(q.statistics(false).unwrap().len(), 1);
        assert!(!self.work.exists());
    }

    fn shutdown_at(&self, gate: Gate, exit: Gate) {
        let saving = self.q.hooks.hold(Point::BeforeSave);
        let q = self.q.clone();
        let shutdown = thread::spawn(move || q.shutdown());
        saving.wait();
        drop(saving);
        drop(gate);
        shutdown.join().unwrap();
        exit.wait();
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.q.shutdown();
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
#[ignore = "requires media tools"]
fn pub_01_pause_before_publish_keeps_work_without_final_files() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::BeforePublish);
    job.q.control(Some(job.id), Action::Pause).unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(job.outputs(), Vec::<String>::new());
    assert!(job.work.is_dir());
    for rows in [job.q.list(), job.reopen().list()] {
        let m = &rows[0];
        assert_eq!((m.state, m.completed), (Status::Paused, 0));
        assert!(m.file.is_none() && m.files.is_empty());
    }
    assert!(job.q.statistics(false).unwrap().is_empty());
}

#[test]
#[ignore = "requires media tools"]
fn pub_02_remove_before_publish_leaves_no_orphans() {
    let job = Job::new(false, false);
    let (gate, exit) = job.start(Point::BeforePublish);
    job.q.control(Some(job.id), Action::Remove).unwrap();
    assert!(job.work.is_dir());
    drop(gate);
    exit.wait();
    assert!(job.q.list().is_empty() && job.reopen().list().is_empty());
    assert!(!job.work.exists());
    assert_eq!(job.outputs(), Vec::<String>::new());
}

#[test]
#[ignore = "requires media tools"]
fn pub_03_shutdown_before_publish_restores_unpublished_work() {
    let job = Job::new(false, false);
    let (gate, exit) = job.start(Point::BeforePublish);
    job.shutdown_at(gate, exit);
    assert_eq!(job.reopen().list()[0].state, Status::Paused);
    assert!(job.work.is_dir());
    assert_eq!(job.outputs(), Vec::<String>::new());
}

#[test]
#[ignore = "requires media tools"]
fn pub_04_pause_after_publish_records_media_and_captions_once() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::Published);
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    job.q.control(None, Action::Pause).unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(job.outputs(), ["Teste.en.srt", "Teste.mp4"]);
    for q in [&job.q, &job.reopen()] {
        job.assert_done(q);
        let files = &q.list()[0].files;
        assert_eq!(files.len(), 2);
        for path in job.outputs() {
            assert!(files.contains(&job.root.join(path).to_string_lossy().into_owned()));
        }
    }
}

#[test]
#[ignore = "requires media tools"]
fn pub_05_shutdown_after_publish_restores_completed_item() {
    let job = Job::new(false, false);
    let (gate, exit) = job.start(Point::Published);
    job.shutdown_at(gate, exit);
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    job.assert_done(&job.reopen());
}

#[test]
#[ignore = "requires media tools"]
fn pub_06_resume_after_late_pause_never_duplicates_output() {
    let job = Job::new(false, false);
    let (gate, exit) = job.start(Point::Published);
    let original = fs::read(job.root.join("Teste.mp4")).unwrap();
    job.q.control(Some(job.id), Action::Pause).unwrap();
    drop(gate);
    exit.wait();
    drop(exit);
    let finished = job.q.hooks.hold(Point::WorkerFinished(job.id));
    job.q.control(Some(job.id), Action::Resume).unwrap();
    let starts = job.q.hooks.reservations.load(Ordering::Relaxed);
    if starts > 1 {
        finished.wait();
    }
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    assert_eq!(fs::read(job.root.join("Teste.mp4")).unwrap(), original);
    assert_eq!(starts, 1);
    job.assert_done(&job.q);
}

#[test]
#[ignore = "requires media tools"]
fn pub_07_private_remove_before_publish_leaks_no_file_or_history() {
    let job = Job::new(true, false);
    let (gate, exit) = job.start(Point::BeforePublish);
    job.q.control(Some(job.id), Action::Remove).unwrap();
    drop(gate);
    exit.wait();
    assert!(!job.work.exists());
    assert!(job.reopen().list().is_empty());
    assert!(job.q.statistics(false).unwrap().is_empty());
    assert_eq!(job.outputs(), Vec::<String>::new());
}

#[test]
#[ignore = "requires media tools"]
fn pub_08_remove_after_publish_preserves_the_finished_file() {
    let job = Job::new(false, false);
    let (gate, exit) = job.start(Point::Published);
    let file = job.root.join("Teste.mp4");
    let bytes = fs::read(&file).unwrap();
    assert!(!bytes.is_empty());
    job.q.control(Some(job.id), Action::Remove).unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(fs::read(file).unwrap(), bytes);
    assert!(!job.work.exists());
    assert!(job.q.list().is_empty() && job.reopen().list().is_empty());
}

// REV-04: a successful removal must win against any name not yet committed.
fn remove_before_commit(private: bool, copy: bool) {
    let job = Job::new(private, false);
    job.q.hooks.force_copy.store(copy, Ordering::Relaxed);
    let (gate, exit) = job.start(if copy {
        Point::Copying
    } else {
        Point::Publishing
    });
    let personal = job.work.join("personal.txt");
    if copy && !private {
        fs::write(&personal, b"added after inventory").unwrap();
    }
    job.q.control(Some(job.id), Action::Remove).unwrap();
    assert!(job.q.list().is_empty());
    assert!(job.work.is_dir(), "the worker still owns its input");
    drop(gate);
    exit.wait();
    assert!(
        job.outputs().is_empty(),
        "late publication: {:?}",
        job.outputs()
    );
    assert!(job.reopen().list().is_empty());
    assert!(job.q.statistics(false).unwrap().is_empty());
    if copy && !private {
        assert_eq!(fs::read(personal).unwrap(), b"added after inventory");
        assert_eq!(fs::read_dir(&job.work).unwrap().count(), 1);
    } else {
        assert!(!job.work.exists());
    }
}

#[test]
#[ignore = "requires media tools"]
fn pub_26_remove_before_the_first_link() {
    remove_before_commit(false, false);
}

#[test]
#[ignore = "requires media tools"]
fn pub_26_remove_during_staging() {
    remove_before_commit(false, true);
}

#[test]
#[ignore = "requires media tools"]
fn pub_26_private_remove_during_staging() {
    remove_before_commit(true, true);
}

#[test]
#[ignore = "requires media tools"]
fn pub_26_remove_preserves_committed_video_and_stops_pending_caption() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::Published);
    let file = job.root.join("Teste.mp4");
    let bytes = fs::read(&file).unwrap();
    job.q.control(Some(job.id), Action::Remove).unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    assert_eq!(fs::read(file).unwrap(), bytes);
    assert!(job.reopen().list().is_empty());
    assert!(!job.work.exists());
}

#[test]
#[ignore = "requires media tools"]
fn pub_26_failed_remove_does_not_cancel_the_publisher() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::Publishing);
    let block = job.root.join("state/queue.tmp");
    fs::create_dir(&block).unwrap();
    assert!(job.q.control(Some(job.id), Action::Remove).is_err());
    fs::remove_dir(block).unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(job.outputs(), ["Teste.en.srt", "Teste.mp4"]);
    job.assert_done(&job.reopen());
}

#[test]
#[ignore = "requires media tools"]
fn pub_09_normal_completion_survives_restart() {
    let job = Job::new(false, false);
    let (gate, exit) = job.start(Point::BeforePublish);
    assert!(job.outputs().is_empty());
    drop(gate);
    exit.wait();
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    job.assert_done(&job.q);
    job.q.shutdown();
    job.assert_done(&job.reopen());
}

#[test]
fn pub_10_collision_preserves_the_existing_file() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path().join("work");
    fs::create_dir(&work).unwrap();
    let source = work.join("Teste.mp4");
    let existing = root.path().join("Teste.mp4");
    fs::write(&source, b"new media").unwrap();
    fs::write(&existing, b"existing media").unwrap();
    let published = library::publish(root.path(), &work, &source, None, None).unwrap();
    assert_eq!(published, root.path().join("Teste (2).mp4"));
    assert_eq!(fs::read(existing).unwrap(), b"existing media");
    assert_eq!(fs::read(published).unwrap(), b"new media");
}

#[test]
#[ignore = "requires media tools"]
fn pub_11_pause_resume_while_finishing_cannot_reserve_a_second_slot() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::Published);
    job.q.control(Some(job.id), Action::Pause).unwrap();
    job.q.control(Some(job.id), Action::Resume).unwrap();
    let during = job.q.list()[0].state;
    drop(gate);
    exit.wait();
    assert_eq!(during, Status::Active);
    assert_eq!(job.q.hooks.reservations.load(Ordering::Relaxed), 1);
    assert_eq!(job.outputs(), ["Teste.en.srt", "Teste.mp4"]);
    job.assert_done(&job.reopen());
}

#[test]
#[ignore = "requires media tools"]
fn pub_12_failed_publish_releases_the_slot_and_allows_retry() {
    let job = Job::new(false, false);
    let (gate, exit) = job.start(Point::BeforePublish);
    let hidden = job.root.join("hidden-work");
    fs::rename(&job.work, &hidden).unwrap();
    drop(gate);
    exit.wait();
    drop(exit);
    fs::rename(hidden, &job.work).unwrap();
    assert_eq!(job.q.list()[0].state, Status::Error);
    assert!(job.outputs().is_empty());
    let retry = job.q.hooks.hold(Point::WorkerFinished(job.id));
    job.q.control(Some(job.id), Action::Resume).unwrap();
    retry.wait();
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    job.assert_done(&job.q);
}

#[test]
#[ignore = "requires media tools"]
fn pub_13_shutdown_after_publish_saves_the_complete_file_list() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::Published);
    job.shutdown_at(gate, exit);
    let reopened = job.reopen();
    job.assert_done(&reopened);
    assert_eq!(job.outputs(), ["Teste.en.srt", "Teste.mp4"]);
    let files = &reopened.list()[0].files;
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|path| PathBuf::from(path).is_file()));
}

// Keep the worker blocked past the real shutdown budget. A late worker may
// finish in this test process, but must never overwrite a reopened queue.
fn slow_shutdown(job: &Job, point: fn(u64) -> Point) -> Vec<Task> {
    let (gate, exit) = job.start(point);
    let saving = job.q.hooks.hold(Point::BeforeSave);
    let q = job.q.clone();
    let shutdown = thread::spawn(move || {
        let start = Instant::now();
        q.shutdown();
        start.elapsed()
    });
    saving.wait();
    drop(saving);
    thread::sleep(Duration::from_millis(4800));
    let returned = shutdown.is_finished();
    let saved = fs::read(job.root.join("state/queue.json")).unwrap();
    let files = job.outputs();
    drop(gate);
    let elapsed = shutdown.join().unwrap();
    exit.wait();
    let data = fs::read(job.root.join("state/queue.json")).unwrap();
    let rows: Vec<Task> = serde_json::from_slice(&data).unwrap();
    println!("shutdown={elapsed:?} returned_before_release={returned} files={:?} stored={:?} reopened={:?}",
        job.outputs(), rows.iter().map(|t| (t.media.state,t.media.completed)).collect::<Vec<_>>(),
        job.reopen().list().iter().map(|m| (m.state,m.completed)).collect::<Vec<_>>());
    assert!(returned, "shutdown waited for worker beyond its deadline");
    assert_eq!(data, saved, "late worker overwrote the closed queue");
    assert_eq!(job.outputs(), files, "late worker published after shutdown");
    rows
}

#[test]
#[ignore = "requires media tools"]
fn pub_14_slow_shutdown_before_publish_preserves_resumable_work() {
    let job = Job::new(false, false);
    let rows = slow_shutdown(&job, Point::BeforePublish);
    assert_eq!(rows[0].media.state, Status::Paused);
    assert!(job.outputs().is_empty());
    assert!(job.work.is_dir());
    assert_eq!(job.reopen().list()[0].state, Status::Paused);
}

#[test]
#[ignore = "requires media tools"]
fn pub_15_slow_shutdown_after_publish_never_requeues_final_media() {
    let job = Job::new(false, true);
    let rows = slow_shutdown(&job, Point::Published);
    assert_eq!(rows[0].media.state, Status::Done);
    let reopened = job.reopen();
    job.assert_done(&reopened);
    // The subtitle had not reached the filesystem when the deadline expired.
    // Never claim it exists, or requeue the already complete video.
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    assert_eq!(reopened.list()[0].files.len(), 1);
    assert!(!reopened.list()[0].caption_warning.is_empty());
    reopened.control(Some(job.id), Action::Resume).unwrap();
    assert_eq!(reopened.hooks.reservations.load(Ordering::Relaxed), 0);
}

#[test]
#[ignore = "requires media tools"]
fn pub_16_slow_shutdown_during_publication_without_a_final_file() {
    let job = Job::new(false, false);
    let rows = slow_shutdown(&job, Point::Publishing);
    assert_eq!(rows[0].media.state, Status::Paused);
    assert_eq!(rows[0].media.completed, 0);
    assert!(job.outputs().is_empty());
    assert!(job.work.is_dir());
    let reopened = job.reopen();
    let exit = reopened.hooks.hold(Point::WorkerFinished(job.id));
    reopened.control(Some(job.id), Action::Resume).unwrap();
    exit.wait();
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    job.assert_done(&reopened);
}

#[test]
fn pub_17_copy_fallback_rechecks_shutdown_after_staging() {
    use std::{cell::Cell, io};
    let root = tempfile::tempdir().unwrap();
    let work = root.path().join("work");
    fs::create_dir(&work).unwrap();
    let source = work.join("Teste.mp4");
    fs::write(&source, b"ready").unwrap();
    let checks = Cell::new(0);
    let result = library::publish_guarded(
        root.path(),
        &work,
        &source,
        None,
        None,
        || {
            checks.set(checks.get() + 1);
            assert!(!root.path().join("Teste.mp4").exists());
            if checks.get() > 1 {
                Err(io::Error::other("closed"))
            } else {
                Ok(())
            }
        },
        |_, _| Err(io::Error::other("no hard links")),
        None,
    );
    assert_eq!(result.unwrap_err().to_string(), "closed");
    assert_eq!(checks.get(), 2);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    assert_eq!(fs::read(source).unwrap(), b"ready");
}

#[test]
fn pub_18_copy_fallback_never_overwrites_a_competing_file() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path().join("work");
    fs::create_dir(&work).unwrap();
    let source = work.join("Teste.mp4");
    let first = root.path().join("Teste.mp4");
    fs::write(&source, b"ready").unwrap();
    let (published, ()) = library::publish_guarded(
        root.path(),
        &work,
        &source,
        None,
        None,
        || Ok(()),
        |_, _| {
            fs::write(&first, b"existing").unwrap();
            Err(std::io::Error::other("no hard links"))
        },
        None,
    )
    .unwrap();
    assert_eq!(fs::read(first).unwrap(), b"existing");
    assert_eq!(published, root.path().join("Teste (2).mp4"));
    assert_eq!(fs::read(published).unwrap(), b"ready");
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 3);
}

// Exit with the worker still parked. A normal test teardown would let its
// epilogue run and hide the abandoned directory.
#[test]
#[ignore = "requires media tools"]
fn pub_19_recover_after_process_exit() {
    recovery_process(false);
}

#[test]
#[ignore = "requires media tools"]
fn pub_20_recover_after_completion_before_cleanup() {
    recovery_process(true);
}

fn recovery_process(after_completion: bool) {
    const ROOT: &str = "YTMD_TEST_PUBLISHED_WORK";
    if let Some(path) = std::env::var_os(ROOT) {
        let root = PathBuf::from(path);
        let q = Queue::restore(tools(), root.clone(), root.join("state")).unwrap();
        let item = q.tasks.lock().unwrap()[0].clone();
        let job = Job {
            q,
            root,
            work: item.work,
            id: item.media.id,
        };
        let (_blocked, _exit) = job.start(if after_completion {
            Point::BeforeCleanup
        } else {
            Point::Published
        });
        let start = Instant::now();
        job.q.shutdown();
        println!("shutdown with blocked worker: {:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(7));
        std::process::exit(0);
    }

    let job = Job::new(false, true);
    job.q.shutdown();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            if after_completion {
                "engine::tests::publication_tests::pub_20_recover_after_completion_before_cleanup"
            } else {
                "engine::tests::publication_tests::pub_19_recover_after_process_exit"
            },
            "--include-ignored",
            "--nocapture",
        ])
        .env(ROOT, &job.root)
        .status()
        .unwrap();
    assert!(status.success());
    let file = job.root.join("Teste.mp4");
    let bytes = fs::read(&file).unwrap();
    assert!(!bytes.is_empty());
    assert!(job.work.is_dir());
    println!(
        "abandoned files: {:?}",
        fs::read_dir(&job.work)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect::<Vec<_>>()
    );
    for _ in 0..2 {
        let reopened = job.reopen();
        job.assert_done(&reopened);
        if after_completion {
            assert_eq!(job.outputs(), ["Teste.en.srt", "Teste.mp4"]);
            assert!(fs::read_to_string(job.root.join("Teste.en.srt"))
                .unwrap()
                .contains("Teste"));
        } else {
            assert_eq!(job.outputs(), ["Teste.mp4"]);
        }
        assert_eq!(fs::read(&file).unwrap(), bytes);
        reopened.control(Some(job.id), Action::Resume).unwrap();
        assert_eq!(reopened.hooks.reservations.load(Ordering::Relaxed), 0);
        reopened.shutdown();
    }
}

#[cfg(windows)]
#[test]
#[ignore = "requires media tools"]
fn pub_21_locked_file_during_normal_cleanup_is_retried() {
    use std::os::windows::fs::OpenOptionsExt;
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::BeforeCleanup);
    let partial = fs::read_dir(&job.work)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|ext| ext == "srt"))
        .unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(&partial)
        .unwrap();
    drop(gate);
    exit.wait();
    let reopened = job.reopen();
    assert_eq!(reopened.list()[0].state, Status::Done);
    assert!(partial.exists());
    drop(lock);
    job.assert_done(&job.reopen());
    assert_eq!(job.outputs(), ["Teste.en.srt", "Teste.mp4"]);
}

// REV-01: files introduced after the inventory must survive live cleanup too.
#[test]
#[ignore = "requires media tools"]
fn pub_22_live_cleanup_preserves_new_and_replaced_files() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::BeforeCleanup);
    let sidecar = fs::read_dir(&job.work)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|ext| ext == "srt"))
        .unwrap();
    let extra = job.work.join("personal.txt");
    fs::remove_file(&sidecar).unwrap();
    fs::write(&sidecar, b"replacement").unwrap();
    fs::write(&extra, b"new data").unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(job.reopen().list()[0].state, Status::Done);
    assert_eq!(fs::read(&extra).unwrap(), b"new data");
    assert_eq!(fs::read(&sidecar).unwrap(), b"replacement");
    assert!(fs::read_to_string(job.root.join("Teste.en.srt"))
        .unwrap()
        .contains("Teste"));
    assert_eq!(fs::read_dir(&job.work).unwrap().count(), 2);
}

#[test]
#[ignore = "requires media tools"]
fn pub_22_trimmed_subtitle_is_in_the_inventory() {
    let job = Job::new(false, true);
    job.q.tasks.lock().unwrap()[0].media.request.clip = Some(Clip {
        start: 0,
        end: 1,
        precise: true,
    });
    let (gate, exit) = job.start(Point::BeforeCleanup);
    assert!(fs::read_dir(&job.work).unwrap().any(|entry| entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with("cut-")));
    drop(gate);
    exit.wait();
    let item = &job.reopen().list()[0];
    assert_eq!(item.state, Status::Done);
    assert!(!job.work.exists());
    let caption = PathBuf::from(item.file.as_ref().unwrap()).with_extension("en.srt");
    assert!(fs::read_to_string(caption).unwrap().contains("Teste"));
}

#[test]
#[ignore = "requires media tools"]
fn pub_23_marker_failure_does_not_authorize_recursive_cleanup() {
    let job = Job::new(false, false);
    job.q.hooks.fail_marker.store(true, Ordering::Relaxed);
    let (gate, exit) = job.start(Point::BeforeCleanup);
    let nested = job.work.join("personal");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("keep"), b"keep").unwrap();
    fs::write(job.work.join("new"), b"user").unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(job.outputs(), ["Teste.mp4"]);
    assert_eq!(job.reopen().list()[0].state, Status::Done);
    assert_eq!(fs::read(nested.join("keep")).unwrap(), b"keep");
    assert_eq!(fs::read(job.work.join("new")).unwrap(), b"user");
}

// Run the real worker and exit without unwinding its stack. The parent owns
// the disposable profile even when the child exits while holding a lease.
#[cfg(windows)]
#[test]
#[ignore = "requires media tools"]
fn pub_24_exit_during_copy() {
    interrupted_process(false, true);
}

#[cfg(windows)]
#[test]
#[ignore = "requires media tools"]
fn pub_25_private_exit_during_copy() {
    interrupted_process(true, true);
}

#[test]
#[ignore = "requires media tools"]
fn persist_21_exit_immediately_after_publication() {
    interrupted_process(false, false);
}

fn interrupted_process(private: bool, copying: bool) {
    const CHILD: &str = "YTMD_PHASE8_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let job = Job::new(private, !copying);
        job.q.hooks.force_copy.store(copying, Ordering::Relaxed);
        let (_blocked, _exit) = job.start(if copying {
            Point::Copying
        } else {
            Point::Published
        });
        if copying {
            let start = Instant::now();
            job.q.shutdown();
            assert!((Duration::from_secs(4)..Duration::from_secs(7)).contains(&start.elapsed()));
        }
        std::process::exit(0);
    }
    let sandbox = tempfile::tempdir().unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            thread::current().name().unwrap(),
            "--include-ignored",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("TMP", sandbox.path())
        .env("TEMP", sandbox.path())
        .env("TMPDIR", sandbox.path())
        .status()
        .unwrap();
    assert!(status.success());
    let root = fs::read_dir(sandbox.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.join("fixture.json").is_file())
        .unwrap();
    let q = Queue::restore(tools(), root.clone(), root.join("state")).unwrap();
    let outputs = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.file_type().unwrap().is_file())
        .map(|e| e.file_name().into_string().unwrap())
        .filter(|s| s != "fixture.json" && !s.starts_with("source."))
        .collect::<Vec<_>>();
    if copying {
        assert!(outputs.is_empty(), "left in destination: {outputs:?}");
        if private {
            assert!(q.list().is_empty());
            assert_eq!(
                fs::read_dir(root.join("state/private-work-v1"))
                    .unwrap()
                    .count(),
                0
            );
        } else {
            assert_eq!(q.list()[0].state, Status::Paused);
            assert!(q.tasks.lock().unwrap()[0].work.is_dir());
        }
    } else {
        assert_eq!(outputs, ["Teste.mp4"]);
        let m = &q.list()[0];
        assert_eq!((m.state, m.completed), (Status::Done, 1));
        assert!(!m.caption_warning.is_empty());
        assert_eq!(m.files.len(), 1);
        assert!(!q.tasks.lock().unwrap()[0].work.exists());
        q.control(Some(m.id), Action::Resume).unwrap();
        assert_eq!(q.hooks.reservations.load(Ordering::Relaxed), 0);
    }
    q.shutdown();
}

#[test]
#[ignore = "requires media tools"]
fn persist_21_final_save_failure_does_not_requeue_a_publication() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::Published);
    let file = job.root.join("Teste.mp4");
    let bytes = fs::read(&file).unwrap();
    job.q.control(None, Action::Pause).unwrap();
    let block = job.root.join("state/queue.tmp");
    fs::create_dir(&block).unwrap();
    drop(gate);
    exit.wait();
    assert!(job.q.retry_at.lock().unwrap().is_some());
    fs::remove_dir(block).unwrap();
    let reopened = job.reopen();
    job.assert_done(&reopened);
    reopened.control(Some(job.id), Action::Resume).unwrap();
    assert_eq!(reopened.hooks.reservations.load(Ordering::Relaxed), 0);
    assert_eq!(fs::read(file).unwrap(), bytes);
    assert_eq!(job.outputs(), ["Teste.en.srt", "Teste.mp4"]);
}

#[test]
#[ignore = "requires media tools"]
fn persist_21_shutdown_loses_only_the_second_save() {
    let job = Job::new(false, true);
    let (gate, exit) = job.start(Point::Published);
    let saving = job.q.hooks.hold(Point::BeforeSave);
    let q = job.q.clone();
    let shutdown = thread::spawn(move || q.shutdown());
    saving.wait();
    drop(saving);
    // The first shutdown save still owns the writer. Once it completes,
    // block only the terminal write, leaving the worker parked past 4 s.
    let writer = job.q.disk.lock().unwrap();
    let block = job.root.join("state/queue.tmp");
    let path = job.root.join("state/queue.json");
    let first = fs::read(&path).unwrap();
    let tasks: Vec<Task> = serde_json::from_slice(&first).unwrap();
    assert_eq!(tasks[0].media.state, Status::Active);
    assert!(tasks[0].publication.is_some());
    fs::create_dir(&block).unwrap();
    drop(writer);
    shutdown.join().unwrap();
    fs::remove_dir(block).unwrap();
    drop(gate);
    exit.wait();
    assert_eq!(fs::read(path).unwrap(), first);
    let reopened = job.reopen();
    job.assert_done(&reopened);
    assert!(!reopened.list()[0].caption_warning.is_empty());
    reopened.control(Some(job.id), Action::Resume).unwrap();
    assert_eq!(reopened.hooks.reservations.load(Ordering::Relaxed), 0);
    assert_eq!(job.outputs(), ["Teste.mp4"]);
}
