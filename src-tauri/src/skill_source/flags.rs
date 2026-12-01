//! What a staged file is, computed in Rust from its bytes (plan 4.3 step 6). The card and the
//! refusal read these flags; nothing a repository says about a file (its name, its description)
//! decides one, except the extension list below and the mode the tree gave.

use serde::Serialize;

/// Extensions that run code. The first six are the ruled list; the rest are Hanger's additions.
const SCRIPT_EXTENSIONS: [&str; 13] = ["sh", "bash", "zsh", "py", "js", "mjs", "cjs", "ts", "rb", "ps1", "pl", "bat", "cmd"];

/// The first bytes of an ELF, a Mach-O (thin and universal) and a PE file.
const EXECUTABLE_MAGIC: [&[u8]; 7] = [
    &[0x7f, b'E', b'L', b'F'],
    &[0xfe, 0xed, 0xfa, 0xce],
    &[0xfe, 0xed, 0xfa, 0xcf],
    &[0xce, 0xfa, 0xed, 0xfe],
    &[0xcf, 0xfa, 0xed, 0xfe],
    &[0xca, 0xfe, 0xba, 0xbe],
    b"MZ",
];

/// A NUL in this many leading bytes makes a file binary.
const NUL_WINDOW: usize = 8 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FileFlags {
    /// The first two bytes are `#!`.
    pub shebang: bool,
    /// A NUL in the first 8 KiB, or bytes that are not UTF-8.
    pub binary: bool,
    /// Binary content that starts like an ELF, Mach-O or PE file, or is binary with mode `100755`. Refuses the install.
    pub binary_executable: bool,
    /// A shebang, mode `100755`, a script extension, or a binary executable. The card opens it and says so.
    pub runs_code: bool,
}

/// `mode` is the tree's: `100644` or `100755`.
pub fn flags_of(path: &str, mode: &str, bytes: &[u8]) -> FileFlags {
    let shebang = bytes.starts_with(b"#!");
    let binary = bytes[..bytes.len().min(NUL_WINDOW)].contains(&0) || std::str::from_utf8(bytes).is_err();
    let executable_bit = mode == "100755";
    let binary_executable = binary && (executable_bit || EXECUTABLE_MAGIC.iter().any(|m| bytes.starts_with(m)));
    let script = path.rsplit_once('.').is_some_and(|(_, ext)| SCRIPT_EXTENSIONS.iter().any(|s| s.eq_ignore_ascii_case(ext)));
    FileFlags { shebang, binary, binary_executable, runs_code: shebang || executable_bit || script || binary_executable }
}

/// What a `SKILL.md`'s leading `---` block says that the card flags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SkillFacts {
    /// Lines of the leading block that start (after indentation) with the `github-` prefix: the key's name only.
    /// Hanger ignores them; they are recorded so the card can say the skill carries them.
    pub preset_gh_keys: Vec<String>,
    /// The block's own top-level `name:`.
    pub frontmatter_name: Option<String>,
}

const MAX_PRESET_KEYS: usize = 20;
const MAX_FRONTMATTER_LINES: usize = 200;
const MAX_NAME_CHARS: usize = 100;

pub fn skill_facts(skill_md: &[u8]) -> SkillFacts {
    let mut facts = SkillFacts::default();
    let text = String::from_utf8_lossy(skill_md);
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return facts;
    }
    for line in lines.take(MAX_FRONTMATTER_LINES) {
        if line.trim_end() == "---" {
            break;
        }
        let key = line.trim_start().split(':').next().unwrap_or("");
        if key.starts_with("github-") && facts.preset_gh_keys.len() < MAX_PRESET_KEYS {
            let key: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(40).collect();
            facts.preset_gh_keys.push(key);
        } else if let Some(value) = line.strip_prefix("name:") {
            let value: String = value.trim().trim_matches(|c| c == '"' || c == '\'').chars().filter(|c| !c.is_control()).take(MAX_NAME_CHARS).collect();
            if !value.is_empty() && facts.frontmatter_name.is_none() {
                facts.frontmatter_name = Some(value);
            }
        }
    }
    facts
}
