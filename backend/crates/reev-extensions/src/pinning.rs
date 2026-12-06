//! MCP tool pinning: a sha256 of (name, description, input schema) is recorded when the user approves a server.
//! A tool that is new or whose hash changed stays disabled until re-approved (rug-pull defense).
use crate::mcp::write_text_atomic;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}};

fn canon(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<_> = m.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{}:{}", serde_json::to_string(k).unwrap(), canon(&m[*k]))).collect::<Vec<_>>().join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        o => o.to_string(),
    }
}

pub fn tool_hash(name: &str, description: &str, schema: &Value) -> String {
    let mut h = Sha256::new();
    h.update(canon(&json!({"name": name, "description": description, "schema": schema})).as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_of(t: &Value) -> (String, String) {
    let name = t["name"].as_str().unwrap_or("").to_string();
    let h = tool_hash(&name, t["description"].as_str().unwrap_or(""), t.get("inputSchema").unwrap_or(&Value::Null));
    (name, h)
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Status { Approved, New, Changed }

pub struct Pins { pub path: PathBuf }
impl Pins {
    pub fn new(dir: &Path) -> Self { Pins { path: dir.join("mcp-pins.json") } }
    fn load(&self) -> Map<String, Value> {
        fs::read_to_string(&self.path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    fn save(&self, m: &Map<String, Value>) -> std::io::Result<()> {
        if let Some(p) = self.path.parent() { fs::create_dir_all(p)?; }
        write_text_atomic(&self.path, &serde_json::to_string_pretty(m)?)
    }
    /// Status per tool (`tools` = [{name, description, inputSchema}]). A server with no pins has every tool New.
    pub fn check(&self, server: &str, tools: &[Value]) -> Vec<(String, Status)> {
        let all = self.load();
        let pinned = all.get(server).and_then(|v| v.get("tools")).and_then(|v| v.as_object());
        tools.iter().map(|t| {
            let (n, h) = hash_of(t);
            let st = match pinned.and_then(|p| p.get(&n)).and_then(|v| v.as_str()) {
                None => Status::New,
                Some(x) if x == h => Status::Approved,
                Some(_) => Status::Changed,
            };
            (n, st)
        }).collect()
    }
    /// Approve the given tool names (None = all) at their current hashes; other pins stay as they are.
    pub fn approve(&self, server: &str, tools: &[Value], only: Option<&[String]>) -> std::io::Result<usize> {
        let mut all = self.load();
        let entry = all.entry(server.to_string()).or_insert_with(|| json!({"tools": {}}));
        let mut n = 0;
        for t in tools {
            let (name, h) = hash_of(t);
            if only.map(|o| o.contains(&name)).unwrap_or(true) { entry["tools"][&name] = json!(h); n += 1; }
        }
        self.save(&all)?;
        Ok(n)
    }
    pub fn revoke(&self, server: &str) -> std::io::Result<bool> {
        let mut all = self.load();
        let had = all.remove(server).is_some();
        self.save(&all)?;
        Ok(had)
    }
    /// Only the tools that match their pin; everything else is withheld from the model.
    pub fn filter_approved(&self, server: &str, tools: &[Value]) -> Vec<Value> {
        let st = self.check(server, tools);
        tools.iter().zip(st).filter(|(_, (_, s))| *s == Status::Approved).map(|(t, _)| t.clone()).collect()
    }
}

// ---------------------------------------------------------------- live pin gate (device)
/// Live MCP pin state installed by a host that holds a running McpManager (the Android
/// in-process build). Lets host/mcp-pins/pending + approveLive answer from the manager's
/// own tool infos: the client never supplies schemas, so it cannot self-attest.
pub trait LivePins: Send + Sync {
    /// Currently withheld tools across all servers: {server, tool, status("new"|"changed"), description}.
    fn pending(&self) -> Vec<Value>;
    /// Approve pins for `server` from the manager's own tool infos (`names` = optional subset),
    /// then release the newly approved tools into the live tool registry.
    /// Returns {"approved": n, "registered": [tool names that went live]}.
    fn approve_live(&self, server: &str, names: Option<&[String]>) -> Result<Value, String>;
    /// Connect a configured server into the live manager and put only its approved tools on the model's
    /// surface (`/mcp connect`). Returns the server's status object, the same one `mcp/list` reports.
    /// A host that holds no live manager answers with an error instead of pretending it connected.
    fn connect_live(&self, _server: &str) -> Result<Value, String> {
        Err("this host has no live MCP manager".to_string())
    }
    /// Close a connected server and take its tools off the model's surface. `None` = the server was not
    /// connected, which the caller reports as "not connected" rather than as an error.
    fn disconnect_live(&self, _server: &str) -> Result<Option<Value>, String> {
        Err("this host has no live MCP manager".to_string())
    }
    /// Status of every configured server, keyed by name, in the shape `mcp/list` reports: what `/mcp list`
    /// prints. `None` = this host cannot say, and the command answers that instead of an empty list that
    /// looks like "no servers configured".
    fn list_statuses(&self) -> Option<Value> {
        None
    }
}

static LIVE: std::sync::RwLock<Option<std::sync::Arc<dyn LivePins>>> = std::sync::RwLock::new(None);

/// Install the live pin gate (once, by the host that owns the McpManager).
pub fn set_live(live: std::sync::Arc<dyn LivePins>) {
    *LIVE.write().unwrap_or_else(|e| e.into_inner()) = Some(live);
}

/// The installed live pin gate, if this build holds a running McpManager.
pub fn live() -> Option<std::sync::Arc<dyn LivePins>> {
    LIVE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Test hook: remove the installed live gate so one test cannot leak into another.
#[doc(hidden)]
pub fn clear_live() {
    *LIVE.write().unwrap_or_else(|e| e.into_inner()) = None;
}
