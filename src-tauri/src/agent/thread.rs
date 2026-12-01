//! Threads: a thread is the runs that name one `thread_id`. The webview mints the
//! id and sends it with each question; the backend builds the earlier turns from
//! the run folders, so the webview never sends turn text and cannot forge history.
//!
//! Each run leaves `record.json` (the thread id and a title, the question's first 60 characters) and
//! `turn.json` (the question, the tool names, the validated answer, the outcome).
//! Listing reads `record.json` alone; replay and reopening read `turn.json` for
//! the one thread asked about. Both look only at the 300 most recently modified
//! run folders, because the folder set has no retention (a thread older than
//! that falls out of the list and out of memory).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::answer::{Answer, Block};
use super::event::Outcome;
use super::run::{write_private, RunRecord};
use super::runner::PriorTurn;

/// Run folders read for a listing or a replay, newest first.
pub const FOLDERS_READ: usize = 300;
/// Earlier turns replayed to the model.
pub const REPLAY_TURNS: usize = 6;
/// Characters of replayed text in all (questions and answers), oldest dropped first.
pub const REPLAY_CHARS: usize = 12_000;
/// One replayed answer is cut here.
pub const ANSWER_CHARS: usize = 2_000;
/// Threads in the history list.
pub const LIST_THREADS: usize = 30;
const TITLE_CHARS: usize = 60;

/// What a run keeps of its turn, beside `record.json`. Never a key or a header.
/// The only provider text is a failed outcome's `detail`, which `wire::provider_detail`
/// has already made safe to show, beside the validated answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnFile {
    pub question: String,
    pub tool_calls: Vec<String>,
    pub answer: Option<Answer>,
    pub outcome: Outcome,
    /// How long the run worked, from its start to its end, in milliseconds; a file from before this field has none.
    #[serde(default)]
    pub worked_ms: Option<u64>,
}

/// One row of the history list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreadSummary {
    pub thread_id: String,
    pub title: String,
    /// The start of the thread's latest run, so a continued thread rises.
    pub started_ms: i64,
}

/// One turn of a reopened thread.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreadTurn {
    pub run_id: String,
    pub question: String,
    pub tool_calls: Vec<String>,
    pub answer: Option<Answer>,
    pub outcome: Outcome,
    /// `null` for a turn saved before the figure existed.
    pub worked_ms: Option<u64>,
    /// When the run ended, from its `record.json`; `null` when the record never got an end. Not a new stored field.
    pub ended_ms: Option<i64>,
}

/// The question as one trimmed line of at most 60 characters.
pub fn title_of(question: &str) -> String {
    let one_line = question.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(TITLE_CHARS).collect::<String>().trim_end().to_string()
}

/// `Err("bad_thread")` unless `id` is a uuid in its one canonical spelling (lowercase, hyphenated):
/// it names no path, and a braced, urn, simple or uppercase form would store a second id for one thread.
pub fn check(id: &str) -> Result<(), String> {
    match uuid::Uuid::parse_str(id) {
        Ok(parsed) if parsed.hyphenated().to_string() == id => Ok(()),
        _ => Err("bad_thread".to_string()),
    }
}

pub fn write_turn(dir: &Path, turn: &TurnFile) -> std::io::Result<()> {
    write_private(&dir.join("turn.json"), &serde_json::to_vec(turn)?)
}

fn read_turn(dir: &Path) -> Option<TurnFile> {
    serde_json::from_slice(&fs::read(dir.join("turn.json")).ok()?).ok()
}

/// The records of the `FOLDERS_READ` most recently modified run folders, with their folders.
fn recent(runs: &Path) -> Vec<(PathBuf, RunRecord)> {
    let mut folders: Vec<(SystemTime, PathBuf)> = fs::read_dir(runs)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_dir())?;
            Some((meta.modified().ok()?, e.path()))
        })
        .collect();
    folders.sort_by(|a, b| b.cmp(a));
    folders
        .into_iter()
        .take(FOLDERS_READ)
        .filter_map(|(_, dir)| Some((dir.clone(), serde_json::from_slice(&fs::read(dir.join("record.json")).ok()?).ok()?)))
        .collect()
}

/// The thread's runs, oldest first.
fn thread_runs(runs: &Path, thread_id: &str) -> Vec<(PathBuf, RunRecord)> {
    let mut found: Vec<_> = recent(runs).into_iter().filter(|(_, r)| r.thread_id.as_deref() == Some(thread_id)).collect();
    found.sort_by_key(|(_, r)| r.started_ms);
    found
}

/// The text of an answer: its text blocks joined by blank lines, the rest dropped.
fn answer_text(answer: &Answer) -> String {
    let texts: Vec<&str> = answer.blocks.iter().filter_map(|b| if let Block::Text { text } = b { Some(text.as_str()) } else { None }).collect();
    texts.join("\n\n").chars().take(ANSWER_CHARS).collect()
}

/// The earlier turns of a thread for the model, oldest first: finished runs with a
/// readable `turn.json` and a text answer, the last `REPLAY_TURNS` of them, then
/// as many of the newest as fit `REPLAY_CHARS`. The caller has checked the id.
pub fn replay(runs: &Path, thread_id: &str) -> Vec<PriorTurn> {
    let mut turns: Vec<PriorTurn> = thread_runs(runs, thread_id)
        .into_iter()
        .filter(|(_, r)| r.ended_ms.is_some())
        .filter_map(|(dir, _)| {
            let turn = read_turn(&dir)?;
            let answer = answer_text(turn.answer.as_ref()?);
            (!answer.trim().is_empty()).then_some(PriorTurn { question: turn.question, answer })
        })
        .collect();
    turns.drain(..turns.len().saturating_sub(REPLAY_TURNS));
    let mut used = 0;
    let keep = turns
        .iter()
        .rev()
        .take_while(|t| {
            used += t.question.chars().count() + t.answer.chars().count();
            used <= REPLAY_CHARS
        })
        .count();
    turns.drain(..turns.len() - keep);
    turns
}

/// The newest threads that have a title, newest first. Reads `record.json` only. A thread's
/// title is its first titled run's; its time is its latest run's start.
pub fn list(runs: &Path) -> Vec<ThreadSummary> {
    let mut found: Vec<RunRecord> = recent(runs).into_iter().map(|(_, r)| r).filter(|r| r.thread_id.is_some() && r.title.is_some()).collect();
    found.sort_by_key(|r| r.started_ms);
    let mut threads: Vec<ThreadSummary> = Vec::new();
    for r in found {
        let (Some(thread_id), Some(title)) = (r.thread_id, r.title) else { continue };
        match threads.iter_mut().find(|t| t.thread_id == thread_id) {
            Some(t) => t.started_ms = r.started_ms,
            None => threads.push(ThreadSummary { thread_id, title, started_ms: r.started_ms }),
        }
    }
    threads.sort_by(|a, b| b.started_ms.cmp(&a.started_ms));
    threads.truncate(LIST_THREADS);
    threads
}

/// A thread's turns for display, oldest first. A run whose `turn.json` cannot be read is skipped.
pub fn turns(runs: &Path, thread_id: &str) -> Result<Vec<ThreadTurn>, String> {
    check(thread_id)?;
    Ok(thread_runs(runs, thread_id)
        .into_iter()
        .filter_map(|(dir, r)| {
            let t = read_turn(&dir)?;
            Some(ThreadTurn { run_id: r.run_id, question: t.question, tool_calls: t.tool_calls, answer: t.answer, outcome: t.outcome, worked_ms: t.worked_ms, ended_ms: r.ended_ms })
        })
        .collect())
}
