//! `EngineConfig.mention_reader`: reads the file behind an `@`-mention for the engine's mention expansion.
//! The engine already refuses `..` and absolute paths outside the cwd; this is the filesystem half:
//! canonicalize both sides, refuse anything (symlinks included) that resolves outside the workspace, refuse
//! non-regular files, skip secret-bearing files, and bound the read.
use std::io::Read;
use std::path::{Component, Path};

/// Hard cap on bytes read per file (the engine applies its own character caps on top).
const MAX_READ_BYTES: u64 = 512 * 1024;

/// Secret-bearing file by name or directory. Conservative: a mention of one of these is skipped, not expanded.
pub fn is_secret_path(rel: &Path) -> bool {
    const SECRET_DIRS: [&str; 6] = [".ssh", ".aws", ".gnupg", ".kube", ".docker", ".git"];
    let comps: Vec<String> = rel.components().filter_map(|c| if let Component::Normal(s) = c { Some(s.to_string_lossy().to_lowercase()) } else { None }).collect();
    let Some((name, dirs)) = comps.split_last() else { return true };
    if dirs.iter().any(|d| SECRET_DIRS.contains(&d.as_str())) {
        return true;
    }
    let exact = [".netrc", ".npmrc", ".pypirc", ".pgpass", ".git-credentials", "credentials", "credentials.json", "secrets.json", "secrets.yml", "secrets.yaml", "service-account.json", "auth.json", "id_rsa", "id_dsa", "id_ecdsa", "id_ed25519", "wallet.dat"];
    if exact.contains(&name.as_str()) || name == ".env" || name.starts_with(".env.") || name.ends_with(".env") {
        return true;
    }
    ["pem", "key", "p12", "pfx", "keystore", "jks", "kdbx", "ppk", "asc", "gpg", "crt"].iter().any(|e| name.ends_with(&format!(".{e}")))
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
}

pub fn read_mention(cwd: &str, rel: &str) -> Result<String, String> {
    let root = std::fs::canonicalize(cwd).map_err(|_| "workspace not found".to_string())?;
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() || rel_path.components().any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir)) {
        return Err("path outside the workspace".into());
    }
    if is_secret_path(rel_path) {
        return Err("secret file skipped".into());
    }
    let full = std::fs::canonicalize(root.join(rel_path)).map_err(|_| "file not found".to_string())?;
    if !full.starts_with(&root) {
        return Err("path outside the workspace".into());
    }
    // the resolved target may be a secret reached through a harmless-looking link name
    if let Ok(resolved_rel) = full.strip_prefix(&root) {
        if is_secret_path(resolved_rel) {
            return Err("secret file skipped".into());
        }
    }
    let meta = std::fs::metadata(&full).map_err(|_| "file not found".to_string())?;
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    let mut buf = Vec::new();
    std::fs::File::open(&full).and_then(|f| f.take(MAX_READ_BYTES).read_to_end(&mut buf)).map_err(|e| e.to_string())?;
    if buf.contains(&0) {
        return Err("binary file skipped".into());
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_files_and_refuses_escapes_secrets_and_binaries() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("ws");
        std::fs::create_dir_all(ws.join("src")).unwrap();
        std::fs::write(ws.join("src/a.rs"), "fn a() {}\n").unwrap();
        std::fs::write(ws.join(".env"), "KEY=1").unwrap();
        std::fs::write(ws.join("bin.dat"), [1u8, 0, 2]).unwrap();
        std::fs::write(t.path().join("outside.txt"), "nope").unwrap();
        std::os::unix::fs::symlink(t.path().join("outside.txt"), ws.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(ws.join(".env"), ws.join("innocent.txt")).unwrap();
        let cwd = ws.to_str().unwrap();
        assert_eq!(read_mention(cwd, "src/a.rs").unwrap(), "fn a() {}\n");
        assert!(read_mention(cwd, ".env").unwrap_err().contains("secret"));
        assert!(read_mention(cwd, "innocent.txt").unwrap_err().contains("secret"));
        assert!(read_mention(cwd, "link.txt").unwrap_err().contains("outside"));
        assert!(read_mention(cwd, "../outside.txt").unwrap_err().contains("outside"));
        assert!(read_mention(cwd, "bin.dat").unwrap_err().contains("binary"));
        assert!(read_mention(cwd, "src").unwrap_err().contains("regular"));
        assert!(read_mention(cwd, "missing.rs").is_err());
        for p in ["server.pem", "a/.ssh/config", "x/id_rsa.pub", ".git/config", "prod.env", ".env.local"] {
            assert!(is_secret_path(Path::new(p)), "{p}");
        }
        assert!(!is_secret_path(Path::new("src/environment.rs")));
    }
}
