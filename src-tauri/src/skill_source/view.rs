//! Reading a staged folder, for the install card and for `read_install_file` (plan 4.4). Nothing here touches the
//! network: the bytes are the ones the staging step verified and wrote, and they are read back only after each is checked
//! against the blob hash the proposal holds, so what the person reads is what approval would write.
//!
//! The staged folder is Hanger's own, but a same-user process can change it, so a read never follows a link, joins the path
//! one checked component at a time and refuses a file whose size or hash is not the proposal's: `staging_changed`.
//! Every line that leaves for the webview passes `clean_text`.

use std::fs;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use serde::Serialize;

use super::fetch::{blob_sha, staging_name_ok};
use super::flags::{flags_of, skill_facts, SkillFacts};
use super::pin::PinnedFile;
use crate::agent::answer::clean_text;
use crate::agent::host_tools::component_ok;

/// Lines of a text file the card shows before the person asks for the rest.
pub const LINES_SHOWN: usize = 200;
/// A line longer than this is cut in the short view and whole in the full one.
pub const LINE_CHARS: usize = 2_000;

/// The staged folder is gone, a file in it changed, or one is a link.
pub const STAGING_CHANGED: &str = "staging_changed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Text,
    /// A shebang, an executable bit or a script extension: the card opens it and flags it.
    Script,
    Binary,
}

/// One file of the install, as the card lists it. Every field is computed here from the staged bytes and the tree's mode.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InstallFile {
    pub path: String,
    pub size: u64,
    pub executable: bool,
    pub kind: FileKind,
    pub runs_code: bool,
}

#[derive(Debug, Clone)]
pub struct StagedView {
    pub files: Vec<InstallFile>,
    /// From `SKILL.md`; the frontmatter name has passed `clean_text`.
    pub facts: SkillFacts,
}

/// A text file, ready to draw: the counts are the backend's.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileText {
    pub lines: Vec<String>,
    pub shown_lines: usize,
    pub total_lines: usize,
    /// There is more than `lines` shows: lines past the 200th, or a line that was cut.
    pub truncated: bool,
}

/// The bytes of one staged file, checked against what the proposal holds.
pub(crate) fn read_staged(data_dir: &Path, staging: &str, file: &PinnedFile) -> Result<Vec<u8>, &'static str> {
    let changed = STAGING_CHANGED;
    if !staging_name_ok(staging) {
        return Err(changed);
    }
    let root = data_dir.join("staging").join(staging);
    if !fs::symlink_metadata(&root).is_ok_and(|m| m.is_dir()) {
        return Err(changed);
    }
    let mut at = root.clone();
    for part in file.path.split('/') {
        if !component_ok(part) {
            return Err(changed);
        }
        at.push(part);
    }
    // The folders on the way are Hanger's; a link among them would put the file outside the staging folder.
    let inside = at.parent().and_then(|p| fs::canonicalize(p).ok()).zip(fs::canonicalize(&root).ok()).is_some_and(|(parent, root)| parent.starts_with(root));
    if !inside {
        return Err(changed);
    }
    let mut open = fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(&at).map_err(|_| changed)?;
    if !open.metadata().is_ok_and(|m| m.is_file() && m.len() == file.size) {
        return Err(changed);
    }
    let mut bytes = Vec::with_capacity(file.size as usize);
    open.by_ref().take(file.size + 1).read_to_end(&mut bytes).map_err(|_| changed)?;
    if bytes.len() as u64 != file.size || blob_sha(&bytes) != file.blob_sha {
        return Err(changed);
    }
    Ok(bytes)
}

/// One line, no control or format character, for a name or a path shown on the card.
fn one_line(text: &str) -> String {
    clean_text(&text.replace('\n', " ")).trim().to_string()
}

/// Every file of the install with its size, executable bit and type, and the facts `SKILL.md` states. `Err` is a code.
pub fn view(data_dir: &Path, staging: &str, files: &[PinnedFile]) -> Result<StagedView, &'static str> {
    let mut rows = Vec::with_capacity(files.len());
    let mut facts = SkillFacts::default();
    for file in files {
        let bytes = read_staged(data_dir, staging, file)?;
        let flags = flags_of(&file.path, &file.mode, &bytes);
        let kind = if flags.binary { FileKind::Binary } else if flags.runs_code { FileKind::Script } else { FileKind::Text };
        rows.push(InstallFile { path: one_line(&file.path), size: file.size, executable: file.mode == "100755", kind, runs_code: flags.runs_code });
        if file.path == "SKILL.md" {
            facts = skill_facts(&bytes);
            facts.frontmatter_name = facts.frontmatter_name.map(|n| one_line(&n)).filter(|n| !n.is_empty());
        }
    }
    Ok(StagedView { files: rows, facts })
}

/// A text file's lines: the first `LINES_SHOWN`, each cut at `LINE_CHARS`, or every line whole when `full`. A tab is four
/// spaces (`clean_text` would drop it and join the words). A binary file has no text: `Err("binary")`.
pub fn read_text(data_dir: &Path, staging: &str, file: &PinnedFile, full: bool) -> Result<FileText, &'static str> {
    let bytes = read_staged(data_dir, staging, file)?;
    if flags_of(&file.path, &file.mode, &bytes).binary {
        return Err("binary");
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "binary")?;
    let total_lines = text.lines().count();
    let mut lines = Vec::new();
    let mut cut_a_line = false;
    for line in text.lines().take(if full { usize::MAX } else { LINES_SHOWN }) {
        let clean = clean_text(&line.replace('\t', "    "));
        let width = clean.chars().count();
        if !full && width > LINE_CHARS {
            cut_a_line = true;
            lines.push(format!("{}… {} more characters", clean.chars().take(LINE_CHARS).collect::<String>(), width - LINE_CHARS));
        } else {
            lines.push(clean);
        }
    }
    Ok(FileText { shown_lines: lines.len(), total_lines, truncated: lines.len() < total_lines || cut_a_line, lines })
}
