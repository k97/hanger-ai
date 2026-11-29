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

#[test]
fn both_spellings_of_the_flag_do_not_fail_the_scan() {
    use tauri_app_lib::scanner::{DirectoryScanner, Scanner};
    let home = tempfile::tempdir().unwrap();
    std::env::set_var("HANGER_TEST_HOME", home.path());
    let proj = tempfile::tempdir().unwrap();
    let dir = proj.path().join(".claude/skills/twice");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SKILL.md"), md("name: twice\ndescription: d\ndisable_model_invocation: true\ndisable-model-invocation: true")).unwrap();
    let db = proj.path().join("t.db");
    let scanner = DirectoryScanner {
        db_path: db.clone(),
        cancellation_token: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    scanner.scan(proj.path()).unwrap();
    let conn = rusqlite::Connection::open(&db).unwrap();
    let status: String = conn
        .query_row("SELECT parse_status FROM assets WHERE category='skill' AND name='twice'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(status, "ok");
}

// ---- Task 12: the per-engine budget ----

mod budget {
    use std::fs;
    use std::os::unix::fs as unix_fs;
    use std::path::PathBuf;
    use tauri_app_lib::preferences::PreferencesStore;
    use tauri_app_lib::skill_budget::{claude_budget, claude_budget_at};

    struct Fx {
        base: PathBuf,
        store: PreferencesStore,
        store_root: i64,
        claude_engine: i64,
        settings: PathBuf,
    }

    /// A Claude root whose `skills` entry symlinks into a store root; skills
    /// live at `<store>/<folder>/SKILL.md`. Nothing reads the real `~/.claude`.
    fn fx(name: &str, settings: Option<&str>) -> Fx {
        let base = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("store")).unwrap();
        fs::create_dir_all(base.join("claude")).unwrap();
        let base = fs::canonicalize(&base).unwrap();
        let store = PreferencesStore::new(&base.join("t.db")).unwrap();
        unix_fs::symlink(base.join("store"), base.join("claude/skills")).unwrap();
        let t = 1;
        let claude_engine = store.upsert_engine("claude_code", "Claude Code", base.join("claude").to_str().unwrap(), t).unwrap();
        let store_root = store.upsert_root("engine_global", base.join("store").to_str().unwrap(), None, ".agents", t).unwrap();
        store.upsert_root("engine_global", base.join("claude").to_str().unwrap(), Some(claude_engine), ".claude", t).unwrap();
        let settings_path = base.join("settings.json");
        if let Some(s) = settings {
            fs::write(&settings_path, s).unwrap();
        }
        Fx { base, store, store_root, claude_engine, settings: settings_path }
    }

    /// Writes `<store>/<folder>/SKILL.md` with a description of `desc_len`
    /// characters and records the skill row; returns the row's abs_path.
    fn skill(f: &Fx, folder: &str, desc: &str, engine: Option<i64>) -> String {
        let dir = f.base.join("store").join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), format!("---\nname: {folder}\ndescription: {desc}\n---\nbody")).unwrap();
        let p = dir.to_str().unwrap().to_string();
        f.store.upsert_asset(f.store_root, engine, "skill", "global", folder, &p, None, None, "ok", None, 1, 1).unwrap();
        p
    }

    fn run(f: &Fx) -> tauri_app_lib::skill_budget::SkillBudget {
        claude_budget(&f.store.connect().unwrap(), &f.settings)
    }

    /// The path form is what the commands run on a blocking thread. It opens
    /// the store itself, and a store it cannot open gives no estimate.
    #[test]
    fn the_path_form_opens_the_store_and_degrades_to_no_estimate() {
        let f = fx("hanger_budget_at", None);
        skill(&f, "a", "bcd", None);
        let db = f.base.join("t.db");
        assert_eq!(claude_budget_at(&db, &f.settings), run(&f));
        assert_eq!(run(&f).skills_counted, 1);

        let gone = f.base.join("no-such-dir").join("t.db");
        let none = claude_budget_at(&gone, &f.settings);
        assert_eq!((none.skills_counted, none.estimated_tokens, none.over_cap, none.at_most), (0, None, false, false));
    }

    #[test]
    fn budget_sums_reached_skills() {
        let f = fx("hanger_budget_sums", None);
        skill(&f, "a", "bcd", None); // 9 bytes
        skill(&f, "b", &"x".repeat(2000), None); // 1544 bytes
        let b = run(&f);
        assert_eq!((b.engine_id.as_str(), b.skills_counted), ("claude-code", 2));
        assert_eq!(b.estimated_tokens, Some(388));
        assert!(!b.over_cap);
        assert!(b.at_most, "no settings file: the model is unknown");
    }

    #[test]
    fn a_listed_model_caps_and_is_not_at_most() {
        let f = fx("hanger_budget_listed", Some(r#"{"model":"opus[1m]"}"#));
        skill(&f, "a", "bcd", None);
        let b = run(&f);
        assert_eq!(b.estimated_tokens, Some(2));
        assert!(!b.at_most && !b.over_cap);
    }

    #[test]
    fn an_unknown_or_unset_model_is_the_uncapped_sum_at_most() {
        for s in [r#"{"model":"gpt-x","skillListingBudgetFraction":0.00001}"#, r#"{}"#] {
            let f = fx("hanger_budget_unknown", Some(s));
            skill(&f, "a", &"x".repeat(2000), None);
            let b = run(&f);
            assert_eq!(b.estimated_tokens, Some(1544 / 4), "{s}");
            assert!(b.at_most && !b.over_cap, "{s}");
        }
    }

    #[test]
    fn a_listing_over_the_budget_is_capped_and_says_so() {
        let s = r#"{"model":"opus","skillListingBudgetFraction":0.00001}"#; // cap 30 characters
        let f = fx("hanger_budget_over", Some(s));
        skill(&f, "a", "bcd", None);
        skill(&f, "b", &"x".repeat(100), None);
        let b = run(&f);
        assert_eq!(b.estimated_tokens, Some(30 / 4));
        assert!(b.over_cap && !b.at_most);

        let f = fx("hanger_budget_under", Some(s));
        skill(&f, "a", "bcd", None); // 9 bytes, under 30
        let b = run(&f);
        assert_eq!(b.estimated_tokens, Some(9 / 4));
        assert!(!b.over_cap);
    }

    #[test]
    fn a_skill_reached_through_two_roots_counts_once() {
        let f = fx("hanger_budget_twice", None);
        let p = skill(&f, "a", "bcd", None);
        // The same folder again as a project-scope row (project rows keep the
        // spelling the walk found, so the symlinked path survives as a second row).
        let via = f.base.join("claude/skills/a");
        let root = f.store.upsert_root("project", f.base.join("claude").to_str().unwrap(), Some(f.claude_engine), ".claude", 1).unwrap();
        f.store.upsert_asset(root, None, "skill", "project", "a", via.to_str().unwrap(), None, None, "ok", None, 1, 1).unwrap();
        assert_ne!(p, via.to_str().unwrap());
        let rows: i64 = f.store.connect().unwrap().query_row("SELECT count(*) FROM assets WHERE category='skill'", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 2, "the fixture must hold two rows for the dedupe to matter");
        let b = run(&f);
        assert_eq!(b.skills_counted, 1);
    }

    #[test]
    fn an_unreached_skill_is_left_out() {
        let f = fx("hanger_budget_unreached", None);
        skill(&f, "a", "bcd", None);
        // Another engine's own skill: no Claude reach.
        let other = f.store.upsert_engine("gemini", "Gemini CLI", f.base.join("g").to_str().unwrap(), 1).unwrap();
        skill(&f, "g", "bcd", Some(other));
        let b = run(&f);
        assert_eq!(b.skills_counted, 1);
    }

    #[test]
    fn unparseable_settings_give_no_figure() {
        let f = fx("hanger_budget_bad", Some("{nope"));
        skill(&f, "a", "bcd", None);
        let b = run(&f);
        assert_eq!(b.estimated_tokens, None);
        assert!(!b.at_most);
    }

    #[test]
    fn an_unreadable_settings_file_gives_no_figure() {
        let f = fx("hanger_budget_dir", None);
        fs::create_dir(&f.settings).unwrap(); // exists, cannot be read as a file
        skill(&f, "a", "bcd", None);
        let b = run(&f);
        assert_eq!(b.estimated_tokens, None);
        assert!(!b.at_most);
    }

    #[test]
    fn the_200k_window_caps_lower_than_a_1m_one() {
        // 200,000 x 0.0001 x 3 = 60 characters; a 1M window would allow 300.
        let s = r#"{"model":"claude-haiku-4-5","skillListingBudgetFraction":0.0001}"#;
        let f = fx("hanger_budget_200k", Some(s));
        skill(&f, "a", &"x".repeat(100), None); // about 106 bytes, between 60 and 300
        let b = run(&f);
        assert_eq!(b.estimated_tokens, Some(60 / 4));
        assert!(b.over_cap && !b.at_most);
    }
}

// ---- T35: the headline holds the skills estimate too ----

mod headline {
    use tauri_app_lib::mcp::switch::context::{EngineContext, WithSkills};
    use tauri_app_lib::skill_budget::{fold_skills, SkillBudget};

    /// An engine with 100 MCP tokens measured, as `assemble` builds it.
    fn context(engine_id: &str) -> EngineContext {
        EngineContext {
            engine_id: engine_id.into(),
            engine_key: None,
            engine_name: engine_id.into(),
            applies: None,
            switches_by_name: false,
            can_add_servers: false,
            can_add_servers_in_project: false,
            items: vec![],
            on_count: 2,
            off_count: 0,
            measured_on_count: 2,
            on_tokens_measured: 100,
            with_skills: None,
        }
    }

    fn budget(engine_id: &str, estimated_tokens: Option<u64>, at_most: bool) -> SkillBudget {
        SkillBudget { engine_id: engine_id.into(), skills_counted: 3, estimated_tokens, over_cap: false, at_most }
    }

    #[test]
    fn the_skills_estimate_is_summed_in_and_the_mcp_figure_is_left_alone() {
        let mut ctx = context("claude-code");
        fold_skills(&mut ctx, &budget("claude-code", Some(385), false));
        assert_eq!(ctx.with_skills, Some(WithSkills { tokens: 485, at_most: false }));
        assert_eq!(ctx.on_tokens_measured, 100, "the MCP servers row still reads the MCP servers alone");
    }

    #[test]
    fn an_upper_bound_says_so() {
        let mut ctx = context("claude-code");
        fold_skills(&mut ctx, &budget("claude-code", Some(385), true));
        assert_eq!(ctx.with_skills, Some(WithSkills { tokens: 485, at_most: true }));
    }

    #[test]
    fn no_estimate_leaves_the_headline_mcp_only() {
        let mut ctx = context("claude-code");
        fold_skills(&mut ctx, &budget("claude-code", None, false));
        assert_eq!(ctx.with_skills, None);
    }

    #[test]
    fn another_engines_context_takes_nothing() {
        let mut ctx = context("codex");
        fold_skills(&mut ctx, &budget("claude-code", Some(385), false));
        assert_eq!(ctx.with_skills, None);
    }

    #[test]
    fn the_wire_form_has_the_key_only_when_skills_are_in() {
        let mut ctx = context("claude-code");
        assert!(serde_json::to_value(&ctx).unwrap().get("with_skills").is_none());
        fold_skills(&mut ctx, &budget("claude-code", Some(385), true));
        assert_eq!(
            serde_json::to_value(&ctx).unwrap()["with_skills"],
            serde_json::json!({ "tokens": 485, "at_most": true })
        );
    }
}
