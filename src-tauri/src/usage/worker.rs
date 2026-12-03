//! The thread that counts. It sweeps the session folders when it is woken, when a file under one changes and when a
//! minute passes without either, and keeps what the last sweep saw of each folder.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use super::store::{self, Commit};
use super::tail::{self, Root, RootReport};

/// The longest wait for a signal. Watch events only wake the thread: whatever one drops, or misses while the Mac
/// sleeps, a later sweep finds.
const IDLE: Duration = Duration::from_secs(60);
/// The least time between two sweeps, so a session that writes without pause is not swept without pause.
const SPACING: Duration = Duration::from_secs(5);
/// What a changed file is given before it is read, so one burst of writes costs one sweep.
const SETTLE: Duration = Duration::from_secs(1);

/// What the last completed sweep saw of each root. Empty is nothing observed, never nothing there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Observed(pub Vec<RootReport>);

fn lock(observed: &Mutex<Observed>) -> MutexGuard<'_, Observed> {
    observed.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One sweep. False when the gate is shut or the store could not answer: `observed` is then emptied, so no root claims
/// a state.
pub fn tick(db: &Path, roots: &[Root], observed: &Mutex<Observed>) -> bool {
    let mut seen: Vec<RootReport> = Vec::new();
    let swept = tail::sweep(db, roots, &mut |report| {
        // A root reports again when one of its files refuses.
        seen.retain(|earlier| earlier.dir != report.dir);
        seen.push(report);
    });
    // Asked again: Turn off can land behind the sweep's last check, and the sweep still answer `Written`.
    let open = matches!(swept, Ok(Commit::Written)) && store::open_writer(db).is_ok_and(|conn| store::may_read(&conn));
    *lock(observed) = Observed(if open { seen } else { Vec::new() });
    open
}

enum Signal {
    Wake,
    Changed,
}

/// The way to the running thread.
#[derive(Clone)]
pub struct Handle {
    tx: Sender<Signal>,
    observed: Arc<Mutex<Observed>>,
}

impl Handle {
    pub fn wake(&self) {
        // A send fails only once the thread is gone, and then there is nothing to wake.
        let _ = self.tx.send(Signal::Wake);
    }

    pub fn observed(&self) -> Observed {
        lock(&self.observed).clone()
    }
}

/// Starts the thread. Its first sweep waits for a wake or a minute.
pub fn spawn(db: PathBuf, roots: Vec<Root>) -> Handle {
    let (tx, rx) = mpsc::channel();
    let handle = Handle { tx: tx.clone(), observed: Arc::default() };
    let observed = handle.observed.clone();
    thread::spawn(move || run(&db, &roots, &observed, &tx, &rx));
    handle
}

/// A recursive watcher, and the roots it holds.
type Watch = (RecommendedWatcher, Vec<PathBuf>);

/// The thread's loop. It keeps a sender of its own for the watcher, so the channel never closes.
fn run(db: &Path, roots: &[Root], observed: &Mutex<Observed>, tx: &Sender<Signal>, rx: &Receiver<Signal>) {
    let mut watch: Option<Watch> = None;
    let mut last: Option<Instant> = None;
    loop {
        if let Ok(Signal::Changed) = rx.recv_timeout(IDLE) {
            thread::sleep(SETTLE);
        }
        if let Some(ended) = last {
            thread::sleep(SPACING.saturating_sub(ended.elapsed()));
        }
        // The sweep below answers everything signalled so far.
        while rx.try_recv().is_ok() {}
        let open = tick(db, roots, observed);
        last = Some(Instant::now());
        if !open {
            watch = None;
        } else if add_watches(&mut watch, roots, tx) {
            // Whatever was written between that sweep and the new watch is read by one more.
            let _ = tx.send(Signal::Wake);
        }
    }
}

/// Watches every root that exists and is not watched yet; true when one was added. A root that cannot be watched is
/// tried again after the next sweep.
fn add_watches(watch: &mut Option<Watch>, roots: &[Root], tx: &Sender<Signal>) -> bool {
    if watch.is_none() {
        let tx = tx.clone();
        let watcher = notify::recommended_watcher(move |_: notify::Result<notify::Event>| {
            let _ = tx.send(Signal::Changed);
        });
        *watch = watcher.ok().map(|watcher| (watcher, Vec::new()));
    }
    let Some((watcher, held)) = watch else { return false };
    let before = held.len();
    for root in roots {
        if !held.contains(&root.dir) && root.dir.is_dir() && watcher.watch(&root.dir, RecursiveMode::Recursive).is_ok() {
            held.push(root.dir.clone());
        }
    }
    held.len() > before
}
