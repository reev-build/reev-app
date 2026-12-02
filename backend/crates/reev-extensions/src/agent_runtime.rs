//! CLI agent runtime state the hub has to know about: restart generation and the runtime's registered slash commands.
//! The supervisor/bridge (integrator) feeds it: `host/agent-runtime/notifyRestarted` when the CLI process is
//! (re)started, `host/agent-runtime/setCommandCatalog` with the commands the runtime advertises. Both are in-memory
//! only (a runtime restart invalidates its catalog). Clients get broadcasts to invalidate caches.
use serde_json::{json, Value};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Mutex, OnceLock}};

pub const MAX_COMMANDS: usize = 500;
pub const RESTART_CHANNEL: &str = "state:agent-runtime-restarted";
pub const COMMANDS_CHANNEL: &str = "state:runtime-commands";

#[derive(Default, Clone)]
struct State { generation: u64, restarted_at: Option<i64>, commands: Vec<Value> }

fn store() -> &'static Mutex<HashMap<PathBuf, State>> {
    static S: OnceLock<Mutex<HashMap<PathBuf, State>>> = OnceLock::new();
    S.get_or_init(Default::default)
}
fn with<R>(home: &Path, f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = store().lock().unwrap_or_else(|e| e.into_inner());
    f(g.entry(home.to_path_buf()).or_default())
}

pub fn generation(home: &Path) -> u64 { with(home, |s| s.generation) }
pub fn status(home: &Path) -> Value { with(home, |s| json!({"generation": s.generation, "restartedAt": s.restarted_at, "commandCount": s.commands.len()})) }

/// Records a restart (bumps the generation, drops the stale catalog). Returns the broadcast payload.
pub fn notify_restarted(home: &Path, now_ms: i64) -> Value {
    with(home, |s| { s.generation += 1; s.restarted_at = Some(now_ms); s.commands.clear(); json!({"generation": s.generation, "restartedAt": now_ms}) })
}

/// Normalises what the runtime advertises: name (no spaces, <=100 chars), description, optional argumentHint.
pub fn set_catalog(home: &Path, raw: &[Value]) -> usize {
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for c in raw {
        let name = c.get("name").and_then(|n| n.as_str()).unwrap_or("").trim().trim_start_matches('/').to_string();
        if name.is_empty() || name.len() > 100 || name.chars().any(|ch| ch.is_whitespace() || ch.is_control()) || !seen.insert(name.to_lowercase()) { continue }
        let t = |k: &str, max: usize| c.get(k).and_then(|v| v.as_str()).map(|s| s.chars().take(max).collect::<String>()).unwrap_or_default();
        out.push(json!({"name": name, "description": t("description", 500), "argumentHint": t("argumentHint", 100), "enabled": true}));
        if out.len() >= MAX_COMMANDS { break }
    }
    let n = out.len();
    with(home, |s| s.commands = out);
    n
}

pub fn catalog(home: &Path) -> Vec<Value> { with(home, |s| s.commands.clone()) }
