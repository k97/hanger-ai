//! Hanger's own HTTP path to GitHub's API and raw host, and the staging of what it fetches (plan 4.3,
//! steps 5 and 6). The model never fetches. The one caller is `agent::host_tools`' `propose_install_skill`, which
//! resolves a result id to a repository and a path itself, and these do the rest. Nothing
//! here carries a credential (Hanger holds no GitHub token), nothing logs, and every failure is a
//! fixed code.
//!
//! Redirects are never followed. A rename answers 301 on the API and an LFS file redirects on the raw
//! host; both are refusals the person can read, not a second request to somewhere else.

use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::flags::{self, FileFlags, SkillFacts};
use super::pin::{self, Pinned, PinnedFile};

/// Plan 4.3 step 4 (R4): the caps on one skill folder.
pub const MAX_FILES: usize = 200;
pub const MAX_FILE_BYTES: u64 = 256 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_DEPTH: usize = 6;
/// A path-scoped tree for a folder of 200 files is a few tens of KiB; this is the body cap on it.
const MAX_API_BYTES: u64 = 1024 * 1024;
/// Files fetched at a time. Carried by the semaphore this sizes in `fetch_all`; no test notices a change to it.
const PARALLEL: usize = 4;

const API: &str = "https://api.github.com";
const RAW: &str = "https://raw.githubusercontent.com";

/// Why a pin or a fetch refused. A code and nothing else: no GitHub text crosses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    /// A 3xx from the API: the repository was renamed or transferred, or answers under another name.
    RepoMoved,
    Archived,
    NotPublic,
    /// The skill's `SKILL.md` is at the repository root, so its folder is the whole repository.
    RootSkill,
    /// A symlink, a submodule, an odd mode, a path component or name the rules refuse, or a case collision.
    UnsupportedEntry,
    /// Over a cap: files, a file, the folder, depth, or a tree GitHub truncated.
    TooLarge,
    BinaryExecutable,
    /// A body or its hash does not match the tree entry it was listed under.
    SourceChanged,
    /// A 404 or 403 on a file, or a folder with no `SKILL.md`.
    SourceGone,
    /// A 3xx on the raw host: Git LFS, or a moved file.
    MovedOrLfs,
    RateLimited,
    /// No connection, a deadline, or a reply that is not what GitHub sends.
    Unreachable,
    /// The staging area could not be written, or the folder already exists.
    WriteFailed,
    /// A refusal that belongs to the caller (`waiting_full`, `queue_full`, `already_there`), passed through `pin`'s precheck.
    Refused(&'static str),
}

impl SourceError {
    pub fn code(&self) -> &'static str {
        match self {
            SourceError::RepoMoved => "repo_moved",
            SourceError::Archived => "archived",
            SourceError::NotPublic => "not_public",
            SourceError::RootSkill => "root_skill",
            SourceError::UnsupportedEntry => "unsupported_entry",
            SourceError::TooLarge => "too_large",
            SourceError::BinaryExecutable => "binary_executable",
            SourceError::SourceChanged => "source_changed",
            SourceError::SourceGone => "source_gone",
            SourceError::MovedOrLfs => "moved_or_lfs",
            SourceError::RateLimited => "rate_limited",
            SourceError::Unreachable => "unreachable",
            SourceError::WriteFailed => "write_failed",
            SourceError::Refused(code) => code,
        }
    }
}

/// How a request ended, before a caller says what it means.
enum Got {
    Body(Vec<u8>),
    Status(u16),
    TooBig,
    Net,
}

#[derive(Clone)]
pub struct Fetcher {
    client: reqwest::Client,
    api: String,
    raw: String,
    /// Whether the client refuses a plain http URL: true for `github()`, false for the loopback bases of tests.
    https_only: bool,
}

impl Fetcher {
    /// GitHub: https only, two fixed hosts, no redirects, a fixed `Hanger/<version>` User-Agent, no credential.
    pub fn github() -> Fetcher {
        Fetcher::build(API.to_string(), RAW.to_string(), true)
    }

    /// The two origins `github()` talks to.
    pub fn github_bases() -> (String, String) {
        (API.to_string(), RAW.to_string())
    }

    /// Two origins on this machine, for tests and the dev mock: `http://127.0.0.1:<port>` and a path. Anything else is refused,
    /// so this cannot be pointed at a host on the network.
    pub fn with_bases(api: &str, raw: &str) -> Result<Fetcher, SourceError> {
        for base in [api, raw] {
            let rest = base.strip_prefix("http://127.0.0.1:").ok_or(SourceError::Refused("bad_base"))?;
            let (port, path) = rest.split_once('/').map_or((rest, ""), |(p, rest)| (p, rest));
            if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) || !path.chars().all(|c| c.is_ascii_alphanumeric() || c == '/') {
                return Err(SourceError::Refused("bad_base"));
            }
        }
        Ok(Fetcher::build(api.trim_end_matches('/').to_string(), raw.trim_end_matches('/').to_string(), false))
    }

    fn build(api: String, raw: String, https_only: bool) -> Fetcher {
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("Hanger/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(10))
            .https_only(https_only);
        if !https_only {
            builder = builder.no_proxy();
        }
        Fetcher { client: builder.build().expect("a client with these options builds"), api, raw, https_only }
    }

    pub(crate) fn api_url(&self, path: &str) -> String {
        format!("{}/{}", self.api, path)
    }

    pub(crate) fn raw_url(&self, path: &str) -> String {
        format!("{}/{}", self.raw, path)
    }

    async fn get(&self, url: &str, cap: u64, json: bool) -> Got {
        let mut request = self.client.get(url);
        if json {
            request = request.header("Accept", "application/vnd.github+json").header("X-GitHub-Api-Version", "2022-11-28");
        }
        let Ok(mut response) = request.send().await else { return Got::Net };
        let status = response.status().as_u16();
        if status != 200 {
            return Got::Status(status);
        }
        let mut body = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    // The cap is on bytes read, never on a Content-Length the server chose.
                    if body.len() as u64 + chunk.len() as u64 > cap {
                        return Got::TooBig;
                    }
                    body.extend_from_slice(&chunk);
                }
                Ok(None) => return Got::Body(body),
                Err(_) => return Got::Net,
            }
        }
    }

    /// One API call, parsed. A 3xx is `repo_moved`; the other statuses are the codes the plan names.
    pub(crate) async fn api_json(&self, path: &str) -> Result<Value, SourceError> {
        match self.get(&self.api_url(path), MAX_API_BYTES, true).await {
            Got::Body(body) => serde_json::from_slice(&body).map_err(|_| SourceError::Unreachable),
            Got::Status(300..=399) => Err(SourceError::RepoMoved),
            Got::Status(404 | 410 | 451) => Err(SourceError::SourceGone),
            Got::Status(403 | 429) => Err(SourceError::RateLimited),
            Got::Status(_) | Got::Net => Err(SourceError::Unreachable),
            Got::TooBig => Err(SourceError::TooLarge),
        }
    }

    /// One file from the raw host, at most `cap` bytes.
    async fn raw_file(&self, path: &str, cap: u64) -> Result<Vec<u8>, SourceError> {
        match self.get(&self.raw_url(path), cap, false).await {
            Got::Body(body) => Ok(body),
            Got::Status(300..=399) => Err(SourceError::MovedOrLfs),
            Got::Status(403 | 404 | 410) => Err(SourceError::SourceGone),
            Got::Status(429) => Err(SourceError::RateLimited),
            Got::Status(_) | Got::Net => Err(SourceError::Unreachable),
            // Longer than the tree said it was: the repository is not what was listed.
            Got::TooBig => Err(SourceError::SourceChanged),
        }
    }
}

/// git's blob id: `sha1("blob <len>\0" + bytes)`. SHA-1 is used only to compare with git's own id;
/// every local decision (the record, the approval-time check, Undo) uses SHA-256.
pub fn blob_sha(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", bytes.len()).as_bytes());
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

// ---- staging --------------------------------------------------------------------------------------

/// A file staged, with what its bytes say it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedFile {
    pub path: String,
    pub size: u64,
    pub mode: String,
    pub flags: FileFlags,
}

#[derive(Debug, Clone)]
pub struct Staged {
    /// `<data dir>/staging/<name>`, as a canonical path.
    pub dir: PathBuf,
    /// `<key>-<nonce>`: the folder's name under `staging/`.
    pub name: String,
    pub files: Vec<StagedFile>,
    pub facts: SkillFacts,
}

/// `<key>-<nonce>`. `key` is the first 16 hex characters of SHA-256 over the source, repository, folder and commit, each
/// length-prefixed so two splits of the same text differ; `nonce` is minted for each proposal. The folder's tree sha is not
/// in it: two proposals of one skill share that, and one declining must not delete the other's bytes (R9).
pub fn staging_name(source: &str, repo: &str, folder: &str, commit: &str, nonce: &str) -> String {
    let mut hasher = Sha256::new();
    for part in [source, repo, folder, commit] {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    format!("{}-{nonce}", &hex::encode(hasher.finalize())[..16])
}

/// A name `staging_name` could have made: 16 hex, a hyphen, a lower-case uuid.
pub(crate) fn staging_name_ok(name: &str) -> bool {
    let Some((key, nonce)) = name.split_once('-') else { return false };
    key.len() == 16 && key.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) && nonce_ok(nonce)
}

fn nonce_ok(nonce: &str) -> bool {
    nonce.len() == 36
        && nonce.char_indices().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() && !c.is_ascii_uppercase() })
}

/// Removes one staging folder, and only a real folder directly under `<data dir>/staging` whose name `staging_name` could have made.
/// A link, a neighbour, `..` and an empty name are refused. `true` when something was removed.
pub fn discard(data_dir: &Path, name: &str) -> bool {
    if !staging_name_ok(name) {
        return false;
    }
    let path = data_dir.join("staging").join(name);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(&path).is_ok(),
        _ => false,
    }
}

/// Fetches every file of `pinned` four at a time under one `deadline`, checks each against its tree entry (length and git
/// blob hash), computes the flags from the bytes, refuses a binary executable, and only then writes the files into
/// `<data dir>/staging/<key>-<nonce>/`. A refused fetch leaves nothing behind. Nothing here is executed or given an executable bit.
pub async fn stage(fetcher: &Fetcher, pinned: &Pinned, data_dir: &Path, nonce: &str, deadline: Duration) -> Result<Staged, SourceError> {
    if !nonce_ok(nonce) {
        return Err(SourceError::WriteFailed);
    }
    // Before any request: a `Pinned` that `pin` did not build is not trusted.
    pin::revalidate(pinned)?;
    let fetched = tokio::time::timeout(deadline, fetch_all(fetcher, pinned)).await.map_err(|_| SourceError::Unreachable)??;
    let mut files = Vec::with_capacity(fetched.len());
    for (file, bytes) in pinned.files.iter().zip(&fetched) {
        let flags = flags::flags_of(&file.path, &file.mode, bytes);
        if flags.binary_executable {
            return Err(SourceError::BinaryExecutable);
        }
        files.push(StagedFile { path: file.path.clone(), size: file.size, mode: file.mode.clone(), flags });
    }
    let skill = pinned.files.iter().position(|f| f.path == "SKILL.md").ok_or(SourceError::SourceGone)?;
    let facts = flags::skill_facts(&fetched[skill]);

    let name = staging_name("github", &pinned.repo, &pinned.folder, &pinned.commit, nonce);
    let dir = write_staging(data_dir, &name, &pinned.files, &fetched)?;
    Ok(Staged { dir, name, files, facts })
}

/// Every file's verified bytes, in `pinned.files` order.
async fn fetch_all(fetcher: &Fetcher, pinned: &Pinned) -> Result<Vec<Vec<u8>>, SourceError> {
    let slots = Arc::new(Semaphore::new(PARALLEL));
    let mut tasks = JoinSet::new();
    for (index, file) in pinned.files.iter().enumerate() {
        let (fetcher, slots, file) = (fetcher.clone(), slots.clone(), file.clone());
        let path = format!("{}/{}/{}/{}", pinned.repo, pinned.commit, pinned.folder, file.path);
        tasks.spawn(async move {
            let _slot = slots.acquire_owned().await.map_err(|_| SourceError::Unreachable)?;
            // The cap is the tree's own size: a body that runs past it is not the listed file.
            let bytes = fetcher.raw_file(&path, file.size).await?;
            // The tree's own length and git hash: bytes that differ are not the listed file.
            if bytes.len() as u64 != file.size || blob_sha(&bytes) != file.blob_sha {
                return Err(SourceError::SourceChanged);
            }
            Ok::<_, SourceError>((index, bytes))
        });
    }
    let mut out: Vec<Option<Vec<u8>>> = vec![None; pinned.files.len()];
    // The first failure ends the rest: dropping the set aborts what is in flight.
    while let Some(joined) = tasks.join_next().await {
        let (index, bytes) = joined.map_err(|_| SourceError::Unreachable)??;
        out[index] = Some(bytes);
    }
    Ok(out.into_iter().map(|b| b.unwrap_or_default()).collect())
}

/// Writes the files under a new folder `name`, `create_new` and component by component, and returns its canonical path.
/// On any failure the folder this call made is removed; one that already existed is never touched.
fn write_staging(data_dir: &Path, name: &str, files: &[PinnedFile], bytes: &[Vec<u8>]) -> Result<PathBuf, SourceError> {
    let io = |_| SourceError::WriteFailed;
    let area = data_dir.join("staging");
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&area).map_err(io)?;
    if fs::symlink_metadata(&area).map_err(io)?.file_type().is_symlink() {
        return Err(SourceError::WriteFailed);
    }
    let area = fs::canonicalize(&area).map_err(io)?;
    let root = area.join(name);
    // `mkdir`, not `create_dir_all`: a folder or a link already there is `EEXIST`, never reused.
    fs::DirBuilder::new().mode(0o700).create(&root).map_err(io)?;
    let written = write_files(&root, files, bytes);
    if written.is_err() {
        let _ = fs::remove_dir_all(&root);
    }
    written.map(|_| root)
}

fn write_files(root: &Path, files: &[PinnedFile], bytes: &[Vec<u8>]) -> Result<(), SourceError> {
    let io = |_| SourceError::WriteFailed;
    let mut made: HashSet<PathBuf> = HashSet::new();
    for (file, body) in files.iter().zip(bytes) {
        let mut at = root.to_path_buf();
        let parts: Vec<&str> = file.path.split('/').collect();
        let (name, folders) = parts.split_last().ok_or(SourceError::WriteFailed)?;
        for part in folders {
            at.push(part);
            if made.insert(at.clone()) {
                fs::DirBuilder::new().mode(0o700).create(&at).map_err(io)?;
            }
        }
        at.push(name);
        // Each parent is a folder this call made; the canonical check is the belt over the `mkdir` braces.
        let parent = fs::canonicalize(at.parent().ok_or(SourceError::WriteFailed)?).map_err(io)?;
        if !parent.starts_with(root) {
            return Err(SourceError::WriteFailed);
        }
        use std::io::Write;
        // `create_new` (O_CREAT|O_EXCL) already refuses an existing link, dangling or not; `O_NOFOLLOW` is a second belt that no test shows alone.
        let mut out = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&at).map_err(io)?;
        out.write_all(body).map_err(io)?;
    }
    Ok(())
}

// A unit test, not an integration test, because the property is the private `https_only` of a client that integration tests can only
// build through `with_bases`, which is plain http by design (dev review finding 4, R12).
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn the_production_fetcher_is_https_only_and_the_loopback_one_is_not() {
        assert!(Fetcher::github().https_only);
        assert!(!Fetcher::with_bases("http://127.0.0.1:1/api", "http://127.0.0.1:1/raw").unwrap().https_only);
    }

    #[tokio::test]
    async fn an_https_only_client_refuses_a_plain_http_url_without_connecting() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let accepted = Arc::new(AtomicUsize::new(0));
        let seen = accepted.clone();
        tokio::spawn(async move {
            while listener.accept().await.is_ok() {
                seen.fetch_add(1, Ordering::SeqCst);
            }
        });
        let strict = Fetcher::build(format!("{base}/api"), format!("{base}/raw"), true);
        assert!(matches!(strict.get(&strict.api_url("x"), 100, false).await, Got::Net));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(accepted.load(Ordering::SeqCst), 0, "an https-only client connected over plain http");
        // The same client without the flag does connect, so the zero above is the flag's doing and not a dead listener.
        let loose = Fetcher::build(format!("{base}/api"), format!("{base}/raw"), false);
        let _ = loose.get(&loose.api_url("x"), 100, false).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(accepted.load(Ordering::SeqCst) >= 1);
    }
}
