//! Mechanical result-shape sweep.
//!
//! Every tool whose dumped contract declares an `outputSchema` is driven with a sample input and
//! its structured result (`ToolOutput::meta`) is validated against that schema with the same
//! validator the crate uses for tool input. A tool that succeeds while returning the wrong shape
//! is the dangerous class: nothing errors, the caller just reads a field that is not there. This
//! module turns that class into a failing test instead of a report somebody has to remember.
//!
//! Tools that are registered but have no `outputSchema` in the contract dump are listed by
//! `registered_tools_without_an_output_schema_are_pinned`. For those a wrong shape is invisible by
//! definition, so the list itself is the deliverable.
#![cfg(test)]

use crate::{ctx_for_tests, Registry};
use serde_json::{json, Value};

fn fixture() -> (tempfile::TempDir, crate::ToolCtx, Registry) {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("src/deep")).unwrap();
    std::fs::write(d.path().join("src/a.rs"), "fn main() {}\n// TODO: أصلح هذا\nlet x = 1;\n").unwrap();
    std::fs::write(d.path().join("src/deep/b.rs"), "// todo later\nfn b() {}\n").unwrap();
    std::fs::write(d.path().join("README.md"), "# title\nhello\n").unwrap();
    std::fs::write(d.path().join("notes.txt"), "plain text\nsecond line\n").unwrap();
    std::fs::write(d.path().join("empty.txt"), "").unwrap();
    // 1x1 PNG: the image branch of Read has its own contract variant, so it needs its own sample.
    std::fs::write(d.path().join("pixel.png"), &[
        0x89u8, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
        0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
        0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
        0x42, 0x60, 0x82,
    ]).unwrap();
    let ctx = ctx_for_tests(d.path());
    (d, ctx, Registry::with_builtin())
}

/// One sample call per tool we can drive without a network, a provider or a session behind it.
fn samples() -> Vec<(&'static str, Value)> {
    vec![
        ("Read", json!({"file_path": "src/a.rs"})),
        ("Read", json!({"file_path": "src/a.rs", "limit": 2, "offset": 1})),
        ("Read", json!({"file_path": "empty.txt"})),
        ("Read", json!({"file_path": "pixel.png"})),
        ("Write", json!({"file_path": "written.txt", "content": "written by the sweep\n"})),
        ("Edit", json!({"file_path": "src/a.rs", "old_string": "fn main", "new_string": "fn main2"})),
        ("Bash", json!({"command": "printf 'out\\n'; printf 'err\\n' 1>&2; exit 0"})),
        ("Bash", json!({"command": "printf 'out\\n'"})),
        ("Glob", json!({"pattern": "**/*.rs"})),
        ("Glob", json!({"pattern": "nothing-matches-this-*"})),
        ("Grep", json!({"pattern": "TODO", "-i": true})),
        ("Grep", json!({"pattern": "TODO", "-i": true, "output_mode": "content"})),
        ("Grep", json!({"pattern": "TODO", "-i": true, "output_mode": "count"})),
        ("Grep", json!({"pattern": "zzzznotthere"})),
        ("LS", json!({"path": "."})),
        ("ApplyPatch", json!({"patch_text": "*** Begin Patch\n*** Add File: patched.txt\n+ok\n*** End Patch"})),
        ("ApplyPatch", json!({"patch_text": "*** Begin Patch\n*** Delete File: notes.txt\n*** End Patch"})),
        ("RepoMap", json!({"path": "."})),
        ("CodeSearch", json!({"query": "main", "mode": "keyword"})),
        ("MultiEdit", json!({"file_path": "src/a.rs", "edits": [
            {"old_string": "fn main", "new_string": "fn main3"},
            {"old_string": "let x = 1;", "new_string": "let x = 2;"},
        ]})),
        ("TodoWrite", json!({"todos": [{"content": "sweep", "status": "pending", "priority": "medium"}]})),
        ("TodoRead", json!({})),
        ("js", json!({"title": "shape sample", "code": "1 + 1"})),
    ]
}

/// The schema a tool's result must satisfy: the dumped contract when it has one, otherwise our own
/// harness schema (`output_schemas`). Tools with neither are the invisible ones.
fn schema_for(name: &str) -> Option<serde_json::Value> {
    if let Some(c) = crate::contract::get(name) {
        if c.output_schema.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
            return Some(c.output_schema.clone());
        }
    }
    crate::output_schemas::get(name)
}

fn has_output_schema(name: &str) -> bool {
    schema_for(name).is_some()
}

#[test]
fn every_registered_tool_with_an_output_schema_returns_that_shape() {
    let (_d, ctx, r) = fixture();
    let registered = r.names();
    let mut covered: Vec<&str> = vec![];
    let mut findings: Vec<String> = vec![];
    for (name, input) in samples() {
        if !registered.iter().any(|n| n == name) {
            findings.push(format!("{name}: not registered in this crate (sample skipped)"));
            continue;
        }
        if !has_output_schema(name) {
            findings.push(format!("{name}: no outputSchema in the contract dump, shape not checkable"));
            continue;
        }
        let out = r.execute(&ctx, name, input.clone());
        if out.is_error {
            findings.push(format!(
                "{name}: sample {} errored: {}",
                input,
                out.text.lines().next().unwrap_or_default()
            ));
            continue;
        }
        covered.push(name);
        let schema = schema_for(name).expect("checked above");
        if let Err(v) = crate::contract::validate(&schema, &out.meta) {
            findings.push(format!("{name}: {} -> meta {}", input, out.meta) + "\n    " + &crate::contract::format_violations(name, &v));
        }
    }
    covered.sort_unstable();
    covered.dedup();
    eprintln!("shape sweep covered {} tool(s): {covered:?}", covered.len());
    for f in &findings {
        eprintln!("  {f}");
    }
    let mut failing: Vec<String> = vec![];
    for f in &findings {
        let name = f.split(':').next().unwrap_or_default().to_string();
        if !f.contains("not registered") && !f.contains("no outputSchema") && !failing.contains(&name) {
            failing.push(name);
        }
    }
    failing.sort();
    // Known wrong shapes, pinned. Each one is a real defect recorded in the sweep report; the test
    // fails when a tool starts failing (new defect) and when a tool stops failing (fix it here so
    // the list cannot go stale). Nothing here is an excuse - it is a worklist.
    let known: Vec<String> = KNOWN_WRONG_SHAPE.iter().map(|s| s.to_string()).collect();
    assert_eq!(failing, known, "the set of tools returning the wrong shape changed:\n{}", findings.join("\n"));
}

/// Tools that succeed but return a shape their contract forbids. Pinned, with the defect.
/// Empty as of the Read fix: every registered tool with an outputSchema now returns that shape.
const KNOWN_WRONG_SHAPE: &[&str] = &[];

#[test]
fn registered_tools_without_an_output_schema_are_pinned() {
    let mut without: Vec<String> = Registry::with_builtin()
        .names()
        .into_iter()
        .filter(|n| !has_output_schema(n))
        .collect();
    without.sort();
    eprintln!("registered tools with NO outputSchema (a wrong shape is invisible): {without:?}");
    // Pinned so the list cannot drift silently: a tool gaining or losing a schema has to be a
    // deliberate edit here, next to the reason.
    let expected: Vec<String> = WITHOUT_SCHEMA.iter().map(|s| s.to_string()).collect();
    assert_eq!(without, expected, "the set of tools without an outputSchema changed");
}

/// Snapshot of the tools the contract dump gives no outputSchema. Update deliberately.
const WITHOUT_SCHEMA: &[&str] = &[];
