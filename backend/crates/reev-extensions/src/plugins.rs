//! Installed plugin roots. Mirrors installedPluginRoots.ts.
use serde_json::{json, Value};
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
    // The original does not consult a record-level `enabled` flag; enablement is
    // resolved from the CLI config (`enabledPlugins` / `suppressedBuiltins`).
    // The hub's own registry records carry `enabled`; we surface it as the
    // candidate's defaultEnabled so both conventions resolve correctly.
    items
        .iter()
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
                    default_enabled: i.get("enabled") == Some(&Value::Bool(true)),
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

// ---------------------------------------------------------------------------
// Plugin config + root resolution. Mirrors readPluginConfigFromConfig /
// resolvePluginStorageRoot / resolveConfigPath (skillsService.ts,
// commandsService.ts), plugins/officialPluginCache.ts and the enabled-record
// resolution in subagentsService.ts. One canonical resolver: the original
// skills/commands scan kept every version dir (lexical asc, dedupe kept the
// lowest version); the subagents scan kept the numeric-latest. We keep the
// numeric-desc/latest-first order for all three, matching the CLI fallback.

pub const OFFICIAL_MARKETPLACE: &str = "zcode-plugins-official";
pub const INLINE_MARKETPLACE: &str = "inline";
// The default-enabled set used to be a hand-kept list here, copied from the
// reference's stale `DEFAULT_ENABLED_OFFICIAL_PLUGIN_IDS` (@zcode/shared). It
// named `document-skills`, which the reference split into documents/pdf/
// presentations/spreadsheets, so four default-on plugins were off and one id
// named nothing. It is now derived from the definitions in `plugins_seed`,
// which is also what seeds the trees.
const MANIFEST_PATHS: [&str; 3] = [
    ".zcode-plugin/plugin.json",
    ".claude-plugin/plugin.json",
    ".codex-plugin/plugin.json",
];

#[derive(Debug, Clone)]
pub struct PluginConfig {
    pub dirs: Vec<String>,
    pub enabled: bool,
    pub enabled_plugins: Vec<(String, bool)>,
    pub storage_dir: String,
    pub suppressed_builtins: Vec<String>,
}
impl PluginConfig {
    pub fn enabled_plugin(&self, id: &str) -> Option<bool> {
        self.enabled_plugins.iter().find(|(k, _)| k == id).map(|(_, v)| *v)
    }
    pub fn suppressed(&self, id: &str) -> bool {
        self.suppressed_builtins.iter().any(|s| s == id)
    }
}

/// `~/.zcode/cli/config.json` → PluginConfigSummary. Unreadable/invalid → defaults (enabled).
pub fn read_plugin_config(home: &Path) -> PluginConfig {
    let v = fs::read_to_string(home.join(".zcode").join("cli").join("config.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .unwrap_or(Value::Null);
    let plugins = v.get("plugins").filter(|p| p.is_object()).cloned().unwrap_or(json!({}));
    let strs = |k: &str| {
        plugins.get(k).and_then(|a| a.as_array()).map(|a| {
            a.iter().filter_map(|x| x.as_str().map(String::from)).collect()
        }).unwrap_or_default()
    };
    let enabled_plugins = plugins.get("enabledPlugins").and_then(|e| e.as_object()).map(|e| {
        e.iter().filter_map(|(k, v)| v.as_bool().map(|b| (k.clone(), b))).collect()
    }).unwrap_or_default();
    let storage_dir = v.get("storage").and_then(|s| s.get("dir")).and_then(|d| d.as_str())
        .filter(|d| !d.trim().is_empty()).unwrap_or("~/.zcode").to_string();
    PluginConfig {
        dirs: strs("dirs"),
        enabled: plugins.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true),
        enabled_plugins,
        storage_dir,
        suppressed_builtins: strs("suppressedBuiltins"),
    }
}

/// `~/`-expansion + absolutize against cwd, mirroring resolveConfigPath.
pub fn resolve_config_path(home: &Path, p: &str) -> PathBuf {
    let exp = p.strip_prefix("~/").map(|r| home.join(r)).unwrap_or_else(|| PathBuf::from(p));
    if exp.is_absolute() {
        exp
    } else {
        std::env::current_dir().map(|c| c.join(&exp)).unwrap_or(exp)
    }
}

/// `<storage>/cli` (unless it already ends in `cli`) + `/plugins`.
pub fn resolve_plugin_storage_root(home: &Path, storage_dir: &str) -> PathBuf {
    let root = resolve_config_path(home, storage_dir);
    let cli = if root.file_name().map(|n| n == "cli").unwrap_or(false) { root } else { root.join("cli") };
    cli.join("plugins")
}

pub struct OfficialCacheRoot {
    pub name: String,
    /// Numeric-aware descending; first is the latest usable version dir.
    pub version_roots: Vec<PathBuf>,
}
fn is_transient_cache_entry(name: &str) -> bool {
    name.contains(".backup") || name.contains(".seed-lock") || name.contains(".tmp-")
}
fn numeric_desc(a: &str, b: &str) -> std::cmp::Ordering {
    // Split into digit / non-digit runs and compare numerically within digit runs (desc).
    let runs = |s: &str| -> Vec<(bool, String)> {
        let mut out = vec![];
        let mut cur = String::new();
        let mut digit = None;
        for ch in s.chars() {
            let d = ch.is_ascii_digit();
            if Some(d) == digit {
                cur.push(ch);
            } else {
                if !cur.is_empty() {
                    out.push((digit.unwrap(), std::mem::take(&mut cur)));
                }
                digit = Some(d);
                cur.push(ch);
            }
        }
        if !cur.is_empty() {
            out.push((digit.unwrap(), cur));
        }
        out
    };
    let (ra, rb) = (runs(a), runs(b));
    for i in 0..ra.len().max(rb.len()) {
        match (ra.get(i), rb.get(i)) {
            (Some((da, xa)), Some((db, xb))) => {
                let ord = if *da && *db {
                    xb.trim_start_matches('0').len().cmp(&xa.trim_start_matches('0').len())
                        .then_with(|| xb.trim_start_matches('0').cmp(xa.trim_start_matches('0')))
                } else {
                    xb.cmp(xa)
                };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(_), None) => return std::cmp::Ordering::Less,
            (None, Some(_)) => return std::cmp::Ordering::Greater,
            _ => {}
        }
    }
    std::cmp::Ordering::Equal
}
/// Scan `<pluginStorage>/cache/zcode-plugins-official/<name>/<version>/`.
/// Mirrors scanOfficialPluginCacheRoots (plugins/officialPluginCache.ts).
pub fn scan_official_plugin_cache_roots(plugin_storage_root: &Path) -> Vec<OfficialCacheRoot> {
    let cache_root = plugin_storage_root.join("cache").join(OFFICIAL_MARKETPLACE);
    let Ok(entries) = fs::read_dir(&cache_root) else {
        return vec![];
    };
    let mut roots: Vec<OfficialCacheRoot> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let versions: Vec<PathBuf> = fs::read_dir(e.path()).ok()?.flatten()
                .filter(|v| v.path().is_dir() && !is_transient_cache_entry(&v.file_name().to_string_lossy()))
                .map(|v| v.path())
                .collect();
            let mut names: Vec<(String, PathBuf)> = versions
                .into_iter()
                .map(|p| (p.file_name().unwrap().to_string_lossy().to_string(), p))
                .collect();
            names.sort_by(|a, b| numeric_desc(&a.0, &b.0));
            (!names.is_empty()).then(|| OfficialCacheRoot {
                name: e.file_name().to_string_lossy().to_string(),
                version_roots: names.into_iter().map(|(_, p)| p).collect(),
            })
        })
        .collect();
    roots.sort_by(|a, b| a.name.cmp(&b.name));
    roots
}

/// First existing of `.zcode-plugin/plugin.json`, `.claude-plugin/plugin.json`,
/// `.codex-plugin/plugin.json`; name must match /^[a-z0-9][a-z0-9._-]{0,127}$/.
pub fn read_plugin_manifest(root: &Path) -> Option<Value> {
    for rel in MANIFEST_PATHS {
        let p = root.join(rel);
        if !p.exists() {
            continue;
        }
        let v = serde_json::from_str::<Value>(&fs::read_to_string(&p).ok()?).ok()?;
        if !v.is_object() {
            return None;
        }
        let name = v.get("name").and_then(|n| n.as_str())?.trim();
        let ok = !name.is_empty() && name.len() <= 128
            && name.chars().next().map(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).unwrap_or(false)
            && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '-');
        return ok.then(|| v.clone());
    }
    None
}

pub fn parse_path_list(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    }
}

fn normalize_path(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}
/// Resolve `raw` inside `root`; absolute paths and escapes are rejected.
pub fn resolve_inside(root: &Path, raw: &str) -> Option<PathBuf> {
    if Path::new(raw).is_absolute() {
        return None;
    }
    let root_n = normalize_path(root);
    let resolved = normalize_path(&root.join(raw));
    (resolved == root_n || resolved.starts_with(&root_n)).then_some(resolved)
}

pub struct PluginRootCandidate {
    pub default_enabled: bool,
    pub marketplace: String,
    pub root: PathBuf,
}

/// Plugin storage root for discovery. Hub layout: `~/.zcode/plugins`
/// (installed_plugins.json, cache/). A custom `storage.dir` in the CLI config
/// follows the original cli-nesting rule (resolvePluginStorageRoot).
pub fn plugin_storage_root(home: &Path, config: &PluginConfig) -> PathBuf {
    if config.storage_dir == "~/.zcode" {
        home.join(".zcode").join("plugins")
    } else {
        resolve_plugin_storage_root(home, &config.storage_dir)
    }
}

/// inline dirs (defaultEnabled) + official cache version roots + installed records.
pub fn plugin_root_candidates(home: &Path, config: &PluginConfig) -> Vec<PluginRootCandidate> {
    let storage_root = plugin_storage_root(home, config);
    let mut out: Vec<PluginRootCandidate> = config.dirs.iter().map(|d| PluginRootCandidate {
        default_enabled: true,
        marketplace: INLINE_MARKETPLACE.into(),
        root: resolve_config_path(home, d),
    }).collect();
    for c in scan_official_plugin_cache_roots(&storage_root) {
        for vr in c.version_roots {
            out.push(PluginRootCandidate { default_enabled: false, marketplace: OFFICIAL_MARKETPLACE.into(), root: vr });
        }
    }
    for p in read_installed(&storage_root) {
        out.push(PluginRootCandidate { default_enabled: p.default_enabled, marketplace: p.marketplace, root: p.root });
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginRoot {
    pub plugin_id: String,
    pub name: String,
    pub marketplace: String,
    pub root: PathBuf,
}

/// Enabled plugin roots: manifest read, suppressedBuiltins skip, plugin-id dedupe,
/// enabled = config.enabledPlugins[id] ?? (defaultEnabled || DEFAULT_ENABLED contains id).
/// `config.enabled == false` disables the whole plugin surface.
pub fn enabled_plugin_roots(home: &Path, config: &PluginConfig) -> Vec<PluginRoot> {
    plugin_roots_with_enabled(home, config).into_iter().filter(|(_, on)| *on).map(|(r, _)| r).collect()
}

/// Every resolvable plugin root with its enablement, disabled ones included.
///
/// This is the single resolver behind both the roots the engine loads and the catalog the page and the
/// model's plugin reference surface read: if the two ever disagreed, a plugin could be listed as on
/// while the engine never saw it, which is the exact class of defect the skills switch had.
pub fn plugin_roots_with_enabled(home: &Path, config: &PluginConfig) -> Vec<(PluginRoot, bool)> {
    if !config.enabled {
        return vec![];
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for cand in plugin_root_candidates(home, config) {
        let Some(m) = read_plugin_manifest(&cand.root) else { continue };
        let name = m.get("name").and_then(|n| n.as_str()).unwrap().trim().to_string();
        let id = format!("{name}@{}", cand.marketplace);
        if cand.marketplace == OFFICIAL_MARKETPLACE && config.suppressed(&id) {
            continue;
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        let enabled = config.enabled_plugin(&id)
            .unwrap_or(cand.default_enabled || crate::plugins_seed::is_default_enabled(&id));
        out.push((PluginRoot { plugin_id: id, name, marketplace: cand.marketplace, root: cand.root }, enabled));
    }
    out
}

impl PluginRoot {
    /// A root carrying no identity, for a caller that has a path and needs the same root resolution
    /// the runtime uses. `component_groups` reads the plugin root through this so the card and the
    /// runtime cannot resolve different directories; the id and name stay empty rather than invented,
    /// because nothing on that path uses them.
    pub fn at(root: &Path) -> PluginRoot {
        PluginRoot {
            plugin_id: String::new(),
            name: String::new(),
            marketplace: String::new(),
            root: root.to_path_buf(),
        }
    }

    /// Skill roots from the manifest `skills` list; `<root>/skills` only when the field is absent.
    pub fn skill_roots(&self) -> Vec<PathBuf> {
        let m = read_plugin_manifest(&self.root);
        let listed = parse_path_list(m.as_ref().and_then(|m| m.get("skills")));
        let mut roots: Vec<PathBuf> = listed.iter().filter_map(|r| resolve_inside(&self.root, r)).collect();
        if roots.is_empty() && m.as_ref().and_then(|m| m.get("skills")).is_none() {
            let d = self.root.join("skills");
            if d.is_dir() {
                roots.push(d);
            }
        }
        roots
    }
    /// Command roots from the manifest `commands` list; `<root>/commands` only when the field is
    /// absent - the same fallback shape as `skill_roots`, which is how the reference resolves both
    /// (resolvePluginCommandRoots, packages/services/src/commands/commandsService.ts:330-347: `roots.length === 0 && manifest.commands
    /// === undefined`). Declared-and-resolving-to-nothing gets no fallback, so a plugin cannot silence
    /// its conventional directory by declaring an empty list.
    pub fn command_roots(&self) -> Vec<PathBuf> {
        let m = read_plugin_manifest(&self.root);
        let listed = parse_path_list(m.as_ref().and_then(|m| m.get("commands")));
        let mut roots: Vec<PathBuf> = listed.iter().filter_map(|r| resolve_inside(&self.root, r)).collect();
        if roots.is_empty() && m.as_ref().and_then(|m| m.get("commands")).is_none() {
            let d = self.root.join("commands");
            if d.is_dir() {
                roots.push(d);
            }
        }
        roots
    }
    /// Agent roots: `<root>/agents` always, plus the manifest `agents` list.
    pub fn agent_roots(&self) -> Vec<PathBuf> {
        let m = read_plugin_manifest(&self.root);
        let mut roots = vec![];
        let mut push = |r: &str| {
            if let Some(p) = resolve_inside(&self.root, r) {
                if !roots.contains(&p) {
                    roots.push(p);
                }
            }
        };
        push("agents");
        for r in parse_path_list(m.as_ref().and_then(|m| m.get("agents"))) {
            push(&r);
        }
        roots
    }
}
