//! Plaintext-secret findings for a server's launch: a pattern name and the
//! key it sat under, never the value.
//!
//! `secret_findings` takes `(key, value)` pairs; `launch_pairs` makes them
//! from args and a URL (`--flag value`, `--flag=value`, query pairs, URL
//! the URL username as `("url-username", name)`, its password as
//! `("userinfo", password)`). A `ConfigFinding` has no field
//! that could hold a value.
//!
//! Ported from mcpick's `src/utils/secrets.ts` at commit 225b5a2: the eight
//! value patterns under their mcpick names, the key-name rule
//! (`sensitive-key-value`, only when no value pattern matched) and its
//! placeholder skips. 14 of that file's cases in `secrets.test.ts` (the
//! pattern and `scan_secret_values` ones) are ported in
//! `tests/mcp_findings_tests.rs`. Differences: `\b` is ASCII, as in
//! JavaScript. `unpinned_finding` differs from mcpick's `detect_unpinned_package`:
//! it reads the package after the runner (npx, uvx, pnpm dlx, bunx; not only
//! after `-y`), accepts only exact versions, handles uvx `==` and `--from`, and
//! carries the runner as the key, never the package. Portions of this module's behaviour derive from mcpick,
//! Copyright (c) 2026 Scott Spence, MIT licence.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    PlaintextSecret,
    UnpinnedPackage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigFinding {
    pub check: Check,
    /// The env or header name, the flag, or `"userinfo"`.
    pub key: String,
    /// The mcpick pattern name.
    pub pattern: String,
}

static VALUE_PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        ("github-personal-access-token", r"(?-u:\b)ghp_[A-Za-z0-9]{20,}(?-u:\b)"),
        ("github-fine-grained-token", r"(?-u:\b)github_pat_[A-Za-z0-9_]{20,}(?-u:\b)"),
        ("gitlab-personal-access-token", r"(?-u:\b)glpat-[A-Za-z0-9_-]{10,}(?-u:\b)"),
        ("api-key-sk", r"(?-u:\b)sk-[A-Za-z0-9][A-Za-z0-9_-]{8,}(?-u:\b)"),
        ("slack-token", r"(?-u:\b)xox[baprs]-[A-Za-z0-9-]{8,}(?-u:\b)"),
        ("aws-access-key-id", r"(?-u:\b)AKIA[0-9A-Z]{16}(?-u:\b)"),
        ("jwt", r"(?-u:\b)eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{5,}(?-u:\b)"),
        ("private-key", r"-----BEGIN (?:RSA |EC |OPENSSH |PGP )?PRIVATE KEY-----"),
    ]
    .into_iter()
    .map(|(n, p)| (n, Regex::new(p).expect("static pattern")))
    .collect()
});

// `userinfo` is the key `launch_pairs` gives a URL's password (never its username); sensitive by name.
static SENSITIVE_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(TOKEN|SECRET|PASSWORD|API[-_]?KEY|^userinfo$)").expect("static pattern"));

static PLACEHOLDERS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"^\$\{.+\}$",
        r"^<.+>$",
        r"(?i)^x+$",
        r"(?i)^(changeme|change-me|placeholder|example|dummy|test|todo|none)$",
        r"(?i)^your[-_ ]?",
    ]
    .into_iter()
    .map(|p| Regex::new(p).expect("static pattern"))
    .collect()
});

fn is_placeholder(value: &str) -> bool {
    let v = value.trim();
    v.chars().count() < 4 || PLACEHOLDERS.iter().any(|p| p.is_match(v))
}

pub fn secret_findings<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<ConfigFinding> {
    let mut out = Vec::new();
    for (key, value) in pairs {
        let mut names: Vec<&str> = VALUE_PATTERNS.iter().filter(|(_, r)| r.is_match(value)).map(|(n, _)| *n).collect();
        if names.is_empty() && SENSITIVE_KEY.is_match(key) && !is_placeholder(value) {
            names.push("sensitive-key-value");
        }
        out.extend(names.into_iter().map(|p| ConfigFinding {
            check: Check::PlaintextSecret,
            key: key.to_string(),
            pattern: p.to_string(),
        }));
    }
    out
}

pub fn launch_pairs(args: &[String], url: Option<&str>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with('-') {
            if let Some((k, v)) = a.split_once('=') {
                out.push((k.to_string(), v.to_string()));
            } else if let Some(next) = args.get(i + 1).filter(|n| !n.starts_with('-')) {
                out.push((a.clone(), next.clone()));
                i += 1;
            }
        }
        i += 1;
    }
    if let Some(u) = url.and_then(|u| reqwest::Url::parse(u).ok()) {
        out.extend(u.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())));
        if !u.username().is_empty() {
            out.push(("url-username".into(), unescape(u.username())));
        }
        if let Some(pw) = u.password().filter(|p| !p.is_empty()) {
            out.push(("userinfo".into(), unescape(pw)));
        }
    }
    out
}

/// `Url` keeps userinfo percent-encoded (`${X}` becomes `%7BX%7D`), which would hide a placeholder.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

static EXACT_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+\.\d+\.\d+([-+][0-9A-Za-z.-]+)?$").expect("static pattern"));

pub fn is_exact_version(v: &str) -> bool {
    EXACT_VERSION.is_match(v)
}

/// The version part of a package spec: `name@ver` (scoped names start with `@`) or, for uvx, `name==ver`.
fn spec_version(spec: &str) -> Option<&str> {
    if let Some((_, v)) = spec.split_once("==") {
        return Some(v);
    }
    spec.rfind('@').filter(|&i| i > 0).map(|i| &spec[i + 1..])
}

/// Flags a runner (`npx`, `uvx`, `pnpm dlx`, `bunx`) whose package has no exact version. The key is
/// the runner's basename; the package name is never carried, because args can hold anything.
pub fn unpinned_finding(command: &str, args: &[String]) -> Option<ConfigFinding> {
    let runner = command.rsplit('/').next().unwrap_or(command);
    if !matches!(runner, "npx" | "uvx" | "pnpm" | "bunx") {
        return None;
    }
    let mut rest = args.iter().map(String::as_str);
    let mut from = None;
    let mut spec = None;
    let mut first = true;
    while let Some(a) = rest.next() {
        if runner == "uvx" && a == "--from" {
            from = rest.next();
        } else if let Some(v) = a.strip_prefix("--from=").filter(|_| runner == "uvx") {
            from = Some(v);
        } else if a.starts_with('-') {
            continue;
        } else if runner == "pnpm" && first {
            if a != "dlx" {
                return None;
            }
        } else {
            spec = Some(a);
            break;
        }
        first = false;
    }
    let spec = from.or(spec)?;
    let pattern = match spec_version(spec) {
        Some(v) if is_exact_version(v) => return None,
        Some("latest") => "latest-tag",
        _ => "unpinned-version",
    };
    Some(ConfigFinding { check: Check::UnpinnedPackage, key: runner.to_string(), pattern: pattern.to_string() })
}
