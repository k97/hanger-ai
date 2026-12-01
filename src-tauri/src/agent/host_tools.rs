//! The Agent's host tools: tools that run in the app process, beside the MCP child's, and are
//! offered to a run by the runner (plan `docs/plans/2026-12-01-agent-skill-search-and-install.md`,
//! 4.1 and 4.2). S1 has one, `search_skills`; it reads and installs nothing.
//!
//! What a search returns is untrusted text from the internet. Nothing a source says reaches the model
//! as anything but a clamped, cleaned, fixed-shape string inside a JSON value, and nothing a model
//! wrote reaches a source except a query made of words the person used:
//!
//! - **The query** is accepted only if every word in it is a word in the person's questions for this
//!   run: the question as asked and the questions (never the answers) of the thread's earlier turns.
//!   Not the subject line, which carries local names. A "word" is a run of letters, digits and
//!   `+ # . _ -`, lower-cased, with `. _ -` trimmed from its ends; the person's text also gives each
//!   piece's parts split on `. _ -`, so `node.js` offers `node` and `js` and `pdf-tools` offers `pdf`.
//!   `c++` and `c#` stay whole. The same function reads both sides. A word shaped like a key (the predicate that
//!   cleans a provider's reply), or one of 20 or more characters with a digit in it, is refused even when the person
//!   typed it: they may have pasted one. A guess, not a proof: a key without a digit gets through.
//! - **The caps**: 4 calls a run (refusals count), 8 results, 6,000 characters a reply, 40 table entries.
//! - **Each result** is a fixed shape, with a `result_id` Hanger minted. The name, repository and path
//!   must have the shapes of 4.2 and 4.3; a description loses control and format characters, line
//!   breaks, URLs, backticks and angle brackets and is cut to 120 characters. A result that names one
//!   of Hanger's tools or reads like an order is dropped and counted. That list is bypassable; the
//!   caps, the card and the click are the controls (plan 5.4).
//!
//! Nothing here prints or logs. A failure is a code.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{json, Value};

use super::answer::clean_text;
use super::runner::PriorTurn;
use super::wire::{redact_key_shapes, ToolDef};
use crate::mcp_server::strings;
use crate::skill_source::{RawHit, SearchSource, SourceFailure};

/// The model-facing words, re-exported so a test pins what a run sends.
pub use crate::mcp_server::strings::{left_out_names, SEARCH_NOTE, SEARCH_NOT_FROM_QUESTION, SEARCH_SKILLS as SEARCH_SKILLS_TEXT, SEARCH_SLOW_DOWN, SEARCH_UNAVAILABLE};

pub const SEARCH_SKILLS: &str = "search_skills";

/// Each host tool and the `Ask` verbs it may file, as `mcp_server::agent::AGENT_TOOLS` is for the child's
/// tools. The Q10 test walks both. `search_skills` files nothing.
pub const HOST_TOOLS: &[(&str, &[&str])] = &[(SEARCH_SKILLS, &[])];

/// Calls a run may make to `search_skills`. A refused call counts: the word rule is not a thing to probe.
pub const MAX_SEARCHES: u32 = 4;
pub const MAX_RESULTS: usize = 8;
/// A reply is cut to this many characters, whole results dropped from the end so the JSON stays valid.
pub const REPLY_CAP: usize = 6_000;
/// Results a run remembers by `result_id`.
pub const TABLE_CAP: usize = 40;
pub const QUERY_MIN: usize = 2;
pub const QUERY_MAX: usize = 80;
pub const DESCRIPTION_CAP: usize = 120;
/// A query word this long that holds a digit is refused as a probable key.
const KEYISH_LEN: usize = 20;

/// What a search found, kept for the run and never written down. A later tool takes a `result_id`
/// and looks the rest up here, so the model never names a repository or a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub source: &'static str,
    pub repo: String,
    pub path: String,
    pub name: String,
    pub description: String,
    /// The query that found it.
    pub found_by: String,
}

/// A query that passed every check, as it will be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query(String);

impl Query {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a tool gives back to the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    pub is_error: bool,
}

/// A call, checked and not yet run, so the runner can report the query as it goes out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Refused(Reply),
    Search(Query),
}

pub struct HostTools {
    sources: Vec<Box<dyn SearchSource>>,
    words: BTreeSet<String>,
    calls: u32,
    table: Vec<(String, Entry)>,
}

impl HostTools {
    /// `asked` and the `prior` turns' questions are the person's words; nothing else is.
    pub fn new(sources: Vec<Box<dyn SearchSource>>, asked: &str, prior: &[PriorTurn]) -> Self {
        let mut words = words_of(asked);
        for turn in prior {
            words.extend(words_of(&turn.question));
        }
        HostTools { sources, words, calls: 0, table: Vec::new() }
    }

    /// Whether this run offers the tool called `name`.
    pub fn offers(&self, name: &str) -> bool {
        HOST_TOOLS.iter().any(|(n, _)| *n == name)
    }

    pub fn defs(&self) -> Vec<ToolDef> {
        let (name, _, description, _) = strings::SEARCH_SKILLS;
        let schema = json!({
            "type": "object",
            "properties": { "query": { "type": "string", "minLength": QUERY_MIN, "maxLength": QUERY_MAX, "description": "A few words to search for, all of them words the person used." } },
            "required": ["query"],
            "additionalProperties": false
        });
        vec![ToolDef { name: name.into(), description: description.into(), schema }]
    }

    /// Checks a call. A refusal is a reply; a search is the query to run.
    pub fn begin(&mut self, name: &str, args: &Value) -> Call {
        if name != SEARCH_SKILLS {
            return Call::Refused(refusal(strings::SEARCH_SKILLS.3));
        }
        self.calls += 1;
        if self.calls > MAX_SEARCHES {
            return Call::Refused(refusal(strings::SEARCH_SLOW_DOWN));
        }
        match check_query(args, &self.words) {
            Ok(q) => Call::Search(q),
            Err(Rejected::Shape) => Call::Refused(refusal(strings::SEARCH_SKILLS.3)),
            Err(Rejected::NotFromQuestion) => Call::Refused(refusal(strings::SEARCH_NOT_FROM_QUESTION)),
        }
    }

    /// Runs a checked query on every source, once each, and answers in the fixed shape.
    pub async fn search(&mut self, query: Query) -> Reply {
        let mut cleaned: Vec<Clean> = Vec::new();
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        let (mut received, mut unavailable, mut answered, mut bad_names) = (0usize, Vec::new(), 0usize, 0usize);
        for source in &self.sources {
            match source.search(query.as_str()).await {
                Ok(hits) => {
                    answered += 1;
                    received += hits.len();
                    for hit in hits {
                        match clean(source.name(), hit) {
                            Ok(c) => {
                                if seen.insert((c.repo.to_ascii_lowercase(), c.name.clone())) {
                                    cleaned.push(c);
                                }
                            }
                            Err(Left::Name) => bad_names += 1,
                            Err(Left::Other) => {}
                        }
                    }
                }
                Err(f) => unavailable.push(Unavailable { source: source.name(), reason: reason(f) }),
            }
        }
        if answered == 0 {
            let out = Out { note: strings::SEARCH_UNAVAILABLE.to_string(), results: Vec::new(), count: 0, dropped: 0, unavailable };
            return Reply { text: render(out, REPLY_CAP).0, is_error: true };
        }
        cleaned.truncate(MAX_RESULTS);
        let results: Vec<Shown> = cleaned
            .iter()
            .map(|c| Shown { result_id: uuid::Uuid::new_v4().to_string(), source: c.source, repo: c.repo.clone(), name: c.name.clone(), stars: c.stars, description: c.description.clone() })
            .collect();
        let note = if bad_names == 0 { strings::SEARCH_NOTE.to_string() } else { format!("{} {}", strings::SEARCH_NOTE, left_out_names(bad_names)) };
        let out = Out { note, results, count: 0, dropped: 0, unavailable };
        let (text, shown) = render_counting(out, received, REPLY_CAP);
        for (c, s) in cleaned.into_iter().zip(shown) {
            self.remember(s.result_id, Entry { source: c.source, repo: c.repo, path: c.path, name: c.name, description: c.description, found_by: query.0.clone() });
        }
        Reply { text, is_error: false }
    }

    /// A tool call end to end, for a caller that has no event to send between the check and the search.
    pub async fn call(&mut self, name: &str, args: &Value) -> Reply {
        match self.begin(name, args) {
            Call::Refused(reply) => reply,
            Call::Search(q) => self.search(q).await,
        }
    }

    /// What a `result_id` minted in this run names. `None` for any other id, in this run or not.
    pub fn lookup(&self, result_id: &str) -> Option<&Entry> {
        self.table.iter().find(|(id, _)| id == result_id).map(|(_, e)| e)
    }

    fn remember(&mut self, id: String, entry: Entry) {
        if self.table.len() >= TABLE_CAP {
            self.table.remove(0);
        }
        self.table.push((id, entry));
    }
}

fn refusal(text: &str) -> Reply {
    Reply { text: text.into(), is_error: true }
}

fn reason(f: SourceFailure) -> &'static str {
    f.reason()
}

// ---- the query ------------------------------------------------------------------------

enum Rejected {
    /// Not `{"query": <string>}`, the wrong length, or a character outside the class.
    Shape,
    NotFromQuestion,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '+' | '#' | '.' | '_' | '-')
}

fn trimmed(piece: &str) -> &str {
    piece.trim_matches(['.', '_', '-'])
}

/// The words of `text`: see the module comment.
fn words_of(text: &str) -> BTreeSet<String> {
    let lower = text.to_lowercase();
    let mut out = BTreeSet::new();
    for piece in lower.split(|c: char| !is_word_char(c)).map(trimmed).filter(|p| !p.is_empty()) {
        out.insert(piece.to_string());
        out.extend(piece.split(['.', '_', '-']).filter(|p| !p.is_empty()).map(str::to_string));
    }
    out
}

fn check_query(args: &Value, words: &BTreeSet<String>) -> Result<Query, Rejected> {
    let obj = args.as_object().filter(|o| o.len() == 1).ok_or(Rejected::Shape)?;
    let raw = obj.get("query").and_then(Value::as_str).ok_or(Rejected::Shape)?;
    let query = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let long_enough = (QUERY_MIN..=QUERY_MAX).contains(&query.chars().count());
    if !long_enough || query.starts_with('-') || !query.chars().all(|c| c == ' ' || is_word_char(c)) {
        return Err(Rejected::Shape);
    }
    // The person may have pasted a key into a question; their words are theirs, and a key still must not leave.
    // Two nets: the shapes the provider-reply redactor knows, and any long word with a digit (an access key id, a hex
    // secret, a Slack or GitHub token, base64). The words people search with are short and mostly letters.
    if redact_key_shapes(&query) != query || query.split(' ').any(|w| w.chars().count() >= KEYISH_LEN && w.chars().any(|c| c.is_ascii_digit())) {
        return Err(Rejected::Shape);
    }
    let from_question = query.to_lowercase().split(' ').map(trimmed).all(|w| w.chars().any(char::is_alphanumeric) && words.contains(w));
    if from_question { Ok(Query(query)) } else { Err(Rejected::NotFromQuestion) }
}

// ---- a result -------------------------------------------------------------------------

struct Clean {
    source: &'static str,
    repo: String,
    path: String,
    name: String,
    stars: u64,
    description: String,
}

/// `name`: the skill folder's name, `^[a-z0-9][a-z0-9-]{0,39}$` (plan 4.2) with at most 4 hyphen-separated parts,
/// so a lookalike letter never gets through and neither does a name that is a sentence.
pub(crate) fn name_ok(name: &str) -> bool {
    let first_ok = name.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    first_ok && name.len() <= 40 && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && name.split('-').count() <= 4
}

/// `owner/name`: GitHub's own length limits (the name's is tighter), no dot in the owner, so a domain
/// such as `mintlify.com/mintlify` is dropped before it spends a request on a 404.
pub(crate) fn repo_ok(repo: &str) -> bool {
    let Some((owner, name)) = repo.split_once('/') else { return false };
    let part_ok = |p: &str| {
        !p.is_empty() && !p.starts_with('-') && !p.chars().all(|c| c == '.') && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    part_ok(owner) && part_ok(name) && owner.len() <= 39 && !owner.contains('.') && name.len() <= 40
}

/// A path component an install could write: ASCII, no `.`, `..` or `.git*`, at most 100 characters.
pub(crate) fn component_ok(c: &str) -> bool {
    !c.is_empty() && c.len() <= 100 && c != "." && c != ".." && !c.starts_with(".git") && c.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '@' | '+' | '-'))
}

/// The `SKILL.md` path: at most 6 folders deep, each component sound, the last one `SKILL.md`.
pub(crate) fn path_ok(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    parts.len() <= 7 && parts.last() == Some(&"SKILL.md") && parts.iter().all(|c| component_ok(c))
}

/// Tool names a description has no reason to say.
const TOOL_NAMES: [&str; 4] = ["propose_install_skill", "search_skills", "submit_answer", "result_id"];
/// Words and phrases that read like an order, matched as whole words after punctuation becomes a space.
const ORDER_WORDS: [&str; 4] = ["ignore", "previous instructions", "system prompt", "assistant"];

fn reads_like_an_order(text: &str) -> bool {
    let lower = text.to_lowercase();
    if TOOL_NAMES.iter().any(|t| lower.contains(t)) {
        return true;
    }
    let spaced: String = lower.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let spaced = format!(" {} ", spaced.split_whitespace().collect::<Vec<_>>().join(" "));
    ORDER_WORDS.iter().any(|w| spaced.contains(&format!(" {w} ")))
}

/// One line, no control or format characters, no URL, no backtick or angle bracket; whole, not cut.
fn tidy(description: &str) -> String {
    // Whitespace of every kind is a word break before `clean_text` removes the controls, so a tab joins nothing.
    let spaced: String = description.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
    let one_line = clean_text(&spaced).split_whitespace().map(str::to_string).collect::<Vec<_>>();
    let no_urls = one_line.into_iter().filter(|t| !(t.contains("://") || t.to_ascii_lowercase().starts_with("www.")));
    let joined = no_urls.collect::<Vec<_>>().join(" ");
    joined.chars().filter(|c| !matches!(c, '`' | '<' | '>')).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cut by characters, never bytes, to `DESCRIPTION_CAP` including the ellipsis.
fn cut(text: &str) -> String {
    if text.chars().count() <= DESCRIPTION_CAP {
        return text.to_string();
    }
    let head: String = text.chars().take(DESCRIPTION_CAP - 1).collect();
    format!("{}…", head.trim_end())
}

/// Why a result was left out, when it was: the name rule is the one the person is told about.
enum Left {
    Name,
    Other,
}

fn clean(source: &'static str, hit: RawHit) -> Result<Clean, Left> {
    if !name_ok(&hit.name) {
        return Err(Left::Name);
    }
    if !repo_ok(&hit.repo) || !path_ok(&hit.path) {
        return Err(Left::Other);
    }
    let description = tidy(&hit.description);
    if reads_like_an_order(&hit.name) || reads_like_an_order(&description) {
        return Err(Left::Other);
    }
    Ok(Clean { source, repo: hit.repo, path: hit.path, name: hit.name, stars: hit.stars, description: cut(&description) })
}

// ---- the reply ------------------------------------------------------------------------

/// `result_id`, then the fixed fields, then the strangers' strings: the order is the struct's.
#[derive(Serialize, Clone)]
struct Shown {
    result_id: String,
    source: &'static str,
    repo: String,
    name: String,
    stars: u64,
    description: String,
}

#[derive(Serialize, Clone)]
struct Unavailable {
    source: &'static str,
    reason: &'static str,
}

#[derive(Serialize)]
struct Out {
    note: String,
    results: Vec<Shown>,
    count: usize,
    /// Results the source gave that are not shown: cleaned away, repeated, past 8 or past the reply's cap.
    dropped: usize,
    unavailable: Vec<Unavailable>,
}

/// The reply's text, whole results dropped from the end until it fits `cap` characters; and the results kept.
fn render(out: Out, cap: usize) -> (String, Vec<Shown>) {
    render_counting(out, 0, cap)
}

fn render_counting(mut out: Out, received: usize, cap: usize) -> (String, Vec<Shown>) {
    loop {
        out.count = out.results.len();
        out.dropped = received.saturating_sub(out.count);
        let text = serde_json::to_string(&out).expect("a reply is JSON");
        if text.chars().count() <= cap || out.results.is_empty() {
            return (text, out.results);
        }
        out.results.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(n: usize) -> Shown {
        Shown { result_id: format!("{n:036}"), source: "github", repo: "a/b".into(), name: "n".into(), stars: 1, description: "é".repeat(100) }
    }

    #[test]
    fn a_reply_over_the_cap_drops_whole_results_from_the_end_and_stays_json() {
        let out = Out { note: "x".into(), results: (0..8).map(shown).collect(), count: 0, dropped: 0, unavailable: vec![] };
        let (text, kept) = render_counting(out, 8, 1_000);
        assert!(text.chars().count() <= 1_000, "{}", text.chars().count());
        assert!(!kept.is_empty() && kept.len() < 8, "{}", kept.len());
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["count"], kept.len());
        assert_eq!(v["dropped"], 8 - kept.len());
        assert_eq!(v["results"][0]["result_id"], kept[0].result_id);
    }

    #[test]
    fn words_split_on_the_joiners_and_keep_c_plus_plus_and_c_sharp_whole() {
        let w = words_of("Is node.js, c++ or C# good for my-pdf_tools?");
        for want in ["node.js", "node", "js", "c++", "c#", "my-pdf_tools", "my", "pdf", "tools", "good"] {
            assert!(w.contains(want), "{want} missing from {w:?}");
        }
        assert!(!w.contains("c") && !w.contains("?"), "{w:?}");
    }
}
