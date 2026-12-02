//! User-chosen folders the agent may read and write (all-files access mode), added at runtime and persisted in
//! `<files_dir>/user-roots.json`. One process-wide set: the agent tools' sandbox (`ToolsConfig::dyn_roots`), the hub's
//! `allowed_roots` check and the `access` channel all read it.
//!
//! Sessions created after an add see the new root (permissions are computed when a session is created); a session that
//! is already open keeps its roots, and its own cwd is always allowed.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

static ROOTS: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());
static FILE: RwLock<Option<PathBuf>> = RwLock::new(None);
static ACTIVE: RwLock<Option<PathBuf>> = RwLock::new(None);

fn rd<T>(l: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    l.read().unwrap_or_else(|e| e.into_inner())
}
fn wr<T>(l: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    l.write().unwrap_or_else(|e| e.into_inner())
}

/// Load the persisted set (roots that no longer exist are dropped) and remember where to save.
pub fn init(files_dir: &Path) {
    let file = files_dir.join("user-roots.json");
    let loaded: Vec<PathBuf> = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .collect();
    *wr(&ROOTS) = loaded;
    *wr(&FILE) = Some(file.clone());
    let active = std::fs::read_to_string(file.with_file_name("active-workspace.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<String>(&t).ok())
        .map(PathBuf::from)
        .filter(|p| p.is_dir());
    *wr(&ACTIVE) = active;
}

pub fn list() -> Vec<PathBuf> {
    rd(&ROOTS).clone()
}

/// Closure form for `ToolsConfig::dyn_roots` and `HubConfig::dyn_allowed_roots`.
pub fn source() -> Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync> {
    Arc::new(list)
}

fn persist() -> Result<(), String> {
    let Some(f) = rd(&FILE).clone() else { return Ok(()) };
    let v: Vec<String> = rd(&ROOTS).iter().map(|p| p.to_string_lossy().into_owned()).collect();
    let tmp = f.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(&v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &f).map_err(|e| e.to_string())
}

/// Add a folder. It must be an absolute, existing directory and not the filesystem root.
pub fn add(path: &str) -> Result<PathBuf, String> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err("path must be absolute".into());
    }
    let canon = std::fs::canonicalize(p).map_err(|e| format!("cannot open {path}: {e}"))?;
    if !canon.is_dir() {
        return Err("not a directory".into());
    }
    if canon.parent().is_none() {
        return Err("the filesystem root cannot be added".into());
    }
    {
        let mut g = wr(&ROOTS);
        if !g.contains(&canon) {
            g.push(canon.clone());
        }
    }
    persist()?;
    Ok(canon)
}

pub fn remove(path: &str) -> Result<bool, String> {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
    let removed = {
        let mut g = wr(&ROOTS);
        let n = g.len();
        g.retain(|r| *r != canon && r.as_path() != Path::new(path));
        g.len() != n
    };
    persist()?;
    Ok(removed)
}

/// Whether the process can list shared storage (what all-files access grants). `None` when there is no shared storage.
pub fn shared_storage_readable() -> Option<bool> {
    let p = Path::new("/storage/emulated/0");
    p.exists().then(|| std::fs::read_dir(p).is_ok())
}

/// The folder the user last picked as the active workspace (survives relaunch); None if unset or gone.
pub fn active() -> Option<PathBuf> {
    rd(&ACTIVE).clone().filter(|p| p.is_dir())
}

/// Persist the active workspace folder (`None` clears it). The path is stored as given (absolute, existing dir).
pub fn set_active(path: Option<&str>) -> Result<Option<PathBuf>, String> {
    let v = match path.filter(|p| !p.is_empty()) {
        None => None,
        Some(p) => {
            let pb = PathBuf::from(p);
            if !pb.is_absolute() || !pb.is_dir() {
                return Err(format!("not an existing absolute directory: {p}"));
            }
            Some(pb)
        }
    };
    *wr(&ACTIVE) = v.clone();
    if let Some(f) = rd(&FILE).clone() {
        let f = f.with_file_name("active-workspace.json");
        match &v {
            Some(p) => {
                let tmp = f.with_extension("json.tmp");
                std::fs::write(&tmp, serde_json::to_vec(&p.to_string_lossy()).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                std::fs::rename(&tmp, &f).map_err(|e| e.to_string())?;
            }
            None => {
                let _ = std::fs::remove_file(&f);
            }
        }
    }
    Ok(v)
}

/// First-run default: when no active workspace was ever chosen, make `default` the active one.
/// The default is NOT added to the user-chosen roots (it is already inside files_dir or passed by Kotlin).
pub fn ensure_active_default(default: &Path) {
    if active().is_none() {
        if let Err(e) = set_active(Some(&default.to_string_lossy())) {
            log::warn!("REEV default active workspace not set: {e}");
        }
    }
}

/// Backend of the `access` hub channel.
pub fn call(cmd: &str, args: &Value) -> Result<Value, String> {
    let path = || args.get("path").and_then(Value::as_str).ok_or_else(|| "path required".to_string());
    match cmd {
        "status" | "listRoots" => Ok(json!({
            "roots": list().iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "sharedStorageReadable": shared_storage_readable(),
            "activeWorkspace": active().map(|p| p.to_string_lossy().into_owned()),
        })),
        "getActiveWorkspace" => Ok(json!({"activeWorkspace": active().map(|p| p.to_string_lossy().into_owned())})),
        "setActiveWorkspace" => {
            let v = set_active(args.get("path").and_then(Value::as_str))?;
            Ok(json!({"activeWorkspace": v.map(|p| p.to_string_lossy().into_owned())}))
        }
        "addRoot" => {
            let p = add(path()?)?;
            Ok(json!({"added": p.to_string_lossy(), "roots": list().iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>()}))
        }
        "removeRoot" => Ok(json!({"removed": remove(path()?)?, "roots": list().iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>()})),
        _ => Err(format!("unknown access command: {cmd}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_validates_persists_and_reloads() {
        let d = std::env::temp_dir().join(format!("ur-{}", std::process::id()));
        let files = d.join("files");
        let folder = d.join("Docs");
        std::fs::create_dir_all(&files).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(d.join("f.txt"), "x").unwrap();
        init(&files);
        assert!(list().is_empty());
        assert!(add("relative/dir").is_err());
        assert!(add(d.join("f.txt").to_str().unwrap()).is_err());
        assert!(add("/").is_err());
        let c = add(folder.to_str().unwrap()).unwrap();
        assert_eq!(list(), vec![c.clone()]);
        assert!(add(folder.to_str().unwrap()).is_ok());
        assert_eq!(list().len(), 1, "no duplicates");
        init(&files); // reload from disk
        assert_eq!(list(), vec![c.clone()]);
        assert_eq!(call("status", &json!({})).unwrap()["roots"][0], json!(c.to_string_lossy()));
        assert!(active().is_none());
        assert!(set_active(Some("relative")).is_err());
        set_active(Some(folder.to_str().unwrap())).unwrap();
        init(&files);
        assert_eq!(active(), Some(folder.clone()), "active workspace survives relaunch");
        set_active(None).unwrap();
        init(&files);
        assert!(active().is_none());
        assert_eq!(remove(folder.to_str().unwrap()), Ok(true));
        assert!(list().is_empty());
        init(&files);
        assert!(list().is_empty());
        // ensure_active_default: fills only an unset active workspace, persists, never overrides a choice
        let ws = d.join("workspace");
        let other = d.join("other");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        assert!(active().is_none());
        ensure_active_default(&ws);
        assert_eq!(active(), Some(ws.clone()));
        init(&files);
        assert_eq!(active(), Some(ws.clone()), "default active workspace survives relaunch");
        set_active(Some(other.to_str().unwrap())).unwrap();
        ensure_active_default(&ws);
        assert_eq!(active(), Some(other.clone()), "an explicit choice is never overridden");
        set_active(None).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
