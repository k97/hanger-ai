//! What a vendor CLI child may see of Hanger's environment (docs/findings.md, "`gh` ran with Hanger's whole
//! environment"). The fake `gh` is a `#!/bin/sh` script that records the NAMES in its environment and whether the
//! leak sentinel's value is anywhere in it, as a word (`present` or `absent`), never the value. The test process
//! holds the sentinel under many names, and the child must see none of them and all of what `gh` reads.
//! One test sets the variables, because the environment is the process's and tests share it.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tauri_app_lib::engine_status::run::vendor_env_allows;
use tauri_app_lib::vendor_cli::gh_skill::{search_limited, status};
use tauri_app_lib::vendor_cli::Cli;

const LEAK: &str = "HANGER-LEAK-SENTINEL-4f81c2";
const KEPT_VALUE: &str = "hanger-kept-value";

/// Names the child must not see: the provider keys, other credentials, a name with SECRET in it, and a name
/// no rule mentions (an allowlist drops what it was not told about).
const DENIED: [&str; 14] = [
    "ANTHROPIC_API_KEY",
    "OPENAI_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "HF_TOKEN",
    "NPM_TOKEN",
    "HANGERTEST_CLIENT_SECRET",
    "HANGERTEST_PLAIN_NAME",
    "hangertest_lower_api_key",
    "OPENAI_ORG_ID",
    "SSH_AUTH_SOCK",
];
/// Names it keeps: gh's own credentials and config, the person's proxies, locale, terminal.
const KEPT: [&str; 17] = [
    "HOME", "GH_TOKEN", "GITHUB_TOKEN", "GH_HOST", "GH_CONFIG_DIR", "GITHUB_ENTERPRISE_TOKEN", "XDG_CONFIG_HOME", "HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "http_proxy", "https_proxy",
    "no_proxy", "LANG", "LC_ALL", "TERM", "USER",
];

fn fake_gh(dir: &Path) -> Cli {
    let body = format!(
        "#!/bin/sh\nenv | cut -d= -f1 | sort > '{d}/names'\nif env | grep -q '{LEAK}'; then echo present > '{d}/leak'; else echo absent > '{d}/leak'; fi\ncase \"$1 $2\" in\n\"skill search\") echo '[]';;\nesac\n",
        d = dir.display()
    );
    let program = dir.join("gh");
    std::fs::write(&program, body).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Cli { program: Some(program), path_env: "/usr/bin:/bin".into() }
}

fn seen(dir: &Path) -> (Vec<String>, String) {
    let names = std::fs::read_to_string(dir.join("names")).expect("the fake gh did not run").lines().map(str::to_string).collect();
    (names, std::fs::read_to_string(dir.join("leak")).unwrap().trim().to_string())
}

#[tokio::test]
async fn a_vendor_cli_child_sees_no_sentinel_and_keeps_what_gh_needs() {
    for name in DENIED {
        std::env::set_var(name, LEAK);
    }
    for name in KEPT {
        std::env::set_var(name, KEPT_VALUE);
    }
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake_gh(tmp.path());
    search_limited(&gh, "pdf", 8).await.unwrap();
    let (names, leak) = seen(tmp.path());
    // Positive controls first: the child ran with an environment, so an absence below means something.
    for name in KEPT {
        assert!(names.iter().any(|n| n == name), "{name} did not reach the child");
    }
    for name in ["PATH", "GH_PROMPT_DISABLED", "NO_COLOR"] {
        assert!(names.iter().any(|n| n == name), "{name}, which Hanger sets, is missing");
    }
    for name in DENIED {
        assert!(!names.iter().any(|n| n == name), "{name} reached the child");
    }
    assert_eq!(leak, "absent", "the sentinel's value is in the child's environment");
    // `status` runs `skill --help` and `auth status`, which take the same path.
    std::fs::remove_file(tmp.path().join("leak")).unwrap();
    status(&gh).await.unwrap();
    assert_eq!(seen(tmp.path()).1, "absent");
}

/// The list, by class. Each denied row is a class a person's shell may export; each kept row is one `gh` reads.
#[test]
fn the_allowlist_names_each_class_it_keeps_and_drops_the_rest() {
    let kept = [
        "PATH", "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "TERM", "LANG", "LC_ALL", "LC_CTYPE", "TZ", "GH_TOKEN", "GH_HOST", "GH_CONFIG_DIR", "GITHUB_TOKEN", "GITHUB_ENTERPRISE_TOKEN",
        "XDG_CONFIG_HOME", "XDG_DATA_HOME", "HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "no_proxy", "SSL_CERT_FILE", "SSL_CERT_DIR", "CLAUDE_CONFIG_DIR",
    ];
    let dropped = [
        "ANTHROPIC_API_KEY", "OPENAI_API_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY", "MISTRAL_API_KEY", "ANTHROPIC_AUTH_TOKEN", "AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "HF_TOKEN", "NPM_TOKEN",
        "STRIPE_SECRET", "APP_SECRET_KEY", "CLIENT_SECRET_ID", "SSH_AUTH_SOCK", "NODE_OPTIONS", "LD_PRELOAD", "DYLD_INSERT_LIBRARIES", "GH_", "XDG_", "LC_", "GH", "githubtoken", "HOMEBREW_GITHUB_API_TOKEN",
    ];
    for n in kept {
        assert!(vendor_env_allows(n), "{n} should be kept");
    }
    for n in dropped {
        assert!(!vendor_env_allows(n), "{n} should be dropped");
    }
}

/// Every vendor CLI spawn goes through the scrubbing helper: the inheriting form in either file is a way around it.
#[test]
fn no_vendor_cli_spawn_uses_an_inheriting_helper() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in ["vendor_cli/mod.rs", "vendor_cli/gh_skill.rs", "vendor_cli/claude_plugin.rs", "mcp/switch/vendor.rs"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        assert!(!text.contains("_inheriting("), "{file} spawns with an inheriting helper");
    }
    let vendor = std::fs::read_to_string(root.join("mcp/switch/vendor.rs")).unwrap();
    assert!(vendor.matches("run_capture_scrubbed(").count() >= 5, "mcp/switch/vendor.rs lost its scrubbed spawns");
}
