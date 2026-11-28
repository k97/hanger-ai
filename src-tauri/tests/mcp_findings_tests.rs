//! Ports of mcpick's `src/utils/secrets.test.ts` (commit 225b5a2), the cases
//! for value patterns and `scan_secret_values`. Every token is built at
//! runtime so no literal credential sits in source.

use tauri_app_lib::mcp::findings::{is_exact_version, launch_pairs, secret_findings, unpinned_finding, Check, ConfigFinding};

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
    let want: Vec<(String, String)> = [("--api-key", "v1"), ("--token", "v2"), ("arg", "pos"), ("api_key", "v3"), ("region", "eu")]
        .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(p, want);
    let p = launch_pairs(&[], Some("https://u:p@x.example/mcp"));
    assert_eq!(p, vec![("url-username".to_string(), "u".to_string()), ("userinfo".to_string(), "p".to_string())]);
    assert!(launch_pairs(&[], Some("not a url")).is_empty());
}

/// Built at run time so no credential sits in source.
fn runtime() -> String {
    format!("rt-{}", "Zq8w".repeat(4))
}

#[test]
fn a_bearer_value_is_flagged_under_any_key_and_a_reference_is_not() {
    let v = format!("Bearer {}", runtime());
    for key in ["Authorization", "X-Custom", "--header"] {
        assert_eq!(patterns_under(key, &v), ["sensitive-key-value"], "{key}");
    }
    assert_eq!(patterns_under("--header", &format!("Authorization: {v}")), ["sensitive-key-value"]);
    for placeholder in ["Bearer ${EXAMPLE_TOKEN}", "bearer <your-token>", "Bearer xxxx"] {
        assert!(patterns_under("Authorization", placeholder).is_empty(), "{placeholder}");
    }
}

fn patterns_under(key: &str, value: &str) -> Vec<String> {
    secret_findings([(key, value)]).into_iter().map(|f| f.pattern).collect()
}

#[test]
fn the_key_rule_is_the_redactors_word_list() {
    // `auth` and `key` are on the shared list; the old rule had neither.
    for key in ["Authorization", "x-auth-header", "KEY", "client_key"] {
        assert_eq!(patterns_under(key, &runtime()), ["sensitive-key-value"], "{key}");
    }
    assert!(patterns_under("LOG_LEVEL", &runtime()).is_empty());
}

#[test]
fn a_positional_argument_is_judged_by_its_value_alone() {
    let ghp = rep("ghp_", "a", 36);
    let args = vec!["serve".to_string(), ghp.clone()];
    let pairs = launch_pairs(&args, None);
    let found = secret_findings(pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].pattern, "github-personal-access-token");
    assert_eq!(found[0].key, "arg");
    assert!(secret_findings(launch_pairs(&["serve".to_string(), runtime()], None).iter().map(|(k, v)| (k.as_str(), v.as_str()))).is_empty());
}

#[test]
fn launch_is_secret_names_what_refused() {
    use tauri_app_lib::mcp::findings::{launch_is_secret, LaunchRefusal};
    let s = |v: &[&str]| v.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    assert_eq!(launch_is_secret("npx", &s(&["-y", "pkg@1.2.3"]), None), None);
    assert_eq!(launch_is_secret("", &[], Some("https://x.example/mcp")), None);
    let header = format!("Authorization: Bearer {}", runtime());
    assert_eq!(launch_is_secret("x", &s(&["--header", &header]), None), Some(LaunchRefusal::Secret));
    assert_eq!(launch_is_secret("", &[], Some(&format!("https://x.example/mcp?key={}", runtime()))), Some(LaunchRefusal::Secret));
    assert_eq!(launch_is_secret("", &[], Some("https://x.example/mcp?region=eu")), Some(LaunchRefusal::UrlQuery));
    assert_eq!(launch_is_secret("", &[], Some("https://x.example/mcp#frag")), Some(LaunchRefusal::UrlQuery));
    assert_eq!(launch_is_secret("", &[], Some("https://u:p@x.example/mcp")), Some(LaunchRefusal::UrlCredentials));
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
    assert_eq!(launch_pairs(&[], Some("https://git@x.example/mcp")), vec![("url-username".to_string(), "git".to_string())]);
    assert!(url_findings("https://git@x.example/mcp").is_empty());
}

#[test]
fn a_url_password_matching_a_value_pattern_is_named_by_it() {
    let u = format!("https://u:{}@x.example/mcp", rep("ghp_", "a", 36));
    let f = url_findings(&u);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].pattern, "github-personal-access-token");
}

#[test]
fn a_url_username_matching_a_value_pattern_is_named_by_it() {
    let u = format!("https://{}@x.example/mcp", rep("ghp_", "a", 36));
    let f = url_findings(&u);
    assert_eq!(
        f,
        vec![ConfigFinding {
            check: Check::PlaintextSecret,
            key: "url-username".into(),
            pattern: "github-personal-access-token".into()
        }]
    );
}

fn unpinned(command: &str, args: &[&str]) -> Option<String> {
    let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    unpinned_finding(command, &a).map(|f| {
        assert_eq!(f.check, Check::UnpinnedPackage);
        f.pattern
    })
}

#[test]
fn unpinned_cases() {
    let u = Some("unpinned-version".to_string());
    let l = Some("latest-tag".to_string());
    let cases: Vec<(&str, Vec<&str>, Option<String>)> = vec![
        ("npx", vec!["-y", "pkg"], u.clone()),
        ("npx", vec!["-y", "pkg@1.2.3"], None),
        ("npx", vec!["pkg"], u.clone()),
        ("npx", vec!["-y", "@s/p"], u.clone()),
        ("npx", vec!["-y", "@s/p@1.2.3"], None),
        ("npx", vec!["-y", "pkg@latest"], l),
        ("npx", vec!["-y", "pkg@^1.2.0"], u.clone()),
        ("uvx", vec!["mcp-server-git"], u.clone()),
        ("uvx", vec!["mcp-server-git==0.6.2"], None),
        ("uvx", vec!["mcp-server-git@0.6.2"], None),
        ("uvx", vec!["--from", "mcp-server-git==0.6.2", "mcp-server-git"], None),
        ("pnpm", vec!["dlx", "pkg"], u.clone()),
        ("pnpm", vec!["install"], None),
        ("bunx", vec!["pkg"], u.clone()),
        ("bunx", vec!["pkg@1.0.0"], None),
        ("/usr/local/bin/npx", vec!["-y", "pkg"], u.clone()),
        ("node", vec!["server.js"], None),
        ("uvx", vec!["--python", "3.12", "pkg==1.0.0"], None),
        ("uvx", vec!["--with", "dep", "pkg"], u.clone()),
        ("npx", vec!["--registry", "https://r.example", "pkg@1.2.3"], None),
        ("npx", vec!["-y", "--package", "pkg@1.2.3", "bin"], None),
        ("npx", vec!["-y", "-p", "pkg", "bin"], u.clone()),
        ("pnpm", vec!["-C", "dir", "dlx", "pkg@1.0.0"], None),
        ("npx", vec!["--package=pkg@1.2.3", "bin"], None),
        ("npx", vec!["--package=pkg", "bin@1.0.0"], u.clone()),
        ("uvx", vec!["--with", "dep", "pkg==1.0.0"], None),
        ("pnpm", vec!["-C", "dir", "dlx", "pkg"], u.clone()),
        ("npx", vec!["--registry=https://r.example", "pkg"], u.clone()),
        ("npx", vec!["--registry=https://r.example", "pkg@1.2.3"], None),
        ("C:\\x\\npx.cmd", vec!["-y", "pkg"], u.clone()),
    ];
    for (c, a, want) in cases {
        assert_eq!(unpinned(c, &a), want, "{c} {a:?}");
    }
}

#[test]
fn an_unpinned_finding_is_keyed_by_the_runner_not_the_package() {
    let f = unpinned_finding("/usr/local/bin/npx", &["-y".to_string(), "secret-pkg".to_string()]).unwrap();
    assert_eq!(f.key, "npx");
    assert!(!serde_json::to_string(&f).unwrap().contains("secret-pkg"));
}

#[test]
fn exact_versions() {
    for v in ["1.2.3", "1.2.3-beta.1", "1.2.3+b5"] {
        assert!(is_exact_version(v), "{v}");
    }
    for v in ["1", "1.2", "^1.2.3", "latest"] {
        assert!(!is_exact_version(v), "{v}");
    }
}

// Task 9: findings at the parse boundary.

use tauri_app_lib::mcp::dialect::parse;
use tauri_app_lib::mcp::registry::{Dialect, ScopeTier};
use tauri_app_lib::mcp::switch::edit::entries::add_server;
use tauri_app_lib::mcp::switch::entry::{render, EnvRef, Launch, NewServer};

fn token() -> String {
    format!("ghp_{}", "a".repeat(36))
}

fn secret(key: &str) -> ConfigFinding {
    ConfigFinding { check: Check::PlaintextSecret, key: key.into(), pattern: "github-personal-access-token".into() }
}

#[test]
fn parse_flags_a_plaintext_env_value() {
    let body = format!(r#"{{"mcpServers":{{"a":{{"command":"x","env":{{"GITHUB_TOKEN":"{}"}}}}}}}}"#, token());
    let servers = parse(&body, Dialect::McpServers, ScopeTier::Global).unwrap();
    assert_eq!(servers[0].findings, vec![secret("GITHUB_TOKEN")]);
}

#[test]
fn parse_flags_headers_and_codex_tables() {
    let t = token();
    let json = format!(r#"{{"mcpServers":{{"a":{{"url":"https://h.example/mcp","headers":{{"X-Auth":"{t}"}}}}}}}}"#);
    let s = parse(&json, Dialect::McpServers, ScopeTier::Global).unwrap();
    assert_eq!(s[0].findings, vec![secret("X-Auth")]);

    let oc = format!(r#"{{"mcp":{{"a":{{"type":"local","command":["x"],"environment":{{"GH":"{t}"}}}}}}}}"#);
    let s = parse(&oc, Dialect::OpenCodeMcp, ScopeTier::Global).unwrap();
    assert_eq!(s[0].findings, vec![secret("GH")]);

    let toml = format!("[mcp_servers.a]\ncommand = \"x\"\nenv = {{ GH = \"{t}\" }}\n[mcp_servers.b]\nurl = \"https://h.example/mcp\"\nhttp_headers = {{ X-Auth = \"{t}\" }}\n");
    let s = parse(&toml, Dialect::CodexToml, ScopeTier::Global).unwrap();
    let find = |n: &str| s.iter().find(|x| x.name == n).unwrap().findings.clone();
    assert_eq!(find("a"), vec![secret("GH")]);
    assert_eq!(find("b"), vec![secret("X-Auth")]);
}

#[test]
fn a_file_hanger_wrote_raises_no_secret_finding() {
    for (host, dialect) in [("claude-code", Dialect::McpServers), ("gemini", Dialect::McpServers), ("codex", Dialect::CodexToml)] {
        let ns = NewServer {
            name: "gh".into(),
            launch: Launch::Command { command: "npx".into(), args: vec!["-y".into(), "@modelcontextprotocol/server-github@2025.4.8".into()] },
            env: vec![EnvRef { key: "GITHUB_TOKEN".into(), var: "GITHUB_TOKEN".into() }],
            headers: vec![],
        };
        let entry = render(host, &ns).unwrap();
        let body = add_server(None, dialect, "gh", &entry).unwrap();
        let s = parse(&body, dialect, ScopeTier::Global).unwrap();
        assert!(!s.is_empty(), "{host}: nothing parsed");
        assert!(s.iter().all(|x| x.findings.iter().all(|f| f.check != Check::PlaintextSecret)), "{host}");
    }
}

#[test]
fn a_url_server_hanger_wrote_with_headers_raises_no_secret_finding() {
    use tauri_app_lib::mcp::switch::entry::{HeaderRef, HeaderScheme, UrlTransport};
    let headers = vec![
        HeaderRef { name: "Authorization".into(), var: "EXAMPLE_TOKEN".into(), scheme: HeaderScheme::Bearer },
        HeaderRef { name: "X-Api-Key".into(), var: "EXAMPLE_KEY".into(), scheme: HeaderScheme::Raw },
    ];
    for (host, dialect) in [("claude-code", Dialect::McpServers), ("codex", Dialect::CodexToml)] {
        let ns = NewServer {
            name: "u".into(),
            launch: Launch::Url { url: "https://api.example.com/mcp".into(), transport: UrlTransport::StreamableHttp },
            env: vec![],
            headers: headers.clone(),
        };
        let entry = render(host, &ns).unwrap();
        let body = add_server(None, dialect, "u", &entry).unwrap();
        let s = parse(&body, dialect, ScopeTier::Global).unwrap();
        assert!(!s.is_empty(), "{host}: nothing parsed");
        assert!(s.iter().all(|x| x.findings.iter().all(|f| f.check != Check::PlaintextSecret)), "{host}: {body}");
    }
}

#[test]
fn a_tool_built_from_a_parsed_secret_serialises_the_finding_and_not_the_token() {
    use tauri_app_lib::domain::Scope;
    use tauri_app_lib::mcp::discover::Registration;
    use tauri_app_lib::provenance::OriginResolver;
    use tauri_app_lib::scanner::tool_from_registration;
    let t = token();
    let body = format!(r#"{{"mcpServers":{{"a":{{"command":"x","env":{{"GITHUB_TOKEN":"{t}"}}}}}}}}"#);
    let server = parse(&body, Dialect::McpServers, ScopeTier::Global).unwrap().remove(0);
    let reg = Registration { server, host_id: "claude-code", tier: ScopeTier::Global, config_path: "/tmp/mcp.json".into() };
    let mut resolver = OriginResolver::new(std::path::Path::new("/nonexistent-home"));
    let tool = tool_from_registration(&mut resolver, &reg, Scope::Global { agent: "claude-code".into() });
    let json = serde_json::to_string(&tool).unwrap();
    assert!(json.contains("GITHUB_TOKEN") && json.contains("github-personal-access-token"), "{json}");
    assert!(!json.contains(&t), "token reached the serialised tool");
}

#[test]
fn parse_flags_an_unpinned_launch() {
    let body = r#"{"mcpServers":{"a":{"command":"npx","args":["-y","pkg"]}}}"#;
    let s = parse(body, Dialect::McpServers, ScopeTier::Global).unwrap();
    assert_eq!(
        s[0].findings,
        vec![ConfigFinding { check: Check::UnpinnedPackage, key: "npx".into(), pattern: "unpinned-version".into() }]
    );
}
