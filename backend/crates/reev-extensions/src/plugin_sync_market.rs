//! Marketplace-source mirror for plugin sync (port of the marketplace half of `pluginSyncService.ts`): bundle a local
//! marketplace manifest plus the local source of the selected plugins (and their same-marketplace dependencies) into a
//! tar.gz, and import it under `~/.zcode/plugins/marketplace-sources/`. Remote plugin sources (git, npm, ...) stay
//! references; only plugin directories that carry a plugin manifest are ever copied.
use crate::plugin_sync::{copy_dir, hash, plugin_root, read_manifest, safe_dir_name, size_of, TmpDir, METADATA_PATH};
use crate::archive;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}};

pub const SOURCE_ROOT_DIR: &str = "marketplace-sources";
pub const MIRRORED_PLUGIN_ROOT: &str = "plugins";
const REMOTE_KINDS: &[&str] = &["github", "git", "url", "git-subdir", "npm", "pip"];

struct Entry { name: String, deps: Vec<String>, raw: Value, source: Option<Value> }
struct Manifest { name: String, description: Option<String>, plugin_root: Option<String>, plugins: Vec<Entry>, raw: Map<String, Value> }
struct Loaded { manifest: Manifest, source_root: Option<PathBuf> }

fn req(v: Option<&Value>, label: &str) -> Result<String, String> {
    v.and_then(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty()).map(String::from).ok_or_else(|| format!("missing {label}"))
}

fn parse_manifest(v: &Value) -> Result<Manifest, String> {
    let o = v.as_object().ok_or("marketplace manifest is invalid")?;
    let name = req(o.get("name"), "marketplace name")?;
    let list: Vec<Value> = match o.get("plugins") {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::Object(m)) => m.iter().map(|(k, p)| match p { Value::Object(po) => { let mut n = Map::new(); n.insert("name".into(), json!(k)); n.extend(po.clone()); Value::Object(n) } _ => json!({"name": k}) }).collect(),
        _ => vec![],
    };
    let mut plugins = vec![];
    for p in list.iter().filter(|p| p.is_object()) {
        let name = req(p.get("name"), "marketplace plugin name")?;
        let deps = p.get("dependencies").and_then(|d| d.as_array()).into_iter().flatten().filter_map(|d| d.as_str()).filter(|d| !d.trim().is_empty()).map(String::from).collect();
        plugins.push(Entry { name, deps, raw: p.clone(), source: p.get("source").cloned() });
    }
    let pr = o.get("pluginRoot").and_then(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty())
        .or_else(|| o.get("metadata").and_then(|m| m.get("pluginRoot")).and_then(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty())).map(String::from);
    Ok(Manifest { name, description: o.get("description").and_then(|d| d.as_str()).map(String::from), plugin_root: pr, plugins, raw: o.clone() })
}
fn read_manifest_file(p: &Path) -> Result<Manifest, String> {
    parse_manifest(&serde_json::from_str(&fs::read_to_string(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?)
}

fn load_source(src: &Value) -> Result<Loaded, String> {
    match src.get("source").and_then(|s| s.as_str()).unwrap_or("") {
        "file" => { let p = PathBuf::from(req(src.get("path"), "marketplace source file path")?); Ok(Loaded { manifest: read_manifest_file(&p)?, source_root: p.parent().map(Path::to_path_buf) }) }
        "directory" => {
            let root = PathBuf::from(req(src.get("path"), "marketplace source directory path")?);
            let mp = [root.join("marketplace.json"), root.join(".claude-plugin").join("marketplace.json")].into_iter().find(|c| c.exists()).ok_or_else(|| format!("marketplace manifest not found in directory: {}", root.display()))?;
            Ok(Loaded { manifest: read_manifest_file(&mp)?, source_root: Some(root) })
        }
        "settings" => Ok(Loaded { manifest: parse_manifest(src.get("marketplace").filter(|m| m.is_object()).ok_or("settings marketplace source is missing marketplace manifest")?)?, source_root: None }),
        k => Err(format!("unsupported marketplace source for SSH sync: {}", if k.is_empty() { "unknown" } else { k })),
    }
}

fn closure<'a>(m: &'a Manifest, mid: &str, names: &[String]) -> Result<Vec<&'a Entry>, String> {
    fn visit<'a>(m: &'a Manifest, mid: &str, name: &str, required_by: &str, seen: &mut Vec<String>, out: &mut Vec<&'a Entry>) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() { return Err("missing marketplace plugin name".into()) }
        if seen.iter().any(|s| s == name) { return Ok(()) }
        let e = m.plugins.iter().find(|e| e.name == name).ok_or_else(|| format!("marketplace plugin not found: {name}"))?;
        seen.push(name.to_string());
        out.push(e);
        for d in &e.deps {
            let t = d.trim();
            let dep = match t.rfind('@') {
                None => t.to_string(),
                Some(i) if &t[i + 1..] == mid => t[..i].to_string(),
                Some(_) => return Err(format!("cross-marketplace dependency is not supported for SSH source mirror: {d} required by {required_by}")),
            };
            visit(m, mid, &dep, &e.name, seen, out)?;
        }
        Ok(())
    }
    let (mut seen, mut out) = (vec![], vec![]);
    for n in names { visit(m, mid, n, n, &mut seen, &mut out)? }
    Ok(out)
}

fn is_remote(s: &Option<Value>) -> bool {
    s.as_ref().and_then(|s| s.get("source")).and_then(|k| k.as_str()).is_some_and(|k| REMOTE_KINDS.contains(&k))
}

fn base_dir(l: &Loaded) -> Result<PathBuf, String> {
    let root = l.source_root.as_ref().ok_or("cannot resolve marketplace plugin source root")?;
    match &l.manifest.plugin_root {
        None => Ok(root.clone()),
        Some(pr) => { let p = within(root, pr, "unsafe marketplace pluginRoot")?; Ok(if p.exists() { p } else { root.clone() }) }
    }
}
fn within(root: &Path, rel: &str, label: &str) -> Result<PathBuf, String> {
    archive::resolve_within(root, rel).map_err(|_| format!("{label}: {rel}"))
}
/// Only directories that carry a plugin manifest are mirrored, so a tampered entry cannot pull arbitrary local files.
fn assert_plugin_root(p: PathBuf) -> Result<PathBuf, String> {
    if read_manifest(&p).is_none() { return Err(format!("local marketplace plugin source is missing plugin manifest: {}", p.display())) }
    Ok(p)
}
fn local_source(l: &Loaded, e: &Entry) -> Result<PathBuf, String> {
    let by_path = |rel: &str, label: &str, allow_abs: bool| -> Result<PathBuf, String> {
        let rel = rel.trim();
        if rel.is_empty() { return Err(format!("missing {label}")) }
        if l.source_root.is_none() {
            if allow_abs && Path::new(rel).is_absolute() {
                let a = PathBuf::from(rel);
                if a.is_dir() { return assert_plugin_root(a) }
                return Err(format!("local marketplace plugin source does not exist: {rel}"));
            }
            return Err(format!("cannot mirror local marketplace plugin source without source root: {rel}"));
        }
        let p = within(&base_dir(l)?, rel.strip_prefix("./").unwrap_or(rel), "unsafe marketplace plugin source path")?;
        if p.is_dir() { assert_plugin_root(p) } else { Err(format!("local marketplace plugin source does not exist: {rel}")) }
    };
    let fallback = || -> Result<PathBuf, String> {
        if l.source_root.is_none() { return Err(format!("cannot mirror local marketplace plugin source without source root: {}", e.name)) }
        let p = within(&base_dir(l)?, &e.name, "unsafe marketplace plugin source path")?;
        if p.is_dir() { assert_plugin_root(p) } else { Err(format!("local marketplace plugin source does not exist: {}", p.display())) }
    };
    match &e.source {
        Some(Value::String(s)) => by_path(s, &format!("{} source", e.name), false),
        Some(Value::Object(o)) if o.get("source").and_then(|k| k.as_str()) == Some("directory") && o.get("path").is_some_and(|p| p.is_string()) =>
            by_path(o["path"].as_str().unwrap(), &format!("{} directory source", e.name), true),
        _ => fallback(),
    }
}

fn fingerprint(p: &Path) -> Result<String, String> {
    let md = fs::symlink_metadata(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    if md.is_file() { h.update(b"file\0"); h.update(fs::read(p).map_err(|e| e.to_string())?); }
    else if md.is_dir() {
        h.update(b"dir\0");
        let mut kids: Vec<_> = fs::read_dir(p).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        kids.sort();
        for k in kids { h.update(k.as_bytes()); h.update(b"\0"); h.update(fingerprint(&p.join(&k))?.as_bytes()); h.update(b"\0"); }
    } else { return Err(format!("unsupported plugin archive source: {}", p.display())) }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn norm_marketplace_id(id: &str) -> Result<String, String> {
    let n = id.trim();
    if n.is_empty() || n.contains('/') || n.contains('\\') { return Err(format!("invalid marketplace id: {id}")) }
    Ok(n.to_string())
}

/// Err(`sizeLimit:<phase>:<actual>:<max>`) when over the cap.
pub fn export(marketplace_id: &str, plugin_names: &[String], source: &Value, max: u64) -> Result<Value, String> {
    let mid = norm_marketplace_id(marketplace_id)?;
    let mut names: Vec<String> = vec![];
    for n in plugin_names { let n = req(Some(&json!(n)), "plugin name")?; if !names.contains(&n) { names.push(n) } }
    if names.is_empty() { return Err("missing marketplace plugin names".into()) }
    let loaded = load_source(source)?;
    if loaded.manifest.name != mid { return Err(format!("marketplace id mismatch: {} !== {mid}", loaded.manifest.name)) }
    let clo = closure(&loaded.manifest, &mid, &names)?;
    let mut mirrors: Vec<(&Entry, Option<(PathBuf, String)>)> = vec![];
    for e in &clo {
        if is_remote(&e.source) { mirrors.push((e, None)); continue }
        let p = local_source(&loaded, e)?;
        mirrors.push((e, Some((p, format!("{MIRRORED_PLUGIN_ROOT}/{}", safe_dir_name(&e.name))))));
    }
    // mirrored manifest: metadata.pluginRoot is the only key the agent marketplace reader honours
    let has_local = mirrors.iter().any(|(_, m)| m.is_some());
    let mut raw = loaded.manifest.raw.clone();
    raw.remove("pluginRoot");
    raw.insert("name".into(), json!(loaded.manifest.name));
    if let Some(d) = &loaded.manifest.description { raw.insert("description".into(), json!(d)); }
    if has_local {
        let mut md = raw.get("metadata").and_then(|m| m.as_object()).cloned().unwrap_or_default();
        md.insert("pluginRoot".into(), json!(MIRRORED_PLUGIN_ROOT));
        raw.insert("metadata".into(), Value::Object(md));
    }
    let plugins: Vec<Value> = mirrors.iter().map(|(e, m)| {
        let mut r = e.raw.as_object().cloned().unwrap_or_default();
        r.insert("name".into(), json!(e.name));
        if let Some((_, rel)) = m { r.insert("source".into(), json!(format!("./{}", rel.split('/').skip(1).collect::<Vec<_>>().join("/")))); }
        Value::Object(r)
    }).collect();
    raw.insert("plugins".into(), Value::Array(plugins));
    let content = format!("{}\n", serde_json::to_string_pretty(&Value::Object(raw)).unwrap());
    let selected: u64 = content.len() as u64 + mirrors.iter().filter_map(|(_, m)| m.as_ref().map(|(p, _)| size_of(p))).sum::<u64>();
    if selected > max { return Err(format!("sizeLimit:selected:{selected}:{max}")) }
    let mut fps = vec![];
    for (_, m) in &mirrors { fps.push(match m { Some((p, _)) => json!(fingerprint(p)?), None => Value::Null }); }
    let dn = format!("{}-{}", safe_dir_name(&mid), &hash(&json!({"manifestContent": content, "sourceFingerprints": fps}).to_string())[..12]);
    let tmp = TmpDir::new()?;
    let mf = tmp.0.join("marketplace.json");
    fs::write(&mf, &content).map_err(|e| e.to_string())?;
    let mp = tmp.0.join(METADATA_PATH);
    fs::write(&mp, format!("{}\n", serde_json::to_string_pretty(&json!({"plugins": [], "marketplaceSources": [{"marketplaceId": mid, "directoryName": dn}]})).unwrap())).map_err(|e| e.to_string())?;
    let mut entries: Vec<(PathBuf, String)> = vec![(mf, format!("{dn}/marketplace.json"))];
    for (_, m) in &mirrors { if let Some((p, rel)) = m { entries.push((p.clone(), format!("{dn}/{rel}"))); } }
    entries.push((mp, METADATA_PATH.into()));
    let tar = archive::create(&entries)?;
    if tar.len() as u64 > max { return Err(format!("sizeLimit:archive:{}:{max}", tar.len())) }
    Ok(json!({"archive": B64.encode(&tar), "archiveBytes": tar.len(), "marketplaceId": mid, "pluginNames": clo.iter().map(|e| e.name.clone()).collect::<Vec<_>>()}))
}

/// Import never overwrites: an existing target directory is `skipped`.
pub fn import(home: &Path, archive_b64: &str, max: u64) -> Result<Value, String> {
    let bytes = B64.decode(archive_b64.trim()).map_err(|_| "invalid archive encoding".to_string())?;
    if bytes.len() as u64 > max { return Err(format!("sizeLimit:archive:{}:{max}", bytes.len())) }
    let tmp = TmpDir::new()?;
    archive::extract(&bytes, &tmp.0, max).map_err(|e| match e { archive::ExtractError::SizeLimit { actual, max } => format!("sizeLimit:extracted:{actual}:{max}"), archive::ExtractError::Other(s) => s })?;
    let v: Value = serde_json::from_str(&fs::read_to_string(tmp.0.join(METADATA_PATH)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let srcs = v.get("marketplaceSources").and_then(|s| s.as_array()).ok_or("invalid plugin marketplace source archive metadata")?;
    if srcs.len() != 1 { return Err("plugin marketplace source archive must contain one marketplace".into()) }
    let mid = norm_marketplace_id(&req(srcs[0].get("marketplaceId"), "marketplace source id")?)?;
    let dn = archive::normalize_rel(&req(srcs[0].get("directoryName"), "marketplace source directory")?)?;
    let extracted = archive::resolve_within(&tmp.0, &dn)?;
    let m = read_manifest_file(&extracted.join("marketplace.json"))?;
    if m.name != mid { return Err(format!("marketplace source archive id mismatch: {} !== {mid}", m.name)) }
    let target_root = plugin_root(home).join(SOURCE_ROOT_DIR);
    let target = archive::resolve_within(&target_root, &dn)?;
    if target.exists() { return Ok(json!({"marketplaceId": mid, "path": target.to_string_lossy(), "status": "skipped"})) }
    if let Some(p) = target.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    // stage beside the target and rename so a failed copy never leaves a half-written source that reads as "synced"
    let staging = target_root.join(format!(".importing-{}", &hash(&format!("{dn}{:?}", std::time::SystemTime::now()))[..12]));
    if let Err(e) = copy_dir(&extracted, &staging).and_then(|_| fs::rename(&staging, &target).map_err(|e| e.to_string())) { let _ = fs::remove_dir_all(&staging); return Err(e) }
    Ok(json!({"marketplaceId": mid, "path": target.to_string_lossy(), "status": "synced"}))
}
