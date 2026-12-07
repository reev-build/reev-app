use reev_extensions::*;
use serde_json::json;
use std::collections::HashSet;
use std::fs;

#[test]
fn agent_listing_block_lists_enabled_profiles_with_their_tools() {
    // the two built-ins, as the store creates them
    let agents = subagents::create_built_in_agents(&json!({}));
    let block = subagents::agent_listing_block(&agents).expect("two built-ins are enabled");
    let lines: Vec<&str> = block.lines().collect();
    assert_eq!(lines[0], "Available agent types and the tools they have access to:");
    // sorted by name: Explore before general-purpose
    assert!(lines[1].starts_with("- Explore: "), "{block}");
    assert!(lines[1].ends_with("(Tools: Bash, Glob, Grep, Read, WebFetch, WebSearch, TodoWrite)"), "{block}");
    assert!(lines[2].starts_with("- general-purpose: ") && lines[2].ends_with("(Tools: *)"), "{block}");
    assert_eq!(lines.len(), 3, "{block}");

    // a disabled profile is not offered to the model
    let mut off = agents.clone();
    assert_eq!(off[0]["name"], "general-purpose", "built-ins: general-purpose first");
    off[0]["enabled"] = json!(false);
    let block = subagents::agent_listing_block(&off).unwrap();
    assert!(!block.contains("general-purpose"), "{block}");

    // disallowedTools and the forced plan-tool disallow are filtered out of the tool text
    let custom = json!([{"name": "reviewer", "description": "reviews", "enabled": true,
        "tools": ["Read", "ExitPlanMode", "EnterPlanMode", "Write"], "disallowedTools": ["Write"]}]);
    let block = subagents::agent_listing_block(custom.as_array().unwrap()).unwrap();
    assert_eq!(block, "Available agent types and the tools they have access to:\n- reviewer: reviews (Tools: Read)");

    // a rule with a spec names the tool; the Agent/Task alias pair hides together; web_search aliases
    let rules = json!([{"name": "r", "description": "d", "enabled": true,
        "tools": ["Bash", "Read", "Agent", "web_search"],
        "disallowedTools": ["Bash(git:*)", "Task", "web_search"]}]);
    assert_eq!(
        subagents::agent_listing_block(rules.as_array().unwrap()).unwrap().lines().nth(1).unwrap(),
        "- r: d (Tools: Read)"
    );

    // a profile with no tool list gets no parenthetical; nothing enabled -> no block at all
    let bare = json!([{"name": "n", "description": "d", "enabled": true}]);
    assert_eq!(subagents::agent_listing_block(bare.as_array().unwrap()).unwrap().lines().nth(1).unwrap(), "- n: d");
    assert!(subagents::agent_listing_block(&[]).is_none());
    let off2 = json!([{"name": "x", "description": "d", "enabled": false}]);
    assert!(subagents::agent_listing_block(off2.as_array().unwrap()).is_none());
}

#[test]
fn frontmatter_basics() {
    let (fm, body) = frontmatter::split(
        "\u{feff}---\r\nname: a\r\ntools: [Read, \"Bash(git: *)\", x]\r\n---\r\nhello",
    );
    let m = frontmatter::parse_loose(&fm.unwrap());
    assert_eq!(body, "hello");
    assert_eq!(m["tools"], json!(["Read", "Bash(git: *)", "x"]));
    assert_eq!(frontmatter::scalar("5 # c"), json!(5));
}

#[test]
fn skills_walk_policy_and_parse() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    for p in ["a", "g/b", ".hidden/x", "node_modules/y", ".system/z"] {
        fs::create_dir_all(r.join(p)).unwrap();
        fs::write(
            r.join(p).join("SKILL.md"),
            format!("---\nname: {p}\ndescription: d\n---\nbody"),
        )
        .unwrap();
    }
    let found: HashSet<_> = skills::walk_skill_paths(r)
        .into_iter()
        .map(|p| p.strip_prefix(r).unwrap().to_string_lossy().to_string())
        .collect();
    let want: HashSet<_> = ["a/SKILL.md", "g/b/SKILL.md", ".system/z/SKILL.md"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(found, want);
    let mut dis = HashSet::new();
    dis.insert("user:a".to_string());
    let l = skills::list_skills(&[("user".into(), r.to_path_buf())], &dis);
    assert_eq!(l.len(), 3);
    assert!(!l.iter().find(|s| s.name == "a").unwrap().enabled);
    let s = skills::parse_skill("no frontmatter", &r.join("dirname/SKILL.md"), "user");
    assert_eq!(s.name, "dirname");
}

#[test]
fn skill_delete_guard() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join(".zcode/skills");
    fs::create_dir_all(root.join("s")).unwrap();
    fs::write(root.join("s/SKILL.md"), "x").unwrap();
    let s = skills::parse_skill("x", &root.join("s/SKILL.md"), "user");
    assert!(skills::delete_skill(&s, &[d.path().join("other")]).is_err());
    let mut p = s.clone();
    p.scope = "plugin".into();
    assert!(skills::delete_skill(&p, &[root.clone()]).is_err());
    skills::delete_skill(&s, &[root.clone()]).unwrap();
    assert!(!root.join("s").exists());
}

#[test]
fn commands_roundtrip_preserves_other_keys() {
    let existing = "---\nallowed-tools: Bash\ndescription: old\n  more\n---\n\nbody";
    let out = commands::generate_command_file(
        "new prompt",
        Some("New desc"),
        Some("<arg>"),
        Some(existing),
    );
    assert!(
        out.contains("allowed-tools: Bash")
            && out.contains("description: New desc")
            && !out.contains("old")
    );
    let p = commands::parse_command_file(&out, "C:\\x\\deploy.MD").unwrap();
    assert_eq!(p.name, "/deploy");
    assert_eq!(p.prompt, "new prompt");
    assert_eq!(p.argument_hint.as_deref(), Some("<arg>"));
    assert_eq!(commands::generate_command_file("p", None, None, None), "p");
}

#[test]
fn subagent_parse_serialize_roundtrip() {
    let src = "---\nname: Reviewer\ndescription: Reviews\\nPRs\ncolor: blue\ntools: Read, Bash(git diff:*), Grep\nmaxTurns: 7\nbackground: true\npermissionMode: plan\n---\nYou review.";
    let subagents::Parsed::Agent(a) = subagents::parse_subagent(src, "/p/r.md", "user") else {
        panic!()
    };
    assert_eq!(a["id"], "user:user:reviewer");
    assert_eq!(a["tools"], json!(["Read", "Bash(git diff:*)", "Grep"]));
    assert_eq!(a["description"], "Reviews\nPRs");
    let md = subagents::serialize_subagent(&a);
    let subagents::Parsed::Agent(b) = subagents::parse_subagent(&md, "/p/r.md", "user") else {
        panic!()
    };
    for k in [
        "name",
        "description",
        "tools",
        "maxTurns",
        "background",
        "permissionMode",
        "systemPrompt",
        "color",
    ] {
        assert_eq!(a[k], b[k], "{k}");
    }
    assert!(matches!(
        subagents::parse_subagent("no fm", "p", "user"),
        subagents::Parsed::Diagnostic {
            code: "agent_missing_frontmatter",
            ..
        }
    ));
    assert!(matches!(
        subagents::parse_subagent("---\nname: x\n---\n", "p", "user"),
        subagents::Parsed::Diagnostic { .. }
    ));
}

#[test]
fn subagent_state_and_plugins_and_styles() {
    let d = tempfile::tempdir().unwrap();
    subagents::set_enabled(d.path(), "user:user:x", false).unwrap();
    assert_eq!(
        subagents::read_state(d.path())["disabledAgentIds"],
        json!(["user:user:x"])
    );
    subagents::set_enabled(d.path(), "user:user:x", true).unwrap();
    assert_eq!(
        subagents::read_state(d.path())["disabledAgentIds"],
        json!([])
    );

    let root = d.path().to_string_lossy().replace('\\', "/");
    fs::write(d.path().join("installed_plugins.json"), json!({"plugins":[
        {"id":"a","marketplace":"m","installPath":format!("{root}/pa")},
        {"id":"rel","marketplace":"m","installPath":"relative"}, {"id":"","marketplace":"m","installPath":format!("{root}/z")}]}).to_string()).unwrap();
    let ps = plugins::read_installed(d.path());
    assert_eq!(ps.len(), 1);
    assert!(plugins::plugin_skill_roots(&ps)[0].1.ends_with("pa/skills"));

    let h = d.path();
    assert_eq!(output_style::list_styles(h).len(), 3);
    output_style::add_style(h, "terse", "Terse", "short", "Be brief").unwrap();
    output_style::set_active(h, "terse").unwrap();
    let l = output_style::list_styles(h);
    assert_eq!(l.iter().filter(|s| s["enabled"] == true).count(), 1);
    assert!(output_style::add_style(h, "../x", "a", "b", "c").is_err());
    assert!(output_style::delete_style(h, "default").is_err());
    output_style::delete_style(h, "terse").unwrap();
}

#[test]
fn hooks_roundtrip() {
    let cfg = json!({"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[
        {"type":"command","command":"echo hi","timeout":5,"async":true},
        {"type":"process","command":"node","args":["a.js"],"timeoutMs":2500}]}],"Bogus":[]}});
    let flat = hooks::from_legacy(&cfg, "zcode", "user");
    assert_eq!(flat.len(), 2);
    assert_eq!(flat[1]["timeout"], json!(2.5));
    assert_eq!(flat[0]["id"], "hook-zcode-user-0");
    let back = hooks::to_legacy(&flat);
    assert_eq!(
        back["hooks"]["PreToolUse"][0]["hooks"][1]["timeoutMs"],
        2500
    );
    assert_eq!(back["hooks"]["PreToolUse"][0]["hooks"][0]["async"], true);
    assert_eq!(hooks::from_legacy(&back, "zcode", "user").len(), 2);
}

#[test]
fn catalog_filters_disabled() {
    let c = catalog::build(
        &[json!({"name":"/a"})],
        &[json!({"name":"x","enabled":false})],
        &[json!({"name":"s"})],
        &[],
    );
    assert_eq!(c["agents"].as_array().unwrap().len(), 0);
    assert_eq!(c["commands"].as_array().unwrap().len(), 1);
}

#[test]
fn mcp_read_write_enable() {
    use reev_extensions::mcp::{self, Source};
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    let zp = mcp::config_path(Source::Zcode, h, None);
    fs::create_dir_all(zp.parent().unwrap()).unwrap();
    fs::write(&zp, json!({"theme":"x","mcp":{"servers":{"Fs":{"command":"npx","enable":false},"Git":{"command":"git"}}}}).to_string()).unwrap();
    let ap = mcp::config_path(Source::Agents, h, None);
    fs::create_dir_all(ap.parent().unwrap()).unwrap();
    fs::write(
        &ap,
        json!({"mcpServers":{"fs":{"command":"dup"},"Web":{"url":"http://x"}}}).to_string(),
    )
    .unwrap();
    let eff = mcp::effective_user_servers(h);
    let names: Vec<_> = eff.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Fs", "Git", "Web"]);
    assert!(!eff[0].enabled && eff[1].enabled);
    assert!(mcp::set_enabled(Source::Zcode, h, None, "Fs", true).unwrap());
    assert!(mcp::set_enabled(Source::Zcode, h, None, "Git", false).unwrap());
    let raw: serde_json::Value = serde_json::from_str(&fs::read_to_string(&zp).unwrap()).unwrap();
    assert_eq!(raw["theme"], "x");
    assert_eq!(raw["mcp"]["servers"]["Fs"], json!({"command":"npx"}));
    assert_eq!(raw["mcp"]["servers"]["Git"]["enabled"], false);
    assert!(mcp::remove_server(Source::Agents, h, None, "Web").unwrap());
    assert!(!mcp::remove_server(Source::Agents, h, None, "Nope").unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&zp).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}

#[test]
fn mcp_save_import_rewrite() {
    use reev_extensions::mcp::{self, Source};
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    mcp::save(h, None, "upsert", "a", Some(&json!({"command":"x"})), None).unwrap();
    assert!(mcp::save(h, None, "upsert", "b", None, None).is_err());
    assert!(mcp::save(h, None, "set-enabled", "a", None, None).is_err());
    mcp::save(h, None, "set-enabled", "a", None, Some(false)).unwrap();
    assert!(!mcp::read_servers(Source::Zcode, h, None)[0].enabled);
    mcp::save(h, None, "delete", "a", None, None).unwrap();
    assert!(mcp::read_servers(Source::Zcode, h, None).is_empty());

    assert_eq!(mcp::relative_if_within(Some("C:\\Users\\me"), "c:/users/me/docs/x"), Some("docs/x".into()));
    assert_eq!(mcp::relative_if_within(Some("/home/me"), "/home/meow/x"), None);
    let servers = [
        json!({"name":"Filesystem","config":{"command":"npx","args":["-y","@modelcontextprotocol/server-filesystem","/Users/me/proj/src","/Users/me/docs","/other"]},"enabled":false}),
        json!({"name":"web","config":{"url":"http://x","args":["/Users/me/docs"]},"enabled":true}),
        json!({"name":"","config":{}}),
    ];
    let r = mcp::import(h, &servers, "/Users/me", Some("/Users/me/proj"), Some("/srv/ws")).unwrap();
    let st: Vec<_> = r.iter().map(|x| x["status"].as_str().unwrap()).collect();
    assert_eq!(st, ["synced", "synced", "failed"]);
    let got = mcp::read_servers(Source::Zcode, h, None);
    let fs_cfg = &got.iter().find(|x| x.name == "Filesystem").unwrap().config;
    let hs = h.to_string_lossy();
    assert_eq!(fs_cfg["args"], json!(["-y", "@modelcontextprotocol/server-filesystem", "/srv/ws/src", format!("{hs}/docs"), "/other"]));
    assert_eq!(fs_cfg["enabled"], false);
    assert_eq!(got.iter().find(|x| x.name == "web").unwrap().config["args"], json!(["/Users/me/docs"]), "non-filesystem untouched");
    let again = mcp::import(h, &servers[..1], "/Users/me", None, None).unwrap();
    assert_eq!(again[0]["status"], "skipped");
}

#[test]
fn mcp_upsert_keeps_a_stored_disable() {
    use reev_extensions::mcp::{self, Source};
    let h = tempfile::tempdir().unwrap();
    let h = h.path();
    mcp::save(h, None, "upsert", "srv", Some(&json!({"url":"https://a.example"})), None).unwrap();
    assert!(mcp::set_enabled(Source::Zcode, h, None, "srv", false).unwrap());
    // Config-only edit from the settings form: no enabled argument, no flag in the config.
    mcp::save(h, None, "upsert", "srv", Some(&json!({"url":"https://b.example","headers":{"x":"1"}})), None).unwrap();
    let row = mcp::effective_user_servers(h).into_iter().find(|r| r.name == "srv").expect("server");
    assert!(!row.enabled, "a config-only edit must not re-enable a disabled server");
    assert_eq!(row.config["url"], json!("https://b.example"));
    // An explicit argument wins.
    mcp::save(h, None, "upsert", "srv", Some(&json!({"url":"https://c.example"})), Some(true)).unwrap();
    let row = mcp::effective_user_servers(h).into_iter().find(|r| r.name == "srv").unwrap();
    assert!(row.enabled);
    // An explicit flag inside the config wins over the stored value too.
    mcp::save(h, None, "upsert", "srv", Some(&json!({"url":"https://d.example","enabled":false})), None).unwrap();
    let row = mcp::effective_user_servers(h).into_iter().find(|r| r.name == "srv").unwrap();
    assert!(!row.enabled);
    // A brand new server with no flag anywhere is enabled, as before.
    mcp::save(h, None, "upsert", "fresh", Some(&json!({"url":"https://e.example"})), None).unwrap();
    let row = mcp::effective_user_servers(h).into_iter().find(|r| r.name == "fresh").unwrap();
    assert!(row.enabled);
}

#[test]
fn agent_color_is_the_colour_the_profile_was_given_in_settings() {
    // A profile as the settings page writes it: frontmatter with a colour, and one without.
    let home = std::env::temp_dir().join(format!(
        "reev-agent-color-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    let dir = home.join(".zcode").join("agents");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("reviewer.md"),
        "---\nname: reviewer\ndescription: Reviews PRs\ncolor: blue\n---\nYou review.",
    )
    .unwrap();
    fs::write(
        dir.join("plain.md"),
        "---\nname: plain\ndescription: No colour set\n---\nPlain.",
    )
    .unwrap();
    let env = rpc::Env { home: home.clone() };
    assert_eq!(env.agent_color(None, "reviewer"), Some("blue".to_string()));
    // The model spells the type however it likes; the profile's name is the identity.
    assert_eq!(env.agent_color(None, "Reviewer"), Some("blue".to_string()));
    // No colour in settings answers None: the card keeps its name-hash colour.
    assert_eq!(env.agent_color(None, "plain"), None);
    assert_eq!(env.agent_color(None, "nobody"), None);
    let _ = fs::remove_dir_all(&home);
}
