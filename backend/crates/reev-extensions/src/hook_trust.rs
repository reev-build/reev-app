//! Workspace hook trust. Repo-supplied hooks never run until the user trusts their exact declaration.
//! Store: `workspace-hook-trust-v1.json` (schemaVersion 1, unique (workspaceIdentity, digest)); any invalid file fails closed.
use crate::{hooks, mcp::write_text_atomic};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}};

pub fn store_path(storage: &Path) -> PathBuf { storage.join("v2").join("workspace-hook-trust-v1.json") }

fn canon(v: &Value) -> String {
    match v {
        Value::Object(m) => { let mut k: Vec<_> = m.keys().collect(); k.sort(); format!("{{{}}}", k.iter().map(|k| format!("{}:{}", serde_json::to_string(k).unwrap(), canon(&m[*k]))).collect::<Vec<_>>().join(",")) }
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        o => o.to_string(),
    }
}
fn sha(s: &str) -> String { Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }

/// Digest over everything that decides what the hook does. Editing the command, args, url, matcher, event... changes it.
pub fn declaration_digest(h: &Value) -> String {
    let mut o = serde_json::Map::new();
    for k in ["event", "matcher", "type", "command", "args", "shell", "async", "url", "headers", "prompt", "builtin", "params"] {
        if let Some(v) = h.get(k) { o.insert(k.into(), v.clone()); }
    }
    sha(&canon(&Value::Object(o)))
}

/// sha256 over the sorted declaration digests joined by "\n" (same as reev-protocol `hook_bundle_digest`).
pub fn bundle_digest(hooks: &[Value]) -> String {
    let mut d: Vec<&str> = hooks.iter().filter_map(|h| h["hookDeclarationDigest"].as_str()).collect();
    d.sort_unstable();
    sha(&d.join("\n"))
}

pub fn workspace_identity(ws: &Path) -> String { fs::canonicalize(ws).unwrap_or_else(|_| ws.to_path_buf()).to_string_lossy().to_string() }

fn is_sha(s: &str) -> bool { s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }

/// None = store invalid (fail closed). Missing file = empty store.
fn read_store(storage: &Path) -> Option<Vec<Value>> {
    let Ok(t) = fs::read_to_string(store_path(storage)) else { return Some(vec![]) };
    let v: Value = serde_json::from_str(&t).ok()?;
    let o = v.as_object()?;
    if o.len() != 2 || o.get("schemaVersion") != Some(&json!(1)) { return None }
    let recs = o.get("records")?.as_array()?;
    let mut seen = std::collections::HashSet::new();
    for r in recs {
        let r = r.as_object()?;
        if r.get("workspaceIdentity")?.as_str()?.trim().is_empty() || !is_sha(r.get("hookDeclarationDigest")?.as_str()?) { return None }
        if r.get("digestAlgorithm")? != "sha256" || r.get("decision")? != "trusted" { return None }
        if !seen.insert((r["workspaceIdentity"].as_str()?.to_string(), r["hookDeclarationDigest"].as_str()?.to_string())) { return None }
    }
    Some(recs.clone())
}

fn write_store(storage: &Path, recs: &[Value]) -> std::io::Result<()> {
    let p = store_path(storage);
    fs::create_dir_all(p.parent().unwrap())?;
    write_text_atomic(&p, &serde_json::to_string_pretty(&json!({"schemaVersion": 1, "records": recs}))?)
}

/// Hooks declared by the workspace (`.zcode/settings.json`, `.claude/settings.json`, `.claude/settings.local.json`).
pub fn discover(ws: &Path) -> Vec<Value> {
    let mut out = vec![];
    for (i, rel) in [".zcode/settings.json", ".claude/settings.json", ".claude/settings.local.json"].iter().enumerate() {
        let p = ws.join(rel);
        let Some(cfg) = fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        for mut h in hooks::from_legacy(&cfg, "workspace", "workspace") {
            h["sourcePath"] = json!(p.to_string_lossy());
            h["sourceFileIndex"] = json!(i);
            h["hookDeclarationDigest"] = json!(declaration_digest(&h));
            out.push(h);
        }
    }
    out
}

/// Each discovered hook plus `trustState`: "trusted" | "untrusted" | "storeInvalid". Only "trusted" may run.
pub fn status(storage: &Path, ws: &Path) -> Vec<Value> {
    let id = workspace_identity(ws);
    let store = read_store(storage);
    discover(ws).into_iter().map(|mut h| {
        let d = h["hookDeclarationDigest"].as_str().unwrap().to_string();
        h["trustState"] = json!(match &store {
            None => "storeInvalid",
            Some(r) if r.iter().any(|x| x["workspaceIdentity"] == id.as_str() && x["hookDeclarationDigest"] == d.as_str()) => "trusted",
            _ => "untrusted",
        });
        h
    }).collect()
}

/// Hooks that may execute for this workspace.
pub fn runnable(storage: &Path, ws: &Path) -> Vec<Value> {
    status(storage, ws).into_iter().filter(|h| h["trustState"] == "trusted" && h["enabled"] != false).collect()
}

/// Trust the exact declaration with this digest (must currently be discovered in the workspace).
pub fn grant(storage: &Path, ws: &Path, digest: &str, now_iso: &str) -> Result<(), String> {
    let h = discover(ws).into_iter().find(|h| h["hookDeclarationDigest"] == digest).ok_or("no such hook declaration in this workspace")?;
    let mut recs = read_store(storage).ok_or("trust store is invalid; refusing to modify it")?;
    let id = workspace_identity(ws);
    if recs.iter().any(|x| x["workspaceIdentity"] == id.as_str() && x["hookDeclarationDigest"] == digest) { return Ok(()) }
    recs.push(json!({
        "workspaceIdentity": id, "hookDeclarationDigest": digest, "digestAlgorithm": "sha256", "decision": "trusted", "grantedAt": now_iso,
        "eventAtGrant": h["event"], "displayCommandAtGrant": if h["command"].as_str().unwrap_or("").is_empty() { h["url"].as_str().or(h["builtin"].as_str()).unwrap_or("hook").to_string() } else { h["command"].as_str().unwrap().to_string() },
        "sourcePathAtGrant": h["sourcePath"], "matcherAtGrant": h.get("matcher").cloned().unwrap_or(Value::Null),
    }));
    write_store(storage, &recs).map_err(|e| e.to_string())
}

pub fn revoke(storage: &Path, ws: &Path, digest: &str) -> Result<bool, String> {
    let mut recs = read_store(storage).ok_or("trust store is invalid; refusing to modify it")?;
    let id = workspace_identity(ws);
    let n = recs.len();
    recs.retain(|x| !(x["workspaceIdentity"] == id.as_str() && x["hookDeclarationDigest"] == digest));
    let changed = recs.len() != n;
    if changed { write_store(storage, &recs).map_err(|e| e.to_string())?; }
    Ok(changed)
}
