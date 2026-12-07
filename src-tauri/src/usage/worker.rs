//! The thread that counts. It sweeps the session folders when it is woken, when a file under one changes and when a
//! minute passes without either, and keeps what the last sweep saw of each folder.

use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;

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

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the screens are told about a read under way. It names no file and says nothing of time left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UsageProgress {
    pub first_read_done: bool,
    /// The share of bytes read: `None` between sweeps, in a sweep's first second and with nothing to read.
    pub percent: Option<u8>,
}

/// How far a sweep has got, as a share of bytes: nothing in its first second, and never 100 while it runs.
pub fn percent(done: u64, total: u64, running: Duration) -> Option<u8> {
    if running < Duration::from_secs(1) || total == 0 {
        return None;
    }
    Some((u128::from(done) * 100 / u128::from(total)).min(99) as u8)
}

/// A sweep under way: bytes read and to read (`tail::sweep_with_progress`), when it began, and whether the first read
/// had finished then. The thread writes the first-read key before its sweep ends, so the key cannot say this.
struct Reading {
    done: u64,
    total: u64,
    began: Instant,
    first_read_done: bool,
}

impl Reading {
    fn percent(&self) -> Option<u8> {
        percent(self.done, self.total, self.began.elapsed())
    }

    fn reply(&self) -> UsageProgress {
        UsageProgress { first_read_done: self.first_read_done, percent: self.percent() }
    }
}

/// One sweep. False when the gate is shut or the store could not answer: `observed` is then emptied, so no root claims
/// a state.
pub fn tick(db: &Path, roots: &[Root], observed: &Mutex<Observed>) -> bool {
    tick_with_progress(db, roots, observed, &mut |_, _| {})
}

/// `tick`, telling `on_bytes` how far the sweep has got.
fn tick_with_progress(db: &Path, roots: &[Root], observed: &Mutex<Observed>, on_bytes: &mut dyn FnMut(u64, u64)) -> bool {
    let mut seen: Vec<RootReport> = Vec::new();
    let swept = tail::sweep_with_progress(db, roots, &mut |report| {
        // A root reports again when one of its files refuses, after every root is listed. It keeps its place: Settings
        // names the refused folders in this order and reveals the first.
        match seen.iter_mut().find(|earlier| earlier.dir == report.dir) {
            Some(earlier) => *earlier = report,
            None => seen.push(report),
        }
    }, on_bytes);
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
    reading: Arc<Mutex<Option<Reading>>>,
}

impl Handle {
    pub fn wake(&self) {
        // A send fails only once the thread is gone, and then there is nothing to wake.
        let _ = self.tx.send(Signal::Wake);
    }

    pub fn observed(&self) -> Observed {
        lock(&self.observed).clone()
    }

    /// How far the sweep under way has got (`percent`); `None` between sweeps.
    pub fn progress(&self) -> Option<u8> {
        lock(&self.reading).as_ref().and_then(Reading::percent)
    }
}

/// The progress reply (`get_usage_progress`): the thread's sweep under way, or what the store says between sweeps.
pub fn usage_progress(worker: Option<&Handle>, db: &Path) -> rusqlite::Result<UsageProgress> {
    if let Some(reading) = worker.and_then(|worker| lock(&worker.reading).as_ref().map(Reading::reply)) {
        return Ok(reading);
    }
    let first_read_done = store::pref(&store::open_writer(db)?, store::FIRST_READ_KEY)?.is_some();
    Ok(UsageProgress { first_read_done, percent: None })
}

/// Starts the thread. Its first sweep waits for a wake or a minute. `on_changed` runs after a sweep that changed what
/// a screen shows, and `on_progress` whenever the progress reply differs from the last one it was given, and at a
/// sweep's end even when that reply repeats the last, if the sweep could have answered a screen with a percent.
pub fn spawn(
    db: PathBuf,
    roots: Vec<Root>,
    on_changed: impl Fn() + Send + 'static,
    on_progress: impl Fn(UsageProgress) + Send + 'static,
) -> Handle {
    spawn_with(db, roots, tick_with_progress, on_changed, on_progress)
}

/// `spawn` with the sweep passed in, for the tests that make one panic.
fn spawn_with(
    db: PathBuf,
    roots: Vec<Root>,
    sweep: impl Fn(&Path, &[Root], &Mutex<Observed>, &mut dyn FnMut(u64, u64)) -> bool + Send + 'static,
    on_changed: impl Fn() + Send + 'static,
    on_progress: impl Fn(UsageProgress) + Send + 'static,
) -> Handle {
    let (tx, rx) = mpsc::channel();
    let handle = Handle { tx: tx.clone(), observed: Arc::default(), reading: Arc::default() };
    let (observed, reading) = (handle.observed.clone(), handle.reading.clone());
    thread::Builder::new()
        .name(THREAD_NAME.to_owned())
        .spawn(move || run(&db, &roots, &observed, &reading, &tx, &rx, sweep, on_changed, on_progress))
        .expect("the counting thread starts");
    handle
}

/// A recursive watcher, and the roots it holds.
type Watch = (RecommendedWatcher, Vec<PathBuf>);

/// The thread's loop. It keeps a sender of its own for the watcher, so the channel never closes.
#[allow(clippy::too_many_arguments)]
fn run(
    db: &Path,
    roots: &[Root],
    observed: &Mutex<Observed>,
    reading: &Mutex<Option<Reading>>,
    tx: &Sender<Signal>,
    rx: &Receiver<Signal>,
    sweep: impl Fn(&Path, &[Root], &Mutex<Observed>, &mut dyn FnMut(u64, u64)) -> bool,
    on_changed: impl Fn(),
    on_progress: impl Fn(UsageProgress),
) {
    let mut watch: Option<Watch> = None;
    let mut last: Option<Instant> = None;
    let mut told: Option<UsageProgress> = None;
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
        let first_read_done = |stored: &Option<(i64, Option<String>)>| stored.as_ref().is_some_and(|(_, first)| first.is_some());
        let reading_first = first_read_done(&before.1);
        // Before the first sweep, the screens hold what they asked for themselves.
        told.get_or_insert(UsageProgress { first_read_done: reading_first, percent: None });
        let mut tell = |reply: UsageProgress, again: bool| {
            if told.replace(reply) != Some(reply) || again {
                on_progress(reply);
            }
        };
        let began = Instant::now();
        let open = panic::catch_unwind(AssertUnwindSafe(|| {
            sweep(db, roots, observed, &mut |done, total| {
                let reply = lock(reading).insert(Reading { done, total, began, first_read_done: reading_first }).reply();
                tell(reply, false);
            })
        }))
        .unwrap_or_else(|_| {
            // What a panic leaves unfinished is unknown, as on a sweep error. The payload is not read: it could quote
            // a session line.
            *lock(observed) = Observed::default();
            false
        });
        // However the sweep ended, before anything is told, so no screen reads it as still under way. A screen that asked
        // after the first second may hold a percent no event carried (`total` is fixed and time only grows, so one that
        // could have been answered is still answerable now): its end is told even when it is what was last sent.
        let answered = lock(reading).take().is_some_and(|reading| reading.percent().is_some());
        last = Some(Instant::now());
        let after = snapshot(db, observed);
        tell(UsageProgress { first_read_done: first_read_done(&after.1), percent: None }, answered);
        if after != before {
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

/// False for an event that names only `-shm` files. Every read of a WAL database rewrites its `-shm`, Hanger's own
/// read of OpenCode's included, and it holds no calls: OpenCode's writes also touch `-wal`, which still wakes.
fn wakes(event: &notify::Event) -> bool {
    event.paths.is_empty() || event.paths.iter().any(|p| !p.to_string_lossy().ends_with("-shm"))
}

/// Session files sit at any depth under a root, so those are watched whole. OpenCode's root holds its database at the
/// top and busy folders with no calls below (`log/`, `snapshot/`, `worktree/` …), so only its top level is watched.
fn watch_mode(root: &Root) -> RecursiveMode {
    if root.engine == super::Engine::OpenCode { RecursiveMode::NonRecursive } else { RecursiveMode::Recursive }
}

/// Watches every root that exists and is not watched yet; true when one was added. A root that cannot be watched is
/// tried again after the next sweep.
fn add_watches(watch: &mut Option<Watch>, roots: &[Root], tx: &Sender<Signal>) -> bool {
    if watch.is_none() {
        let tx = tx.clone();
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if event.as_ref().map_or(true, wakes) {
                let _ = tx.send(Signal::Changed);
            }
        });
        *watch = watcher.ok().map(|watcher| (watcher, Vec::new()));
    }
    let Some((watcher, held)) = watch else { return false };
    let before = held.len();
    for root in roots {
        if !held.contains(&root.dir) && root.dir.is_dir() && watcher.watch(&root.dir, watch_mode(root)).is_ok() {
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

    fn event(paths: &[&str]) -> notify::Event {
        paths.iter().fold(notify::Event::new(notify::EventKind::Any), |e, p| e.add_path(PathBuf::from(p)))
    }

    // OpenCode's database files sit at the root; `log/`, `snapshot/`, `worktree/` and its other folders change with
    // every session and hold no calls (--dev review 2026-12-07, finding 2).
    #[test]
    fn opencodes_folder_is_watched_at_its_top_level_only() {
        let root = |engine, dir: &str| Root { engine, dir: PathBuf::from(dir) };
        assert_eq!(watch_mode(&root(Engine::OpenCode, "/h/.local/share/opencode")), RecursiveMode::NonRecursive);
        assert_eq!(watch_mode(&root(Engine::ClaudeCode, "/h/.claude/projects")), RecursiveMode::Recursive);
        assert_eq!(watch_mode(&root(Engine::Codex, "/h/.codex/sessions")), RecursiveMode::Recursive);
    }

    // Every read of a WAL database rewrites its `-shm`, Hanger's own read-only one included (measured 2026-12-07), so
    // a wake on it would sweep again every 5 s for as long as OpenCode's folder is watched.
    #[test]
    fn a_change_to_a_shm_file_alone_wakes_no_sweep() {
        assert!(!wakes(&event(&["/h/.local/share/opencode/opencode.db-shm"])));
        assert!(wakes(&event(&["/h/.local/share/opencode/opencode.db-shm", "/h/.local/share/opencode/opencode.db-wal"])));
        assert!(wakes(&event(&["/h/.local/share/opencode/opencode.db-wal"])));
        assert!(wakes(&event(&["/h/.claude/projects/p/s.jsonl"])));
        assert!(wakes(&event(&[])), "an event naming no path may be a rescan, and still wakes");
    }

    // Here and not in tests/: no input is known to make a sweep panic, so one that does is passed in.
    #[test]
    fn a_panicking_sweep_forgets_what_was_seen_and_leaves_the_thread_running() {
        let ticks = Arc::new(AtomicUsize::new(0));
        let counted = ticks.clone();
        let handle = spawn_with(PathBuf::new(), Vec::new(), move |_, _, _, _| {
            if counted.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("a planted panic");
            }
            false
        }, || {}, |_| {});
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
        let handle = spawn_with(PathBuf::new(), Vec::new(), move |_, _, _, _| {
            *seen.lock().unwrap() = Some(thread::current().name().map(str::to_owned));
            false
        }, || {}, |_| {});
        handle.wake();
        wait_until("a sweep", || named.lock().unwrap().is_some());
        assert_eq!(named.lock().unwrap().take().unwrap().as_deref(), Some(THREAD_NAME));
    }

    // Here and not in tests/: no input is known to make a sweep panic, so one that does is passed in.
    #[test]
    fn progress_is_gone_after_a_sweep_that_panics() {
        let told = Arc::new(Mutex::new(Vec::new()));
        let heard = told.clone();
        let handle = spawn_with(PathBuf::new(), Vec::new(), |_, _, _, on_bytes: &mut dyn FnMut(u64, u64)| {
            on_bytes(1, 2);
            thread::sleep(Duration::from_millis(1100));
            // Told twice with the same answer, it is passed on once.
            on_bytes(1, 2);
            on_bytes(1, 2);
            panic!("a planted panic");
        }, || {}, move |reply| heard.lock().unwrap().push(reply));

        handle.wake();
        wait_until("the end of the sweep is told", || told.lock().unwrap().len() == 2);

        let reading = UsageProgress { first_read_done: false, percent: Some(50) };
        let idle = UsageProgress { first_read_done: false, percent: None };
        assert_eq!(*told.lock().unwrap(), [reading, idle]);
        assert_eq!(handle.progress(), None);
    }

    /// What a sweep that reports once in its first second and runs on past it sends, checking on the way that a screen
    /// asking in that stretch is answered with a percent.
    fn told_after_a_slow_sweep(db: PathBuf, panics: bool) -> Vec<UsageProgress> {
        let told = Arc::new(Mutex::new(Vec::new()));
        let heard = told.clone();
        // The sweep runs on until the percent has been seen, however slowly this thread polls.
        let (seen, held) = mpsc::channel::<()>();
        let held = Mutex::new(held);
        let handle = spawn_with(db.clone(), Vec::new(), move |_, _, _, on_bytes: &mut dyn FnMut(u64, u64)| {
            on_bytes(50, 100);
            // Bounded, so a failed wait below cannot park the thread for good.
            let _ = lock(&held).recv_timeout(Duration::from_secs(30));
            assert!(!panics, "a planted panic");
            true
        }, || {}, move |reply| heard.lock().unwrap().push(reply));

        handle.wake();
        wait_until("a screen that asks is told a percent", || usage_progress(Some(&handle), &db).is_ok_and(|r| r.percent == Some(50)));
        seen.send(()).unwrap();
        wait_until("the end is told", || !told.lock().unwrap().is_empty());
        thread::sleep(Duration::from_millis(200));
        let told = told.lock().unwrap().clone();
        told
    }

    // No report after the first second carried a percent, so the end reply equals the last one sent; it is sent anyway.
    #[test]
    fn a_read_that_could_have_shown_a_percent_is_told_when_it_ends() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("hanger.db");
        crate::preferences::PreferencesStore::new(&db).unwrap().set_preference(store::FIRST_READ_KEY, "true").unwrap();
        assert_eq!(told_after_a_slow_sweep(db, false), [UsageProgress { first_read_done: true, percent: None }], "a later read");

        // A first read that panics writes no key: its end is the same reply as its start.
        assert_eq!(told_after_a_slow_sweep(PathBuf::new(), true), [UsageProgress { first_read_done: false, percent: None }], "a first read that panics");
    }

    // The counting thread writes the first-read key at the end of the sweep, while the sweep is still under way.
    #[test]
    fn a_first_read_is_not_told_as_done_before_its_sweep_ends() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("hanger.db");
        crate::preferences::PreferencesStore::new(&db).unwrap();
        let (ended, end) = mpsc::channel::<()>();
        let (written, at_end) = mpsc::channel();
        let end = Mutex::new(end);
        let handle = spawn_with(db.clone(), Vec::new(), move |db, _, _, on_bytes: &mut dyn FnMut(u64, u64)| {
            on_bytes(1, 2);
            let conn = store::open_writer(db).unwrap();
            conn.execute("INSERT INTO preferences (key, value) VALUES (?1, 'true')", [store::FIRST_READ_KEY]).unwrap();
            written.send(()).unwrap();
            let _ = lock(&end).recv();
            true
        }, || {}, |_| {});
        let first_read = UsageProgress { first_read_done: false, percent: None };
        assert_eq!(usage_progress(Some(&handle), &db).unwrap(), first_read, "before the sweep");

        handle.wake();
        at_end.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(usage_progress(Some(&handle), &db).unwrap(), first_read, "the key is written, the sweep runs on");

        drop(ended);
        wait_until("the sweep ends", || usage_progress(Some(&handle), &db).unwrap().first_read_done);
        assert_eq!(usage_progress(None, &db).unwrap(), UsageProgress { first_read_done: true, percent: None });
    }
}
