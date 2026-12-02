use reev_services::settings_sync::{parse_toml, read_skill_metadata_from_markdown, MemoryFlagStore, SettingsSyncService};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn svc(home: &Path) -> SettingsSyncService {
    SettingsSyncService::new(home.to_path_buf(), Box::new(MemoryFlagStore::default()))
}

fn write(p: &Path, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
}

fn cats(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn skill_metadata_reads_name_and_version_with_quotes() {
    let (n, v) = read_skill_metadata_from_markdown("---\nname: \"My Skill\"\nversion: '1.2'\n---\nbody", "fb");
    assert_eq!(n, "My Skill");
    assert_eq!(v.as_deref(), Some("1.2"));
    let (n, v) = read_skill_metadata_from_markdown("no frontmatter", "fb");
    assert_eq!((n.as_str(), v), ("fb", None));
    let (n, _) = read_skill_metadata_from_markdown("---\nother: 1\n---\n", "fb");
    assert_eq!(n, "fb");
}

#[test]
fn toml_parser_handles_codex_mcp_tables() {
    let src = r#"
model = "gpt"
[mcp_servers.fs]
command = "npx"
args = ["-y", "server", # c
  "x"]
startup_timeout_sec = 20
[mcp_servers.fs.env]
KEY = 'v'
FLAG = true
[mcp_servers."web site"]
url = "http://x"
inline = { a = 1, b = "two" }
"#;
    let v = parse_toml(src).unwrap();
    assert_eq!(v["mcp_servers"]["fs"]["command"], "npx");
    assert_eq!(v["mcp_servers"]["fs"]["args"], json!(["-y", "server", "x"]));
    assert_eq!(v["mcp_servers"]["fs"]["env"]["KEY"], "v");
    assert_eq!(v["mcp_servers"]["fs"]["env"]["FLAG"], true);
    assert_eq!(v["mcp_servers"]["web site"]["inline"], json!({"a": 1, "b": "two"}));
    assert!(parse_toml("a = ").is_none());
}

#[test]
fn skills_discovery_and_import_copy_then_skip() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    write(&home.join(".claude/skills/alpha/SKILL.md"), "---\nname: Alpha\nversion: 2\n---\nbody");
    write(&home.join(".codex/skills/beta/SKILL.md"), "---\nname: Beta\n---\n");
    let s = svc(home);
    let d = s.detect(None, &cats(&["skills"]), Some("manualImport"));
    let agents = d["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 2);
    assert_eq!(agents[0]["agent"], "claudeCode");
    let cat = &agents[0]["categories"][0];
    assert_eq!(cat["importableCount"], 1);
    assert_eq!(cat["selectedByDefault"], true);
    assert_eq!(cat["sourceRoots"][0]["skills"][0]["version"], "2");

    let sel = vec![json!({"agent": "claudeCode", "category": "skills", "importMode": "copy"})];
    let r = s.import_selected(None, &sel);
    assert_eq!(r["successCount"], 1);
    assert!(home.join(".zcode/skills/alpha/SKILL.md").exists());
    // second pass: target exists
    let r2 = s.import_selected(None, &sel);
    assert_eq!(r2["skippedCount"], 1);
    assert_eq!(r2["taskResults"][0]["skillResults"][0]["skipReason"], "targetExists");
}

#[test]
fn detect_requires_manual_import_intent() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join(".claude/skills/a/SKILL.md"), "x");
    let s = svc(tmp.path());
    assert_eq!(s.detect(None, &cats(&["skills"]), Some("firstRun")), json!({"agents": []}));
    assert_eq!(s.detect(None, &cats(&["providers"]), Some("manualImport")), json!({"agents": []}));
}

#[test]
fn symlink_import_links_skill_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    write(&home.join(".claude/skills/alpha/SKILL.md"), "---\nname: Alpha\n---\n");
    let s = svc(home);
    let r = s.import_selected(None, &[json!({"agent": "claudeCode", "category": "skills"})]);
    assert_eq!(r["successCount"], 1);
    let meta = fs::symlink_metadata(home.join(".zcode/skills/alpha")).unwrap();
    assert!(meta.file_type().is_symlink());
}

#[test]
fn same_name_skill_is_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    write(&home.join(".claude/skills/alpha/SKILL.md"), "---\nname: Alpha\n---\n");
    write(&home.join(".zcode/skills/other/SKILL.md"), "---\nname: alpha\n---\n");
    let s = svc(home);
    let r = s.import_selected(None, &[json!({"agent": "claudeCode", "category": "skills", "importMode": "copy"})]);
    assert_eq!(r["taskResults"][0]["skillResults"][0]["skipReason"], "sameNameExists");
}

#[test]
fn commands_import_preserves_nested_relative_path_and_metadata() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    write(&home.join(".claude/commands/git/commit.md"), "---\ndescription: Commit it\nargument-hint: <msg>\n---\nDo.");
    write(&home.join(".claude/commands/.hidden/x.md"), "x");
    let s = svc(home);
    let d = s.detect(None, &cats(&["commands"]), Some("manualImport"));
    let cmd = &d["agents"][0]["categories"][0]["sourceRoots"][0]["commands"][0];
    assert_eq!(cmd["name"], "/git/commit");
    assert_eq!(cmd["description"], "Commit it");
    assert_eq!(cmd["argumentHint"], "<msg>");
    assert_eq!(d["agents"][0]["categories"][0]["selectedByDefault"], false);
    let r = s.import_selected(None, &[json!({"agent": "claudeCode", "category": "commands", "importMode": "copy"})]);
    assert_eq!(r["successCount"], 1);
    assert!(home.join(".zcode/commands/git/commit.md").exists());
}

#[test]
fn project_scope_needs_workspace_and_targets_workspace_root() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let ws = tmp.path().join("ws");
    write(&ws.join(".claude/commands/p.md"), "hi");
    fs::create_dir_all(&home).unwrap();
    let s = svc(&home);
    let r = s.import_selected(Some(&ws), &[json!({"agent": "claudeCode", "category": "commands", "importMode": "copy"})]);
    assert_eq!(r["successCount"], 1);
    assert!(ws.join(".zcode/commands/p.md").exists());
    // without a workspace, project roots are not scanned at all
    let r = s.import_selected(None, &[json!({"agent": "claudeCode", "category": "commands", "importMode": "copy"})]);
    assert_eq!(r["taskResults"][0]["importedCount"], 0);
}

#[test]
fn plugins_import_registers_dir_in_config_and_dedupes_by_id() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    write(&home.join(".claude/plugins/p1/.claude-plugin/plugin.json"), r#"{"name":"Pretty","version":"0.3.0"}"#);
    write(&home.join(".claude/plugins/bad/.claude-plugin/plugin.json"), r#"{"nope":1}"#);
    let s = svc(home);
    let d = s.detect(None, &cats(&["plugins"]), Some("manualImport"));
    assert_eq!(d["agents"][0]["categories"][0]["discoveredCount"], 1);
    let sel = vec![json!({"agent": "claudeCode", "category": "plugins", "importMode": "copy"})];
    let r = s.import_selected(None, &sel);
    assert_eq!(r["successCount"], 1);
    assert_eq!(r["taskResults"][0]["pluginResults"][0]["version"], "0.3.0");
    let cfg: Value = serde_json::from_str(&fs::read_to_string(home.join(".zcode/cli/config.json")).unwrap()).unwrap();
    assert_eq!(cfg["plugins"]["dirs"].as_array().unwrap().len(), 1);
    let r2 = s.import_selected(None, &sel);
    assert_eq!(r2["skippedCount"], 1);
}

#[test]
fn mcp_import_from_json_and_toml_strips_timeouts_and_skips_same_name() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    write(
        &home.join(".claude/settings.json"),
        r#"{"mcpServers":{"fs":{"command":"npx","timeout":30,"args":["a"]},"bad":5}}"#,
    );
    write(&home.join(".codex/config.toml"), "[mcp_servers.web]\nurl = \"http://x\"\nstartup_timeout_sec = 9\n");
    write(
        &home.join(".config/opencode/opencode.json"),
        r#"{"mcp":{"loc":{"type":"local","command":["node","srv.js","--x"]}}}"#,
    );
    let s = svc(home);
    let sel = vec![
        json!({"agent": "claudeCode", "category": "mcpServers"}),
        json!({"agent": "codexCli", "category": "mcpServers"}),
        json!({"agent": "openCode", "category": "mcpServers"}),
    ];
    let r = s.import_selected(None, &sel);
    assert_eq!(r["successCount"], 3);
    let cfg: Value = serde_json::from_str(&fs::read_to_string(home.join(".zcode/cli/config.json")).unwrap()).unwrap();
    let servers = &cfg["mcp"]["servers"];
    assert_eq!(servers["fs"], json!({"command": "npx", "args": ["a"]}));
    assert_eq!(servers["web"], json!({"url": "http://x"}));
    assert_eq!(servers["loc"], json!({"type": "stdio", "command": "node", "args": ["srv.js", "--x"]}));
    let r2 = s.import_selected(None, &sel);
    assert_eq!(r2["skippedCount"], 3);
    assert_eq!(r2["taskResults"][0]["mcpServerResults"][0]["skipReason"], "sameNameExists");
}

#[test]
fn unknown_category_is_skipped_with_count_one() {
    let tmp = tempfile::tempdir().unwrap();
    let s = svc(tmp.path());
    let r = s.import_selected(None, &[json!({"agent": "claudeCode", "category": "providers"})]);
    assert_eq!(r["skippedCount"], 1);
    assert_eq!(r["taskResults"][0]["status"], "skipped");
}

#[test]
fn claude_agents_file_migration_status_and_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let s = svc(home);
    let st = s.get_claude_agents_file_migration_status();
    assert_eq!(st["supported"], false);
    assert_eq!(st["unavailableReason"], "missingSource");
    let r = s.copy_claude_agents_file_to_zcode_agents_file(false).unwrap();
    assert_eq!(r["skippedReason"], "missingSource");

    write(&home.join(".claude/CLAUDE.md"), "rules");
    assert_eq!(s.get_claude_agents_file_migration_status()["supported"], true);
    let r = s.copy_claude_agents_file_to_zcode_agents_file(false).unwrap();
    assert_eq!(r["status"], "copied");
    assert_eq!(r["overwritten"], false);
    write(&home.join(".claude/CLAUDE.md"), "new rules");
    let r = s.copy_claude_agents_file_to_zcode_agents_file(false).unwrap();
    assert_eq!(r["skippedReason"], "targetExists");
    let r = s.copy_claude_agents_file_to_zcode_agents_file(true).unwrap();
    assert_eq!(r["overwritten"], true);
    assert_eq!(fs::read_to_string(home.join(".zcode/AGENTS.md")).unwrap(), "new rules");
}

#[test]
fn first_run_prompt_flag_round_trips() {
    let tmp = tempfile::tempdir().unwrap();
    let s = svc(tmp.path());
    assert_eq!(s.get_first_run_prompt_state(), json!({"handled": false}));
    s.mark_first_run_prompt_handled();
    assert_eq!(s.get_first_run_prompt_state(), json!({"handled": true}));
}
