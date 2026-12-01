//! Run one program and hand back each line it prints, as it prints it.
//!
//! The streaming sibling of `run::run_capture_inheriting`. Nothing is logged from this
//! module, on any path: a CLI's output can carry account details.

use std::path::Path;
use std::pin::pin;
use std::process::Stdio;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;

/// How long a child gets to act on SIGINT before it is killed.
const GRACE: Duration = Duration::from_secs(3);

/// How long stdout may stay open after the child itself has exited: a
/// grandchild that inherited the pipe must not hold the run open.
const DRAIN: Duration = Duration::from_secs(1);

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The program ran to its own end. `code` is `None` when a signal ended it.
    Exited { code: Option<i32> },
    TimedOut,
    Cancelled,
    /// `program` is not an absolute path, or could not be started.
    NotStarted,
}

/// A cancel switch: clone it, hand one copy to `run_streaming`, call
/// `cancel()` on another.
#[derive(Clone)]
pub struct CancelToken {
    tx: Arc<watch::Sender<bool>>,
    rx: watch::Receiver<bool>,
    /// The running child's process group id, 0 while there is none. Set by
    /// `run_streaming` after the spawn and cleared when it returns.
    pgid: Arc<AtomicI32>,
}

impl CancelToken {
    pub fn new() -> Self {
        let (tx, rx) = watch::channel(false);
        Self { tx: Arc::new(tx), rx, pgid: Arc::new(AtomicI32::new(0)) }
    }

    pub fn cancel(&self) {
        let _ = self.tx.send(true);
    }

    /// SIGKILL to the live child's group, inline: for an exit that runs no
    /// destructor, where cancelling would never be acted on. Never signals a
    /// group id of 1 or less (0, 1 and -1 would reach far more than the child).
    /// `true` when a signal was sent. The id is cleared when `run_streaming`
    /// returns, after its own final kill, so a reaped leader's id is not reused here.
    pub fn kill_group(&self) -> bool {
        let pgid = self.pgid.load(Ordering::SeqCst);
        // SAFETY: a negative pid addresses the group; ESRCH when empty is fine.
        pgid > 1 && unsafe { libc::kill(-pgid, libc::SIGKILL) } == 0
    }

    /// Record the group id of a child that outlives any one call, as
    /// `run_streaming` does for its own: `kill_group` then reaches it. The
    /// returned guard kills the group when dropped and clears the id.
    /// Not a group (`pgid` of 1 or less) records nothing and signals nothing.
    pub fn watch_group(&self, pgid: i32) -> Group {
        let pgid = (pgid > 1).then_some(pgid);
        self.pgid.store(pgid.unwrap_or(0), Ordering::SeqCst);
        Group(pgid, self.pgid.clone())
    }

    /// Resolves once `cancel()` has been called.
    pub async fn cancelled(&mut self) {
        // The sender lives in this token, so the channel cannot close under us.
        let _ = self.rx.wait_for(|c| *c).await;
    }
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

/// Signals the child's whole process group, and does so once more on drop: a
/// run dropped mid-way (an app exit) leaves no group member behind. The child
/// is its own group leader, so the group id is its pid.
pub struct Group(Option<i32>, Arc<AtomicI32>);

impl Group {
    fn signal(&self, sig: i32) {
        if let Some(pgid) = self.0 {
            // SAFETY: a negative pid addresses the group; ESRCH when empty is fine.
            unsafe { libc::kill(-pgid, sig) };
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        self.signal(libc::SIGKILL);
        self.1.store(0, Ordering::SeqCst);
    }
}

/// Run `program` and call `on_line` with each stdout line, without its
/// newline; a last line with no newline is delivered too.
///
/// - No shell. The environment is cleared: the child gets only `envs`, so
///   nothing of this process (`CLAUDE_CODE_CHILD_SESSION` included) leaks in.
/// - `stdin` is written in full, then closed. Stderr is discarded.
/// - The child leads its own process group. On cancel or timeout the group
///   gets SIGINT, then `GRACE` (stdout keeps being read, so a shutdown tail
///   still reaches `on_line`), then SIGKILL. The direct child is reaped
///   before this returns.
/// - After the child exits, stdout is read for at most `DRAIN`, then the
///   group is killed: a program that exits cleanly while a grandchild holds
///   the pipe still ends `Exited`.
/// - Dropping this future kills the child (`kill_on_drop`) and its group.
pub async fn run_streaming(
    program: &Path,
    args: &[String],
    stdin: Option<&[u8]>,
    envs: &[(String, String)],
    cwd: &Path,
    timeout: Duration,
    mut cancel: CancelToken,
    mut on_line: impl FnMut(&str),
) -> Ended {
    if !program.is_absolute() {
        return Ended::NotStarted;
    }
    let Ok(mut child) = Command::new(program)
        .args(args)
        .env_clear()
        .envs(envs.iter().map(|(k, v)| (k, v)))
        .current_dir(cwd)
        .process_group(0)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        return Ended::NotStarted;
    };
    let group = Group(child.id().map(|p| p as i32), cancel.pgid.clone());
    cancel.pgid.store(group.0.unwrap_or(0), Ordering::SeqCst);

    let input = child.stdin.take();
    let Some(output) = child.stdout.take() else {
        let _ = child.kill().await;
        return Ended::NotStarted;
    };

    let mut feed = pin!(async {
        if let (Some(mut pipe), Some(bytes)) = (input, stdin) {
            // A child that exits without reading answers through its status.
            let _ = pipe.write_all(bytes).await;
            let _ = pipe.shutdown().await;
        }
    });
    let mut read = pin!(async {
        let mut reader = BufReader::new(output);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if buf.last() == Some(&b'\n') {
                        buf.pop();
                    }
                    on_line(&String::from_utf8_lossy(&buf));
                }
            }
        }
    });
    let mut deadline = pin!(tokio::time::sleep(timeout));
    let (mut fed, mut read_done) = (false, false);
    let mut status = None;
    let mut why = None;

    // The child is owned out here, as in `run_capture_inheriting`: the run ends when it
    // exits, however long stdout stays open.
    while why.is_none() && status.is_none() {
        tokio::select! {
            _ = &mut feed, if !fed => fed = true,
            _ = &mut read, if !read_done => read_done = true,
            st = child.wait() => status = Some(st),
            _ = &mut deadline => why = Some(Ended::TimedOut),
            _ = cancel.cancelled() => why = Some(Ended::Cancelled),
        }
    }

    if why.is_some() {
        group.signal(libc::SIGINT);
        let waited = tokio::time::timeout(GRACE, async {
            loop {
                tokio::select! {
                    _ = &mut read, if !read_done => read_done = true,
                    st = child.wait() => break st,
                }
            }
        })
        .await;
        if waited.is_err() {
            group.signal(libc::SIGKILL);
            let _ = child.kill().await;
        }
    }
    if !read_done {
        let _ = tokio::time::timeout(DRAIN, &mut read).await;
    }
    // `group` kills what is left when it drops, at the end of this function.
    why.unwrap_or(Ended::Exited { code: status.and_then(|s| s.ok()).and_then(|s| s.code()) })
}
