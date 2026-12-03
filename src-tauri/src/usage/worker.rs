//! The thread that counts. It sweeps the session folders when it is woken, when a file under one changes and when a
//! minute passes without either, and keeps what the last sweep saw of each folder.

use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use super::store::{self, Commit};
use super::tail::{self, Root, RootReport};

/// The counting thread's name. It alone reads session lines, so crash reporting drops what a panic on it says.
pub const THREAD_NAME: &str = "usage-count";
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
    let open = matches!(swept, Ok(Commit::Written))
        && store::open_writer(db).is_ok_and(|conn| {
            let open = store::may_read(&conn);
            if open {
                // OR IGNORE: written once. A write that fails is tried again by the next sweep, and does not shut it.
                let _ = conn.execute("INSERT OR IGNORE INTO preferences (key, value) VALUES (?1, 'true')", [store::FIRST_READ_KEY]);
            }
            open
        });
    *lock(observed) = Observed(if open { seen } else { Vec::new() });
    open
}

/// What a tick can change that a screen shows: the roots' states, how many calls are held, and the first read.
/// A store that cannot be asked reads as `None`, which never panics the thread.
fn snapshot(db: &Path, observed: &Mutex<Observed>) -> (Observed, Option<(i64, Option<String>)>) {
    let stored = store::open_writer(db).ok().and_then(|conn| {
        let calls = conn.query_row("SELECT count(*) FROM usage_event", [], |r| r.get(0)).ok()?;
        Some((calls, store::pref(&conn, store::FIRST_READ_KEY).ok()?))
    });
    (lock(observed).clone(), stored)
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

/// Starts the thread. Its first sweep waits for a wake or a minute. `on_changed` runs after a sweep that changed what
/// a screen shows.
pub fn spawn(db: PathBuf, roots: Vec<Root>, on_changed: impl Fn() + Send + 'static) -> Handle {
    spawn_with(db, roots, tick, on_changed)
}

/// `spawn` with the sweep passed in, for the test that makes one panic.
fn spawn_with(
    db: PathBuf,
    roots: Vec<Root>,
    sweep: impl Fn(&Path, &[Root], &Mutex<Observed>) -> bool + Send + 'static,
    on_changed: impl Fn() + Send + 'static,
) -> Handle {
    let (tx, rx) = mpsc::channel();
    let handle = Handle { tx: tx.clone(), observed: Arc::default() };
    let observed = handle.observed.clone();
    thread::Builder::new()
        .name(THREAD_NAME.to_owned())
        .spawn(move || run(&db, &roots, &observed, &tx, &rx, sweep, on_changed))
        .expect("the counting thread starts");
    handle
}

/// A recursive watcher, and the roots it holds.
type Watch = (RecommendedWatcher, Vec<PathBuf>);

/// The thread's loop. It keeps a sender of its own for the watcher, so the channel never closes.
fn run(
    db: &Path,
    roots: &[Root],
    observed: &Mutex<Observed>,
    tx: &Sender<Signal>,
    rx: &Receiver<Signal>,
    sweep: impl Fn(&Path, &[Root], &Mutex<Observed>) -> bool,
    on_changed: impl Fn(),
) {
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
        let before = snapshot(db, observed);
        let open = panic::catch_unwind(AssertUnwindSafe(|| sweep(db, roots, observed))).unwrap_or_else(|_| {
            // What a panic leaves unfinished is unknown, as on a sweep error. The payload is not read: it could quote
            // a session line.
            *lock(observed) = Observed::default();
            false
        });
        last = Some(Instant::now());
        if snapshot(db, observed) != before {
            on_changed();
        }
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::usage::tail::SourceState;
    use crate::usage::Engine;

    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let until = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < until, "not within 10 s: {what}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    // Here and not in tests/: no input is known to make a sweep panic, so one that does is passed in.
    #[test]
    fn a_panicking_sweep_forgets_what_was_seen_and_leaves_the_thread_running() {
        let ticks = Arc::new(AtomicUsize::new(0));
        let counted = ticks.clone();
        let handle = spawn_with(PathBuf::new(), Vec::new(), move |_, _, _| {
            if counted.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("a planted panic");
            }
            false
        }, || {});
        let seen = RootReport { engine: Engine::ClaudeCode, dir: "/r".into(), state: SourceState::Readable, blocked: None };
        *lock(&handle.observed) = Observed(vec![seen]);

        handle.wake();
        wait_until("the earlier sweep's states are gone", || handle.observed() == Observed::default());
        handle.wake();
        wait_until("a second sweep", || ticks.load(Ordering::SeqCst) == 2);
    }

    #[test]
    fn the_sweep_runs_on_a_thread_of_that_name() {
        let named = Arc::new(Mutex::new(None));
        let seen = named.clone();
        let handle = spawn_with(PathBuf::new(), Vec::new(), move |_, _, _| {
            *seen.lock().unwrap() = Some(thread::current().name().map(str::to_owned));
            false
        }, || {});
        handle.wake();
        wait_until("a sweep", || named.lock().unwrap().is_some());
        assert_eq!(named.lock().unwrap().take().unwrap().as_deref(), Some(THREAD_NAME));
    }
}
