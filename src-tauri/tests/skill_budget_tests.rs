use std::collections::HashMap;
use tauri_app_lib::skill_budget::{listing_bytes, parse_listing_settings, parse_skill_overrides, SkillOverride};

fn md(front: &str) -> String {
    format!("---\n{front}\n---\nbody")
}
fn none() -> HashMap<String, SkillOverride> {
    HashMap::new()
}

#[test]
fn plain_skill_is_name_plus_description() {
    assert_eq!(listing_bytes("a", &md("name: a\ndescription: bcd"), &none(), 1536), Some(9));
}

#[test]
fn description_is_capped_at_1536_chars() {
    let d = "x".repeat(2000);
    assert_eq!(listing_bytes("a", &md(&format!("name: a\ndescription: {d}")), &none(), 1536), Some(1544));
}

#[test]
fn the_cap_counts_characters_not_bytes() {
    let d = "é".repeat(1600);
    assert_eq!(listing_bytes("a", &md(&format!("name: a\ndescription: {d}")), &none(), 1536), Some(3079));
}

#[test]
fn a_name_differing_from_the_folder_is_listed_in_parentheses() {
    assert_eq!(listing_bytes("f", &md("name: n\ndescription: d"), &none(), 1536), Some(11));
}

#[test]
fn when_to_use_joins_the_description() {
    assert_eq!(listing_bytes("a", &md("name: a\ndescription: b\nwhen_to_use: c"), &none(), 1536), Some(11));
}

#[test]
fn disable_model_invocation_true_is_zero() {
    assert_eq!(listing_bytes("a", &md("name: a\ndescription: b\ndisable-model-invocation: true"), &none(), 1536), Some(0));
}

#[test]
fn disable_model_invocation_as_the_string_true_is_honoured() {
    assert_eq!(listing_bytes("a", &md("name: a\ndescription: b\ndisable-model-invocation: \"true\""), &none(), 1536), Some(0));
}

#[test]
fn a_list_valued_flag_parses_and_does_not_count() {
    assert_eq!(listing_bytes("a", &md("name: a\ndescription: bcd\ndisable-model-invocation: [1]"), &none(), 1536), Some(9));
}

#[test]
fn name_only_override_is_the_bare_folder_line() {
    let o = HashMap::from([("a".to_string(), SkillOverride::NameOnly)]);
    assert_eq!(listing_bytes("a", &md("name: a\ndescription: bcd"), &o, 1536), Some(4));
}

#[test]
fn off_and_user_invocable_only_are_zero() {
    for v in [SkillOverride::Off, SkillOverride::UserInvocableOnly] {
        let o = HashMap::from([("a".to_string(), v)]);
        assert_eq!(listing_bytes("a", &md("name: a\ndescription: bcd"), &o, 1536), Some(0));
    }
}

#[test]
fn overrides_match_the_folder_not_the_name() {
    let o = HashMap::from([("n".to_string(), SkillOverride::Off)]);
    assert_eq!(listing_bytes("f", &md("name: n\ndescription: d"), &o, 1536), Some(11));
}

#[test]
fn unparseable_frontmatter_is_none() {
    assert_eq!(listing_bytes("a", "no frontmatter", &none(), 1536), None);
}

#[test]
fn bad_settings_json_is_err() {
    assert!(parse_skill_overrides("{nope").is_err());
    assert!(parse_listing_settings("{nope").is_err());
}

#[test]
fn unknown_override_values_are_left_out() {
    let o = parse_skill_overrides(r#"{"skillOverrides":{"a":"off","b":"weird"}}"#).unwrap();
    assert_eq!(o.get("a"), Some(&SkillOverride::Off));
    assert!(!o.contains_key("b"));
}

#[test]
fn listing_settings_read_the_two_caps() {
    let s = parse_listing_settings(r#"{"skillListingMaxDescChars": 100, "skillListingBudgetFraction": 0.02}"#).unwrap();
    assert_eq!((s.max_desc_chars, s.budget_fraction), (100, 0.02));
    let d = parse_listing_settings("{}").unwrap();
    assert_eq!((d.max_desc_chars, d.budget_fraction), (1536, 0.01));
}

#[test]
fn a_list_valued_flag_does_not_fail_the_scan() {
    use tauri_app_lib::scanner::{DirectoryScanner, Scanner};
    let home = tempfile::tempdir().unwrap();
    std::env::set_var("HANGER_TEST_HOME", home.path());
    let proj = tempfile::tempdir().unwrap();
    let dir = proj.path().join(".claude/skills/listy");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SKILL.md"), md("name: listy\ndescription: d\ndisable-model-invocation: [1]")).unwrap();
    let db = proj.path().join("t.db");
    let scanner = DirectoryScanner {
        db_path: db.clone(),
        cancellation_token: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    scanner.scan(proj.path()).unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    let status: String = conn
        .query_row("SELECT parse_status FROM assets WHERE category='skill' AND name='listy'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(status, "ok");
}
