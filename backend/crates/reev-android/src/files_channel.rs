//! `files` hub channel: the Files tab's list / read / write / create / delete / rename over the sandbox roots
//! (workspace + files_dir + every user-chosen root from `user_roots`). Paths are absolute; the nearest existing
//! ancestor is canonicalized (symlinks cannot escape) and `..` is refused. Roots themselves cannot be deleted/renamed.
use crate::user_roots;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

pub const COMMANDS: &[&str] = &["list", "stat", "read", "write", "create", "delete", "rename"];
const READ_MAX: u64 = 8 * 1024 * 1024;
const LIST_MAX: usize = 5000;

fn canon_best(p: &Path) -> Option<PathBuf> {
    // canonicalize the longest existing prefix, then re-append the rest
    let mut rest = vec![];
    let mut cur = p.to_path_buf();
    loop {
        if let Ok(c) = std::fs::canonicalize(&cur) {
            return Some(rest.iter().rev().fold(c, |a, r: &std::ffi::OsString| a.join(r)));
        }
        let name = cur.file_name()?.to_os_string();
        rest.push(name);
        if !cur.pop() {
            return None;
        }
    }
}

fn resolve(path: &str, static_roots: &[PathBuf]) -> Result<(PathBuf, bool), String> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err("path must be absolute".into());
    }
    if p.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("'..' is not allowed".into());
    }
    let real = canon_best(p).ok_or("path not accessible")?;
    let mut is_root = false;
    let allowed = static_roots.iter().cloned().chain(user_roots::list()).filter_map(|r| std::fs::canonicalize(r).ok()).any(|r| {
        if real == r {
            is_root = true;
        }
        real.starts_with(&r)
    });
    if !allowed {
        return Err("path is outside the allowed roots (grant access to this folder first)".into());
    }
    Ok((real, is_root))
}

fn entry(p: &Path) -> Value {
    let md = std::fs::symlink_metadata(p).ok();
    let (dir, size, mtime) = md
        .map(|m| (m.is_dir(), m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)))
        .unwrap_or((false, 0, 0));
    json!({"name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "path": p.to_string_lossy(), "type": if dir { "dir" } else { "file" }, "size": size, "modifiedAt": mtime})
}

pub fn call(cmd: &str, args: &Value, static_roots: &[PathBuf]) -> Result<Value, String> {
    let get = |k: &str| args.get(k).and_then(Value::as_str).ok_or_else(|| format!("{k} required"));
    let io = |e: std::io::Error| e.to_string();
    match cmd {
        "list" => {
            let (p, _) = resolve(get("path")?, static_roots)?;
            let mut v: Vec<Value> = std::fs::read_dir(&p).map_err(io)?.flatten().take(LIST_MAX + 1).map(|e| entry(&e.path())).collect();
            let truncated = v.len() > LIST_MAX;
            v.truncate(LIST_MAX);
            v.sort_by(|a, b| (a["type"] != "dir", a["name"].as_str().unwrap_or("").to_lowercase()).cmp(&(b["type"] != "dir", b["name"].as_str().unwrap_or("").to_lowercase())));
            Ok(json!({"path": p.to_string_lossy(), "entries": v, "truncated": truncated}))
        }
        "stat" => {
            let (p, _) = resolve(get("path")?, static_roots)?;
            if !p.exists() {
                return Ok(json!({"exists": false}));
            }
            let mut e = entry(&p);
            e["exists"] = json!(true);
            Ok(e)
        }
        "read" => {
            let (p, _) = resolve(get("path")?, static_roots)?;
            let max = args.get("maxBytes").and_then(Value::as_u64).unwrap_or(READ_MAX).min(READ_MAX);
            let len = std::fs::metadata(&p).map_err(io)?.len();
            if len > max {
                return Err(format!("file is {len} bytes, limit {max}"));
            }
            let bytes = std::fs::read(&p).map_err(io)?;
            match String::from_utf8(bytes) {
                Ok(t) => Ok(json!({"path": p.to_string_lossy(), "encoding": "utf8", "content": t, "size": len})),
                Err(e) => Ok(json!({"path": p.to_string_lossy(), "encoding": "base64", "content": reev_protocol::binary::base64_encode(e.as_bytes()), "size": len})),
            }
        }
        "write" => {
            let (p, root) = resolve(get("path")?, static_roots)?;
            if root || p.is_dir() {
                return Err("path is a directory".into());
            }
            let content = get("content")?;
            let bytes = if args.get("encoding").and_then(Value::as_str) == Some("base64") {
                reev_protocol::binary::base64_decode(content).ok_or("invalid base64")?
            } else {
                content.as_bytes().to_vec()
            };
            if bytes.len() as u64 > READ_MAX * 4 {
                return Err("content too large".into());
            }
            if args.get("createDirs").and_then(Value::as_bool).unwrap_or(false) {
                if let Some(d) = p.parent() {
                    std::fs::create_dir_all(d).map_err(io)?;
                }
            }
            if args.get("overwrite").and_then(Value::as_bool) == Some(false) && p.exists() {
                return Err("file exists".into());
            }
            std::fs::write(&p, &bytes).map_err(io)?;
            Ok(entry(&p))
        }
        "create" => {
            let (p, _) = resolve(get("path")?, static_roots)?;
            if p.exists() {
                return Err("already exists".into());
            }
            match args.get("kind").and_then(Value::as_str).unwrap_or("file") {
                "dir" | "directory" => std::fs::create_dir_all(&p).map_err(io)?,
                "file" => {
                    if let Some(d) = p.parent() {
                        std::fs::create_dir_all(d).map_err(io)?;
                    }
                    std::fs::File::create(&p).map_err(io)?;
                }
                k => return Err(format!("unknown kind {k}")),
            }
            Ok(entry(&p))
        }
        "delete" => {
            let (p, root) = resolve(get("path")?, static_roots)?;
            if root {
                return Err("an access root cannot be deleted".into());
            }
            let md = std::fs::symlink_metadata(&p).map_err(io)?;
            if md.is_dir() {
                if args.get("recursive").and_then(Value::as_bool).unwrap_or(false) {
                    std::fs::remove_dir_all(&p).map_err(io)?
                } else {
                    std::fs::remove_dir(&p).map_err(|e| format!("{e} (pass recursive:true for a non-empty folder)"))?
                }
            } else {
                std::fs::remove_file(&p).map_err(io)?
            }
            Ok(json!({"deleted": p.to_string_lossy()}))
        }
        "rename" => {
            let (from, root) = resolve(get("from")?, static_roots)?;
            let (to, _) = resolve(get("to")?, static_roots)?;
            if root {
                return Err("an access root cannot be renamed".into());
            }
            if to.exists() {
                return Err("target exists".into());
            }
            std::fs::rename(&from, &to).map_err(io)?;
            Ok(entry(&to))
        }
        _ => Err(format!("unknown files command: {cmd}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crud_inside_roots_and_refusals_outside() {
        let d = std::env::temp_dir().join(format!("fc-{}", std::process::id()));
        let ws = d.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let other = d.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let roots = vec![ws.clone()];
        let p = |s: &str| ws.join(s).to_string_lossy().to_string();
        call("create", &json!({"path": p("sub"), "kind": "dir"}), &roots).unwrap();
        call("write", &json!({"path": p("sub/a.txt"), "content": "héllo"}), &roots).unwrap();
        assert_eq!(call("read", &json!({"path": p("sub/a.txt")}), &roots).unwrap()["content"], "héllo");
        let l = call("list", &json!({"path": p("sub")}), &roots).unwrap();
        assert_eq!(l["entries"][0]["name"], "a.txt");
        call("rename", &json!({"from": p("sub/a.txt"), "to": p("sub/b.txt")}), &roots).unwrap();
        assert_eq!(call("stat", &json!({"path": p("sub/a.txt")}), &roots).unwrap()["exists"], false);
        assert!(call("delete", &json!({"path": p("sub")}), &roots).is_err(), "non-empty needs recursive");
        call("delete", &json!({"path": p("sub"), "recursive": true}), &roots).unwrap();
        // refusals
        let out = other.join("x.txt").to_string_lossy().to_string();
        assert!(call("write", &json!({"path": out, "content": "x"}), &roots).is_err());
        assert!(call("read", &json!({"path": format!("{}/../other/x.txt", ws.display())}), &roots).is_err());
        assert!(call("delete", &json!({"path": ws.to_string_lossy()}), &roots).is_err());
        assert!(call("list", &json!({"path": "relative"}), &roots).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&other, ws.join("link")).unwrap();
            assert!(call("write", &json!({"path": p("link/x.txt"), "content": "x"}), &roots).is_err(), "symlink escape");
        }
        // a granted user root opens it
        user_roots::init(&d.join("filesdir"));
        std::fs::create_dir_all(d.join("filesdir")).unwrap();
        user_roots::add(other.to_str().unwrap()).unwrap();
        call("write", &json!({"path": other.join("ok.txt").to_string_lossy(), "content": "y"}), &roots).unwrap();
    }
}
