//! Where a turn's bytes land on disk, measured per file, with the tool output counted separately.
//!
//! One turn, three Bash calls at the tool's own cap and one browser step. Real engine, real `FileStore`,
//! scripted model. Nothing here changes behaviour: it exists so a fix can be measured against a before.
use reev_agent_core::testing::ScriptedModel;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

const BASH_BYTES: usize = 10_000_000; // bash.rs:15
const PAGE_BYTES: usize = 60_000; // engine.rs page-text cap

struct BigTools;
impl ToolRuntime for BigTools {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["Bash", "Browser"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool {
        false
    }
    fn execute(&self, c: &ToolCall, _ctx: &ToolContext, _cancel: &Cancel) -> ToolOutput {
        let n = if c.name == "Bash" { BASH_BYTES } else { PAGE_BYTES };
        ToolOutput { content: "x".repeat(n), is_error: false }
    }
}

fn walk(dir: &std::path::Path, out: &mut Vec<(String, u64)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            walk(&p, out);
        } else {
            out.push((p.to_string_lossy().to_string(), md.len()));
        }
    }
}

fn template(path: &str, root: &str) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    match parts.len() {
        0 => rel.to_string(),
        1 => parts[0].to_string(),
        _ => format!("{}/{}", parts[0], parts[1]),
    }
}

#[test]
fn one_turn_three_bash_calls_and_a_browser_step() {
    let d = tempfile::tempdir().unwrap();
    let steps = vec![
        vec![
            ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Bash".into(), input: json!({"command": "a"}) }),
            ModelEvent::ToolCall(ToolCall { id: "c2".into(), name: "Bash".into(), input: json!({"command": "b"}) }),
            ModelEvent::ToolCall(ToolCall { id: "c3".into(), name: "Bash".into(), input: json!({"command": "c"}) }),
            ModelEvent::ToolCall(ToolCall { id: "c4".into(), name: "Browser".into(), input: json!({"command": {"method": "read"}}) }),
        ],
        vec![ModelEvent::Text("done".into())],
    ];
    let e = Engine::new(EngineConfig::new(
        Arc::new(FileStore::new(d.path()).unwrap()),
        Arc::new(ScriptedModel::new(steps)),
        Arc::new(BigTools),
    ));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "run it"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(60)), "turn did not finish");

    let root = d.path().to_string_lossy().to_string();
    let mut files = vec![];
    walk(d.path(), &mut files);
    files.sort();
    let total: u64 = files.iter().map(|(_, n)| n).sum();
    let tool_output: u64 = (3 * BASH_BYTES + PAGE_BYTES) as u64;

    println!("\nfiles in one turn's session dir (tool output produced: {tool_output} bytes):");
    let mut by_template: std::collections::BTreeMap<String, u64> = Default::default();
    for (p, n) in &files {
        *by_template.entry(template(p, &root)).or_default() += n;
        println!("  {n:>12}  {}", p.strip_prefix(&root).unwrap_or(p));
    }
    println!("\nby path template:");
    for (t, n) in &by_template {
        println!("  {n:>12}  {t}");
    }
    println!("\ntotal {total} bytes for {tool_output} bytes of tool output ({}x)", total as f64 / tool_output as f64);
}
