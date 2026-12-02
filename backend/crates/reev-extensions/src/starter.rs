//! Starter catalog of MCP servers and skill/plugin sources. Nothing is installed or enabled by default.
//! Installing needs an explicit approval flag and a pin (version or commit) supplied by the approver:
//! the catalog never invents versions. Serena (GPL-3.0) is intentionally absent.
use crate::mcp;
use serde_json::{json, Value};
use std::path::Path;

pub struct Entry {
    pub id: &'static str,
    pub kind: &'static str, // "mcp" | "skills"
    pub title: &'static str,
    pub source: &'static str,
    pub license: &'static str,
    pub license_verified: bool,
    pub tier: &'static str, // "default" | "add-on"
    pub note: &'static str,
    /// MCP server config template; `url` entries run remotely, `command` entries need the hub runtime.
    pub config: Option<&'static str>,
}

pub const ENTRIES: &[Entry] = &[
    Entry { id: "github", kind: "mcp", title: "GitHub MCP", source: "github/github-mcp-server", license: "MIT", license_verified: true, tier: "default",
        note: "Remote HTTP, read-only endpoint by default (/mcp/readonly; full /mcp/ is opt-in). Bearer token only via vault reference ${vault:github-mcp-token}; never stored in the config.", config: Some(r#"{"type":"http","url":"https://api.githubcopilot.com/mcp/readonly","headers":{"Authorization":"Bearer ${vault:github-mcp-token}"}}"#) },
    Entry { id: "context7", kind: "mcp", title: "Context7 docs", source: "upstash/context7", license: "MIT", license_verified: true, tier: "default",
        note: "Remote HTTP, library docs lookup. API key only via vault reference ${vault:context7-api-key}.", config: Some(r#"{"type":"http","url":"https://mcp.context7.com/mcp","headers":{"Authorization":"Bearer ${vault:context7-api-key}"}}"#) },
    Entry { id: "playwright", kind: "mcp", title: "Playwright MCP", source: "microsoft/playwright-mcp", license: "unverified", license_verified: false, tier: "add-on",
        note: "Hub-run only (needs a runtime and browser). Add-on; verify license before install.", config: Some(r#"{"command":"hub-run:playwright-mcp"}"#) },
    Entry { id: "chrome-devtools", kind: "mcp", title: "Chrome DevTools MCP", source: "ChromeDevTools/chrome-devtools-mcp", license: "unverified", license_verified: false, tier: "add-on",
        note: "Hub-run only. Alternative to Playwright.", config: Some(r#"{"command":"hub-run:chrome-devtools-mcp"}"#) },
    Entry { id: "mcp-toolbox", kind: "mcp", title: "MCP Toolbox for Databases", source: "googleapis/genai-toolbox", license: "unverified", license_verified: false, tier: "default",
        note: "Read-only by default; point it at a hub-run or remote endpoint.", config: Some(r#"{"command":"hub-run:toolbox","args":["--read-only"]}"#) },
    Entry { id: "android-mcp", kind: "mcp", title: "Android-MCP", source: "CursorTouch/Android-MCP", license: "unverified", license_verified: false, tier: "add-on",
        note: "Hub-run only. Add-on; verify license before install.", config: Some(r#"{"command":"hub-run:android-mcp"}"#) },
    Entry { id: "anthropic-skills", kind: "skills", title: "anthropics/skills", source: "anthropics/skills", license: "Apache-2.0 for most; check each skill's LICENSE", license_verified: false, tier: "default",
        note: "Agent Skills format (SKILL.md). Instruction-only skills by default; script skills need the hub runtime.", config: None },
    Entry { id: "superpowers", kind: "skills", title: "obra/superpowers", source: "obra/superpowers", license: "MIT", license_verified: true, tier: "default",
        note: "Instruction-only skills. Review hooks and MCP entries before install.", config: None },
    Entry { id: "claude-plugins-official", kind: "skills", title: "claude-plugins-official (discovery)", source: "anthropics/claude-plugins-official", license: "per plugin", license_verified: false, tier: "add-on",
        note: "Discovery source only: .claude-plugin/plugin.json + marketplace.json. License is per plugin.", config: None },
];

fn state_path(storage: &Path) -> std::path::PathBuf { storage.join("v2").join("starter-installed.json") }
fn read_state(storage: &Path) -> serde_json::Map<String, Value> {
    std::fs::read_to_string(state_path(storage)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn list(storage: &Path) -> Vec<Value> {
    let st = read_state(storage);
    ENTRIES.iter().map(|e| json!({
        "id": e.id, "kind": e.kind, "title": e.title, "source": e.source, "license": e.license,
        "licenseVerified": e.license_verified, "tier": e.tier, "note": e.note,
        "config": e.config.and_then(|c| serde_json::from_str::<Value>(c).ok()),
        "installed": st.get(e.id).cloned().unwrap_or(Value::Null),
    })).collect()
}

/// Install an MCP entry as a DISABLED server. Requires `approved == true` and a non-empty pin.
pub fn install_mcp(home: &Path, storage: &Path, id: &str, pin: &str, approved: bool) -> Result<Value, String> {
    if !approved { return Err("approval required".into()) }
    if pin.trim().is_empty() { return Err("a pin (version or commit) is required".into()) }
    let e = ENTRIES.iter().find(|e| e.id == id && e.kind == "mcp").ok_or_else(|| format!("unknown mcp entry {id}"))?;
    let cfg: Value = serde_json::from_str(e.config.ok_or("no config")?).map_err(|x| x.to_string())?;
    if cfg.get("command").and_then(|c| c.as_str()).map(|c| c.starts_with("hub-run:")).unwrap_or(false) && !e.license_verified {
        // allowed, but surfaced so the approver sees it
    }
    mcp::save(home, None, "upsert", e.id, Some(&cfg), None)?;
    mcp::save(home, None, "set-enabled", e.id, None, Some(false))?;
    let mut st = read_state(storage);
    st.insert(e.id.to_string(), json!({"pin": pin, "enabled": false, "licenseVerified": e.license_verified}));
    let p = state_path(storage);
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|x| x.to_string())?;
    mcp::write_text_atomic(&p, &serde_json::to_string_pretty(&st).unwrap()).map_err(|x| x.to_string())?;
    Ok(json!({"id": e.id, "enabled": false, "pin": pin}))
}
