//! settings-sync: discovery + import over external agent sources,
//! CLAUDE.md migration, first-run prompt state. Mirrors settingsSyncService.ts.
use reev_extensions::rpc::register_all;
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn call(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    match r.dispatch(m, p).expect("host method") {
        Ok(v) => v,
        Err((c, msg)) => json!({"error": c, "msg": msg}),
    }
}

fn setup(home: &Path, ws: &Path) {
    fs::create_dir_all(home.join(".claude/skills/myskill")).unwrap();
    fs::write(home.join(".claude/skills/myskill/SKILL.md"), "---\nname: myskill\nversion: 1.2\ndescription: d\n---\nbody").unwrap();
    fs::create_dir_all(ws.join(".claude/commands")).unwrap();
    fs::write(ws.join(".claude/commands/deploy.md"), "---\ndescription: Deploy\nargument-hint: env\n---\ndeploy it").unwrap();
    fs::create_dir_all(ws.join(".claude/plugins/cool/.claude-plugin")).unwrap();
    fs::write(ws.join(".claude/plugins/cool/.claude-plugin/plugin.json"), json!({"name":"cool","version":"1.0.0"}).to_string()).unwrap();
    fs::write(ws.join(".mcp.json"), json!({"mcpServers":{"db":{"command":"npx","timeout":5}}}).to_string()).unwrap();
    fs::create_dir_all(home.join(".config/opencode")).unwrap();
    fs::write(home.join(".config/opencode/opencode.json"), json!({"mcp":{"remote":{"type":"local","command":["bun","x"],"startup_timeout_sec":3}}}).to_string()).unwrap();
}

#[test]
fn detect_scans_only_manual_import_and_summarizes() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    setup(home.path(), ws.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let wsp = ws.path().to_string_lossy().to_string();
    // wrong intent → empty
    let d = call(&r, "host/settings-sync/detect", json!({"workspacePath": wsp, "categories": ["skills"]}));
    assert_eq!(d["agents"].as_array().unwrap().len(), 0);
    // skills discovery: one importable claude skill, selected by default
    let d = call(&r, "host/settings-sync/detect", json!({"workspacePath": wsp, "categories": ["skills"], "intent": "manualImport"}));
    let agents = d["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 1);
    assert_eq!(agents[0]["agent"], "claudeCode");
    let cat = &agents[0]["categories"][0];
    assert_eq!((cat["discoveredCount"].as_u64(), cat["importableCount"].as_u64()), (Some(1), Some(1)));
    assert_eq!(cat["selectedByDefault"], true);
    // commands discovery: not selected by default
    let d = call(&r, "host/settings-sync/detect", json!({"workspacePath": wsp, "categories": ["commands"], "intent": "manualImport"}));
    let cat = &d["agents"][0]["categories"][0];
    assert_eq!(cat["selectedByDefault"], false);
    // mcp discovery: project (.mcp.json → db) + global (opencode.json → remote)
    let d = call(&r, "host/settings-sync/detect", json!({"workspacePath": wsp, "categories": ["mcpServers"], "intent": "manualImport"}));
    let agents = d["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 2);
    assert!(agents.iter().any(|a| a["agent"] == "claudeCode" && a["categories"][0]["discoveredCount"] == 1));
    assert!(agents.iter().any(|a| a["agent"] == "openCode" && a["categories"][0]["discoveredCount"] == 1));
    // existing target → sameNameExists skip
    fs::create_dir_all(home.path().join(".zcode/skills/myskill")).unwrap();
    let d = call(&r, "host/settings-sync/detect", json!({"workspacePath": wsp, "categories": ["skills"], "intent": "manualImport"}));
    let cat = &d["agents"][0]["categories"][0];
    assert_eq!(cat["importableCount"], 0);
    assert_eq!(cat["sourceRoots"][0]["skills"][0]["skipReason"], "targetExists");
}

#[test]
fn import_selected_skills_plugins_and_mcp() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    setup(home.path(), ws.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let wsp = ws.path().to_string_lossy().to_string();
    // skills copy import
    let res = call(&r, "host/settings-sync/importSelected", json!({
        "workspacePath": wsp,
        "selections": [{"agent": "claudeCode", "category": "skills", "importMode": "copy"}]}));
    assert_eq!(res["successCount"], 1);
    assert!(home.path().join(".zcode/skills/myskill/SKILL.md").exists());
    // re-import skips with sameNameExists
    let res = call(&r, "host/settings-sync/importSelected", json!({
        "workspacePath": wsp,
        "selections": [{"agent": "claudeCode", "category": "skills", "importMode": "copy"}]}));
    assert_eq!(res["skippedCount"], 1);
    assert_eq!(res["taskResults"][0]["skillResults"][0]["skipReason"], "targetExists");
    // plugin import registers the dir in the workspace config
    let res = call(&r, "host/settings-sync/importSelected", json!({
        "workspacePath": wsp,
        "selections": [{"agent": "claudeCode", "category": "plugins", "importMode": "copy"}]}));
    assert_eq!(res["successCount"], 1);
    let cfg: Value = serde_json::from_str(&fs::read_to_string(ws.path().join(".zcode/config.json")).unwrap()).unwrap();
    assert_eq!(cfg["plugins"]["dirs"].as_array().unwrap().len(), 1);
    // mcp import: timeout fields stripped; project scope → workspace config
    let res = call(&r, "host/settings-sync/importSelected", json!({
        "workspacePath": wsp,
        "selections": [{"agent": "claudeCode", "category": "mcpServers", "sourceScope": "project"}]}));
    assert_eq!(res["successCount"], 1);
    let cfg: Value = serde_json::from_str(&fs::read_to_string(ws.path().join(".zcode/config.json")).unwrap()).unwrap();
    assert_eq!(cfg["mcp"]["servers"]["db"]["command"], "npx");
    assert!(cfg["mcp"]["servers"]["db"].get("timeout").is_none());
    // opencode normalization: local → stdio, command array split
    let res = call(&r, "host/settings-sync/importSelected", json!({
        "workspacePath": wsp,
        "selections": [{"agent": "openCode", "category": "mcpServers"}]}));
    assert_eq!(res["successCount"], 1);
    let cfg: Value = serde_json::from_str(&fs::read_to_string(home.path().join(".zcode/cli/config.json")).unwrap()).unwrap();
    assert_eq!(cfg["mcp"]["servers"]["remote"]["type"], "stdio");
    assert_eq!(cfg["mcp"]["servers"]["remote"]["command"], "bun");
    assert_eq!(cfg["mcp"]["servers"]["remote"]["args"], json!(["x"]));
    assert!(cfg["mcp"]["servers"]["remote"].get("startup_timeout_sec").is_none());
    // unknown category → skipped task
    let res = call(&r, "host/settings-sync/importSelected", json!({
        "workspacePath": wsp,
        "selections": [{"agent": "claudeCode", "category": "providers"}]}));
    assert_eq!(res["skippedCount"], 1);
}

#[test]
fn claude_agents_file_migration_and_first_run_state() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    // missing source
    let s = call(&r, "host/settings-sync/getClaudeAgentsFileMigrationStatus", json!({}));
    assert_eq!(s["supported"], false);
    assert_eq!(s["unavailableReason"], "missingSource");
    let c = call(&r, "host/settings-sync/copyClaudeAgentsFileToZcodeAgentsFile", json!({}));
    assert_eq!(c["status"], "skipped");
    assert_eq!(c["skippedReason"], "missingSource");
    // copy, then skip on existing, then overwrite
    fs::create_dir_all(home.path().join(".claude")).unwrap();
    fs::write(home.path().join(".claude/CLAUDE.md"), "rules").unwrap();
    let c = call(&r, "host/settings-sync/copyClaudeAgentsFileToZcodeAgentsFile", json!({"workspacePath": ws.path().to_string_lossy()}));
    assert_eq!(c["status"], "copied");
    assert_eq!(c["overwritten"], false);
    assert_eq!(fs::read_to_string(home.path().join(".zcode/AGENTS.md")).unwrap(), "rules");
    let c = call(&r, "host/settings-sync/copyClaudeAgentsFileToZcodeAgentsFile", json!({}));
    assert_eq!(c["skippedReason"], "targetExists");
    let c = call(&r, "host/settings-sync/copyClaudeAgentsFileToZcodeAgentsFile", json!({"overwrite": true}));
    assert_eq!(c["status"], "copied");
    assert_eq!(c["overwritten"], true);
    // first-run prompt state roundtrip
    let s = call(&r, "host/settings-sync/getFirstRunPromptState", json!({}));
    assert_eq!(s["handled"], false);
    call(&r, "host/settings-sync/markFirstRunPromptHandled", json!({}));
    let s = call(&r, "host/settings-sync/getFirstRunPromptState", json!({}));
    assert_eq!(s["handled"], true);
}
