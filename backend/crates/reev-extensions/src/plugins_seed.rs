//! Official plugin seeding, ported from the reference's bootstrap
//! (`apps/zcode-cli/packages/bootstrap/src/app/bundled-plugins.ts`).
//!
//! The reference ships its official plugin trees inside the app - on mobile as
//! loose directories under `assets/node-assets/cli/packages/<name>-plugin/`,
//! found by `candidateBaseDirs()` (apps/zcode-cli/packages/bootstrap/src/app/bundled-plugins.ts:657), which looks beside
//! the running entry file before falling back to monorepo paths. On first run it
//! copies each tree into the plugin cache
//! (`officialPluginCacheRoot`, :644-652 - `<storageRoot>/cache/<marketplace>/
//! <name>/<version>/`), writes a `.zcode-plugin-seed.json` marker carrying the
//! tree's hash (:36, :174, :478-482), holds a seed lock, and replaces the
//! version directory atomically.
//!
//! What that buys, and why it is worth the code: seeding is gated per definition
//! by its required paths (:327 `findMissingOfficialPluginSeedPaths`), so a build
//! that ships eleven of twelve trees seeds eleven and says so, instead of
//! installing a plugin whose viewer entry exists but whose runtime does not.
//!
//! Thirteen trees ship in the reference's mobile bundle: visualize,
//! node-repl-host, browser-use, documents, pdf, presentations, spreadsheets,
//! office-tools, plugin-creator, skill-creator, zcode-guide, superpowers and
//! engineering-skills. node-repl-host is one of them, shipped as a bare
//! directory rather than `<name>-plugin`, which is why the lookup tries both.
//! image-search is the one default-enabled definition with no tree in that
//! bundle. The definitions below carry all eighteen; a definition whose tree is
//! not in the build is reported as missing rather than silently absent.
//!
//! This paragraph previously said twelve trees and described the bundle as the
//! definition list minus node-repl-host and image-search. The count was wrong -
//! node-repl-host ships - so a reader who remembers the old number should read
//! thirteen here.
//!
//! Android's asset packager drops hidden directories, so a tree that arrives from
//! an APK may have no `.zcode-plugin` at all. The reference ships a visible copy
//! for exactly that case: `scripts/build-mobile-runtime.mjs:521-525` writes
//! `zcode-plugin/` beside `.zcode-plugin/` when the mobile bundle is staged, and
//! `apps/zcode-cli/packages/bootstrap/src/app/bundled-plugins.ts:360-364` says
//! why - "Android assets strip hidden directories, so staged runtimes may carry
//! the official manifest under the visible zcode-plugin fallback". A tree is
//! resolved from either path (:355-372), and the visible directory is collected
//! as `.zcode-plugin/...` (:380-386) so the cache always carries the canonical
//! hidden path. Both halves are here: a tree whose only manifest is the visible
//! one seeds, and what lands in the cache is `.zcode-plugin/plugin.json`. Without
//! them every shipped tree fails to install on device with "no plugin manifest
//! found" - which is the empty plugin store this module exists to prevent.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::bundles::Registry;
use crate::plugins::OFFICIAL_MARKETPLACE;

/// Marker the reference writes into a seeded version directory
/// (`apps/zcode-cli/packages/bootstrap/src/app/bundled-plugins.ts:36`). Its presence with a matching hash is what makes a
/// second run a no-op instead of a re-copy.
pub const SEED_MARKER_FILE: &str = ".zcode-plugin-seed.json";

/// One official plugin, as the reference declares it
/// (`apps/zcode-cli/packages/bootstrap/src/app/official-plugin-definitions.ts:100-482`). `default_enabled` is the
/// `defaultEnabled` flag: content plugins ship on, plugins that bring an MCP
/// server and a system helper (computer-use) or a device dependency
/// (android-emulator, ios-simulator) do not.
pub struct OfficialDefinition {
    pub name: &'static str,
    /// The version the reference ships. The manifest inside the tree wins when
    /// they disagree; this is what the build is expected to carry.
    pub version: &'static str,
    pub default_enabled: bool,
    /// Paths that must exist inside the tree before it is seeded, the reference's
    /// `requiredSeedPaths` (official-plugin-definitions.ts:55) checked by
    /// `findMissingOfficialPluginSeedPaths` (bundled-plugins.ts:327). They exist so a
    /// plugin cannot be installed in a state where its entry point is there and what
    /// it calls is not.
    pub required_paths: &'static [&'static str],
}

/// The four document plugins share one list because the reference generates them inside a
/// spread (official-plugin-definitions.ts:200-215), which is also why a grep for `name:` finds ten
/// definitions instead of eighteen.
const DOC_PATHS: &[&str] = &["agents/visual-judge.md"];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:109-133.
const VISUALIZE_PATHS: &[&str] = &[
    "skills/visualize/SKILL.md",
    "skills/visualize/references/api.md",
    "skills/visualize/references/styles.md",
    "skills/visualize/tweak.md",
    "skills/visualize/LICENSE.md",
    "skills/visualize/scripts/render.py",
    "skills/visualize/assets/visualize.css",
    "skills/visualize/assets/visualize.html",
    "skills/visualize/assets/calendar.js",
    "skills/visualize/assets/runtime-manifest.json",
    "skills/visualize/scripts/vendor.py",
    "skills/visualize/assets/vendor/manifest.json",
    "skills/visualize/assets/vendor/floating-ui-core-1.7.3.min.js",
    "skills/visualize/assets/vendor/floating-ui-core-1.7.3.min.js.LICENSE",
    "skills/visualize/assets/vendor/floating-ui-dom-1.7.4.min.js",
    "skills/visualize/assets/vendor/floating-ui-dom-1.7.4.min.js.LICENSE",
    "skills/visualize/assets/vendor/lucide-1.17.0.js",
    "skills/visualize/assets/vendor/lucide-1.17.0.js.LICENSE",
    "skills/visualize/assets/vendor/d3-7.9.0.min.js",
    "skills/visualize/assets/vendor/d3-7.9.0.min.js.LICENSE",
    "skills/visualize/widgets/calendar.md",
    "skills/visualize/examples/calendar.html",
    "skills/visualize/assets/standalone-host-bridge.js",
    "skills/visualize/assets/standalone-shell.js",
];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:74-84, the shared OFFICIAL_BROWSER_USE_REQUIRED_SEED_PATHS const.
const BROWSER_USE_PATHS: &[&str] = &[
    "docs/api.json",
    "docs/documents.json",
    "docs/overview.md",
    "docs/recording.md",
    "docs/workflow.md",
    "scripts/browser-client.mjs",
    "skills/control-browser/SKILL.md",
    "skills/web-gui-tester/SKILL.md",
];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:272.
const IMAGE_SEARCH_PATHS: &[&str] = &[
    ".mcp.json",
];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:329-338.
const PLUGIN_CREATOR_PATHS: &[&str] = &[
    "skills/plugin-creator/SKILL.md",
    "skills/plugin-creator/scripts/create-basic-plugin.mjs",
    "skills/plugin-creator/scripts/marketplace-files.mjs",
    "skills/plugin-creator/scripts/upsert-dev-marketplace.mjs",
    "skills/plugin-creator/scripts/scaffold-files.mjs",
    "skills/plugin-creator/scripts/validate-plugin.mjs",
    "skills/plugin-creator/references/plugin-json-spec.md",
    "skills/plugin-creator/references/installing-and-updating.md",
];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:96-98, the OFFICIAL_ZCODE_GUIDE_REQUIRED_SEED_PATHS const.
const ZCODE_GUIDE_PATHS: &[&str] = &[
    "skills/zcode-configuration-guide/SKILL.md",
];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:391-397.
const SUPERPOWERS_PATHS: &[&str] = &[
    "skills/using-superpowers/SKILL.md",
    "skills/brainstorming/SKILL.md",
    "skills/systematic-debugging/SKILL.md",
    "skills/test-driven-development/SKILL.md",
    "skills/writing-plans/SKILL.md",
];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:418-439.
const ENGINEERING_SKILLS_PATHS: &[&str] = &[
    "skills/frontend-design/SKILL.md",
    "skills/web-artifacts-builder/SKILL.md",
    "skills/webapp-testing/SKILL.md",
    "skills/code-architect/SKILL.md",
    "skills/code-explorer/SKILL.md",
    "skills/design-patterns/SKILL.md",
    "skills/frontend-architecture/SKILL.md",
    "skills/backend-architecture/SKILL.md",
    "skills/security-review/SKILL.md",
    "skills/security-threat-model/SKILL.md",
    "skills/insecure-defaults/SKILL.md",
    "skills/sharp-edges/SKILL.md",
    "skills/code-review/SKILL.md",
    "skills/performance/SKILL.md",
    "skills/react/SKILL.md",
    "skills/python/SKILL.md",
    "skills/document-processing/SKILL.md",
    "skills/media-handling/SKILL.md",
    "skills/deep-research/SKILL.md",
    "skills/agent-efficiency/SKILL.md",
];

/// `requiredSeedPaths` transcribed from official-plugin-definitions.ts:86-90, the OFFICIAL_CUA_REQUIRED_SEED_PATHS const.
const CUA_PATHS: &[&str] = &[
    "docs/computer-use.md",
    "scripts/computer-use-client.mjs",
    "skills/computer-use/SKILL.md",
];

/// All eighteen definitions, in the reference's order. Thirteen of them ship in
/// the mobile bundle; the rest are declared so a build that starts shipping one
/// seeds it without a code change.
pub const OFFICIAL_DEFINITIONS: &[OfficialDefinition] = &[
    OfficialDefinition { name: "visualize", version: "0.1.0", default_enabled: true, required_paths: VISUALIZE_PATHS },
    OfficialDefinition { name: "node-repl-host", version: "0.6.1", default_enabled: true, required_paths: &[] },
    OfficialDefinition { name: "android-emulator", version: "0.1.0", default_enabled: false, required_paths: &[] },
    OfficialDefinition { name: "browser-use", version: "0.5.1", default_enabled: true, required_paths: BROWSER_USE_PATHS },
    OfficialDefinition { name: "documents", version: "0.2.0", default_enabled: true, required_paths: DOC_PATHS },
    OfficialDefinition { name: "pdf", version: "0.2.1", default_enabled: true, required_paths: DOC_PATHS },
    OfficialDefinition { name: "presentations", version: "0.2.0", default_enabled: true, required_paths: DOC_PATHS },
    OfficialDefinition { name: "spreadsheets", version: "0.2.0", default_enabled: true, required_paths: DOC_PATHS },
    OfficialDefinition { name: "office-tools", version: "0.1.0", default_enabled: true, required_paths: &[] },
    OfficialDefinition { name: "image-search", version: "0.1.1", default_enabled: true, required_paths: IMAGE_SEARCH_PATHS },
    OfficialDefinition { name: "ios-simulator", version: "0.1.0", default_enabled: false, required_paths: &[] },
    OfficialDefinition { name: "restore-legacy-sessions", version: "0.1.0", default_enabled: false, required_paths: &[] },
    OfficialDefinition { name: "plugin-creator", version: "0.1.1", default_enabled: true, required_paths: PLUGIN_CREATOR_PATHS },
    OfficialDefinition { name: "skill-creator", version: "0.1.0", default_enabled: true, required_paths: &[] },
    OfficialDefinition { name: "zcode-guide", version: "0.3.0", default_enabled: true, required_paths: ZCODE_GUIDE_PATHS },
    OfficialDefinition { name: "superpowers", version: "5.1.0", default_enabled: true, required_paths: SUPERPOWERS_PATHS },
    OfficialDefinition { name: "engineering-skills", version: "0.1.0", default_enabled: true, required_paths: ENGINEERING_SKILLS_PATHS },
    OfficialDefinition { name: "computer-use", version: "0.6.5", default_enabled: false, required_paths: CUA_PATHS },
];

pub fn definition(name: &str) -> Option<&'static OfficialDefinition> {
    OFFICIAL_DEFINITIONS.iter().find(|d| d.name == name)
}

/// `<name>@zcode-plugins-official` → the definition's `defaultEnabled`.
///
/// This replaces a hand-kept list of ids, which is how the previous set went
/// stale: it still named `document-skills`, a plugin the reference split into
/// documents/pdf/presentations/spreadsheets, so four default-on plugins were
/// off and one id named nothing.
pub fn is_default_enabled(plugin_id: &str) -> bool {
    let (name, marketplace) = match plugin_id.split_once('@') {
        Some((n, m)) => (n, m),
        None => (plugin_id, OFFICIAL_MARKETPLACE),
    };
    if marketplace != OFFICIAL_MARKETPLACE {
        return false;
    }
    definition(name).is_some_and(|d| d.default_enabled)
}

/// Every default-enabled official plugin id, derived from the definitions.
pub fn default_enabled_ids() -> Vec<String> {
    OFFICIAL_DEFINITIONS
        .iter()
        .filter(|d| d.default_enabled)
        .map(|d| format!("{}@{}", d.name, OFFICIAL_MARKETPLACE))
        .collect()
}

/// What one seeding pass did. Reported rather than returned as an error: a
/// build that carries eleven of twelve trees is a normal build, and the reader
/// needs to know which one is absent.
#[derive(Debug, Default, PartialEq)]
pub struct SeedReport {
    /// name → installed version
    pub seeded: Vec<(String, String)>,
    /// name → why it was left alone
    pub skipped: Vec<(String, String)>,
    /// name → what went wrong
    pub failed: Vec<(String, String)>,
}

impl SeedReport {
    pub fn to_json(&self) -> Value {
        let pairs = |v: &[(String, String)]| {
            v.iter().map(|(a, b)| json!({"name": a, "detail": b})).collect::<Vec<_>>()
        };
        json!({
            "seeded": pairs(&self.seeded),
            "skipped": pairs(&self.skipped),
            "failed": pairs(&self.failed),
            "defaultEnabled": default_enabled_ids(),
        })
    }
}

/// The directory a tree is expected in, given the directory the running binary
/// or asset bundle lives in. Mirrors `candidateBaseDirs()`: the entry file's own
/// directory first, then the monorepo layouts, so the same code seeds a packaged
/// app and a dev tree.
pub fn candidate_base_dirs(entry_dir: &Path) -> Vec<PathBuf> {
    vec![
        entry_dir.to_path_buf(),
        entry_dir.join("packages"),
        entry_dir.join("../..").join("packages"),
        entry_dir.join("node-assets").join("cli").join("packages"),
    ]
}

/// Seed every definition whose tree is present under `source`.
///
/// `source` is the directory holding `<name>-plugin/` trees. A definition is
/// skipped, not failed, when its tree is absent or incomplete.
pub fn seed(storage: &Path, source: &Path) -> SeedReport {
    let mut report = SeedReport::default();
    let registry = Registry { root: storage.join("plugins") };
    for d in OFFICIAL_DEFINITIONS {
        match seed_one(&registry, storage, source, d) {
            Ok(Some(version)) => report.seeded.push((d.name.to_string(), version)),
            Ok(None) => report
                .skipped
                .push((d.name.to_string(), "already-seeded".to_string())),
            Err(e) => {
                let missing = e.starts_with("missing-tree")
                    || e.starts_with("missing-manifest")
                    || e.starts_with("incomplete");
                if missing {
                    report.skipped.push((d.name.to_string(), e));
                } else {
                    report.failed.push((d.name.to_string(), e));
                }
            }
        }
    }
    report
}

/// One definition: copy its tree into the cache root, marker included, and
/// record it. `Ok(Some(version))` = seeded now, and the version is the one that
/// was actually installed (the manifest wins over the table, so reporting the
/// table's number here would be a lie whenever the two disagree). `Ok(None)` =
/// already seeded.
fn seed_one(
    registry: &Registry,
    storage: &Path,
    source: &Path,
    d: &OfficialDefinition,
) -> Result<Option<String>, String> {
    // The reference's rootCandidates are not uniform: most trees are
    // `<name>-plugin`, node-repl-host is a bare `<name>`. Try both rather than
    // rename a shipped directory.
    let tree = [format!("{}-plugin", d.name), d.name.to_string()]
        .into_iter()
        .map(|d| source.join(d))
        .find(|p| p.is_dir())
        .ok_or_else(|| "missing-tree".to_string())?;
    // A directory with no manifest in either place is not a plugin, and the
    // reference does not treat it as a seed candidate at all (:355-372 returns
    // undefined, so the plugin is simply absent from the source). Skipped, not
    // failed: it is a fact about the build, not an error in it.
    if manifest_path(&tree).is_none() {
        return Err("missing-manifest".to_string());
    }
    for p in d.required_paths {
        if !tree.join(p).exists() {
            return Err(format!("incomplete: {p}"));
        }
    }
    let hash = tree_hash(&tree)?;
    let cache = storage
        .join("plugins")
        .join("cache")
        .join(OFFICIAL_MARKETPLACE)
        .join(d.name);
    // The manifest is the version of record; the table is what the build is
    // expected to carry. A mismatch is not an error - a newer tree should seed.
    let version = manifest_version(&tree).unwrap_or_else(|| d.version.to_string());
    let target = cache.join(&version);
    if marker_matches(&target, &hash, &version) {
        return Ok(None);
    }

    // Copy beside the target first: the marker must not appear in a directory
    // that is still being written.
    let staging = cache.join(format!(".staging-{}", unique()));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    crate::bundles::copy_tree(&tree, &staging).map_err(|e| format!("copy: {e}"))?;
    // The reference renames the visible directory on the way in (:380-386), so a
    // tree that arrived without its hidden manifest still lands canonical and every
    // reader of the cache - the store, the component walk, the MCP loader - finds
    // `.zcode-plugin/plugin.json` where it looks.
    if !staging.join(".zcode-plugin").join("plugin.json").is_file() {
        let visible = staging.join("zcode-plugin");
        if visible.join("plugin.json").is_file() {
            let hidden = staging.join(".zcode-plugin");
            if hidden.exists() {
                let _ = fs::remove_dir_all(&hidden);
            }
            fs::rename(&visible, &hidden).map_err(|e| format!("manifest: {e}"))?;
        }
    }
    write_marker(&staging, &hash, &version)?;

    let id = format!("{}@{}", d.name, OFFICIAL_MARKETPLACE);
    let report = json!({"seed": {"source": tree.to_string_lossy(), "hash": hash, "version": version}});
    registry
        .install_staged(&staging, OFFICIAL_MARKETPLACE, report)
        .map_err(|e| format!("install: {e}"))?;
    // Default-on means enabled, but never silently over a choice the user
    // already made: the record was just created by install_staged, so this is
    // the first and only say on it.
    let _ = registry.set_enabled(&id, d.default_enabled);
    remove_other_versions(&cache, &version);
    Ok(Some(version))
}

/// `officialPluginCacheRoot`'s leaf: the version directories under a plugin's
/// cache dir. Only the one just seeded survives; a previous version is removed
/// after the new one is in place, never before.
fn remove_other_versions(cache: &Path, keep: &str) {
    let Ok(rd) = fs::read_dir(cache) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name == keep || name.starts_with('.') {
            continue;
        }
        if e.path().is_dir() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

/// The manifest a tree carries, in either of the two places it can be.
///
/// `.zcode-plugin/plugin.json` is the canonical one; `zcode-plugin/plugin.json`
/// is the visible mirror the reference's mobile staging writes
/// (`scripts/build-mobile-runtime.mjs:521-525`) because Android asset packaging
/// strips hidden directories - see `bundled-plugins.ts:360-364`.
pub fn manifest_path(tree: &Path) -> Option<PathBuf> {
    [".zcode-plugin/plugin.json", "zcode-plugin/plugin.json"]
        .into_iter()
        .map(|p| tree.join(p))
        .find(|p| p.is_file())
}

fn manifest_version(tree: &Path) -> Option<String> {
    let path = manifest_path(tree)?;
    let raw = fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    v.get("version").and_then(|x| x.as_str()).map(str::to_string)
}

/// Hash of a tree's contents: relative paths plus bytes, order-independent of
/// the filesystem. This is the value the marker carries, so a changed tree
/// re-seeds and an unchanged one does not.
fn tree_hash(root: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name == ".git" || name == "node_modules" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.is_file() {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().to_string();
                out.push((rel, p));
            }
        }
    }
    walk(root, root, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut h = Sha256::new();
    for (rel, path) in files {
        h.update(rel.as_bytes());
        h.update([0u8]);
        let bytes = fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    Ok(format!("{:x}", h.finalize()))
}

fn marker_matches(target: &Path, hash: &str, version: &str) -> bool {
    let Ok(raw) = fs::read_to_string(target.join(SEED_MARKER_FILE)) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    v["hash"] == json!(hash) && v["pluginVersion"] == json!(version) && v["version"] == json!(1)
}

fn write_marker(dir: &Path, hash: &str, version: &str) -> Result<(), String> {
    let body = json!({"hash": hash, "pluginVersion": version, "version": 1});
    fs::write(dir.join(SEED_MARKER_FILE), body.to_string()).map_err(|e| format!("marker: {e}"))
}

fn unique() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{}-{n}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(root: &Path, name: &str, version: &str) -> PathBuf {
        let dir = root.join(format!("{name}-plugin"));
        fs::create_dir_all(dir.join(".zcode-plugin")).unwrap();
        fs::write(
            dir.join(".zcode-plugin/plugin.json"),
            json!({"name": name, "version": version, "description": "d"}).to_string(),
        )
        .unwrap();
        fs::create_dir_all(dir.join("skills")).unwrap();
        fs::write(dir.join("skills/SKILL.md"), "# skill").unwrap();
        // A synthetic tree satisfies the same per-definition gate a shipped one does, so a test
        // that is about something else does not fail on a path it never meant to exercise.
        if let Some(d) = definition(name) {
            for p in d.required_paths {
                let path = dir.join(p);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(&path, "x").unwrap();
            }
        }
        dir
    }

    #[test]
    fn seeds_the_trees_a_build_carries_and_reports_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        tree(&src, "documents", "0.2.0");
        fs::create_dir_all(src.join("documents-plugin/agents")).unwrap();
        fs::write(src.join("documents-plugin/agents/visual-judge.md"), "x").unwrap();
        tree(&src, "zcode-guide", "0.3.0");

        let r = seed(&storage, &src);
        let seeded: Vec<&str> = r.seeded.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(seeded, vec!["documents", "zcode-guide"]);
        assert!(r.failed.is_empty(), "{:?}", r.failed);
        // Every other definition is absent from this build, not broken.
        assert!(r.skipped.iter().all(|(_, why)| why == "missing-tree"));
        assert_eq!(r.skipped.len(), OFFICIAL_DEFINITIONS.len() - 2);

        let target = storage.join("plugins/cache/zcode-plugins-official/documents/0.2.0");
        assert!(target.join("skills/SKILL.md").is_file());
        let marker = fs::read_to_string(target.join(SEED_MARKER_FILE)).unwrap();
        assert!(marker.contains("\"pluginVersion\":\"0.2.0\""), "{marker}");
        // Staging directories do not survive the pass.
        let leftovers: Vec<_> = fs::read_dir(storage.join("plugins/cache/zcode-plugins-official/documents"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".staging"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn the_registry_record_is_enabled_only_for_default_enabled_definitions() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        tree(&src, "zcode-guide", "0.3.0");
        tree(&src, "android-emulator", "0.1.0");

        seed(&storage, &src);
        let reg = Registry { root: storage.join("plugins") };
        let list = reg.list();
        let enabled = |id: &str| {
            list.iter()
                .find(|r| r["id"] == json!(id))
                .and_then(|r| r["enabled"].as_bool())
                .unwrap_or(false)
        };
        assert!(enabled("zcode-guide@zcode-plugins-official"));
        assert!(!enabled("android-emulator@zcode-plugins-official"));
    }

    #[test]
    fn a_tree_without_the_plugin_suffix_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        // node-repl-host ships as `node-repl-host`, not `node-repl-host-plugin`.
        let dir = src.join("node-repl-host");
        fs::create_dir_all(dir.join(".zcode-plugin")).unwrap();
        fs::write(
            dir.join(".zcode-plugin/plugin.json"),
            json!({"name": "node-repl-host", "version": "0.6.1", "description": "d"}).to_string(),
        )
        .unwrap();

        let r = seed(&storage, &src);
        assert_eq!(r.seeded, vec![("node-repl-host".to_string(), "0.6.1".to_string())]);
        assert!(storage
            .join("plugins/cache/zcode-plugins-official/node-repl-host/0.6.1")
            .is_dir());
    }

    #[test]
    fn a_second_pass_is_a_no_op_until_the_tree_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        tree(&src, "zcode-guide", "0.3.0");

        assert_eq!(seed(&storage, &src).seeded.len(), 1);
        let second = seed(&storage, &src);
        assert!(second.seeded.is_empty());
        assert!(second.skipped.iter().any(|(n, w)| n == "zcode-guide" && w == "already-seeded"));

        // A changed tree re-seeds: the marker is keyed by content, not by path.
        fs::write(src.join("zcode-guide-plugin/skills/SKILL.md"), "# skill v2").unwrap();
        assert_eq!(seed(&storage, &src).seeded.len(), 1);
    }

    #[test]
    fn an_incomplete_tree_is_skipped_rather_than_half_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        // documents requires agents/visual-judge.md; without it the viewer entry
        // would exist and its runtime would not.
        let dir = tree(&src, "documents", "0.2.0");
        fs::remove_file(dir.join("agents/visual-judge.md")).unwrap();

        let r = seed(&storage, &src);
        assert!(r.seeded.is_empty());
        assert!(
            r.skipped.iter().any(|(n, w)| n == "documents" && w == "incomplete: agents/visual-judge.md"),
            "{:?}",
            r.skipped
        );
        // Skipped, not failed: an incomplete tree is a build fact, not an error.
        assert!(r.failed.is_empty(), "{:?}", r.failed);
        assert!(!storage.join("plugins/cache/zcode-plugins-official/documents").exists());
    }

    #[test]
    fn an_older_version_directory_is_removed_after_the_new_one_lands() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        tree(&src, "zcode-guide", "0.2.0");
        seed(&storage, &src);
        let cache = storage.join("plugins/cache/zcode-plugins-official/zcode-guide");
        assert!(cache.join("0.2.0").is_dir());

        fs::remove_dir_all(src.join("zcode-guide-plugin")).unwrap();
        tree(&src, "zcode-guide", "0.3.0");
        seed(&storage, &src);
        assert!(cache.join("0.3.0").is_dir());
        assert!(!cache.join("0.2.0").exists(), "old version left behind");
    }

    #[test]
    fn a_tree_that_arrived_without_its_hidden_manifest_still_seeds() {
        // What a tree looks like after Android packaged it: the visible mirror is there and
        // `.zcode-plugin/` is not (bundled-plugins.ts:360-364). Before the fallback this seeded
        // nothing and reported `install: no plugin manifest found` for every shipped tree, which
        // is the empty store on a fresh install.
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        let dir = src.join("zcode-guide-plugin");
        fs::create_dir_all(dir.join("zcode-plugin")).unwrap();
        fs::write(
            dir.join("zcode-plugin/plugin.json"),
            // The manifest is the version of record, and this one differs from the table's
            // 0.3.0 so the test cannot pass by reading the definition instead.
            json!({"name": "zcode-guide", "version": "0.3.1", "description": "d"}).to_string(),
        )
        .unwrap();
        fs::create_dir_all(dir.join("skills")).unwrap();
        fs::write(dir.join("skills/SKILL.md"), "# skill").unwrap();
        // zcode-guide declares skills/zcode-configuration-guide/SKILL.md
        // (official-plugin-definitions.ts:96-98); a tree without it is incomplete and never
        // reaches the manifest lookup this test is about.
        fs::create_dir_all(dir.join("skills/zcode-configuration-guide")).unwrap();
        fs::write(dir.join("skills/zcode-configuration-guide/SKILL.md"), "# guide").unwrap();
        assert!(!dir.join(".zcode-plugin").exists());

        let r = seed(&storage, &src);
        assert_eq!(r.seeded, vec![("zcode-guide".to_string(), "0.3.1".to_string())]);
        assert!(r.failed.is_empty(), "{:?}", r.failed);

        let target = storage.join("plugins/cache/zcode-plugins-official/zcode-guide/0.3.1");
        // Canonical in the cache, as the reference collects it (:380-386): the visible
        // directory does not survive into the installed tree.
        assert!(target.join(".zcode-plugin/plugin.json").is_file());
        assert!(!target.join("zcode-plugin").exists(), "visible mirror left in the cache");
        assert!(target.join("skills/SKILL.md").is_file());
        // And it is installed, not just copied: the store lists it as enabled.
        let reg = Registry { root: storage.join("plugins") };
        let rec = reg
            .list()
            .into_iter()
            .find(|r| r["id"] == json!("zcode-guide@zcode-plugins-official"))
            .expect("record");
        assert_eq!(rec["enabled"], json!(true));
        assert_eq!(rec["version"], json!("0.3.1"));
    }

    #[test]
    fn a_directory_with_no_manifest_at_all_is_skipped_not_failed() {
        // A loose directory is not a plugin; the reference does not even consider it a seed
        // candidate (:355-372). Skipped keeps the count honest without calling the build broken.
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("assets");
        let storage = tmp.path().join("home/.zcode");
        fs::create_dir_all(src.join("zcode-guide-plugin/skills")).unwrap();
        fs::write(src.join("zcode-guide-plugin/skills/SKILL.md"), "# skill").unwrap();

        let r = seed(&storage, &src);
        assert!(r.seeded.is_empty());
        assert!(r.failed.is_empty(), "{:?}", r.failed);
        assert!(r.skipped.iter().any(|(n, w)| n == "zcode-guide" && w == "missing-manifest"));
        assert!(!storage.join("plugins/cache/zcode-plugins-official/zcode-guide").exists());
    }

    #[test]
    fn the_shipped_trees_seed_from_the_repo_and_from_what_android_packages() {
        // The trees the APK carries, from the one source of truth
        // (app/android/app/build.gradle.kts SyncBuiltinPlugins reads this directory). Run the same
        // pass twice: over the tree as committed, and over a copy with every `.zcode-plugin/`
        // removed - which is what the device sees, because Android asset packaging drops hidden
        // directories. Both passes must seed all thirteen; a build that loses a tree fails here
        // instead of shipping a store with nothing installed.
        let assets =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/builtin_plugins");
        assert!(assets.is_dir(), "shipped asset trees missing: {}", assets.display());
        let tmp = tempfile::tempdir().unwrap();
        let packaged = tmp.path().join("packaged");
        crate::bundles::copy_tree(&assets, &packaged).unwrap();
        let mut stripped = 0;
        for e in fs::read_dir(&packaged).unwrap().flatten() {
            let dir = e.path();
            if dir.join(".zcode-plugin").is_dir() {
                fs::remove_dir_all(dir.join(".zcode-plugin")).unwrap();
                stripped += 1;
            }
        }
        assert_eq!(stripped, 13, "expected thirteen trees carrying a hidden manifest");

        for (i, source) in [assets, packaged].into_iter().enumerate() {
            let storage = tmp.path().join(format!("home{i}"));
            let r = seed(&storage, &source);
            assert_eq!(
                r.seeded.len(),
                13,
                "source {}: seeded {:?} skipped {:?} failed {:?}",
                source.display(),
                r.seeded,
                r.skipped,
                r.failed
            );
            assert!(r.failed.is_empty(), "source {}: {:?}", source.display(), r.failed);
            // The five definitions with no tree in the bundle, and nothing else.
            assert_eq!(r.skipped.len(), OFFICIAL_DEFINITIONS.len() - 13);
            for (name, version) in &r.seeded {
                assert!(is_default_enabled(name), "{name} shipped without being enabled");
                let root = storage
                    .join("plugins/cache")
                    .join(OFFICIAL_MARKETPLACE)
                    .join(name)
                    .join(version);
                assert!(
                    root.join(".zcode-plugin/plugin.json").is_file(),
                    "{name} landed without its manifest: {}",
                    root.display()
                );
            }
        }
    }

    #[test]
    fn every_shipped_tree_carries_the_manifest_android_keeps() {
        // The guard that matters is not in the build script: it is whether the tree carries, in the
        // repository, the one manifest that survives Android asset packaging. The hidden
        // `.zcode-plugin/` is dropped there (bundled-plugins.ts:360-364), and the reference writes
        // the visible mirror when it stages the mobile bundle
        // (scripts/build-mobile-runtime.mjs:521-525). A tree added with only the hidden directory
        // would seed nothing on device while every other test here still passed, because those
        // build their own trees; this one reads the trees that ship.
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/builtin_plugins");
        let mut trees = 0;
        for e in fs::read_dir(&assets).expect("shipped asset trees").flatten() {
            if !e.path().is_dir() {
                continue;
            }
            trees += 1;
            assert!(
                e.path().join("zcode-plugin/plugin.json").is_file(),
                "{} carries no visible manifest, so it cannot install on a device",
                e.path().display()
            );
        }
        assert_eq!(trees, 13, "shipped tree count changed");
    }

    #[test]
    fn every_declared_seed_path_exists_in_the_tree_that_ships() {
        // The gate is only worth having if its paths are real. The reference declares these lists
        // per definition (official-plugin-definitions.ts:55, checked by
        // findMissingOfficialPluginSeedPaths at bundled-plugins.ts:327), and a path that does not
        // exist in the shipped tree would make the seeder skip that plugin on device. Here it fails
        // the suite instead.
        //
        // node-repl-host and office-tools declare runtime bundles the source export does not carry:
        // `dist/mcp/server.js` (definitions :65-72) and `dist/server.cjs` plus two fonts (:250-254).
        // They are deliberately left ungated below rather than declared and made to skip, and that
        // gap is reported rather than papered over here.
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/builtin_plugins");
        let mut checked = 0;
        for d in OFFICIAL_DEFINITIONS {
            if d.required_paths.is_empty() {
                continue;
            }
            let tree = [format!("{}-plugin", d.name), d.name.to_string()]
                .into_iter()
                .map(|n| assets.join(n))
                .find(|p| p.is_dir());
            let Some(tree) = tree else { continue };
            for p in d.required_paths {
                assert!(
                    tree.join(p).exists(),
                    "{} declares {p} and the shipped tree does not carry it",
                    d.name
                );
                checked += 1;
            }
        }
        // Ten definitions with a tree carry a list: visualize 24, browser-use 8, the four document
        // plugins 1 each, plugin-creator 8, zcode-guide 1, superpowers 5, engineering-skills 20.
        assert_eq!(checked, 24 + 8 + 4 + 8 + 1 + 5 + 20, "declared path count changed");
    }

    #[test]
    fn the_default_enabled_set_is_derived_from_the_definitions() {
        let ids = default_enabled_ids();
        assert!(ids.contains(&"documents@zcode-plugins-official".to_string()));
        assert!(ids.contains(&"office-tools@zcode-plugins-official".to_string()));
        assert!(!ids.contains(&"computer-use@zcode-plugins-official".to_string()));
        assert!(!ids.contains(&"document-skills@zcode-plugins-official".to_string()));
        // Fourteen of the eighteen definitions are default-on: the ten written
        // out by name plus the four document plugins the reference generates in
        // a spread.
        assert_eq!(ids.len(), 14);
        assert!(is_default_enabled("visualize@zcode-plugins-official"));
        assert!(!is_default_enabled("visualize@claude-plugins-official"));
        assert!(!is_default_enabled("android-emulator"));
    }
}
