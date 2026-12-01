//! A throwaway home and data folder for the Update tests (plan 2026-12-01, S2b). It stages bytes by hand under
//! `<data>/staging/<name>/`, the layout `fetch::stage` writes and `view::read_staged` reads, so a test installs and updates with
//! no GitHub and no network, and a child process that aborts mid-swap needs none either.
//!
//! A test file includes it with `mod swap_support;`.
#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tauri_app_lib::mcp_server::places::{server_places_in, ServerPlaces};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};
use tauri_app_lib::skill_source::fetch::{blob_sha, staging_name};
use tauri_app_lib::skill_source::install::{install, Installed, Request};
use tauri_app_lib::skill_source::pin::PinnedFile;

pub const REPO: &str = "owner1/skills";
pub const FOLDER: &str = "skills/pdf-tools";
pub const NAME: &str = "pdf-tools";
pub const COMMIT_1: &str = "1111111111111111111111111111111111111111";
pub const COMMIT_2: &str = "2222222222222222222222222222222222222222";

pub const SKILL_V1: &str = "---\nname: pdf-tools\ndescription: Works with PDF files\n---\nUse the tools.\n";
pub const SKILL_V2: &str = "---\nname: pdf-tools\ndescription: Works with PDF files, now faster\n---\nUse the tools, then check.\n";
pub const SCRIPT: &[u8] = b"#!/bin/sh\necho hi\n";

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

/// One staged folder: what a proposal holds besides the names.
pub struct Staged {
    pub staging: String,
    pub commit: String,
    pub tree_sha: String,
    pub files: Vec<PinnedFile>,
}

impl Staged {
    pub fn request(&self) -> Request<'_> {
        Request {
            repo: REPO,
            repo_id: 1234,
            commit: &self.commit,
            folder: FOLDER,
            tree_sha: &self.tree_sha,
            staging: &self.staging,
            name: NAME,
            files: &self.files,
            found_by: Some("pdf"),
        }
    }
}

pub struct Fx {
    pub _tmp: tempfile::TempDir,
    pub home: PathBuf,
    pub data: PathBuf,
    pub places: ServerPlaces,
}

impl Fx {
    pub fn new() -> Fx {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let (home, data) = (root.join("home"), root.join("data"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&data).unwrap();
        let places = server_places_in(&home, Path::new("/"), &data);
        // A filing asks the store whether a scan has finished (`scanned`).
        PreferencesStore::new(&places.db_path).unwrap().set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
        Fx { _tmp: tmp, home, data, places }
    }

    /// `<home>/.agents/skills/pdf-tools`.
    pub fn store_dir(&self) -> PathBuf {
        self.places.skills.store.join(NAME)
    }

    pub fn records(&self) -> PathBuf {
        tauri_app_lib::skill_source::records::records_dir(&self.data)
    }

    /// Stage `files` (path, bytes, tree mode) for `commit`, each a fresh nonce, as `fetch::stage` would have left them.
    pub fn stage(&self, commit: &str, files: &[(&str, &[u8], &str)]) -> Staged {
        let name = staging_name("github", REPO, FOLDER, commit, &uuid::Uuid::new_v4().to_string());
        let root = self.data.join("staging").join(&name);
        let mut pinned = Vec::new();
        for (path, bytes, mode) in files {
            let at = root.join(path);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(&at, bytes).unwrap();
            pinned.push(PinnedFile { path: path.to_string(), blob_sha: blob_sha(bytes), size: bytes.len() as u64, mode: mode.to_string() });
        }
        pinned.sort_by(|a, b| a.path.cmp(&b.path));
        let tree_sha = blob_sha(commit.as_bytes());
        Staged { staging: name, commit: commit.to_string(), tree_sha, files: pinned }
    }

    pub fn stage_v1(&self) -> Staged {
        self.stage(COMMIT_1, &[("SKILL.md", SKILL_V1.as_bytes(), "100644"), ("scripts/run.sh", SCRIPT, "100755")])
    }

    /// `SKILL.md` changed, `scripts/run.sh` as it was, `notes.md` new.
    pub fn stage_v2(&self) -> Staged {
        self.stage(COMMIT_2, &[("SKILL.md", SKILL_V2.as_bytes(), "100644"), ("scripts/run.sh", SCRIPT, "100755"), ("notes.md", b"Some notes.\n", "100644")])
    }

    /// Version 1, installed the way an approval installs it.
    pub fn install_v1(&self) -> (Staged, Installed) {
        let staged = self.stage_v1();
        let done = install(&self.places.skills, &self.data, &staged.request(), now()).expect("the install lands");
        (staged, done)
    }
}

/// Every file under `root` as (relative path, bytes, mode & 0o777), sorted: the whole of a folder as a test compares it.
pub fn tree_of(root: &Path) -> Vec<(String, Vec<u8>, u32)> {
    fn walk(base: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>, u32)>) {
        let mut entries: Vec<_> = fs::read_dir(at).unwrap().flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).unwrap();
            let rel = path.strip_prefix(base).unwrap().to_string_lossy().into_owned();
            if meta.is_dir() {
                walk(base, &path, out);
            } else {
                out.push((rel, fs::read(&path).unwrap(), meta.permissions().mode() & 0o777));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

/// Every name under `root`, at any depth, that ends `.tmp`.
pub fn temp_files_under(root: &Path) -> Vec<PathBuf> {
    fn walk(at: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(at) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.to_string_lossy().ends_with(".tmp") {
                out.push(path.clone());
            }
            if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
                walk(&path, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out
}
