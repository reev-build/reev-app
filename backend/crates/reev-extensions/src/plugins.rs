//! Installed plugin roots. Mirrors installedPluginRoots.ts.
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct InstalledPlugin {
    pub id: String,
    pub marketplace: String,
    pub root: PathBuf,
    pub default_enabled: bool,
}

pub fn read_installed(storage_root: &Path) -> Vec<InstalledPlugin> {
    let Ok(raw) = fs::read_to_string(storage_root.join("installed_plugins.json")) else {
        return vec![];
    };
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return vec![];
    };
    let Some(items) = v.get("plugins").and_then(|p| p.as_array()) else {
        return vec![];
    };
    items
        .iter()
        .filter(|i| i.get("enabled") != Some(&Value::Bool(false)))
        .filter_map(|i| {
            let g = |k: &str| {
                i.get(k)
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            };
            let (id, mk, ip) = (g("id"), g("marketplace"), g("installPath"));
            (!id.is_empty() && !mk.is_empty() && !ip.is_empty() && Path::new(&ip).is_absolute())
                .then(|| InstalledPlugin {
                    id,
                    marketplace: mk,
                    root: PathBuf::from(ip),
                    default_enabled: false,
                })
        })
        .collect()
}

/// Skill roots contributed by installed plugins (`<root>/skills`), scope "plugin".
pub fn plugin_skill_roots(plugins: &[InstalledPlugin]) -> Vec<(String, PathBuf)> {
    plugins
        .iter()
        .map(|p| ("plugin".to_string(), p.root.join("skills")))
        .collect()
}
pub fn plugin_agent_roots(plugins: &[InstalledPlugin]) -> Vec<PathBuf> {
    plugins.iter().map(|p| p.root.join("agents")).collect()
}
