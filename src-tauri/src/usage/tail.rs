//! The sweep: walks each engine's session folders, reads each file from where the last sweep stopped, and commits
//! the calls with the new offset; then reads OpenCode's database (`opencode::read_db`). Backfill and follow are the
//! same code path.
//!
//! Ported from CodeBurn (MIT, Copyright (c) 2026 AgentSeal; THIRD-PARTY-NOTICES.md),
//! commit c69d597355e250accf6f4f94bdee428c2c82198a: src/parser.ts (recursive session and subagent discovery),
//! src/fs-utils.ts:28-37 (a `.zst` read through a decoder) and src/providers/codex.ts:683-686 (the plain twin wins).
//! Differs: its `collectJsonlFiles` takes a project folder's own `.jsonl` files and those under `subagents/` (the
//! project's and each session folder's), symlinked files and session folders included. This walk takes every `.jsonl`
//! at any depth under a root, and under a Codex root every `.jsonl.zst` without a plain twin in its folder, and
//! follows no link below the root. CodeBurn matches twins by name across the live and archived folders; here that
//! pair is read twice and the `(engine, call_id)` key keeps each call once.
//!
//! Nothing here stores a path: the store knows a file by the blake3 of its path and a session by a blake3 of its key.
//! A root's report does hand paths to the caller.

use std::cell::Cell;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use regex::bytes::Regex;
use rusqlite::Connection;
use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};
use ruzstd::decoding::{BlockDecodingStrategy, FrameDecoder};
use walkdir::WalkDir;

use super::store::{self, Commit, SourceRow};
use super::{claude, codex, opencode, BadLine, Call, Engine, Parsed};
use crate::agents::engine_base;
use crate::scanner::{classify_denial, nearest_that_answers, Denial};

/// A longer line is not buffered: it is read past and counted as skipped.
pub const MAX_LINE: usize = 32 * 1024 * 1024;
const BATCH_CALLS: usize = 1_000;
const BATCH_BYTES: u64 = 16 * 1024 * 1024;
/// How much of one file is read between two questions of the gate, so Turn off does not wait for a batch to fill.
// shortcut: asked between lines, so a line already begun is read to its end first; ask inside `next_line` if lines
// over `MAX_LINE` turn up long enough to matter.
const GATE_BYTES: u64 = 1024 * 1024;

/// One folder an engine writes session files under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub engine: Engine,
    pub dir: PathBuf,
}

/// Claude Code's projects folder and Codex's live and archived sessions, wherever `CLAUDE_CONFIG_DIR` and
/// `CODEX_HOME` put them, and the folder of OpenCode's database.
pub fn roots(home: &Path) -> Vec<Root> {
    let codex = engine_base(home, ".codex");
    vec![
        Root { engine: Engine::ClaudeCode, dir: engine_base(home, ".claude").join("projects") },
        Root { engine: Engine::Codex, dir: codex.join("sessions") },
        Root { engine: Engine::Codex, dir: codex.join("archived_sessions") },
        Root { engine: Engine::OpenCode, dir: home.join(".local/share/opencode") },
    ]
}

/// What a root looked like to the last sweep, worst first: `BlockedByMacos`, `NotReadable`, `Readable`, `Missing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    Missing,
    Readable,
    BlockedByMacos,
    NotReadable,
}

impl SourceState {
    fn rank(self) -> u8 {
        match self {
            SourceState::Missing => 0,
            SourceState::Readable => 1,
            SourceState::NotReadable => 2,
            SourceState::BlockedByMacos => 3,
        }
    }

    fn is_refusal(self) -> bool {
        self.rank() >= SourceState::NotReadable.rank()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootReport {
    pub engine: Engine,
    pub dir: PathBuf,
    pub state: SourceState,
    /// The first folder or file that refused as `state` says, or the nearest folder above it that can be looked up: a
    /// macOS refusal replaces a plain one found before it.
    pub blocked: Option<PathBuf>,
}

impl RootReport {
    /// Keeps the worse state, with the path that gave it when it is a refusal; returns whether the report changed.
    fn note(&mut self, state: SourceState, path: &Path) -> bool {
        let worse = state.rank() > self.state.rank();
        if worse {
            self.state = state;
            if state.is_refusal() {
                self.blocked = Some(path.to_path_buf());
            }
        }
        worse
    }

    /// `note` for a path that failed. A refused one is named by what Finder can show.
    fn note_failed(&mut self, state: SourceState, path: &Path) -> bool {
        self.note(state, if state.is_refusal() { nearest_that_answers(path) } else { path })
    }
}

/// `None` is a read that worked. An error that is neither a denial nor a missing path is still not readable.
pub fn state_for_error(e: Option<&io::Error>) -> SourceState {
    match e {
        None => SourceState::Readable,
        Some(e) if e.kind() == io::ErrorKind::NotFound => SourceState::Missing,
        Some(e) => match classify_denial(Some(e)) {
            Some(Denial::MacosBlocked) => SourceState::BlockedByMacos,
            _ => SourceState::NotReadable,
        },
    }
}

/// Reads every root once, committing as it goes. `Refused` (`store::reading_allowed` says no, asked
/// before each root is listed, before each file is opened and every `GATE_BYTES` within one) ends the sweep; an `Err`
/// is the store's. Every root is listed before any file is read. A file that cannot be
/// read is reported through `on_root`, which fires once a root is listed and again when one of its files refuses.
pub fn sweep(db: &Path, roots: &[Root], on_root: &mut dyn FnMut(RootReport)) -> rusqlite::Result<Commit> {
    sweep_with_progress(db, roots, on_root, &mut |_, _| {})
}

/// `sweep`, telling `on_bytes` (done, total) once every root is listed, every `GATE_BYTES` within a file and after each
/// file. A first read (`store::FIRST_READ_KEY` unset) totals every listed file's size and starts from the bytes earlier
/// sweeps read; a later one totals the bytes pending and starts from 0. A file that refuses counts as read, and bytes
/// written after the listing are not counted.
pub fn sweep_with_progress(
    db: &Path,
    roots: &[Root],
    on_root: &mut dyn FnMut(RootReport),
    on_bytes: &mut dyn FnMut(u64, u64),
) -> rusqlite::Result<Commit> {
    let mut conn = store::open_writer(db)?;
    if !store::reading_allowed(&conn)? {
        return Ok(Commit::Refused);
    }
    let known = store::sources(&conn)?;
    let first_read = store::pref(&conn, store::FIRST_READ_KEY)?.is_none();
    let claude_lines = Regex::new(r#""tool_use"|<command-name>"#).expect("a fixed pattern");
    let codex_lines = Regex::new("McpToolCall|mcp_tool_call_end").expect("a fixed pattern");
    let mut line = Vec::new();
    let (mut done, mut total) = (0, 0);
    let mut listed = Vec::with_capacity(roots.len());
    let mut databases = Vec::new();
    for root in roots {
        if !store::reading_allowed(&conn)? {
            return Ok(Commit::Refused);
        }
        if root.engine == Engine::OpenCode {
            let report = opencode::list_db(root);
            on_root(report.clone());
            databases.push((root, report));
            continue;
        }
        let (files, report) = list(root);
        on_root(report.clone());
        let mut to_read = Vec::new();
        for (path, meta) in files {
            let path_hash = blake3::hash(path.as_os_str().as_bytes()).to_hex().to_string();
            let prior = known.get(&(root.engine.id().to_string(), path_hash.clone()));
            let size = meta.size();
            let skip = prior.is_some_and(|row| unchanged(row, &meta));
            // A changed `.zst` is read again from its start.
            let read = if skip {
                size
            } else if is_zst(&path) {
                0
            } else {
                prior.filter(|row| resumes(row, &meta)).map_or(0, |row| row.offset)
            };
            if first_read {
                (done, total) = (done + read, total + size);
            } else {
                total += size - read;
            }
            if !skip {
                to_read.push((path, path_hash, prior, size - read));
            }
        }
        listed.push((root, to_read, report));
    }
    on_bytes(done, total);
    for (root, files, mut report) in listed {
        let prefilter = match root.engine {
            Engine::ClaudeCode => &claude_lines,
            Engine::Codex => &codex_lines,
            Engine::OpenCode => unreachable!("read by opencode::read_db"),
        };
        for (path, path_hash, prior, pending) in files {
            if !store::reading_allowed(&conn)? {
                return Ok(Commit::Refused);
            }
            let file = Source { root, path: &path, path_hash: &path_hash, prior, prefilter, gate: store::reading_allowed };
            let start = done;
            match file.read(&mut conn, &mut line, &mut |read| on_bytes(start + read.min(pending), total)) {
                Ok(Commit::Written) => {}
                Ok(Commit::Refused) => return Ok(Commit::Refused),
                Err(Failed::Store(e)) => return Err(e),
                Err(Failed::File(e)) => {
                    if report.note_failed(state_for_error(Some(&e)), &path) {
                        on_root(report.clone());
                    }
                }
            }
            // Read, refused or grown since the listing: what the listing saw is done.
            done = start + pending;
            on_bytes(done, total);
        }
    }
    // After every file root: a database read adds nothing to the bytes told.
    for (root, mut report) in databases {
        if report.state != SourceState::Readable {
            continue;
        }
        if !store::reading_allowed(&conn)? {
            return Ok(Commit::Refused);
        }
        let listed = report.clone();
        if opencode::read_db(&mut conn, root, &mut report, store::reading_allowed)? == Commit::Refused {
            return Ok(Commit::Refused);
        }
        if report != listed {
            on_root(report);
        }
    }
    Ok(Commit::Written)
}

/// The root's session files, a session's own file before the files under it, and how the walk went.
fn list(root: &Root) -> (Vec<(PathBuf, Metadata)>, RootReport) {
    let mut report = RootReport { engine: root.engine, dir: root.dir.clone(), state: SourceState::Missing, blocked: None };
    let mut files = Vec::new();
    for entry in WalkDir::new(&root.dir) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                report.note_failed(walk_state(&e), e.path().unwrap_or(&root.dir));
                continue;
            }
        };
        if entry.depth() == 0 {
            report.note(SourceState::Readable, entry.path());
        }
        // `*.jsonl.superseded-*` does not end in `.jsonl`; a `.jsonl.zst` is Codex's compressed rollout.
        let name = entry.file_name().as_bytes();
        let zst = root.engine == Engine::Codex && name.ends_with(b".jsonl.zst");
        if !entry.file_type().is_file() || !(name.ends_with(b".jsonl") || zst) {
            continue;
        }
        match entry.metadata() {
            Ok(meta) => files.push((entry.depth(), entry.into_path(), meta)),
            Err(e) => {
                report.note_failed(walk_state(&e), entry.path());
            }
        }
    }
    // While Codex compresses a rollout both forms exist; the plain one wins, because it may still be growing.
    let plain: HashSet<PathBuf> = files.iter().filter(|f| !is_zst(&f.1)).map(|f| f.1.clone()).collect();
    files.retain(|(_, path, _)| !is_zst(path) || !plain.contains(&path.with_extension("")));
    // Shallower first, so a session's own copy of a call is claimed before its subagents' copies.
    files.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    (files.into_iter().map(|(_, path, meta)| (path, meta)).collect(), report)
}

fn walk_state(e: &walkdir::Error) -> SourceState {
    e.io_error().map_or(SourceState::NotReadable, |e| state_for_error(Some(e)))
}

/// A compressed Codex rollout: `list` takes one only under a Codex root.
fn is_zst(path: &Path) -> bool {
    path.as_os_str().as_bytes().ends_with(b".jsonl.zst")
}

fn mtime_ns(meta: &Metadata) -> i64 {
    meta.mtime().saturating_mul(1_000_000_000).saturating_add(meta.mtime_nsec())
}

fn unchanged(row: &SourceRow, meta: &Metadata) -> bool {
    (row.dev, row.inode, row.size, row.mtime_ns) == (meta.dev(), meta.ino(), meta.size() as i64, mtime_ns(meta))
}

/// Whether a read of this file goes on from the row's offset: the same file, not shorter than what was read.
fn resumes(row: &SourceRow, meta: &Metadata) -> bool {
    (row.dev, row.inode) == (meta.dev(), meta.ino()) && row.offset <= meta.size()
}

enum Failed {
    Store(rusqlite::Error),
    File(io::Error),
}

impl From<io::Error> for Failed {
    fn from(e: io::Error) -> Self {
        Failed::File(e)
    }
}

impl From<rusqlite::Error> for Failed {
    fn from(e: rusqlite::Error) -> Self {
        Failed::Store(e)
    }
}

/// How one line ended.
enum Line {
    Whole,
    /// Over `MAX_LINE`, read past to its newline and not kept.
    TooLong,
    /// No newline yet: left for a later sweep.
    Unfinished,
}

/// Reads one line into `line`, never holding more than `MAX_LINE` bytes of it. Returns how it ended and the bytes
/// consumed.
fn next_line(src: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<(Line, u64)> {
    line.clear();
    let mut read = src.by_ref().take(MAX_LINE as u64 + 1).read_until(b'\n', line)? as u64;
    if line.last() == Some(&b'\n') {
        return Ok((Line::Whole, read));
    }
    if line.len() <= MAX_LINE {
        return Ok((Line::Unfinished, read));
    }
    loop {
        line.clear();
        let n = src.by_ref().take(1 << 20).read_until(b'\n', line)?;
        read += n as u64;
        if n == 0 {
            return Ok((Line::Unfinished, read));
        }
        if line.last() == Some(&b'\n') {
            line.clear();
            return Ok((Line::TooLong, read));
        }
    }
}

struct Source<'a> {
    root: &'a Root,
    path: &'a Path,
    path_hash: &'a str,
    prior: Option<&'a SourceRow>,
    prefilter: &'a Regex,
    /// What is asked while the file is read: `store::reading_allowed`, passed in so a test can shut it mid-file.
    gate: fn(&Connection) -> rusqlite::Result<bool>,
}

impl Source<'_> {
    /// `progress` is told the bytes read past the starting offset every `GATE_BYTES`.
    fn read(&self, conn: &mut Connection, line: &mut Vec<u8>, progress: &mut dyn FnMut(u64)) -> Result<Commit, Failed> {
        // The listing saw a regular file. One swapped since for a link is not followed, a FIFO is not waited on, and
        // whatever is not a regular file is skipped, as the walk skips it.
        // shortcut: a parent folder swapped for a link is still followed; refusing links in every part of the path
        // (`O_NOFOLLOW_ANY`) would refuse a linked root too.
        let file = match File::options().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(self.path) {
            Err(e) if e.raw_os_error() == Some(libc::ELOOP) => return Ok(Commit::Written),
            opened => opened?,
        };
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Ok(Commit::Written);
        }
        let (dev, inode, size, mtime_ns) = (meta.dev(), meta.ino(), meta.size(), mtime_ns(&meta));
        // A `.zst` is read whole every time its stat changes: a decoder cannot start mid-archive. `Some` says so, and
        // holds whether it failed to decode.
        let decode_failed = Cell::new(false);
        let zst = is_zst(self.path).then_some(&decode_failed);
        // shortcut: a file rewritten in place (same inode, not shorter than the offset) is read as an append, so
        // changed bytes before the offset are never seen; compare a hash of those bytes if real files show it.
        let (mut offset, mut skipped) = match self.prior {
            Some(row) if zst.is_none() && resumes(row, &meta) => (row.offset, row.skipped),
            _ => (0, 0),
        };
        let start = offset;
        let rel = self.path.strip_prefix(&self.root.dir).unwrap_or(self.path);
        let session_ref = session_ref(self.root.engine, rel);
        let in_subagent_file = rel.components().any(|c| c.as_os_str() == "subagents");
        let mut reader = open_at(&file, 0, size, zst)?;
        // Read on every open, a resumed one too: it carries the fork's replay bound.
        let head = match self.root.engine {
            Engine::Codex => match next_line(&mut reader, line)? {
                (Line::Whole, _) => codex::head(line),
                _ => codex::Head::default(),
            },
            Engine::ClaudeCode => codex::Head::default(),
            Engine::OpenCode => unreachable!("read by opencode::read_db"),
        };
        // A stream cannot seek back, so an archive is decoded again from its start and its first line is scanned too.
        let mut src = open_at(&file, offset, size, zst)?;
        let mut calls: Vec<Call> = Vec::new();
        let mut unsaved = 0;
        let mut unasked = 0;
        loop {
            let (ended, n) = next_line(&mut src, line)?;
            match ended {
                Line::Unfinished => break,
                Line::TooLong => skipped += 1,
                Line::Whole if self.prefilter.is_match(line) => {
                    let parsed = match self.root.engine {
                        Engine::ClaudeCode => claude::calls_in_line(line, in_subagent_file),
                        Engine::Codex => codex::calls_in_line(line, &head),
                        Engine::OpenCode => unreachable!("read by opencode::read_db"),
                    };
                    match parsed {
                        Ok(Parsed { calls: found, rejected }) => {
                            skipped += u64::from(rejected);
                            calls.extend(found);
                        }
                        Err(BadLine) => skipped += 1,
                    }
                }
                Line::Whole => {}
            }
            offset += n;
            unsaved += n;
            unasked += n;
            if unasked >= GATE_BYTES {
                progress(offset - start);
                // Nothing is committed on the way out, so what was read since the last batch is read again.
                if !(self.gate)(conn)? {
                    return Ok(Commit::Refused);
                }
                unasked = 0;
            }
            if calls.len() >= BATCH_CALLS || unsaved >= BATCH_BYTES {
                // Mid-file: size -1 never matches a stat, so the next sweep opens the file again. An archive's starts
                // from 0, as a read of it always does.
                let offset = if zst.is_some() { 0 } else { offset };
                let row = SourceRow { dev, inode, offset, size: -1, mtime_ns, skipped };
                if self.commit(conn, &calls, &row, &session_ref)? == Commit::Refused {
                    return Ok(Commit::Refused);
                }
                calls.clear();
                unsaved = 0;
            }
        }
        if zst.is_some() {
            // Read to its end, or to where it failed to decode: one skipped line, and not tried again until it
            // changes. It is not a file error, so one bad archive does not mark Codex unreadable.
            offset = size;
            skipped += u64::from(decode_failed.get());
        }
        let row = SourceRow { dev, inode, offset, size: size as i64, mtime_ns, skipped };
        Ok(self.commit(conn, &calls, &row, &session_ref)?)
    }

    fn commit(&self, conn: &mut Connection, calls: &[Call], row: &SourceRow, session_ref: &str) -> rusqlite::Result<Commit> {
        store::commit_batch(conn, self.root.engine, self.path_hash, session_ref, calls, row)
    }
}

/// The file's lines from `offset`, only as far as the stat saw so the size stored at the end is the size read. For
/// an archive (`zst` is `Some`) the lines are its decoded ones, from its start.
fn open_at<'a>(file: &'a File, offset: u64, size: u64, zst: Option<&'a Cell<bool>>) -> io::Result<Box<dyn BufRead + 'a>> {
    let mut file = file;
    file.seek(SeekFrom::Start(offset))?;
    let raw = file.take(size - offset);
    Ok(match zst {
        Some(failed) => Box::new(BufReader::with_capacity(1 << 20, Frames { src: BufReader::new(raw), dec: FrameDecoder::new(), failed })),
        None => Box::new(BufReader::with_capacity(1 << 20, raw)),
    })
}

/// Every frame of a zstd archive in turn, skippable ones passed over: ruzstd's `StreamingDecoder` stops after the
/// first, and Codex may append a frame. A decode or read error ends the stream and sets `failed`.
struct Frames<'a, R> {
    src: BufReader<R>,
    dec: FrameDecoder,
    failed: &'a Cell<bool>,
}

impl<R: Read> Read for Frames<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed.get() {
            return Ok(0);
        }
        self.decode(buf).or_else(|_| {
            self.failed.set(true);
            Ok(0)
        })
    }
}

impl<R: Read> Frames<'_, R> {
    fn decode(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let n = self.dec.read(buf)?;
            if n > 0 || buf.is_empty() {
                return Ok(n);
            }
            if !self.dec.is_finished() {
                self.dec.decode_blocks(&mut self.src, BlockDecodingStrategy::UptoBlocks(1)).map_err(io::Error::other)?;
            } else if self.src.fill_buf()?.is_empty() {
                return Ok(0);
            } else {
                match self.dec.reset(&mut self.src) {
                    Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame { length, .. })) => {
                        let length = u64::from(length);
                        if io::copy(&mut (&mut self.src).take(length), &mut io::sink())? < length {
                            return Err(io::ErrorKind::UnexpectedEof.into());
                        }
                    }
                    started => started.map_err(io::Error::other)?,
                }
            }
        }
    }
}

/// Claude Code: `<project>/<session>.jsonl` and `<project>/<session>/subagents/**` are one session; a project-level
/// `subagents/…` file is its own. Codex: one rollout file per session, the same session once it is compressed.
fn session_ref(engine: Engine, rel: &Path) -> String {
    let parts: Vec<&OsStr> = rel.iter().collect();
    let key: Vec<u8> = match (engine, parts.as_slice()) {
        (Engine::ClaudeCode, [project, session, ..]) if *session != "subagents" => {
            let session = session.as_bytes();
            [project.as_bytes(), b"/", session.strip_suffix(b".jsonl").unwrap_or(session)].concat()
        }
        (Engine::Codex, _) => {
            let name = rel.file_name().unwrap_or_default().as_bytes();
            let name = name.strip_suffix(b".zst").unwrap_or(name);
            Path::new(OsStr::from_bytes(name)).file_stem().unwrap_or_default().as_bytes().to_vec()
        }
        _ => rel.as_os_str().as_bytes().to_vec(),
    };
    let mut hasher = blake3::Hasher::new();
    hasher.update(engine.id().as_bytes()).update(b"\0").update(&key);
    hasher.finalize().to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Here and not in tests/: EPERM, macOS's own refusal, cannot be staged on disk.
    #[test]
    fn the_blocked_path_is_the_one_that_gave_the_root_its_state() {
        use SourceState::{BlockedByMacos, NotReadable, Readable};
        let mut report = RootReport { engine: Engine::ClaudeCode, dir: "/r".into(), state: Readable, blocked: None };
        let changed: Vec<bool> = [(NotReadable, "/r/a"), (NotReadable, "/r/b"), (BlockedByMacos, "/r/c"), (BlockedByMacos, "/r/d"), (NotReadable, "/r/e"), (Readable, "/r")]
            .into_iter()
            .map(|(state, path)| report.note(state, Path::new(path)))
            .collect();
        assert_eq!(changed, [true, false, true, false, false, false]);
        assert_eq!((report.state, report.blocked), (BlockedByMacos, Some("/r/c".into())));
    }

    // Here and not in tests/: nothing read after Turn off is ever stored, so only the read loop's own question shows
    // that it stops. The store's gate stays open, so a loop that read on to the end would commit.
    #[test]
    fn a_gate_that_shuts_mid_file_stops_the_read_with_nothing_marked_read() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("hanger.db");
        crate::preferences::PreferencesStore::new(&db).unwrap().set_preference("onboarding_complete", "true").unwrap();
        let path = tmp.path().join("s.jsonl");
        let call = r#"{"type":"assistant","timestamp":"2026-11-01T10:00:00.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"mcp__demo__look","input":{}}]}}"#;
        let prose = format!("{}\n", "p".repeat(4095));
        std::fs::write(&path, format!("{call}\n{}", prose.repeat(600))).unwrap();
        let root = Root { engine: Engine::ClaudeCode, dir: tmp.path().to_path_buf() };
        let prefilter = Regex::new("tool_use").unwrap();
        let mut conn = store::open_writer(&db).unwrap();
        let mut read = |gate| {
            let file = Source { root: &root, path: &path, path_hash: "h", prior: None, prefilter: &prefilter, gate };
            let ended = file.read(&mut conn, &mut Vec::new(), &mut |_| {});
            let stored: (i64, i64) = conn
                .query_row("SELECT (SELECT count(*) FROM usage_event), (SELECT count(*) FROM usage_source)", [], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap();
            (ended, stored)
        };

        let (shut, stored) = read(|_| Ok(false));
        assert!(matches!(shut, Ok(Commit::Refused)), "a shut gate is not read past");
        assert_eq!(stored, (0, 0));

        let (unreadable, stored) = read(|_| Err(rusqlite::Error::QueryReturnedNoRows));
        assert!(matches!(unreadable, Err(Failed::Store(_))), "a gate that cannot answer is not read past");
        assert_eq!(stored, (0, 0));

        let (open, stored) = read(store::reading_allowed);
        assert!(matches!(open, Ok(Commit::Written)));
        assert_eq!(stored, (1, 1));
    }
}
