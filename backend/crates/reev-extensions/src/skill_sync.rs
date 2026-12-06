//! Skill sync: list user skills as candidates, export selected ones as tar.gz, import an archive without overwriting.
//! Mirrors the original skill-sync service (20 MiB cap, skip on existing dir or existing skill name).
use crate::{archive, frontmatter, skills};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

pub const MAX_ARCHIVE: u64 = 20 * 1024 * 1024;
/// Cap for a single skill written from the create form. A SKILL.md is prose, so a megabyte is generous;
/// the number is ours, not the reference's, and it is named in the fault when it is hit.
pub const MAX_SKILL_MD: u64 = 1024 * 1024;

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
    let tmp = target_root.join(format!(".sync-tmp-{}", &id_of(Path::new(&format!("{:?}", std::time::SystemTime::now())))[..16]));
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

/// Whether the user skill root can be written, with the path and the reason when it cannot. One copy:
/// the sync probe and both write methods ask this, so a dialog that offers to write and the write itself
/// cannot disagree about whether the target is writable.
pub fn write_probe(storage: &Path) -> Value {
    let dir = storage.join("skills");
    let ok = fs::create_dir_all(&dir).and_then(|_| {
        let f = dir.join(".write-probe");
        fs::write(&f, b"")?;
        fs::remove_file(f)
    });
    match ok {
        Ok(()) => json!({"writable": true, "path": dir.to_string_lossy()}),
        Err(e) => json!({"writable": false, "path": dir.to_string_lossy(), "error": e.to_string()}),
    }
}

fn require_writable(storage: &Path) -> Result<(), String> {
    let probe = write_probe(storage);
    if probe["writable"] == json!(true) {
        return Ok(());
    }
    Err(format!(
        "{} is not writable: {}",
        probe["path"].as_str().unwrap_or_default(),
        probe["error"].as_str().unwrap_or("unknown error")
    ))
}

/// Install skills that are already on this machine, the way `import` installs them from an archive: the
/// import dialog lists `candidates()` and this copies the ones the user picked. `names` are candidate
/// `directoryName`s, and a name that is not a candidate is refused rather than resolved, so a caller
/// cannot name an arbitrary path. Existing directories and existing skill names are skipped, not
/// overwritten, exactly as `import` does.
/// Why a candidate cannot be imported, if it cannot. Checked before the copy so a skill that would
/// land unreadable fails on its own row instead of reporting `synced` and only breaking later, when
/// the registry parses it and the caller is no longer holding this list.
fn refuse_reason(src: &Path) -> Option<String> {
    let p = src.join("SKILL.md");
    let Ok(text) = fs::read_to_string(&p) else {
        return Some(format!("SKILL.md is missing or not readable as UTF-8: {}", p.to_string_lossy()));
    };
    let n = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    // `split` reports no frontmatter for both "there is none" and "it never closes". Only the second
    // is a defect: a document that opens with --- and never closes it loses its whole header.
    if n.lines().next().map(str::trim) == Some("---") && frontmatter::split(&n).0.is_none() {
        return Some("SKILL.md opens with --- but its frontmatter is never closed".to_string());
    }
    None
}

pub fn import_local(storage: &Path, home: &Path, names: &[String], max: u64) -> Result<Value, String> {
    if names.is_empty() { return Err("no skills selected".to_string()) }
    require_writable(storage)?;
    let cands = candidates(storage, home);
    let target_root = storage.join("skills");
    // Names already installed in the TARGET root, not in every root: a candidate that lives in the agents
    // root is exactly what this method is for, so counting it as existing would make every import a skip.
    // (`import` scans both roots because an archive's skills are not on disk yet; that difference is why
    // this is not `existing_by_name`.)
    let mut existing: HashMap<String, PathBuf> = skill_dirs(&target_root)
        .into_iter()
        .map(|(_, dir)| {
            let (n, _) = meta(&dir.join("SKILL.md"), dir.file_name().unwrap().to_str().unwrap());
            (key(&n), dir)
        })
        .collect();
    let mut results = vec![];
    for n in names {
        let Some(c) = cands.iter().find(|c| c["directoryName"].as_str() == Some(n.as_str())) else {
            return Err(format!("not a skill candidate: {n}"));
        };
        let size = c["sizeBytes"].as_u64().unwrap_or(0);
        let Some(src) = c["path"].as_str().map(PathBuf::from).and_then(|p| p.parent().map(|d| d.to_path_buf())) else {
            return Err(format!("candidate has no path: {n}"));
        };
        let (name, _) = meta(&src.join("SKILL.md"), n);
        let target = archive::resolve_within(&target_root, n)?;
        // Already-installed is answered before the size and content checks: the truthful row for a
        // skill that is not going to be copied is "it is already there", not why it could not be.
        if target.exists() {
            results.push(json!({"name": name, "directoryName": n, "status": "skipped", "path": target.to_string_lossy()}));
            continue;
        }
        if let Some(p) = existing.get(&key(&name)) {
            results.push(json!({"name": name, "directoryName": n, "status": "skipped", "path": p.to_string_lossy()}));
            continue;
        }
        // One skill the user selected that cannot be imported fails its own row. It used to abort the
        // whole call with a fault, which left the caller with no per-row answer for the skills that
        // would have imported fine.
        if size > max {
            results.push(json!({"name": name, "directoryName": n, "status": "failed", "path": target.to_string_lossy(),
                "error": format!("too large: {size} of {max} bytes allowed")}));
            continue;
        }
        if let Some(why) = refuse_reason(&src) {
            results.push(json!({"name": name, "directoryName": n, "status": "failed", "path": target.to_string_lossy(), "error": why}));
            continue;
        }
        match copy_dir(&src, &target) {
            Ok(()) => {
                existing.insert(key(&name), target.clone());
                results.push(json!({"name": name, "directoryName": n, "status": "synced", "path": target.to_string_lossy()}));
            }
            Err(e) => results.push(json!({"name": name, "directoryName": n, "status": "failed", "path": target.to_string_lossy(), "error": e})),
        }
    }
    Ok(json!({"results": results}))
}

/// The directory name a new skill gets. A name that cannot be reduced to one is refused rather than
/// silently cleaned, because a silently changed name is a skill the user cannot find afterwards.
fn slug_of(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() { return Err("the name is empty".to_string()) }
    if n.starts_with('.') { return Err(format!("the name starts with a dot: {name}")) }
    let mut out = String::new();
    for ch in n.chars() {
        if ch.is_alphanumeric() {
            for l in ch.to_lowercase() { out.push(l) }
        } else if ch == '-' || ch == '_' || ch.is_whitespace() {
            if !out.ends_with('-') { out.push('-') }
        } else {
            return Err(format!("the name has {ch:?}, which cannot be in a directory name: {name}"));
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { return Err(format!("the name has no letters or digits: {name}")) }
    Ok(out)
}

/// Frontmatter values are one line each; newlines are flattened rather than quoted, so nothing depends on
/// how the loose parser treats quotes.
fn one_line(s: &str) -> String { s.replace(['\n', '\r'], " ").trim().to_string() }

/// The SKILL.md for a new skill: the two frontmatter fields `skills::parse_skill` reads, then the body.
/// Values are flattened to one line rather than quoted, so nothing here depends on how the loose
/// frontmatter parser treats quotes.
fn render_skill_md(name: &str, description: &str, body: &str) -> String {
    format!("---\nname: {name}\ndescription: {description}\n---\n\n{}\n", body.trim_end())
}

/// Write one new skill. Refuses an existing directory and an existing skill name instead of overwriting,
/// and refuses a name it cannot turn into a directory name. The frontmatter is the shape the catalog
/// parser reads, so a created skill shows up in the list, the mention popup and the Skill tool.
pub fn create(storage: &Path, home: &Path, name: &str, description: &str, body: &str, max: u64) -> Result<Value, String> {
    let slug = slug_of(name).map_err(|why| format!("not a usable skill name: {why}"))?;
    let flat_name = one_line(name);
    let flat_desc = one_line(description);
    let content = render_skill_md(&flat_name, &flat_desc, body);
    if content.len() as u64 > max { return Err(format!("sizeLimit:skill-md:{}:{max}", content.len())) }
    require_writable(storage)?;
    let target_root = storage.join("skills");
    let dir = archive::resolve_within(&target_root, &slug)?;
    if dir.exists() {
        return Err(format!("a skill already exists at {}", dir.to_string_lossy()));
    }
    if let Some(p) = existing_by_name(storage, home).get(&key(&flat_name)) {
        return Err(format!("a skill named {flat_name} already exists at {}", p.to_string_lossy()));
    }
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.to_string_lossy()))?;
    let md = dir.join("SKILL.md");
    crate::mcp::write_text_atomic(&md, &content).map_err(|e| format!("{}: {e}", md.to_string_lossy()))?;
    // The file has to parse back as the skill that was asked for. A directory with a SKILL.md that the
    // catalog parser does not read is not a skill, and a write that leaves one behind is worse than a
    // write that fails: it looks installed.
    let back = fs::read_to_string(&md).map_err(|e| format!("{}: {e}", md.to_string_lossy()))?;
    let parsed = skills::parse_skill(&back, &md, "user");
    if parsed.name != flat_name || parsed.description != flat_desc {
        let _ = fs::remove_dir_all(&dir);
        return Err(format!(
            "the SKILL.md written for {slug} does not parse back as the skill asked for: name {:?}, description {:?}",
            parsed.name, parsed.description
        ));
    }
    Ok(json!({"name": flat_name, "directoryName": slug, "status": "created", "path": md.to_string_lossy()}))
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

#[cfg(test)]
mod write_tests {
    use super::*;

    /// A home with an empty user skill root, which is what a fresh install looks like.
    fn home() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().to_path_buf();
        let storage = home.join(".zcode");
        fs::create_dir_all(storage.join("skills")).unwrap();
        (d, home, storage)
    }

    #[test]
    fn create_writes_a_skill_the_catalog_parser_reads() {
        let (_d, home, st) = home();
        let out = create(&st, &home, "Code Review", "Reviews a diff.", "Step one.\n", MAX_SKILL_MD).unwrap();
        assert_eq!(out["directoryName"], json!("code-review"), "{out}");
        let md = PathBuf::from(out["path"].as_str().unwrap());
        assert_eq!(md.file_name().unwrap(), "SKILL.md");
        let text = fs::read_to_string(&md).unwrap();
        // The parser the catalog and the Skill tool both use is the contract, so it is what the test asks.
        let skill = skills::parse_skill(&text, &md, "user");
        assert_eq!(skill.name, "Code Review");
        assert_eq!(skill.description, "Reviews a diff.");
        assert!(skill.body.contains("Step one."), "{}", skill.body);
        // It is a candidate immediately: the import list and the created skill agree.
        let cands = candidates(&st, &home);
        assert!(cands.iter().any(|c| c["directoryName"] == json!("code-review")), "{cands:?}");
    }

    #[test]
    fn create_refuses_an_existing_skill_and_an_unsafe_name() {
        let (_d, home, st) = home();
        create(&st, &home, "code review", "", "", MAX_SKILL_MD).unwrap();
        let err = create(&st, &home, "Code Review", "", "", MAX_SKILL_MD).unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        // Same directory name, so the second create is refused before it can overwrite anything.
        let err = create(&st, &home, "code/review", "", "", MAX_SKILL_MD).unwrap_err();
        assert!(err.contains("not a usable skill name"), "{err}");
        let err = create(&st, &home, "   ", "", "", MAX_SKILL_MD).unwrap_err();
        assert!(err.contains("not a usable skill name"), "{err}");
        // Nothing was written by the refused calls: one directory, one SKILL.md.
        let dirs: Vec<_> = fs::read_dir(st.join("skills")).unwrap().flatten().collect();
        assert_eq!(dirs.len(), 1, "{dirs:?}");
    }

    #[test]
    fn import_local_copies_a_candidate_and_refuses_a_name_that_is_not_one() {
        let (_d, home, st) = home();
        // A skill in the agents root, which is a candidate but not yet in the user root.
        let src = home.join(".agents").join("skills").join("helper");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("SKILL.md"), "---\nname: helper\ndescription: Helps.\n---\n\nBody.\n").unwrap();
        let out = import_local(&st, &home, &["helper".to_string()], MAX_ARCHIVE).unwrap();
        assert_eq!(out["results"][0]["status"], json!("synced"), "{out}");
        assert!(st.join("skills").join("helper").join("SKILL.md").is_file());
        // A name that is not a candidate is refused, not resolved into an arbitrary path.
        let err = import_local(&st, &home, &["../../etc".to_string()], MAX_ARCHIVE).unwrap_err();
        assert!(err.contains("not a skill candidate"), "{err}");
        let err = import_local(&st, &home, &[], MAX_ARCHIVE).unwrap_err();
        assert!(err.contains("no skills selected"), "{err}");
    }

    /// A skill that would land broken fails its own row and says why, and the skill beside it still
    /// imports: one bad selection is not allowed to take the whole batch down.
    #[test]
    fn import_local_reports_a_broken_candidate_on_its_own_row() {
        let (_d, home, st) = home();
        let good = home.join(".agents").join("skills").join("good");
        fs::create_dir_all(&good).unwrap();
        fs::write(good.join("SKILL.md"), "---\nname: good\ndescription: Fine.\n---\n\nBody.\n").unwrap();
        // Opens with --- and never closes it: `split` reads that as no frontmatter at all, so the skill
        // would import and lose its whole header without a word.
        let broken = home.join(".agents").join("skills").join("broken");
        fs::create_dir_all(&broken).unwrap();
        fs::write(broken.join("SKILL.md"), "---\nname: broken\ndescription: Lost.\n\nBody.\n").unwrap();
        let out = import_local(&st, &home, &["broken".to_string(), "good".to_string()], MAX_ARCHIVE).unwrap();
        let rows = out["results"].as_array().unwrap();
        assert_eq!(rows[0]["status"], json!("failed"), "{out}");
        assert!(rows[0]["error"].as_str().unwrap().contains("never closed"), "{out}");
        assert_eq!(rows[1]["status"], json!("synced"), "{out}");
        assert!(st.join("skills").join("good").join("SKILL.md").is_file());
        assert!(!st.join("skills").join("broken").exists(), "a refused candidate must not leave a directory");
    }

    /// The probe is the gate both writes ask, so its failing branch is the one that matters: a root under
    /// a regular file cannot be created by any user, root included.
    #[test]
    fn the_write_probe_reports_the_path_and_the_reason_when_it_cannot_write() {
        let d = tempfile::tempdir().unwrap();
        let blocker = d.path().join("blocker");
        fs::write(&blocker, b"not a directory").unwrap();
        let storage = blocker.join("home").join(".zcode");
        let probe = write_probe(&storage);
        assert_eq!(probe["writable"], json!(false), "{probe}");
        assert_eq!(probe["path"].as_str().unwrap(), storage.join("skills").to_string_lossy());
        assert!(!probe["error"].as_str().unwrap_or_default().is_empty(), "{probe}");
        let err = create(&storage, d.path(), "x", "", "", MAX_SKILL_MD).unwrap_err();
        assert!(err.contains("is not writable"), "the write refuses before writing: {err}");
    }
}
