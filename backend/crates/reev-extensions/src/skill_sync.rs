//! Skill sync: list user skills as candidates, export selected ones as tar.gz, import an archive without overwriting.
//! Mirrors the original skill-sync service (20 MiB cap, skip on existing dir or existing skill name).
use crate::{archive, frontmatter, skills};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

pub const MAX_ARCHIVE: u64 = 20 * 1024 * 1024;

fn roots(storage: &Path, home: &Path) -> [PathBuf; 2] { [storage.join("skills"), home.join(".agents").join("skills")] }
fn id_of(dir: &Path) -> String { Sha256::digest(dir.to_string_lossy().as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
fn size_of(p: &Path, seen: &mut Vec<PathBuf>) -> u64 {
    let Ok(c) = fs::canonicalize(p) else { return 0 };
    let Ok(md) = fs::metadata(&c) else { return 0 };
    if md.is_file() { return md.len() }
    if !md.is_dir() || seen.contains(&c) { return 0 }
    seen.push(c.clone());
    fs::read_dir(&c).map(|rd| rd.flatten().map(|e| size_of(&e.path(), seen)).sum()).unwrap_or(0)
}
fn meta(skill_md: &Path, fallback: &str) -> (String, String) {
    let text = fs::read_to_string(skill_md).unwrap_or_default();
    let (fm, _) = frontmatter::split(&text);
    let m = fm.map(|f| frontmatter::parse_loose(&f)).unwrap_or_default();
    let g = |k: &str| m.get(k).and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    (g("name").unwrap_or_else(|| fallback.to_string()), g("description").unwrap_or_default())
}
fn key(n: &str) -> String { n.trim().to_lowercase() }

/// Directories (relative to a root) that contain SKILL.md, depth-bounded.
fn skill_dirs(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    fn go(root: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>, seen: &mut Vec<PathBuf>) {
        let Ok(c) = fs::canonicalize(dir) else { return };
        if depth > 6 || seen.contains(&c) { return }
        seen.push(c);
        if depth > 0 && dir.join("SKILL.md").is_file() { out.push((dir.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), dir.to_path_buf())); }
        let mut kids: Vec<_> = fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !p.file_name().unwrap().to_string_lossy().starts_with('.')).collect()).unwrap_or_default();
        kids.sort();
        for k in kids { go(root, &k, depth + 1, out, seen); }
    }
    go(root, root, 0, &mut out, &mut vec![]);
    out
}

pub fn candidates(storage: &Path, home: &Path) -> Vec<Value> {
    let [zr, ar] = roots(storage, home);
    let mut seen_real = vec![];
    let mut out = vec![];
    let mut names = std::collections::HashSet::new();
    let mut dirs = std::collections::HashSet::new();
    for (i, root) in [zr, ar].iter().enumerate() {
        for (rel, dir) in skill_dirs(root) {
            let canon = fs::canonicalize(&dir).unwrap_or(dir.clone());
            let (name, desc) = meta(&dir.join("SKILL.md"), dir.file_name().unwrap().to_str().unwrap());
            // agents-root skills are skipped when the zcode root already covers the directory name or skill name
            if i == 1 && (dirs.contains(&rel) || names.contains(&key(&name))) { continue }
            if seen_real.contains(&canon) { continue }
            seen_real.push(canon);
            if i == 0 { names.insert(key(&name)); dirs.insert(rel.clone()); }
            out.push(json!({"id": id_of(&dir), "name": name, "directoryName": rel, "description": desc, "path": dir.join("SKILL.md").to_string_lossy(), "sizeBytes": size_of(&dir, &mut vec![])}));
        }
    }
    out.sort_by(|a, b| a["directoryName"].as_str().cmp(&b["directoryName"].as_str()));
    out
}

/// Existing skills by lowercase name -> dir (zcode root first).
fn existing_by_name(storage: &Path, home: &Path) -> HashMap<String, PathBuf> {
    let mut m = HashMap::new();
    for root in roots(storage, home) {
        for (_, dir) in skill_dirs(&root) {
            let (n, _) = meta(&dir.join("SKILL.md"), dir.file_name().unwrap().to_str().unwrap());
            m.entry(key(&n)).or_insert(dir);
        }
    }
    m
}

pub fn remote_statuses(storage: &Path, home: &Path, dirs: &[String], by_name: &[(String, String)]) -> Result<Vec<Value>, String> {
    let root = storage.join("skills");
    let existing = existing_by_name(storage, home);
    let names: HashMap<String, String> = by_name.iter().map(|(d, n)| Ok((archive::normalize_rel(d)?, n.clone()))).collect::<Result<_, String>>()?;
    dirs.iter().map(|d| {
        let d = archive::normalize_rel(d)?;
        let p = archive::resolve_within(&root, &d)?;
        if p.exists() { return Ok(json!({"directoryName": d, "exists": true, "path": p.to_string_lossy()})) }
        Ok(match names.get(&d).and_then(|n| existing.get(&key(n))) {
            Some(ep) => json!({"directoryName": d, "exists": true, "path": ep.to_string_lossy()}),
            None => json!({"directoryName": d, "exists": false}),
        })
    }).collect()
}

/// Returns {archive (base64), archiveBytes, skills[]} or a size-limit error value in Err as `sizeLimit:<phase>:<actual>:<max>`.
pub fn export(storage: &Path, home: &Path, ids: &[String], max: u64) -> Result<Value, String> {
    let cands = candidates(storage, home);
    let mut selected = vec![];
    for id in ids { selected.push(cands.iter().find(|c| c["id"] == id.as_str()).ok_or_else(|| format!("skill sync candidate not found: {id}"))?.clone()); }
    let bytes: u64 = selected.iter().map(|c| c["sizeBytes"].as_u64().unwrap_or(0)).sum();
    if bytes > max { return Err(format!("sizeLimit:selected-content:{bytes}:{max}")) }
    let entries: Vec<(PathBuf, String)> = selected.iter().map(|c| (PathBuf::from(c["path"].as_str().unwrap()).parent().unwrap().to_path_buf(), c["directoryName"].as_str().unwrap().to_string())).collect();
    let arc = archive::create(&entries)?;
    if arc.len() as u64 > max { return Err(format!("sizeLimit:archive:{}:{max}", arc.len())) }
    Ok(json!({"archive": B64.encode(&arc), "archiveBytes": arc.len(), "skills": selected.iter().map(|c| json!({"id": c["id"], "name": c["name"], "directoryName": c["directoryName"]})).collect::<Vec<_>>()}))
}

pub fn import(storage: &Path, home: &Path, archive_b64: &str, max: u64) -> Result<Value, String> {
    let bytes = B64.decode(archive_b64).map_err(|_| "archive is not valid base64".to_string())?;
    if bytes.len() as u64 > max { return Err(format!("sizeLimit:archive:{}:{max}", bytes.len())) }
    let target_root = storage.join("skills");
    fs::create_dir_all(&target_root).map_err(|e| e.to_string())?;
    let tmp = target_root.join(format!(".sync-tmp-{}", id_of(Path::new(&format!("{:?}", std::time::SystemTime::now())))[..16].to_string()));
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let res = (|| {
        archive::extract(&bytes, &tmp, max).map_err(|e| match e { archive::ExtractError::SizeLimit { actual, max } => format!("sizeLimit:extracted-content:{actual}:{max}"), archive::ExtractError::Other(s) => s })?;
        let mut existing = existing_by_name(storage, home);
        let mut results = vec![];
        for (rel, src) in skill_dirs(&tmp) {
            let (name, _) = meta(&src.join("SKILL.md"), &rel);
            let target = archive::resolve_within(&target_root, &rel)?;
            if target.exists() { results.push(json!({"name": name, "directoryName": rel, "status": "skipped", "path": target.to_string_lossy()})); continue }
            if let Some(p) = existing.get(&key(&name)) { results.push(json!({"name": name, "directoryName": rel, "status": "skipped", "path": p.to_string_lossy()})); continue }
            match copy_dir(&src, &target) {
                Ok(()) => { existing.insert(key(&name), target.clone()); results.push(json!({"name": name, "directoryName": rel, "status": "synced", "path": target.to_string_lossy()})) }
                Err(e) => results.push(json!({"name": name, "directoryName": rel, "status": "failed", "path": target.to_string_lossy(), "error": e})),
            }
        }
        Ok::<Value, String>(json!({"results": results}))
    })();
    let _ = fs::remove_dir_all(&tmp);
    res
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for e in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let (p, q) = (e.path(), dst.join(e.file_name()));
        if p.is_dir() { copy_dir(&p, &q)? } else { fs::copy(&p, &q).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

#[allow(dead_code)]
fn _uses(_: &skills::Skill) {}
