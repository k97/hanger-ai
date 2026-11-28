//! Reading a version out of what a CLI prints, and comparing two of them.

use std::time::Duration;

/// How long any one probe of an engine CLI may run.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(5);

/// `major.minor.patch` as numbers, ignoring a `-suffix`.
fn core(v: &str) -> Option<[u64; 3]> {
    let mut parts = v.split('-').next()?.split('.');
    let n = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(n)
}

/// The first whitespace token that, after an optional leading `v`, is
/// `N.N.N` with an optional `-suffix`.
pub fn parse_version(stdout: &str) -> Option<String> {
    stdout
        .split_whitespace()
        .map(|t| t.strip_prefix('v').unwrap_or(t))
        .find(|t| core(t).is_some())
        .map(str::to_string)
}

// shortcut: pre-releases compare equal to their release; upgrade to semver
// ordering if a source ever serves a pre-release on `latest` or `stable`.
pub fn is_newer(latest: &str, installed: &str) -> Option<bool> {
    Some(core(latest)? > core(installed)?)
}
