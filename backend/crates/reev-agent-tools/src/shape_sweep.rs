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
    let mut v = vec![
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
    ];
    // `js` ships only with the embedded QuickJS runtime. With the feature off the tool is not
    // registered, so a sample for it would drive nothing - and that is exactly what it did: the
    // sweep skipped it on every no-feature run, which is the configuration the gate uses.
    if cfg!(feature = "quickjs") {
        v.push(("js", json!({"title": "shape sample", "code": "1 + 1"})));
    }
    v
}

/// A value that satisfies a property schema, for the fields a branch requires: the const or the
/// first enum member when there is one, otherwise a value of the declared type.
fn sample_value(schema: &Value) -> Value {
    if let Some(c) = schema.get("const") {
        return c.clone();
    }
    if let Some(e) = schema.get("enum").and_then(|v| v.as_array()) {
        if let Some(first) = e.first() {
            return first.clone();
        }
    }
    match schema.get("type").and_then(|v| v.as_str()) {
        Some("string") => json!("x"),
        Some("integer") | Some("number") => json!(1),
        Some("boolean") => json!(true),
        Some("array") => json!([sample_value(schema.get("items").unwrap_or(&json!({})))]),
        Some("object") => {
            let mut o = serde_json::Map::new();
            if let Some(p) = schema.get("properties").and_then(|v| v.as_object()) {
                for (k, v) in p {
                    o.insert(k.clone(), sample_value(v));
                }
            }
            Value::Object(o)
        }
        _ => json!("x"),
    }
}

/// The pipeline stamps `truncated` and `pipelineCut` on any result it shortened, for every tool, and
/// no schema in the contract declared `pipelineCut` at all - so every cut result on every tool failed
/// its own contract, silently, because the sweep only drove small results. Grep is the sample that
/// proves it: the fixture is pushed over the budget and the result must validate.
#[test]
fn a_grep_result_the_pipeline_cut_validates_against_its_declared_schema() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..300 {
        let body: String = (0..40)
            .map(|j| format!("fn sample_{i}_{j}() {{ /* {} */ }}", "x".repeat(60)))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(d.path().join(format!("f{i}.rs")), body).unwrap();
    }
    let ctx = ctx_for_tests(d.path());
    let r = Registry::with_builtin();
    let o = r.execute(&ctx, "Grep", json!({"pattern": "fn sample_", "output_mode": "content"}));
    assert!(!o.is_error, "{}", o.text);
    assert_eq!(o.meta["pipelineCut"].is_object(), true, "the sample has to be cut by the pipeline: {:?}", o.meta.get("truncated"));
    let schema = schema_for("Grep").expect("Grep declares an output schema");
    crate::contract::validate(&schema, &o.meta)
        .unwrap_or_else(|v| panic!("a cut Grep result violates Grep's declared schema: {v:?}"));
}

/// WebFetch had no sample here, and its result never matched its own declared schema: five required
/// fields missing (finalUrl, statusText, durationMs, result, cacheHit) and eight undeclared ones
/// (reason, requested, upgradedFrom, chars, charsReturned, bytesReturned, timeoutMs, pipelineCut).
/// A green sweep could not have said so. This drives it for real with a fake client and a body over
/// the preview budget, so the artifact fields are on the meta too.
#[test]
fn a_webfetch_result_over_the_preview_validates_against_its_declared_schema() {
    struct Big;
    impl crate::web::HttpClient for Big {
        fn get(&self, url: &str, _max: usize) -> Result<crate::web::HttpResponse, String> {
            Ok(crate::web::HttpResponse {
                status: 200,
                final_url: url.to_string(),
                content_type: "text/plain".into(),
                body: vec![b'a'; 40_000],
                redirect_location: None,
            })
        }
    }
    let d = tempfile::tempdir().unwrap();
    let ctx = ctx_for_tests(d.path());
    let mut r = Registry::new();
    r.register(std::sync::Arc::new(crate::web::WebFetch { http: std::sync::Arc::new(Big), allow_private: true }));
    let o = r.execute(&ctx, "WebFetch", json!({"url": "https://example.invalid/big"}));
    assert!(!o.is_error, "{}", o.text);
    assert!(o.meta.get("artifactPath").is_some(), "the sample must be over the preview budget: {:?}", o.meta.get("artifactBytes"));
    let schema = schema_for("WebFetch").expect("WebFetch declares an output schema");
    crate::contract::validate(&schema, &o.meta)
        .unwrap_or_else(|v| panic!("WebFetch meta violates its own declared schema: {v:?}"));
}

/// Agent and Task cannot be driven without a provider, so what this pins is the schema itself: a
/// result carrying the artifact fields validates against every branch of the oneOf. Before this
/// patch each branch was additionalProperties:false with no artifact key, so the store's own
/// unconditional fields were forbidden by the tool's own contract.
#[test]
fn an_agent_result_carrying_artifact_fields_validates_against_every_branch() {
    for tool in ["Agent", "Task"] {
        let schema = schema_for(tool).expect("declares an output schema");
        let branches = schema
            .get("oneOf")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_else(|| vec![schema.clone()]);
        assert!(!branches.is_empty(), "{tool} has no branch to check");
        for (i, br) in branches.iter().enumerate() {
            let mut m = json!({});
            let props = br.get("properties").and_then(|v| v.as_object()).cloned().unwrap_or_default();
            for k in br.get("required").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let k = k.as_str().unwrap_or_default();
                m[k] = match props.get(k) {
                    Some(prop) => sample_value(prop),
                    None => json!("x"),
                };
            }
            m["artifactBytes"] = json!(40_000);
            m["artifactComplete"] = json!(true);
            m["artifactPath"] = json!(".reev/tool-results/s/agent-0001.txt");
            crate::contract::validate(br, &m)
                .unwrap_or_else(|v| panic!("{tool} branch {i} rejects the artifact fields: {v:?}\n{m}"));
        }
    }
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
    // A sample whose tool is not registered drives nothing, and a skip that reads as a pass is how a
    // green sweep stops meaning anything: the sample keeps its place, the tool it was written for
    // disappears, and the only sign is a line in a report nobody fails on. It is a failure now, with
    // the name in the message.
    let mut unregistered: Vec<String> = vec![];
    for (name, input) in samples() {
        if !registered.iter().any(|n| n == name) {
            unregistered.push(name.to_string());
            findings.push(format!("{name}: not registered in this crate, so this sample proves nothing"));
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
    assert!(
        unregistered.is_empty(),
        "these samples name tools that are not registered in this crate, so they drive nothing and prove nothing: {}",
        unregistered.join(", ")
    );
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
