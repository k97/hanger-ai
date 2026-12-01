//! T49 for Gemini: one real question through the provider runner against the real
//! `generativelanguage.googleapis.com`, with Hanger's own MCP child. Ignored by
//! default; run it with `GEMINI_KEY` in the environment:
//!
//!   GEMINI_KEY=... cargo test --test agent_live_gemini -- --ignored --nocapture
//!
//! Two tests, both `#[ignore]`. `gemini_answers_one_question_through_the_runner` is the control: today's whole-reply path
//! (`Caps.stream` false, no F sentence), which must still answer. `gemini_streams_contract_f_through_the_runner_three_times`
//! is the exit criterion of the F prompt (plan ruling 12): three runs with `Caps.stream` true and the F sentence, through the
//! real runner, the real MCP child, the assembler and the turn-2 replay. It prints counts and flags per run and never text
//! (the control prints its validated answer, as it always did), and fails unless the pass bar holds: a prose preview before
//! the call in 3 of 3 runs and a non-empty `Answered` in 3 of 3. Whether the preview equals the answer, and whether it is the
//! answer written twice, are printed and not asserted. GEMINI_PROMPT_VARIANT=once swaps the F sentence for an alternate that
//! asks for the answer text once; it exists to be tried when the doubled flag comes back true, and it never ships.
//!
//! GEMINI_RUNS=<n> sets how many streamed runs to make (default 3, at most 50). The pass bar is defined for the default batch
//! of 3 and is asserted only there; for any other n the totals are printed and the line says the bar is not applied.
//!
//! A failed streamed run also prints `ended`, which internal path ended it (`runner::Ended`), and the provider's status word
//! when it is one of a fixed vocabulary (a finish reason or an RPC status), else `other`. No provider text is printed.
//!
//! Optional: GEMINI_LIST=1 prints the listed model ids and stops before the run; GEMINI_MODEL=<listed id> picks the model; GEMINI_TAP=1 relays the run through
//! loopback to the same endpoint and prints each exchange's HTTP status and error text.
//!
//! The key goes into a `MemoryStore` and from there into one request header. The
//! child's home is a tempdir (so no real store is read), the Keychain is never
//! built, and nothing here prints a header, a request or a response body: only
//! counts, tool names, the outcome code and the model's validated answer.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use tauri_app_lib::agent::answer::{validate, with_leading_text, Block};
use tauri_app_lib::agent::event::{AgentEvent, Outcome};
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider};
use tauri_app_lib::agent::mcp_client::McpChild;
use tauri_app_lib::agent::models::{default_model, list_models};
use tauri_app_lib::agent::runner::{drive, system_prompt, Caps, Ended, RunResult};
use tauri_app_lib::agent::wire::wire;
use tauri_app_lib::engine_status::stream::CancelToken;
use tauri_app_lib::mcp_server::agent::{scope_path, Scope};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");
const RUN: &str = "0a1b2c3d-0000-4000-8000-000000000049";
const QUESTION: &str = "Which engines does Hanger know about?";
/// How many streamed runs the exit criterion makes (plan ruling 12), and the batch the pass bar is defined for.
const STREAMED_RUNS: usize = 3;
/// The most `GEMINI_RUNS` may ask for, so a typo does not spend the quota.
const MOST_RUNS: usize = 50;
/// The alternate F sentence behind `GEMINI_PROMPT_VARIANT=once`: the same contract, with the answer asked for once before the
/// call. Test-only. The production sentence is `STREAM_ANSWER_SENTENCE`, the verbatim `PLAIN_THEN_BOTH` of the probes.
const ONCE_SENTENCE: &str = "Before you call submit_answer, write your whole answer in plain text exactly once, without repeating it, then call submit_answer with the references you used and put the same text in a text block.";

/// What one run needs, built once by `setup`: the key lives in `store`, the model is a listed one, and the child's home is a
/// tempdir with one finished scan and a machine scope.
struct Live {
    store: MemoryStore,
    secret: String,
    model: String,
    home: std::path::PathBuf,
    scope: Scope,
    _dir: tempfile::TempDir,
}

/// `None` when there is no key (the test says so and passes, as before) or when GEMINI_LIST asked only for the model ids.
async fn setup() -> Option<Live> {
    let Ok(secret) = std::env::var("GEMINI_KEY").map(|k| k.trim().to_string()).and_then(|k| if k.is_empty() { Err(std::env::VarError::NotPresent) } else { Ok(k) }) else {
        eprintln!("SKIPPED: GEMINI_KEY is not set, so no live request was made");
        return None;
    };
    let store = MemoryStore::default();
    store.set(Provider::Gemini, &secret).unwrap();
    let key = store.get(Provider::Gemini).unwrap().unwrap();
    let base = wire(Provider::Gemini).origin();

    // (a) the model list, by the production call.
    let listed = list_models(Provider::Gemini, base, &key).await.unwrap_or_else(|code| panic!("model list failed: {code}"));
    let default = default_model(Provider::Gemini, &listed).expect("a default model");
    println!("LIVE models: {} chat models listed; default = {default}", listed.len());
    if std::env::var("GEMINI_LIST").is_ok() {
        println!("LIVE listed ids: {}", listed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(" "));
        return None;
    }
    // GEMINI_MODEL runs a listed model other than the default, e.g. a stable one when the newest hangs.
    let model = std::env::var("GEMINI_MODEL").ok().filter(|m| listed.iter().any(|l| &l.id == m)).unwrap_or(default);
    println!("LIVE run: model = {model}");

    // (b) a throwaway home with one finished scan and a machine scope.
    let dir = tempfile::Builder::new().prefix("hanger-live-gemini-").tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\n").unwrap();
    PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap().set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    let scope_file = scope_path(&server_places_at(&home, Path::new("/")).agent_runs, RUN);
    fs::create_dir_all(scope_file.parent().unwrap()).unwrap();
    fs::write(scope_file, serde_json::to_vec(&scope).unwrap()).unwrap();
    Some(Live { store, secret, model, home, scope, _dir: dir })
}

/// One question through the real runner, with a fresh MCP child. `relay` is a loopback base to use instead of the origin.
async fn ask(live: &Live, caps: &Caps, system: &str, relay: Option<&str>) -> (RunResult, Vec<AgentEvent>) {
    let w = wire(Provider::Gemini);
    let key = live.store.get(Provider::Gemini).unwrap().unwrap();
    let cancel = CancelToken::new();
    let mut child = McpChild::start(Path::new(BUILT), RUN, &live.home, "/usr/bin:/bin", &cancel).await.expect("the MCP child starts");
    let base = relay.unwrap_or(w.origin());
    let mut events = Vec::new();
    let result = drive(w, base, &live.model, &key, &mut child, system, QUESTION, &[], caps, &cancel, &mut |e| events.push(e)).await;
    (result, events)
}

#[tokio::test]
#[ignore = "calls the real Gemini API; needs GEMINI_KEY"]
async fn gemini_answers_one_question_through_the_runner() {
    let Some(live) = setup().await else { return };
    let scope = &live.scope;
    let caps = Caps { request: Duration::from_secs(200), wall: Duration::from_secs(300), ..Caps::default() };
    // GEMINI_TAP=1 sends the run through a loopback relay to the same real endpoint, which
    // prints each exchange's status and the provider's own error or finish text (key redacted).
    let relay = if std::env::var("GEMINI_TAP").is_ok() { Some(tap(wire(Provider::Gemini).origin(), &live.secret).await) } else { None };
    println!("LIVE control: Caps.stream = {}, F sentence in the prompt = false", caps.stream);
    let (result, events) = ask(&live, &caps, &system_prompt(false), relay.as_deref()).await;

    let tools: Vec<&str> = events.iter().filter_map(|e| if let AgentEvent::ToolCalled { tool, .. } = e { Some(tool.as_str()) } else { None }).collect();
    println!("LIVE run: outcome = {:?}", result.outcome);
    println!("LIVE run: turns = {}, tokens = {:?}", result.turns, result.tokens);
    println!("LIVE run: tool calls (names) = {tools:?}");
    println!("LIVE run: submit_answer called = {}", result.answer_raw.is_some());
    // The prose of the reply that carried the call (`RunResult::answer_text`): a length and a flag, asserted on nowhere.
    // Replies before the final one that made no tool call were nudged; that count is derived, exact when no reply made two calls.
    let said = result.answer_text.as_deref().map(|t| t.chars().count());
    println!("LIVE run: answer_text present = {}, length = {} chars, empty = {}", said.is_some(), said.unwrap_or(0), said.is_none_or(|n| n == 0));
    println!("LIVE run: text-only replies before the call (derived) = {}", result.turns.saturating_sub(1).saturating_sub(tools.len() as u32));
    // The runner keeps a failure as a fixed code, not the status: 401/403/400-invalid-key is
    // authentication_failed, 429 rate_limited, any other non-2xx or a reply that was cut short provider_error.
    if let Outcome::Failed { code, detail } = &result.outcome {
        println!("LIVE run: provider/runner error code = {code}; detail = {detail:?}");
    }

    match &result.outcome {
        Outcome::Answered => {
            let answer = validate(result.answer_raw.as_ref().unwrap(), scope, &[]).expect("the answer validates");
            println!("LIVE run: validated answer, {} blocks", answer.blocks.len());
            println!("LIVE run: answer = {}", serde_json::to_string(&answer).unwrap().chars().take(600).collect::<String>());
        }
        Outcome::Failed { .. } => {}
        other => panic!("not a validated answer or a typed failure: {other:?}"),
    }
}

/// `GEMINI_RUNS`: a positive whole number up to `MOST_RUNS`, else the default batch.
fn runs_from(var: Option<&str>) -> usize {
    match var.and_then(|v| v.trim().parse::<usize>().ok()) {
        Some(n) if n >= 1 => n.min(MOST_RUNS),
        _ => STREAMED_RUNS,
    }
}

/// Gemini's finish reasons and the RPC status names an error object carries. A status is printed only if it is one of these.
const KNOWN_STATUSES: [&str; 30] = [
    "STOP", "MAX_TOKENS", "SAFETY", "RECITATION", "LANGUAGE", "OTHER", "BLOCKLIST", "PROHIBITED_CONTENT", "SPII", "MALFORMED_FUNCTION_CALL", "IMAGE_SAFETY", "UNEXPECTED_TOOL_CALL",
    "TOO_MANY_TOOL_CALLS", "FINISH_REASON_UNSPECIFIED", "CANCELLED", "UNKNOWN", "INVALID_ARGUMENT", "DEADLINE_EXCEEDED", "NOT_FOUND", "ALREADY_EXISTS", "PERMISSION_DENIED",
    "RESOURCE_EXHAUSTED", "FAILED_PRECONDITION", "ABORTED", "OUT_OF_RANGE", "UNIMPLEMENTED", "INTERNAL", "UNAVAILABLE", "DATA_LOSS", "UNAUTHENTICATED",
];

/// A provider's status word as it may be printed here: itself when it is in `KNOWN_STATUSES`, else `other`; `none` when absent.
fn named_status(status: Option<&str>) -> &'static str {
    match status {
        None => "none",
        Some(s) => KNOWN_STATUSES.iter().find(|k| **k == s).copied().unwrap_or("other"),
    }
}

/// The three flags a streamed run prints for its preview `P` (the final turn's text events joined) and its validated answer
/// `V` (the text blocks joined by a blank line). Booleans only: the test never prints either text.
struct Flags {
    /// `P.trim_end() == V.trim_end()`, ruling 8's comparison: the slot already shows the answer and nothing moves.
    preview_equals_answer: bool,
    /// `P`, trimmed, is `V` trimmed, then whitespace (or nothing), then `V` again: the model wrote its answer twice in prose
    /// while the call holds it once (the `--dev` review's F3). The preview then shrinks when `answered` lands.
    preview_is_answer_repeated: bool,
    /// The final turn showed text before the run ended: a preview exists at all (ruling 9: none is allowed, and a pass needs one).
    prose_before_call: bool,
}

fn flags(preview: &str, answer: &str) -> Flags {
    let v = answer.trim();
    let repeated = !v.is_empty() && preview.trim().strip_prefix(v).and_then(|rest| rest.strip_suffix(v)).is_some_and(|between| between.chars().all(char::is_whitespace));
    Flags { preview_equals_answer: !preview.trim().is_empty() && preview.trim_end() == answer.trim_end(), preview_is_answer_repeated: repeated, prose_before_call: !preview.trim().is_empty() }
}

/// What one streamed run reports: only counts and flags.
struct Summary {
    flags: Flags,
    answered_with_text: bool,
    /// The class that ended the run, for the tally; `None` for a run no reply ended.
    ended: Option<Ended>,
    /// The provider answered 429: this run says nothing about the prompt.
    rate_limited: bool,
}

fn report(n: usize, result: &RunResult, events: &[AgentEvent], scope: &Scope) -> Summary {
    let last = result.turns;
    let deltas: Vec<&str> = events.iter().filter_map(|e| if let AgentEvent::TextDelta { turn, text } = e { (*turn == last).then_some(text.as_str()) } else { None }).collect();
    let preview: String = deltas.concat();
    // The answer as `run` builds it: the prose leads a call with no text block, then `validate` cleans and caps.
    let answer = (result.outcome == Outcome::Answered).then(|| result.answer_raw.as_ref().and_then(|raw| validate(&with_leading_text(raw, result.answer_text.as_deref()), scope, &[]))).flatten();
    let texts: Vec<&str> = answer.iter().flat_map(|a| a.blocks.iter()).filter_map(|b| if let Block::Text { text } = b { Some(text.as_str()) } else { None }).collect();
    let joined = texts.join("\n\n");
    let flags = flags(&preview, &joined);
    let all_text_events = events.iter().filter(|e| matches!(e, AgentEvent::TextDelta { .. })).count();
    let replies_without_calls = events.iter().filter(|e| matches!(e, AgentEvent::TurnEnded { calls: 0, .. })).count();
    let tools = events.iter().filter(|e| matches!(e, AgentEvent::ToolCalled { .. })).count();
    let code = match &result.outcome {
        Outcome::Failed { code, detail } => format!("failed:{code} (http {})", detail.as_ref().map_or(0, |d| d.http_status)),
        other => format!("{other:?}"),
    };
    // Why a run failed, by the runner's own fixed classes. `unreadable_answer` is `run`'s: a call that does not validate.
    let unreadable_answer = result.outcome == Outcome::Answered && answer.is_none();
    let status_word = match &result.outcome {
        Outcome::Failed { detail: Some(d), .. } => named_status(d.status.as_deref()),
        _ => "none",
    };
    println!(
        "LIVE streamed run {n}: ended = {:?}; error_frame = {}; no_finish_reason = {}; assembler_refused_frame = {}; reply_rejected = {}; unreadable_answer = {unreadable_answer}; no_answer = {}; provider_status = {status_word}",
        result.ended,
        result.ended == Some(Ended::StreamErrorFrame),
        result.ended == Some(Ended::StreamNoFinish),
        result.ended == Some(Ended::StreamFrameRefused),
        result.ended == Some(Ended::ReplyRejected),
        result.ended == Some(Ended::NoAnswer),
    );
    println!("LIVE streamed run {n}: outcome = {code}; turns = {}; tokens = {:?}; tool calls = {tools}", result.turns, result.tokens);
    println!("LIVE streamed run {n}: final turn: {} text events, {} chars before the call; text events in the run = {all_text_events}", deltas.len(), preview.chars().count());
    println!("LIVE streamed run {n}: validated answer: {} text blocks, {} chars of text; nudged = {}", texts.len(), joined.chars().count(), replies_without_calls.saturating_sub(1));
    println!(
        "LIVE streamed run {n}: preview_equals_answer = {}, preview_is_answer_repeated = {}, prose_before_call = {}",
        flags.preview_equals_answer, flags.preview_is_answer_repeated, flags.prose_before_call
    );
    Summary { answered_with_text: result.outcome == Outcome::Answered && !joined.trim().is_empty(), flags, ended: result.ended, rate_limited: matches!(&result.outcome, Outcome::Failed { code, .. } if code == "rate_limited") }
}

/// The exit criterion of the F prompt (plan ruling 12, T2b.L). `Caps.stream` is set here and the production gate is not
/// touched, so this runs the streaming path before `streams()` is true for Gemini. The prompt is `system_prompt(true)`, or the
/// alternate sentence with GEMINI_PROMPT_VARIANT=once.
#[tokio::test]
#[ignore = "calls the real Gemini API; needs GEMINI_KEY"]
async fn gemini_streams_contract_f_through_the_runner_three_times() {
    let Some(live) = setup().await else { return };
    let once = std::env::var("GEMINI_PROMPT_VARIANT").is_ok_and(|v| v == "once");
    let system = if once { format!("{}\n{ONCE_SENTENCE}", system_prompt(false)) } else { system_prompt(true) };
    let caps = Caps { stream: true, request: Duration::from_secs(200), wall: Duration::from_secs(300), ..Caps::default() };
    println!("LIVE streamed: Caps.stream = {}, prompt variant = {}", caps.stream, if once { "once" } else { "production (STREAM_ANSWER_SENTENCE)" });
    if std::env::var("GEMINI_TAP").is_ok() {
        println!("LIVE streamed: GEMINI_TAP is ignored here; the relay answers whole bodies and would end the stream");
    }
    let total = runs_from(std::env::var("GEMINI_RUNS").ok().as_deref());
    println!("LIVE streamed: runs = {total} (GEMINI_RUNS; the pass bar is defined for {STREAMED_RUNS})");
    let mut runs = Vec::new();
    for n in 1..=total {
        let (result, events) = ask(&live, &caps, &system, None).await;
        runs.push(report(n, &result, &events, &live.scope));
    }
    let count = |f: fn(&Summary) -> bool| runs.iter().filter(|r| f(r)).count();
    let (prose, answered) = (count(|r| r.flags.prose_before_call), count(|r| r.answered_with_text));
    println!("LIVE streamed totals: prose_before_call {prose} of {total}; answered with text {answered} of {total}");
    println!("LIVE streamed totals: preview_equals_answer {} of {total}; preview_is_answer_repeated {} of {total} (printed, not a bar)", count(|r| r.flags.preview_equals_answer), count(|r| r.flags.preview_is_answer_repeated));
    // How the runs that did not answer ended, by class; a rate-limited run is not a sample of the prompt at all.
    let mut classes = std::collections::BTreeMap::new();
    for r in &runs {
        if let Some(e) = r.ended {
            *classes.entry(format!("{e:?}")).or_insert(0usize) += 1;
        }
    }
    println!("LIVE streamed totals: runs ended by a reply, by class = {classes:?}; rate_limited runs = {} (a batch with any is not a valid sample)", count(|r| r.rate_limited));
    let pass = prose == total && answered == total;
    if total == STREAMED_RUNS {
        println!("LIVE streamed pass bar (prose preview {STREAMED_RUNS} of {STREAMED_RUNS}, non-empty Answered {STREAMED_RUNS} of {STREAMED_RUNS}): {}", if pass { "PASS" } else { "FAIL" });
        assert!(pass, "the pass bar of ruling 12 did not hold: prose {prose}, answered {answered}, of {total}");
    } else {
        println!("LIVE streamed pass bar: not applied, it is defined for {STREAMED_RUNS} runs; all {total} would be {}", if pass { "PASS" } else { "FAIL" });
    }
}

// ---- the flags a streamed run prints, and the tests that need no key ------------------------------------------------------

#[cfg(test)]
mod flag_tests {
    use super::{flags, named_status, runs_from};

    const S: &str = "Codex and Claude Code are set up on this Mac.";

    #[test]
    fn a_preview_that_is_the_answer_is_equal_and_not_repeated() {
        let f = flags(S, S);
        assert!(f.prose_before_call && f.preview_equals_answer && !f.preview_is_answer_repeated);
        // Trailing whitespace is ruling 8's comparison and nothing else is.
        assert!(flags(&format!("{S}\n\n"), S).preview_equals_answer);
        assert!(!flags(&format!("{S} Also Gemini."), S).preview_equals_answer);
    }

    /// The shape of the committed `k1-F` and `k2-F` recordings: the sentence, a blank line, the sentence again.
    #[test]
    fn a_preview_that_is_the_answer_twice_is_repeated_whatever_whitespace_sits_between() {
        for gap in ["\n\n", " ", "\n", "", " \n \n "] {
            let f = flags(&format!("{S}{gap}{S}"), S);
            assert!(f.preview_is_answer_repeated && !f.preview_equals_answer, "gap {gap:?}");
        }
        assert!(flags(&format!("\n{S}\n\n{S}\n"), &format!("{S}\n")).preview_is_answer_repeated, "outer whitespace does not hide it");
    }

    #[test]
    fn a_preview_that_only_resembles_a_repeat_is_not_one() {
        assert!(!flags(&format!("{S} And more. {S}"), S).preview_is_answer_repeated, "words between are not whitespace");
        assert!(!flags(&format!("{S}\n\n{S}\n\nOne more line."), S).preview_is_answer_repeated, "three parts");
        assert!(!flags("aaa", "aa").preview_is_answer_repeated, "the two copies may not overlap");
        assert!(!flags(S, S).preview_is_answer_repeated);
    }

    #[test]
    fn the_run_count_defaults_to_three_and_ignores_what_is_not_a_positive_number() {
        assert_eq!(runs_from(None), 3);
        assert_eq!(runs_from(Some("10")), 10);
        assert_eq!(runs_from(Some(" 7 ")), 7);
        for bad in ["", "0", "-2", "many", "2.5"] {
            assert_eq!(runs_from(Some(bad)), 3, "{bad:?}");
        }
        assert_eq!(runs_from(Some("100000")), 50, "a typo does not spend the quota");
    }

    /// The test prints a provider's status word only when it is one of a fixed set, so a printed line holds no provider text.
    #[test]
    fn a_status_is_named_only_from_the_fixed_vocabulary() {
        for known in ["MALFORMED_FUNCTION_CALL", "MAX_TOKENS", "UNAVAILABLE", "RESOURCE_EXHAUSTED", "INTERNAL"] {
            assert_eq!(named_status(Some(known)), known);
        }
        assert_eq!(named_status(Some("Please retry in 31s, key AIzaSyA1b2C3d4E5f6G7h8I9j0K1l")), "other");
        assert_eq!(named_status(Some("unavailable")), "other", "the match is exact");
        assert_eq!(named_status(None), "none");
    }

    #[test]
    fn no_prose_and_no_answer_text_set_nothing() {
        let none = flags("", S);
        assert!(!none.prose_before_call && !none.preview_equals_answer && !none.preview_is_answer_repeated);
        let blank = flags("  \n", "");
        assert!(!blank.prose_before_call && !blank.preview_is_answer_repeated, "an empty answer is never a repeat of anything");
    }
}

/// A loopback relay to `origin`: forwards each request as it came (the key header too, never printed)
/// and prints what the provider answered, with `secret` redacted. Returns its loopback origin.
async fn tap(origin: &'static str, secret: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let secret = secret.to_string();
    tokio::spawn(async move {
        let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(180)).build().unwrap();
        let mut n = 0;
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            n += 1;
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let (head, mut body) = loop {
                let got = sock.read(&mut chunk).await.unwrap_or(0);
                if got == 0 {
                    return;
                }
                buf.extend_from_slice(&chunk[..got]);
                if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    break (String::from_utf8_lossy(&buf[..i]).into_owned(), buf[i + 4..].to_vec());
                }
            };
            let mut lines = head.split("\r\n");
            let mut first = lines.next().unwrap().split(' ');
            let (method, target) = (first.next().unwrap().to_string(), first.next().unwrap().to_string());
            let mut req = client.request(method.parse().unwrap(), format!("{origin}{target}"));
            let mut want = 0;
            for l in lines {
                let Some((k, v)) = l.split_once(':') else { continue };
                let k = k.trim().to_lowercase();
                if k == "content-length" {
                    want = v.trim().parse().unwrap_or(0);
                } else if !matches!(k.as_str(), "host" | "connection" | "accept-encoding") {
                    req = req.header(k, v.trim());
                }
            }
            while body.len() < want {
                let got = sock.read(&mut chunk).await.unwrap_or(0);
                if got == 0 {
                    return;
                }
                body.extend_from_slice(&chunk[..got]);
            }
            let sent: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let names: Vec<&str> = sent.pointer("/tools/0/functionDeclarations").and_then(|d| d.as_array()).into_iter().flatten().filter_map(|d| d["name"].as_str()).collect();
            println!("TAP #{n} {method} {} body={}B contents={} tools={names:?}", target.split('?').next().unwrap_or(""), body.len(), sent["contents"].as_array().map_or(0, Vec::len));
            let began = std::time::Instant::now();
            let (status, reply) = match req.body(body).send().await {
                Ok(r) => (r.status().as_u16(), r.bytes().await.map(|b| b.to_vec()).unwrap_or_default()),
                Err(e) => {
                    println!("TAP #{n} transport error: timeout={} connect={}", e.is_timeout(), e.is_connect());
                    return;
                }
            };
            let v: serde_json::Value = serde_json::from_slice(&reply).unwrap_or_default();
            let show = |x: &serde_json::Value| x.to_string().replace(&secret, "[key]").chars().take(500).collect::<String>();
            println!("TAP #{n} status={status} in {:?}, {}B", began.elapsed(), reply.len());
            if let Some(e) = v.get("error") {
                println!("TAP #{n} error.status={} message={}", e["status"], show(&e["message"]));
                println!("TAP #{n} error.details={}", show(&e["details"]));
            } else {
                let parts: Vec<String> = v.pointer("/candidates/0/content/parts").and_then(|p| p.as_array()).into_iter().flatten().map(|p| {
                    if let Some(c) = p.get("functionCall") { format!("functionCall:{}", c["name"]) } else if p["thought"] == true { "thought".into() } else { format!("text:{}ch", p["text"].as_str().map_or(0, str::len)) }
                }).collect();
                println!("TAP #{n} finishReason={} finishMessage={} blockReason={} parts={parts:?} usage(total,prompt,candidates,thoughts)={}", v.pointer("/candidates/0/finishReason").unwrap_or(&serde_json::Value::Null), show(v.pointer("/candidates/0/finishMessage").unwrap_or(&serde_json::Value::Null)), v.pointer("/promptFeedback/blockReason").unwrap_or(&serde_json::Value::Null), ["totalTokenCount", "promptTokenCount", "candidatesTokenCount", "thoughtsTokenCount"].map(|k| v["usageMetadata"][k].to_string()).join(","));
            }
            let head = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", reply.len());
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(&reply).await;
        }
    });
    base
}
