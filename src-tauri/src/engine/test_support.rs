//! Per-queue test controls. No global switches or changes to application IPC.
use super::*;
use std::sync::{atomic::AtomicUsize, mpsc};

const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Point {
    BeforeSave,
    Transferring(u64),
    BeforePublish(u64),
    Publishing(u64),
    Copying(u64),
    Published(u64),
    BeforeCleanup(u64),
    WorkerFinished(u64),
}

struct Stop {
    point: Point,
    reached: mpsc::Sender<()>,
    resume: mpsc::Receiver<()>,
}

/// Dropping the handle also releases the worker, including on assertion failure.
pub(super) struct Gate {
    reached: mpsc::Receiver<()>,
    _resume: mpsc::Sender<()>,
}

impl Gate {
    pub(super) fn wait(&self) {
        self.reached
            .recv_timeout(TIMEOUT)
            .expect("checkpoint not reached");
    }
}

#[derive(Default)]
pub(super) struct Hooks {
    pub(super) fail_marker: AtomicBool,
    pub(super) force_copy: AtomicBool,
    stops: Mutex<Vec<Stop>>,
    pub(super) reservations: AtomicUsize,
    pub(super) simulate_transfer: bool,
}

impl Hooks {
    pub(super) fn hold(&self, point: Point) -> Gate {
        let (tx, reached) = mpsc::channel();
        let (_resume, rx) = mpsc::channel();
        let mut stops = self.stops.lock().unwrap();
        assert!(!stops.iter().any(|s| s.point == point));
        stops.push(Stop {
            point,
            reached: tx,
            resume: rx,
        });
        Gate { reached, _resume }
    }

    pub(super) fn reach(&self, point: Point) {
        let stop = {
            let mut stops = self.stops.lock().unwrap();
            let Some(index) = stops.iter().position(|s| s.point == point) else {
                return;
            };
            stops.swap_remove(index)
        };
        if stop.reached.send(()).is_ok() {
            assert_eq!(
                stop.resume.recv_timeout(TIMEOUT),
                Err(mpsc::RecvTimeoutError::Disconnected),
                "checkpoint {point:?} was not released"
            );
        }
    }

    // Exercise the real scheduler, cancellation flag, wakeup and worker epilogue
    // without spawning a downloader or making network requests.
    pub(super) fn transfer(&self, id: u64, cancel: &AtomicBool) -> Result<(), String> {
        self.reach(Point::Transferring(id));
        let deadline = Instant::now() + TIMEOUT;
        while !cancel.load(Ordering::Acquire) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("test transfer timed out".into());
            }
            thread::park_timeout(remaining);
        }
        Err("Cancelado.".into())
    }
}
