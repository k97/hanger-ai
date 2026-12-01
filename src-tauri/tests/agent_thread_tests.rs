//! A thread is a list of runs that name the same `thread_id`: what each run
//! leaves (`record.json`, `turn.json`), how the earlier turns are chosen and
//! capped for replay, and how threads are listed and reopened. Folders are
//! written here by hand, in the shape `Prepared::run` leaves them, so every
//! cap and filter is exercised without a provider.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tauri_app_lib::agent::answer::{Answer, Block};
use tauri_app_lib::agent::event::Outcome;
use tauri_app_lib::agent::key::KeySource;
use tauri_app_lib::agent::run::{RunRecord, Subject};
use tauri_app_lib::agent::thread::{check, list, replay, title_of, turns, write_turn, TurnFile};

const T1: &str = "7a1b2c3d-0000-4000-8000-000000000001";
const T2: &str = "7a1b2c3d-0000-4000-8000-000000000002";

struct Run<'a> {
    thread: Option<&'a str>,
    started: i64,
    title: Option<&'a str>,
    question: &'a str,
    /// `None`: the run left no answer. `Some`: these blocks.
    answer: Option<Vec<Block>>,
    ended: bool,
}

fn text(s: &str) -> Vec<Block> {
    vec![Block::Text { text: s.into() }]
}

impl<'a> Run<'a> {
    fn new(thread: &'a str, started: i64, question: &'a str, answer: &str) -> Run<'a> {
        Run { thread: Some(thread), started, title: Some(question), question, answer: Some(text(answer)), ended: true }
    }
}

fn record(id: &str, r: &Run) -> RunRecord {
    RunRecord {
        run_id: id.into(),
        engine_id: "anthropic".into(),
        engine_version: Some("m".into()),
        subject: Subject::Machine,
        question_sha256: "00".into(),
        started_ms: r.started,
        ended_ms: r.ended.then_some(r.started + 5),
        outcome: r.ended.then_some(Outcome::Answered),
        tools_called: vec![],
        proposal_ids: vec![],
        turns: Some(1),
        tokens: None,
        key_source: KeySource::Keychain,
        thread_id: r.thread.map(str::to_string),
        title: r.title.map(str::to_string),
    }
}

/// Writes one run folder the way a run leaves it; returns its path.
fn put(runs: &Path, r: &Run) -> PathBuf {
    let id = uuid::Uuid::new_v4().to_string();
    let dir = runs.join(&id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("record.json"), serde_json::to_vec(&record(&id, r)).unwrap()).unwrap();
    let turn = TurnFile { question: r.question.into(), tool_calls: vec!["list_engines".into()], answer: r.answer.clone().map(|blocks| Answer { blocks, shortened: false }), outcome: Outcome::Answered, worked_ms: None };
    fs::write(dir.join("turn.json"), serde_json::to_vec(&turn).unwrap()).unwrap();
    dir
}

fn set_mtime(dir: &Path, secs: u64) {
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
    fs::File::open(dir).unwrap().set_modified(at).unwrap();
}

fn runs() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("agent_runs");
    fs::create_dir_all(&dir).unwrap();
    (tmp, dir)
}

fn pairs(prior: &[tauri_app_lib::agent::runner::PriorTurn]) -> Vec<(String, String)> {
    prior.iter().map(|t| (t.question.clone(), t.answer.clone())).collect()
}

// ---- the record ------------------------------------------------------------------------

#[test]
fn a_record_from_before_threads_still_reads() {
    let old = r#"{"run_id":"r","engine_id":"anthropic","engine_version":null,"subject":{"kind":"machine"},"question_sha256":"00","started_ms":1,"ended_ms":2,"outcome":{"kind":"answered"},"tools_called":[],"proposal_ids":[],"turns":1,"tokens":null,"key_source":"keychain"}"#;
    let r: RunRecord = serde_json::from_str(old).unwrap();
    assert_eq!((r.thread_id, r.title), (None, None));
}

#[test]
fn a_title_is_one_trimmed_line_of_at_most_60_characters() {
    assert_eq!(title_of("  hello\n\nworld \t again  "), "hello world again");
    let long = "é".repeat(80);
    assert_eq!(title_of(&long).chars().count(), 60);
    assert!(title_of(&long).chars().all(|c| c == 'é'), "cut inside a character");
    // A cut that lands on a space does not leave one behind.
    let spaced = format!("{} tail", "a".repeat(59));
    assert_eq!(title_of(&spaced), "a".repeat(59));
}

#[test]
fn turn_json_is_written_0600() {
    let (_tmp, dir) = runs();
    let run = dir.join("r");
    fs::create_dir_all(&run).unwrap();
    let turn = TurnFile { question: "q".into(), tool_calls: vec![], answer: None, outcome: Outcome::Cancelled, worked_ms: None };
    write_turn(&run, &turn).unwrap();
    assert_eq!(fs::metadata(run.join("turn.json")).unwrap().permissions().mode() & 0o777, 0o600);
    let back: TurnFile = serde_json::from_slice(&fs::read(run.join("turn.json")).unwrap()).unwrap();
    assert_eq!((back.question.as_str(), back.outcome), ("q", Outcome::Cancelled));
}

// ---- the thread id ----------------------------------------------------------------------

#[test]
fn a_thread_id_is_a_uuid_or_bad_thread() {
    assert_eq!(check(T1), Ok(()));
    // Other spellings of a valid uuid parse too; only the lowercase hyphenated one is a thread's id.
    let (upper, simple, braced, urn) = (T1.to_uppercase(), T1.replace('-', ""), format!("{{{T1}}}"), format!("urn:uuid:{T1}"));
    for bad in ["", "not-a-uuid", "../../etc", "7a1b2c3d", &format!("{T1}/.."), &upper, &simple, &braced, &urn] {
        assert_eq!(check(bad), Err("bad_thread".to_string()), "{bad:?}");
    }
    let (_tmp, dir) = runs();
    assert_eq!(turns(&dir, "nope").err().as_deref(), Some("bad_thread"));
    // A uuid with no runs is a thread with no turns, not an error.
    assert!(replay(&dir, T1).is_empty());
    assert_eq!(turns(&dir, T1).unwrap().len(), 0);
}

// ---- replay --------------------------------------------------------------------------------

#[test]
fn replay_is_the_earlier_turns_oldest_first() {
    let (_tmp, dir) = runs();
    // Written out of order: replay orders by start time, not by folder.
    put(&dir, &Run::new(T1, 300, "q3", "a3"));
    put(&dir, &Run::new(T1, 100, "q1", "a1"));
    put(&dir, &Run::new(T1, 200, "q2", "a2"));
    assert_eq!(pairs(&replay(&dir, T1)), [("q1".into(), "a1".into()), ("q2".into(), "a2".into()), ("q3".into(), "a3".into())]);
}

#[test]
fn seven_earlier_turns_send_the_newest_six() {
    let (_tmp, dir) = runs();
    for i in 1..=7 {
        put(&dir, &Run::new(T1, i * 100, &format!("q{i}"), &format!("a{i}")));
    }
    let got = pairs(&replay(&dir, T1));
    assert_eq!(got.len(), 6);
    assert_eq!(got.first().unwrap().0, "q2");
    assert_eq!(got.last().unwrap().0, "q7");
}

#[test]
fn thirteen_long_turns_send_the_newest_that_fit_in_12000_characters() {
    let (_tmp, dir) = runs();
    // 1,500 + 1,500 characters a turn: four fit in 12,000, five would not.
    for i in 1..=13 {
        let q = format!("{i:02}{}", "q".repeat(1498));
        let a = format!("{i:02}{}", "a".repeat(1498));
        put(&dir, &Run::new(T1, i * 100, &q, &a));
    }
    let got = replay(&dir, T1);
    let heads: Vec<String> = got.iter().map(|t| t.question[..2].to_string()).collect();
    assert_eq!(heads, ["10", "11", "12", "13"], "the newest four, oldest first");
    let total: usize = got.iter().map(|t| t.question.chars().count() + t.answer.chars().count()).sum();
    assert!(total <= 12_000, "{total}");
}

#[test]
fn one_answer_is_cut_at_2000_characters() {
    let (_tmp, dir) = runs();
    put(&dir, &Run::new(T1, 100, "q", &"a".repeat(5000)));
    let got = replay(&dir, T1);
    assert_eq!(got[0].answer.chars().count(), 2000);
}

#[test]
fn a_turn_is_the_question_and_the_text_blocks_joined_by_blank_lines() {
    let (_tmp, dir) = runs();
    let blocks = vec![
        Block::Text { text: "first".into() },
        Block::Asset { asset_id: "/a/b".into() },
        Block::Engine { engine_id: "codex".into() },
        Block::Proposal { proposal_id: "p".into() },
        Block::Text { text: "second".into() },
    ];
    put(&dir, &Run { answer: Some(blocks), ..Run::new(T1, 100, "q", "") });
    let got = replay(&dir, T1);
    assert_eq!(pairs(&got), [("q".to_string(), "first\n\nsecond".to_string())]);
}

#[test]
fn a_turn_with_no_text_answer_is_skipped_whole() {
    let (_tmp, dir) = runs();
    put(&dir, &Run::new(T1, 100, "kept", "yes"));
    put(&dir, &Run { answer: None, ..Run::new(T1, 200, "cancelled", "") });
    put(&dir, &Run { answer: Some(vec![Block::Engine { engine_id: "codex".into() }]), ..Run::new(T1, 300, "no text", "") });
    put(&dir, &Run { ended: false, ..Run::new(T1, 400, "still running", "x") });
    let unreadable = put(&dir, &Run::new(T1, 500, "broken", "x"));
    fs::write(unreadable.join("turn.json"), b"{not json").unwrap();
    let missing = put(&dir, &Run::new(T1, 600, "gone", "x"));
    fs::remove_file(missing.join("turn.json")).unwrap();
    assert_eq!(pairs(&replay(&dir, T1)), [("kept".to_string(), "yes".to_string())]);
}

#[test]
fn another_threads_turns_are_not_replayed() {
    let (_tmp, dir) = runs();
    put(&dir, &Run::new(T1, 100, "mine", "a"));
    put(&dir, &Run::new(T2, 200, "theirs", "b"));
    put(&dir, &Run { thread: None, ..Run::new(T1, 300, "no thread", "c") });
    assert_eq!(pairs(&replay(&dir, T1)), [("mine".to_string(), "a".to_string())]);
}

// ---- the list --------------------------------------------------------------------------------

#[test]
fn threads_list_newest_first_by_their_latest_run_with_the_first_runs_title() {
    let (_tmp, dir) = runs();
    put(&dir, &Run::new(T1, 100, "first thread", "a"));
    put(&dir, &Run::new(T2, 200, "second thread", "a"));
    // T1 continues: it rises, and keeps the title of the question that began it.
    put(&dir, &Run::new(T1, 300, "a follow-up", "a"));
    let got = list(&dir);
    let rows: Vec<(String, String, i64)> = got.iter().map(|t| (t.thread_id.clone(), t.title.clone(), t.started_ms)).collect();
    assert_eq!(rows, [(T1.to_string(), "first thread".to_string(), 300), (T2.to_string(), "second thread".to_string(), 200)]);
}

#[test]
fn untitled_and_threadless_runs_are_not_listed() {
    let (_tmp, dir) = runs();
    put(&dir, &Run { title: None, ..Run::new(T1, 100, "from before titles", "a") });
    put(&dir, &Run { thread: None, ..Run::new(T2, 200, "no thread", "a") });
    assert!(list(&dir).is_empty());
}

#[test]
fn the_list_stops_at_30_threads() {
    let (_tmp, dir) = runs();
    for i in 0..35 {
        let id = format!("7a1b2c3d-0000-4000-8000-{i:012}");
        put(&dir, &Run::new(&id, 1000 + i as i64, &format!("t{i}"), "a"));
    }
    let got = list(&dir);
    assert_eq!(got.len(), 30);
    assert_eq!(got[0].title, "t34");
    assert_eq!(got[29].title, "t5");
}

#[test]
fn listing_reads_record_json_alone() {
    let (_tmp, dir) = runs();
    let run = put(&dir, &Run::new(T1, 100, "still listed", "a"));
    fs::remove_file(run.join("turn.json")).unwrap();
    assert_eq!(list(&dir).len(), 1);
}

#[test]
fn only_the_300_most_recently_modified_folders_are_read() {
    let (_tmp, dir) = runs();
    let old = put(&dir, &Run::new(T1, 100, "the oldest folder", "a"));
    set_mtime(&old, 1_000);
    for i in 0..300 {
        let id = format!("7a1b2c3d-0000-4000-9000-{i:012}");
        let d = put(&dir, &Run::new(&id, 1000 + i as i64, "recent", "a"));
        set_mtime(&d, 2_000 + i as u64);
    }
    // (The list stops at 30 threads, so it could not show the bound; replay and reopening can.)
    assert!(replay(&dir, T1).is_empty() && turns(&dir, T1).unwrap().is_empty(), "a folder past 300 was read");
    // Control: the same folder, made recent, is found, so the absence above is the bound's doing.
    set_mtime(&old, 9_000);
    assert!(replay(&dir, T1).len() == 1 && turns(&dir, T1).unwrap().len() == 1);
}

// ---- reopening a thread -------------------------------------------------------------------

#[test]
fn a_thread_reopens_in_start_order_and_skips_what_it_cannot_read() {
    let (_tmp, dir) = runs();
    put(&dir, &Run::new(T1, 200, "second", "a2"));
    put(&dir, &Run::new(T1, 100, "first", "a1"));
    put(&dir, &Run::new(T2, 150, "other", "x"));
    let broken = put(&dir, &Run::new(T1, 300, "broken", "x"));
    fs::write(broken.join("turn.json"), b"nope").unwrap();
    let got = turns(&dir, T1).unwrap();
    let qs: Vec<&str> = got.iter().map(|t| t.question.as_str()).collect();
    assert_eq!(qs, ["first", "second"]);
    assert_eq!(got[0].tool_calls, ["list_engines"]);
    assert_eq!(got[0].outcome, Outcome::Answered);
    assert_eq!(got[0].answer, Some(Answer { blocks: text("a1"), shortened: false }));
    assert!(!got[0].run_id.is_empty());
}

// ---- how long a run worked --------------------------------------------------------------

/// `worked_ms` is what the "Worked for 12s" line of a reopened turn reads: without it the turn has no timing.
#[test]
fn a_turn_keeps_how_long_the_run_worked_and_reopens_with_it() {
    let (_tmp, dir) = runs();
    let run = put(&dir, &Run::new(T1, 100, "q", "a"));
    let turn = TurnFile { question: "q".into(), tool_calls: vec![], answer: Some(Answer { blocks: text("a"), shortened: false }), outcome: Outcome::Answered, worked_ms: Some(12_345) };
    write_turn(&run, &turn).unwrap();
    let back: TurnFile = serde_json::from_slice(&fs::read(run.join("turn.json")).unwrap()).unwrap();
    assert_eq!(back, turn);
    let got = turns(&dir, T1).unwrap();
    assert_eq!(got[0].worked_ms, Some(12_345));
    assert_eq!(serde_json::to_value(&got[0]).unwrap()["worked_ms"], serde_json::json!(12_345));
}

/// A `turn.json` written before the field existed still reads; its turn says `null`, never a made-up figure.
#[test]
fn a_turn_file_from_before_worked_ms_still_reads_and_reopens_with_null() {
    let old = r#"{"question":"q","tool_calls":["list_engines"],"answer":null,"outcome":{"kind":"cancelled"}}"#;
    let parsed: TurnFile = serde_json::from_str(old).unwrap();
    assert_eq!(parsed.worked_ms, None);
    let (_tmp, dir) = runs();
    let run = put(&dir, &Run::new(T1, 100, "q", "a"));
    fs::write(run.join("turn.json"), old).unwrap();
    let got = turns(&dir, T1).unwrap();
    assert_eq!(got[0].worked_ms, None);
    assert_eq!(serde_json::to_value(&got[0]).unwrap()["worked_ms"], serde_json::Value::Null);
}

// ---- when a run ended ---------------------------------------------------------------------

/// `ended_ms` is what the time under a reopened answer reads. It is `record.json`'s own figure, not a new stored one.
#[test]
fn a_reopened_turn_carries_the_time_its_run_ended() {
    let (_tmp, dir) = runs();
    put(&dir, &Run::new(T1, 100, "q", "a"));
    let got = turns(&dir, T1).unwrap();
    assert_eq!(got[0].ended_ms, Some(105));
    assert_eq!(serde_json::to_value(&got[0]).unwrap()["ended_ms"], serde_json::json!(105));
}

/// A run whose record never got an end (one that left a `turn.json` and then stopped) says `null`, never its start.
#[test]
fn a_reopened_turn_whose_run_never_ended_says_null_not_its_start() {
    let (_tmp, dir) = runs();
    put(&dir, &Run { ended: false, ..Run::new(T1, 100, "q", "a") });
    let got = turns(&dir, T1).unwrap();
    assert_eq!(got[0].ended_ms, None);
    assert_eq!(serde_json::to_value(&got[0]).unwrap()["ended_ms"], serde_json::Value::Null);
}
