//! Plaintext-secret findings for a server's launch: a pattern name and the
//! key it sat under, never the value.
//!
//! `secret_findings` takes `(key, value)` pairs; `launch_pairs` makes them
//! from args and a URL (`--flag value`, `--flag=value`, query pairs, URL
//! the URL username as `("url-username", name)`, its password as
//! `("userinfo", password)`). A `ConfigFinding` has no field
//! that could hold a value.
//!
//! Differences from mcpick's key rule: the key is tested against `redact::looks_secret`'s word list
//! (the two redactors share it), and a non-placeholder `Bearer <x>` value is a finding under any key.
//! `launch_is_secret` is the one test a launch passes before Hanger writes or copies it.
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

/// Whether `v` has the shape of a known credential. The scan flags it under any key, and the copy never
/// reads an env or header value of it as a reference (`switch::entry::reference`). A variable name that
/// matches is refused too (`switch::entry::var_name`), including the names in Codex's `env_vars`,
/// `bearer_token_env_var` and `env_http_headers`, which the scan never reads.
pub(crate) fn matches_value_pattern(v: &str) -> bool {
    VALUE_PATTERNS.iter().any(|(_, r)| r.is_match(v))
}

/// The shared word list (`redact::looks_secret`, which the two redactors also use), plus `userinfo`,
/// the key `launch_pairs` gives a URL's password (never its username).
fn key_is_sensitive(key: &str) -> bool {
    crate::mcp::redact::looks_secret(key) || key.eq_ignore_ascii_case("userinfo")
}

/// `Bearer <x>` at the start of a value or after a header name (`Authorization: Bearer <x>`).
static BEARER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^|:\s*)bearer\s+(.+)$").expect("static pattern"));

static PLACEHOLDERS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        // One reference and nothing else: `${NAME}`, `${NAME:-}` (an empty default carries no value), or
        // VS Code's `${env:NAME}` (NAME a variable spelling) / `${input:id}`. A non-empty default (`${NAME:-x}`), another operator
        // (`:=` `:+` `-` `:?`), nesting, or text around a reference can carry a value, so it is judged as one (T42).
        r"^\$\{(?:[A-Za-z_][A-Za-z0-9_]*(?::-)?|env:[A-Za-z_][A-Za-z0-9_]*|input:[A-Za-z0-9_][A-Za-z0-9_.-]*)\}$",
        r"^<.+>$",
        r"(?i)^x+$",
        r"(?i)^(changeme|change-me|placeholder|example|dummy|test|todo|none)$",
        r"(?i)^your[-_ ]?",
    ]
    .into_iter()
    .map(|p| Regex::new(p).expect("static pattern"))
    .collect()
});

/// A variable spelling: a letter or underscore, then letters, digits or underscores.
pub(crate) fn var_is_valid(var: &str) -> bool {
    let mut chars = var.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `$NAME` with nothing else around it, NAME upper-case (`[A-Z_][A-Z0-9_]*`). Whether an engine expands
/// it is `registry::expands_bare_ref`. Narrower than `var_is_valid` on purpose: nothing tells `$ecret123`
/// from a variable name, so it stays with the detector, whose false positives are the safe side.
pub(crate) fn bare_ref_name(v: &str) -> Option<&str> {
    let name = v.strip_prefix('$')?;
    let is_upper_name = name.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    is_upper_name.then_some(name)
}

fn is_placeholder(value: &str, bare_ref: bool) -> bool {
    let v = value.trim();
    v.chars().count() < 4 || PLACEHOLDERS.iter().any(|p| p.is_match(v)) || (bare_ref && bare_ref_name(v).is_some())
}

/// `secret_findings_for` where `$NAME` is a literal.
pub fn secret_findings<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<ConfigFinding> {
    secret_findings_for(pairs, false)
}

/// `bare_ref`: the engine reading these pairs expands `$NAME` (`registry::expands_bare_ref`), so a
/// value that is only that is a reference, as `${NAME}` always is. A value pattern still wins.
pub fn secret_findings_for<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>, bare_ref: bool) -> Vec<ConfigFinding> {
    let mut out = Vec::new();
    for (key, value) in pairs {
        let mut names: Vec<&str> = VALUE_PATTERNS.iter().filter(|(_, r)| r.is_match(value)).map(|(n, _)| *n).collect();
        // A bearer value is a credential under any key; its token is judged alone, so `Bearer ${VAR}` is a reference.
        let bearer = BEARER.captures(value).map(|c| c.get(1).map_or("", |m| m.as_str()));
        if names.is_empty() && (bearer.is_some() || key_is_sensitive(key)) && !is_placeholder(bearer.unwrap_or(value), bare_ref) {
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
        } else {
            // A positional argument has no flag name to judge, so only the value patterns see it.
            out.push(("arg".to_string(), a.clone()));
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

/// Why a launch cannot be written or copied, from `launch_is_secret`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchRefusal {
    /// The detector finds a secret, or showing the launch would redact something.
    Secret,
    /// The URL carries a query or fragment, which storage would cut and which can hold a credential.
    UrlQuery,
    /// A user name or password in the URL.
    UrlCredentials,
    /// A URL that does not parse, so neither check can read it.
    UrlUnreadable,
}

/// A reference to a shell variable and nothing else: `${NAME}`, `${NAME:-}` or `${env:NAME}`.
static ENV_REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\$\{(?:env:)?[A-Za-z_][A-Za-z0-9_]*(?::-)?\}$").expect("static pattern"));

/// How a word of a container launch carries an environment pair, when it does.
enum EnvFlag<'a> {
    /// `-e`, `--env`, `-ie`: the next word is the pair.
    Next,
    /// `--env=A=v`, `-eA=v`, `-e=A=v`, `-ieA=v`: the pair is in the word.
    Inline(&'a str),
    No,
}

/// A single-dash word is an env flag when it is zero or more of `i t d q P` and then `e`. The pair is what
/// follows the `e` (a leading `=` dropped), or the next word when nothing does. A joined pair needs an `=`, so
/// an unknown word such as `-env` is not read as the variable `nv`. `docker_env_cases.json` holds the layouts,
/// and the TypeScript reader (`dockerEnv` in `pasteServer.ts`) follows the same rule.
fn env_flag(word: &str) -> EnvFlag<'_> {
    if word == "--env" {
        return EnvFlag::Next;
    }
    if let Some(pair) = word.strip_prefix("--env=") {
        return EnvFlag::Inline(pair);
    }
    let Some(body) = word.strip_prefix('-').filter(|b| !b.starts_with('-')) else { return EnvFlag::No };
    let rest = body.trim_start_matches(['i', 't', 'd', 'q', 'P']);
    match rest.strip_prefix('e') {
        Some("") => EnvFlag::Next,
        Some(pair) if pair.contains('=') => EnvFlag::Inline(pair.strip_prefix('=').unwrap_or(pair)),
        _ => EnvFlag::No,
    }
}

/// Whether a `docker`, `podman`, `nerdctl` or `finch` launch passes an environment variable a literal value:
/// an env flag (`env_flag`) anywhere in it whose pair is `NAME=value` with a value that is not empty and not
/// a reference to a shell variable. A literal env value never crosses, whatever its shape, so only a name
/// (`-e NAME`), an empty value or a reference is allowed.
/// The rule does not look for the subcommand or the image, which would need a table of the flags that take a
/// value and would be wrong for each one missing from it. So a flag after the image is read too, and
/// `docker run img sh -e A=v` is refused: the rare false refusal the rule accepts.
pub fn container_env_literal(command: &str, args: &[String]) -> bool {
    let base = command.rsplit(['/', '\\']).next().unwrap_or(command).to_ascii_lowercase();
    if !matches!(base.strip_suffix(".exe").unwrap_or(&base), "docker" | "podman" | "nerdctl" | "finch") {
        return false;
    }
    let literal = |pair: &str| pair.split_once('=').is_some_and(|(_, v)| !v.is_empty() && !ENV_REFERENCE.is_match(v));
    let mut words = args.iter().map(String::as_str);
    while let Some(word) = words.next() {
        let found = match env_flag(word) {
            EnvFlag::Next => words.next().is_some_and(literal),
            EnvFlag::Inline(pair) => literal(pair),
            EnvFlag::No => false,
        };
        if found {
            return true;
        }
    }
    false
}

/// The one test a launch passes before Hanger writes or copies it: the detector finds nothing in
/// its arguments or URL, `redact_launch` would change none of it, no docker `-e` carries a literal value
/// (`container_env_literal`), and the URL is its own sanitised form.
/// The scan keeps the detector alone (a `?region=` is not a finding there).
pub fn launch_is_secret(command: &str, args: &[String], url: Option<&str>) -> Option<LaunchRefusal> {
    let parsed = match url.map(reqwest::Url::parse) {
        Some(Err(_)) => return Some(LaunchRefusal::UrlUnreadable),
        Some(Ok(u)) => Some(u),
        None => None,
    };
    if parsed.is_some_and(|u| !u.username().is_empty() || u.password().is_some()) {
        return Some(LaunchRefusal::UrlCredentials);
    }
    let pairs = launch_pairs(args, url);
    let flagged = !secret_findings(pairs.iter().map(|(k, v)| (k.as_str(), v.as_str()))).is_empty();
    let plain = std::iter::once(command).filter(|c| !c.is_empty()).chain(args.iter().map(String::as_str)).collect::<Vec<_>>().join(" ");
    if flagged || container_env_literal(command, args) || crate::mcp::redact::redact_launch(command, args) != plain {
        return Some(LaunchRefusal::Secret);
    }
    url.filter(|u| crate::mcp::dialect::sanitise_url(u) != *u).map(|_| LaunchRefusal::UrlQuery)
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

// Known value-taking flags per runner; an unknown one still falls through, and its value reads as the package.
const UVX_VALUE_FLAGS: &[&str] = &["--python", "-p", "--with", "--index-url", "--extra-index-url", "--index"];
const NPX_VALUE_FLAGS: &[&str] = &["--registry", "--cache", "--userconfig"];
const BUNX_VALUE_FLAGS: &[&str] = &["--registry"];
const PNPM_VALUE_FLAGS: &[&str] = &["-C", "--dir", "--filter"];

/// Flags a runner (`npx`, `uvx`, `pnpm dlx`, `bunx`) whose package has no exact version. The key is
/// the runner's basename; the package name is never carried, because args can hold anything.
pub fn unpinned_finding(command: &str, args: &[String]) -> Option<ConfigFinding> {
    let base = command.rsplit(['/', '\\']).next().unwrap_or(command).to_ascii_lowercase();
    let runner = base.strip_suffix(".cmd").or_else(|| base.strip_suffix(".exe")).unwrap_or(&base);
    let (value_flags, named): (&[&str], &[&str]) = match runner {
        "uvx" => (UVX_VALUE_FLAGS, &["--from"]),
        "npx" => (NPX_VALUE_FLAGS, &["-p", "--package"]),
        "bunx" => (BUNX_VALUE_FLAGS, &[]),
        "pnpm" => (PNPM_VALUE_FLAGS, &[]),
        _ => return None,
    };
    let mut rest = args.iter().map(String::as_str);
    let mut named_spec = None;
    let mut spec = None;
    let mut first = true;
    while let Some(a) = rest.next() {
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) if a.starts_with('-') => (f, Some(v)),
            _ => (a, None),
        };
        if named.contains(&flag) {
            named_spec = inline.or_else(|| rest.next());
        } else if value_flags.contains(&flag) {
            if inline.is_none() {
                rest.next();
            }
        } else if a.starts_with('-') {
            continue;
        } else if runner == "pnpm" && first {
            if a != "dlx" {
                return None;
            }
            first = false;
        } else {
            spec = Some(a);
            break;
        }
    }
    let spec = named_spec.or(spec)?;
    let pattern = match spec_version(spec) {
        Some(v) if is_exact_version(v) => return None,
        Some("latest") => "latest-tag",
        _ => "unpinned-version",
    };
    Some(ConfigFinding { check: Check::UnpinnedPackage, key: runner.to_string(), pattern: pattern.to_string() })
}
