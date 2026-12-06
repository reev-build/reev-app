use reev_extensions::*;
use serde_json::json;
use std::fs;

#[test]
fn cron_next_and_fields() {
    let c = automations::Cron::parse("*/15 9-17 * * mon-fri").unwrap();
    // 2026-12-02 (Wed) 00:36 UTC -> next 09:00 UTC same day
    let t = 1_796_171_760_000i64; // 2026-12-02T00:36:00Z
    let n = c.next_after(t).unwrap();
    assert_eq!(n, t - 36 * 60_000 + 9 * 3_600_000);
    // Saturday never fires: from Sat 2026-12-05 10:00 -> Monday 09:00
    let sat = 1_796_171_760_000i64 + 3 * 86_400_000 + 9 * 3_600_000 + 24 * 60_000;
    let n2 = c.next_after(sat).unwrap();
    assert_eq!((n2 - sat), 2 * 86_400_000 - (sat - (1_796_171_760_000 - 36 * 60_000 + 3 * 86_400_000)) + 9 * 3_600_000);
    assert!(automations::Cron::parse("61 * * * *").is_err());
    assert!(automations::Cron::parse("* * *").is_err());
    assert!(automations::Cron::parse("*/0 * * * *").is_err());
    assert!(automations::Cron::parse("0 0 29 feb *").is_ok());
    // Sunday as 0 and 7
    assert_eq!(automations::Cron::parse("0 0 * * 7").unwrap(), automations::Cron::parse("0 0 * * 0").unwrap());
}

#[test]
fn due_resume_collapses_missed_runs() {
    let hourly = automations::Task::from_json(&json!({"id":"h","prompt":"p","cron":"0 * * * *","lastRunMs": 0, "maxCatchup": 2})).unwrap();
    let now = 5 * 3_600_000 + 10 * 60_000; // 5h10m after epoch: 5 missed hourly fires
    let d = automations::due(&[hourly.clone()], now);
    assert_eq!(d, vec![("h".to_string(), 4 * 3_600_000), ("h".to_string(), 5 * 3_600_000)]);
    let mut no_resume = hourly.clone();
    no_resume.resume = false;
    assert!(automations::due(&[no_resume], now).is_empty(), "stale fire is dropped without resume");
    let mut off = hourly;
    off.enabled = false;
    assert!(automations::due(&[off], now).is_empty());
    let ev = automations::Task::from_json(&json!({"id":"e","prompt":"p","event":"git.push*"})).unwrap();
    assert_eq!(automations::on_event(&[ev.clone()], "git.push.main").len(), 1);
    assert_eq!(automations::on_event(&[ev], "git.pull").len(), 0);
    assert!(automations::Task::from_json(&json!({"id":"x","prompt":"p"})).is_err());
    assert!(automations::Task::from_json(&json!({"id":"x","prompt":"p","cron":"bad"})).is_err());
}

#[test]
fn tool_search_ranks_by_description() {
    let t = |s: &str, n: &str, d: &str| tool_search::ToolEntry { server: s.into(), name: n.into(), description: d.into(), schema: json!({"type":"object","properties":{"x":{"type":"string"}}}) };
    let idx = tool_search::ToolIndex::new(vec![
        t("github", "createIssue", "Create a new issue in a GitHub repository."),
        t("github", "listPullRequests", "List open pull requests for a repository."),
        t("db", "runQuery", "Execute a read-only SQL query against the database."),
        t("fs", "readFile", "Read the contents of a file from disk."),
    ]);
    assert_eq!(idx.search("sql database query", 2)[0].name, "runQuery");
    assert_eq!(idx.search("create issue", 1)[0].name, "createIssue");
    assert_eq!(idx.search("pull request", 1)[0].name, "listPullRequests");
    assert!(idx.search("zzz", 3).is_empty());
    let compact = idx.compact_listing(30);
    assert!(compact[0]["name"] == "mcp__github__createIssue" && compact[0].get("inputSchema").is_none());
    let loaded = idx.load(&["mcp__db__runQuery".to_string()]);
    assert_eq!(loaded.len(), 1);
    assert!(loaded[0]["inputSchema"].is_object());
    assert!(idx.token_estimate(true) < idx.token_estimate(false));
}

#[test]
fn skills_progressive_disclosure_and_modes() {
    let d = tempfile::tempdir().unwrap();
    let sd = d.path().join("skills/deploy");
    fs::create_dir_all(sd.join("scripts")).unwrap();
    fs::write(sd.join("SKILL.md"), "---\nname: deploy\ndescription: Deploy the app to an environment with checks\n---\nRun deploy for $1 with $ARGUMENTS").unwrap();
    fs::write(sd.join("scripts/run.sh"), "echo").unwrap();
    let l = skills::list_skills(&[("user".into(), d.path().join("skills"))], &Default::default());
    let cat = skills::catalog_entries(&l, 20);
    assert_eq!(cat[0]["description"].as_str().unwrap().chars().count(), 20);
    assert!(cat[0].get("body").is_none());
    let (s, args) = skills::resolve_slash(&l, "  /Deploy staging --fast").unwrap();
    assert_eq!(skills::render_invocation(s, &args), "Run deploy for staging with staging --fast");
    assert!(skills::resolve_slash(&l, "/nope").is_none() && skills::resolve_slash(&l, "deploy").is_none());
    assert_eq!(skills::bundled_files(s), ["scripts/run.sh"]);
    skills::save_mode(d.path(), json!({"name":"review","skills":["user:deploy"]})).unwrap();
    skills::save_mode(d.path(), json!({"name":"ship","pinned":true})).unwrap();
    skills::save_mode(d.path(), json!({"name":"review","pinned":false,"skills":[]})).unwrap();
    let m = skills::read_modes(d.path());
    assert_eq!(m.len(), 2);
    assert_eq!(m[0]["name"], "ship", "pinned first");
    assert!(skills::save_mode(d.path(), json!({"name":" "})).is_err());
}

#[test]
fn component_groups_carry_names_and_descriptions_and_absent_kinds_are_absent() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    fs::create_dir_all(src.join("skills/a")).unwrap();
    fs::create_dir_all(src.join("agents")).unwrap();
    fs::create_dir_all(src.join("commands")).unwrap();
    fs::write(src.join("skills/a/SKILL.md"), "---\nname: a\ndescription: does a thing\n---\nbody").unwrap();
    fs::write(src.join("agents/reviewer.md"), "---\nname: reviewer\ndescription: reviews a diff\n---\n").unwrap();
    // No frontmatter name: the file stem stands in rather than an empty row.
    fs::write(src.join("commands/deploy.md"), "---\ndescription: ships it\n---\nrun").unwrap();

    let groups = bundles::component_groups(&src);
    let kind = |k: &str| groups.iter().find(|g| g["kind"] == k).cloned();

    let skill = kind("skill").expect("skill group");
    assert_eq!(skill["count"], 1);
    assert_eq!(skill["items"][0]["name"], "a");
    assert_eq!(skill["items"][0]["description"], "does a thing");
    assert_eq!(kind("agent").unwrap()["items"][0]["description"], "reviews a diff");
    // The card carries the name dispatch accepts, which is the parser's own form: parse_command_file
    // stores format!("/{stem}") (commands.rs:88-96), and component_groups copies that through
    // (bundles.rs:118-134). "deploy" was the output of the second enumeration this row removed -
    // a bare read_dir + file_stem that bypassed the parser - so the expectation recorded the defect.
    assert_eq!(kind("command").unwrap()["items"][0]["name"], "/deploy");
    assert_eq!(kind("command").unwrap()["items"][0]["description"], "ships it");
    // Nothing ships hooks or MCP servers here: absent, not an empty group.
    assert!(kind("hook").is_none() && kind("mcp").is_none(), "absent kinds must be absent: {groups:?}");

    fs::create_dir_all(src.join("hooks")).unwrap();
    fs::write(
        src.join("hooks/hooks.json"),
        json!({"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo hi"}]}]}})
            .to_string(),
    )
    .unwrap();
    fs::write(src.join(".mcp.json"), json!({"mcpServers":{"srv":{"url":"https://x.example"}}}).to_string()).unwrap();

    let groups = bundles::component_groups(&src);
    let kind = |k: &str| groups.iter().find(|g| g["kind"] == k).cloned();
    let hook = kind("hook").expect("hook group");
    assert_eq!(hook["count"], 1);
    assert_eq!(hook["items"][0]["event"], "PreToolUse");
    assert_eq!(hook["items"][0]["matcher"], "Bash");
    assert_eq!(hook["items"][0]["command"], "echo hi");
    assert_eq!(hook["items"][0]["runnable"], true);
    let mcp = kind("mcp").expect("mcp group");
    assert_eq!(mcp["count"], 1);
    assert_eq!(mcp["items"][0]["name"], "srv");
    assert_eq!(mcp["items"][0]["description"], "https://x.example");
}

#[test]
fn bundles_install_enable_uninstall() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    fs::create_dir_all(src.join(".claude-plugin")).unwrap();
    fs::create_dir_all(src.join("skills/a")).unwrap();
    fs::create_dir_all(src.join("agents")).unwrap();
    fs::create_dir_all(src.join("hooks")).unwrap();
    fs::write(src.join(".claude-plugin/plugin.json"), json!({"name":"acme","version":"1.2.0","description":"x"}).to_string()).unwrap();
    fs::write(src.join("skills/a/SKILL.md"), "---\nname: a\n---\n").unwrap();
    fs::write(src.join("agents/r.md"), "---\nname: r\ndescription: d\n---\n").unwrap();
    fs::write(src.join("hooks/hooks.json"), json!({"hooks":{}}).to_string()).unwrap();
    fs::write(src.join(".mcp.json"), json!({"mcpServers":{"s":{"command":"x"}}}).to_string()).unwrap();
    let comp = bundles::components(&src);
    assert_eq!((comp["skills"].as_u64(), comp["hooks"].as_bool(), comp["mcp"].as_bool()), (Some(1), Some(true), Some(true)));
    assert!(bundles::bundle_mcp(&src).contains_key("s"));
    let reg = bundles::Registry { root: d.path().join("plugins") };
    let rec = reg.install_local(&src, "local").unwrap();
    assert_eq!(rec["id"], "acme@local");
    assert_eq!(reg.enabled_roots().len(), 1);
    // reader used by discovery sees it
    assert_eq!(plugins::read_installed(&reg.root).len(), 1);
    assert!(reg.set_enabled("acme@local", false).unwrap());
    assert!(reg.enabled_roots().is_empty());
    assert!(!reg.set_enabled("nope", true).unwrap());
    reg.install_local(&src, "local").unwrap();
    assert_eq!(reg.list().len(), 1, "reinstall replaces");
    assert!(reg.uninstall("acme@local", true).unwrap());
    assert!(reg.list().is_empty() && !d.path().join("plugins/cache/local/acme").join("1.2.0").exists());
    assert!(reg.install_local(&src, "../x").is_err());
    fs::remove_file(src.join(".claude-plugin/plugin.json")).unwrap();
    assert!(bundles::read_manifest(&src).is_err());
}

#[test]
fn claude_compat() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let ws = home.join("proj/app");
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::create_dir_all(ws.join(".claude/agents")).unwrap();
    fs::write(home.join(".claude/CLAUDE.md"), "global").unwrap();
    fs::write(home.join("proj/CLAUDE.md"), "parent").unwrap();
    fs::write(ws.join("CLAUDE.md"), "root\n@docs.md\n```\n@not-an-import\n```\n@missing.md\n@~/shared.md").unwrap();
    fs::write(ws.join("docs.md"), "DOCS @ws.md").unwrap();
    fs::write(home.join("shared.md"), "SHARED").unwrap();
    let files = compat::instruction_files(&home, &ws);
    let names: Vec<_> = files.iter().map(|p| p.strip_prefix(&home).unwrap().to_string_lossy().to_string()).collect();
    assert_eq!(names, [".claude/CLAUDE.md", "proj/CLAUDE.md", "proj/app/CLAUDE.md"]);
    let out = compat::expand_imports(&ws.join("CLAUDE.md"), &home);
    assert!(out.contains("DOCS @ws.md") && out.contains("SHARED") && out.contains("@not-an-import") && out.contains("@missing.md"));
    // import cycle is safe
    fs::write(ws.join("a.md"), "@b.md").unwrap();
    fs::write(ws.join("b.md"), "B\n@a.md").unwrap();
    assert!(compat::expand_imports(&ws.join("a.md"), &home).contains('B'));
    assert_eq!(compat::claude_roots(&home, Some(&ws))["agents"].as_array().unwrap().len(), 1);
    assert_eq!(compat::alias_flag("--dangerously-skip-permissions"), "--mode=yolo");
    assert_eq!(compat::alias_flag("--unknown"), "--unknown");
    let j = "{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}\nnot json\n{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"yo\"},{\"type\":\"tool_use\",\"name\":\"Bash\"}]}}\n{\"type\":\"summary\"}";
    let s = compat::import_session_jsonl(j);
    assert_eq!(s["messages"].as_array().unwrap().len(), 2);
    assert_eq!(s["messages"][1]["text"], "yo\n[tool: Bash]");
    assert_eq!(s["skippedLines"], 1);
}

#[test]
fn component_groups_follow_the_loaders_not_a_second_walk() {
    // A nested agent loads (the agent walk recurses), a nested command loads (list_commands recurses),
    // and a bundle with no `commands` manifest key still loads <root>/commands. The card has to agree
    // with that, or it lists things that do not run and hides things that do.
    let d = tempfile::tempdir().unwrap();
    let src = d.path();
    fs::create_dir_all(src.join(".zcode-plugin")).unwrap();
    fs::create_dir_all(src.join("skills/a")).unwrap();
    fs::create_dir_all(src.join("agents/review")).unwrap();
    fs::create_dir_all(src.join("commands/ops")).unwrap();
    fs::write(src.join(".zcode-plugin/plugin.json"), json!({"name":"acme"}).to_string()).unwrap();
    fs::write(src.join("skills/a/SKILL.md"), "---\nname: a\ndescription: does a thing\n---\nbody").unwrap();
    fs::write(
        src.join("agents/review/reviewer.md"),
        "---\nname: reviewer\ndescription: reviews a diff\n---\n",
    )
    .unwrap();
    fs::write(src.join("commands/deploy.md"), "---\ndescription: ships it\n---\nrun").unwrap();
    fs::write(src.join("commands/ops/restart.md"), "---\ndescription: restarts\n---\nrun").unwrap();

    let groups = bundles::component_groups(src);
    let kind = |k: &str| groups.iter().find(|g| g["kind"] == k).cloned();

    // The name is the one dispatch accepts, qualified the way discover_plugin_agents renames it.
    let agents = kind("agent").expect("agent group");
    assert_eq!(agents["count"], 1);
    assert_eq!(agents["items"][0]["name"], "acme:reviewer");
    assert_eq!(agents["items"][0]["description"], "reviews a diff");

    let cmds = kind("command").expect("command group");
    assert_eq!(cmds["count"], 2);
    let names: Vec<&str> = cmds["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    assert!(names.contains(&"/deploy"), "{names:?}");
    assert!(names.contains(&"/restart"), "{names:?}");

    // Reference kind order, not discovery order.
    let order: Vec<&str> = groups.iter().filter_map(|g| g["kind"].as_str()).collect();
    assert_eq!(order, vec!["agent", "command", "skill"], "{order:?}");

    // Two different files declaring one name: both rows stay (the runtime loads both under that name)
    // and the collision is recorded rather than looking like a card that lost a row.
    fs::create_dir_all(src.join("agents/more")).unwrap();
    fs::write(
        src.join("agents/more/reviewer.md"),
        "---\nname: reviewer\ndescription: reviews it again\n---\n",
    )
    .unwrap();
    let groups = bundles::component_groups(src);
    let agents = groups.iter().find(|g| g["kind"] == "agent").cloned().expect("agent group");
    assert_eq!(agents["count"], 2);
    assert_eq!(agents["duplicateNames"], json!(["acme:reviewer"]));

    // One file reached through two roots is one component, not two.
    fs::create_dir_all(src.join("agents2")).unwrap();
    fs::write(
        src.join("agents2/extra.md"),
        "---\nname: extra\ndescription: once\n---\n",
    )
    .unwrap();
    fs::write(
        src.join(".zcode-plugin/plugin.json"),
        json!({"name":"acme","agents":["agents","agents2"]}).to_string(),
    )
    .unwrap();
    let groups = bundles::component_groups(src);
    let agents = groups.iter().find(|g| g["kind"] == "agent").cloned().expect("agent group");
    let names: Vec<&str> = agents["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    assert_eq!(names.iter().filter(|n| **n == "acme:extra").count(), 1, "{names:?}");
}

#[test]
fn components_projects_the_same_enumeration_as_the_card() {
    // components() is what the registry list and the components command return. It used to count a
    // flat read_dir: any subdirectory under agents/ or commands/ became a "component" the runtime
    // never loads, and anything the loader reaches through a manifest entry was invisible. It now
    // projects component_groups, so the two surfaces cannot disagree about what a plugin contributes.
    let d = tempfile::tempdir().unwrap();
    let src = d.path();
    fs::create_dir_all(src.join(".zcode-plugin")).unwrap();
    fs::create_dir_all(src.join("agents/review")).unwrap();
    fs::create_dir_all(src.join("commands/ops")).unwrap();
    fs::write(src.join(".zcode-plugin/plugin.json"), json!({"name":"acme"}).to_string()).unwrap();
    fs::write(
        src.join("agents/review/reviewer.md"),
        "---\nname: reviewer\ndescription: reviews a diff\n---\n",
    )
    .unwrap();
    fs::write(src.join("commands/deploy.md"), "---\ndescription: ships it\n---\nrun").unwrap();
    fs::write(src.join("commands/ops/restart.md"), "---\ndescription: restarts\n---\nrun").unwrap();
    // A directory that is not a command: the old read_dir counted it as one.
    fs::create_dir_all(src.join("commands/notes")).unwrap();

    let comp = bundles::components(src);
    let groups = bundles::component_groups(src);
    let group_names = |kind: &str| -> Vec<serde_json::Value> {
        groups
            .iter()
            .find(|g| g["kind"] == kind)
            .and_then(|g| g["items"].as_array())
            .map(|items| items.iter().map(|i| i["name"].clone()).collect())
            .unwrap_or_default()
    };
    // Same names, same order, in both surfaces.
    assert_eq!(comp["agents"], json!(group_names("agent")), "{comp:?}");
    assert_eq!(comp["commands"], json!(group_names("command")), "{comp:?}");
    // The names are the ones the loaders produce: qualified agent, parsed slash command.
    assert_eq!(comp["agents"], json!(["acme:reviewer"]));
    assert_eq!(comp["commands"], json!(["/deploy", "/restart"]));
}
