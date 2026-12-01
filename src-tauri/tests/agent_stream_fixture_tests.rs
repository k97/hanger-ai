//! The recorded Gemini streams under `tests/fixtures/`: what may sit in a committed recording, and
//! (below) what the assembler makes of each one. Recordings are real provider output, so they are
//! redacted before they are committed: ids, call ids and thinking signatures become numbered
//! placeholders (`RESPONSE_ID`, `MODEL_VERSION`, `CALL_ID_1`, `SIGNATURE_1`), the same ones in a
//! recording and in its golden file.

use std::fs;
use std::path::{Path, PathBuf};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// Runs of letters, digits, `_` and `-` that look like a credential, by the rule `wire::provider_detail` applies to
/// provider text (`redact_key_shapes`): a known prefix (`AIza`, `sk-`) at 20 characters or more, or 24 or more with an
/// upper-case letter, a lower-case one and a digit. A copy, because that function is private; if one moves, so must the other.
fn key_shaped_runs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut check = |run: &str| {
        let (upper, lower, digit) = (run.chars().any(|c| c.is_ascii_uppercase()), run.chars().any(|c| c.is_ascii_lowercase()), run.chars().any(|c| c.is_ascii_digit()));
        let prefixed = run.len() >= 20 && (run.starts_with("AIza") || run.starts_with("sk-"));
        if prefixed || (run.len() >= 24 && upper && lower && digit) {
            found.push(run.to_string());
        }
    };
    let mut run = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            run.push(c);
        } else {
            check(&run);
            run.clear();
        }
    }
    check(&run);
    found
}

/// Every recording and golden file the stream tests read: `*.sse` and `*.golden.json`, in `fixtures/` and `fixtures/stream/`.
fn stream_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in [Path::new(FIXTURES).to_path_buf(), Path::new(FIXTURES).join("stream")] {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with(".sse") || name.ends_with(".golden.json") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// A committed recording is redacted: no run in it can pass for a key or a thinking signature. Reports file and length only.
#[test]
fn no_recording_holds_a_key_shaped_run() {
    let files = stream_files();
    assert!(files.len() >= 9, "the recordings were not found: {files:?}");
    let mut bad = Vec::new();
    for path in &files {
        let text = fs::read_to_string(path).unwrap();
        for run in key_shaped_runs(&text) {
            bad.push(format!("{}: a {}-character run starting {:?}", path.file_name().unwrap().to_string_lossy(), run.len(), &run[..4]));
        }
    }
    assert!(bad.is_empty(), "key-shaped runs in committed recordings:\n{}", bad.join("\n"));
}

/// The check itself can fail: a planted 40-character mixed-case string and a provider prefix are caught, and the placeholders are not.
#[test]
fn the_hygiene_check_catches_a_planted_run_and_passes_the_placeholders() {
    assert_eq!(key_shaped_runs("a-b: Qw3rTy9uIo1pAs5dFg7hJk2lZx4cVb6nM8qWe0rT"), ["Qw3rTy9uIo1pAs5dFg7hJk2lZx4cVb6nM8qWe0rT"]);
    assert_eq!(key_shaped_runs("\"x\": \"AIzaSyA1b2C3d4E5f6G7h8I9j0K1l\""), ["AIzaSyA1b2C3d4E5f6G7h8I9j0K1l"]);
    assert!(key_shaped_runs("\"thoughtSignature\": \"SIGNATURE_12\", \"id\": \"CALL_ID_3\", \"responseId\": \"RESPONSE_ID\", \"modelVersion\": \"MODEL_VERSION\"").is_empty());
    assert!(key_shaped_runs("gemini-3.5-flash-lite and a lower-case run of twenty-four chars aaaaaaaaaaaaaaaaaaaaaaaa").is_empty());
}
