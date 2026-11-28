//! Ports of mcpick's `src/utils/secrets.test.ts` (commit 225b5a2), the cases
//! for value patterns and `scan_secret_values`. Every token is built at
//! runtime so no literal credential sits in source.

use tauri_app_lib::mcp::findings::{launch_pairs, secret_findings, Check, ConfigFinding};

fn rep(prefix: &str, c: &str, n: usize) -> String {
    format!("{prefix}{}", c.repeat(n))
}

fn patterns(value: &str) -> Vec<String> {
    secret_findings([("X", value)]).into_iter().map(|f| f.pattern).collect()
}

fn has(value: &str, name: &str) -> bool {
    patterns(value).iter().any(|p| p == name)
}

#[test]
fn github_pat_is_found() {
    assert!(has(&rep("ghp_", "a", 36), "github-personal-access-token"));
}

#[test]
fn github_fine_grained_is_found() {
    assert!(has(&rep("github_pat_", "A1b2", 8), "github-fine-grained-token"));
}

#[test]
fn gitlab_pat_is_found() {
    assert!(has(&rep("glpat-", "a1", 10), "gitlab-personal-access-token"));
}

#[test]
fn api_key_sk_is_found() {
    assert!(has(&rep("sk-", "a1", 10), "api-key-sk"));
    assert!(has("sk-abcdefghijk", "api-key-sk"));
}

#[test]
fn slack_token_is_found() {
    assert!(has(&format!("xoxb-{}-{}", "1".repeat(10), "a".repeat(10)), "slack-token"));
}

#[test]
fn aws_key_id_is_found() {
    assert!(has(&format!("AKIA{}", "A1".repeat(8)), "aws-access-key-id"));
}

#[test]
fn jwt_is_found() {
    let v = format!("eyJ{}.eyJ{}.{}", "a".repeat(12), "b".repeat(12), "c".repeat(8));
    assert!(has(&v, "jwt"));
}

#[test]
fn private_key_header_is_found() {
    let head = "-----BEGIN ";
    let tail = "PRIVATE KEY-----\nMIIE...";
    assert!(has(&format!("{head}{tail}"), "private-key"));
    assert!(has(&format!("{head}RSA {tail}"), "private-key"));
}

#[test]
fn ordinary_values_are_not_flagged() {
    assert!(patterns("hello world").is_empty());
    assert!(patterns("us-east-1").is_empty());
}

#[test]
fn sensitive_key_name_with_a_real_value() {
    let f = secret_findings([("GITHUB_TOKEN", "some-real-token-value-123")]);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].check, Check::PlaintextSecret);
    assert_eq!(f[0].key, "GITHUB_TOKEN");
    assert_eq!(f[0].pattern, "sensitive-key-value");
}

#[test]
fn a_value_pattern_suppresses_the_key_name_finding() {
    let f = secret_findings([("GITHUB_TOKEN", rep("ghp_", "a", 36).as_str())]);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].pattern, "github-personal-access-token");
}

#[test]
fn placeholders_are_ignored_under_a_sensitive_key() {
    for v in ["changeme", "${GITHUB_TOKEN}", "<your-token>", "your-api-key-here", "xxxx", "placeholder", "abc"] {
        assert!(secret_findings([("API_KEY", v)]).is_empty(), "{v}");
    }
}

#[test]
fn hyphenated_api_key_names_match() {
    let f = secret_findings([("x-api-key", "supersecretvalue123")]);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].pattern, "sensitive-key-value");
}

#[test]
fn non_sensitive_keys_with_ordinary_values_are_ignored() {
    assert!(secret_findings([("LOG_LEVEL", "debug")]).is_empty());
}

#[test]
fn launch_pairs_reads_flags_and_query() {
    let args: Vec<String> = ["--api-key", "v1", "--token=v2", "pos"].iter().map(|s| s.to_string()).collect();
    let p = launch_pairs(&args, Some("https://x.example/mcp?api_key=v3&region=eu"));
    let want: Vec<(String, String)> = [("--api-key", "v1"), ("--token", "v2"), ("api_key", "v3"), ("region", "eu")]
        .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(p, want);
    let p = launch_pairs(&[], Some("https://u:p@x.example/mcp"));
    assert_eq!(p, vec![("userinfo".to_string(), "u:p".to_string())]);
    assert!(launch_pairs(&[], Some("not a url")).is_empty());
}

#[test]
fn a_finding_never_holds_the_value() {
    let token = rep("ghp_", "a", 36);
    let f = secret_findings([("GITHUB_TOKEN", token.as_str())]);
    let s = serde_json::to_string(&f[0]).unwrap();
    assert!(!s.contains(&token));
    let v: serde_json::Value = serde_json::from_str(&s).unwrap();
    let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["check", "key", "pattern"]);
    assert_eq!(v["check"], "plaintext_secret");
    let _: ConfigFinding = serde_json::from_str(&s).unwrap();
}

#[test]
fn a_url_password_is_found() {
    let pw = format!("hunter{}", "2x");
    let url = format!("https://u:{pw}@x.example/mcp");
    let f = secret_findings(launch_pairs(&[], Some(&url)).iter().map(|(k, v)| (k.as_str(), v.as_str())));
    assert_eq!(
        f,
        vec![ConfigFinding { check: Check::PlaintextSecret, key: "userinfo".into(), pattern: "sensitive-key-value".into() }]
    );
    assert!(!serde_json::to_string(&f).unwrap().contains(&pw));
}

fn url_findings(url: &str) -> Vec<ConfigFinding> {
    secret_findings(launch_pairs(&[], Some(url)).iter().map(|(k, v)| (k.as_str(), v.as_str())))
}

#[test]
fn a_url_placeholder_password_is_not_a_finding() {
    for u in ["https://u:${TOKEN}@x.example/mcp", "https://u:changeme@x.example/mcp", "https://u:<password>@x.example/mcp"] {
        assert!(url_findings(u).is_empty(), "{u}");
    }
}

#[test]
fn a_url_username_alone_is_not_a_secret() {
    assert!(launch_pairs(&[], Some("https://git@x.example/mcp")).is_empty());
    assert!(url_findings("https://git@x.example/mcp").is_empty());
}

#[test]
fn a_url_password_matching_a_value_pattern_is_named_by_it() {
    let u = format!("https://u:{}@x.example/mcp", rep("ghp_", "a", 36));
    let f = url_findings(&u);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].pattern, "github-personal-access-token");
}
