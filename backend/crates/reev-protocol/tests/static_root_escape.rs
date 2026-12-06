#![cfg(feature = "ws")]
//! The static-file exemption is the widest hole in the hub's HTTP gate: a GET on any path that is not `/ws`,
//! `/ws/*` or `/api/*` is served from `static_root` with no credential, because the listener is loopback-only and
//! the files are the web UI. That is only survivable while "served from static_root" cannot become "read from the
//! filesystem", so this pins the resolver itself: every escape vector must resolve to nothing, and a real file
//! inside the root must still resolve.
use reev_protocol::http_routes::resolve_static_file;
use std::path::{Path, PathBuf};

fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("web");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("index.html"), "<title>reev</title>").unwrap();
    std::fs::write(root.join("assets/app.js"), "console.log(1)").unwrap();
    std::fs::write(root.join("assets/index.html"), "<p>assets</p>").unwrap();
    // Two things that must never be reachable: a file beside the root, and a file above it.
    std::fs::write(t.path().join("secret.txt"), "SECRET").unwrap();
    std::fs::create_dir_all(t.path().join("other")).unwrap();
    std::fs::write(t.path().join("other/secret.txt"), "SECRET").unwrap();
    let real_root = std::fs::canonicalize(&root).unwrap();
    (t, root, real_root)
}

fn assert_inside(real_root: &Path, got: Option<PathBuf>, vector: &str) {
    let Some(p) = got else { return };
    let real = std::fs::canonicalize(&p).unwrap_or(p);
    assert!(real.starts_with(real_root), "{vector} escaped the root: {}", real.display());
    let body = std::fs::read_to_string(&real).unwrap_or_default();
    assert!(!body.contains("SECRET"), "{vector} served a file from outside the root: {}", real.display());
}

#[test]
fn no_path_resolves_outside_the_static_root() {
    let (_t, root, real_root) = setup();
    let vectors = [
        // raw traversal, and the same through a subdirectory
        "/../secret.txt",
        "/assets/../../secret.txt",
        "/assets/../../../secret.txt",
        "/./../secret.txt",
        // percent-encoded, upper and lower case, and an encoded separator
        "/%2e%2e/secret.txt",
        "/%2E%2E/secret.txt",
        "/assets%2f..%2f..%2fsecret.txt",
        "/%2e%2e%2fsecret.txt",
        // absolute, doubled-slash, and drive-qualified
        "/etc/passwd",
        "//etc/passwd",
        "/C:/Windows/win.ini",
        "/c:secret.txt",
        // traversal that lands on a sibling whose name shares the root's prefix
        "/../website/secret.txt",
        "/../other/secret.txt",
    ];
    for v in vectors {
        assert_inside(&real_root, resolve_static_file(&root, v, true), v);
        assert_inside(&real_root, resolve_static_file(&root, v, false), v);
    }
}

#[test]
fn a_symlink_inside_the_root_cannot_point_out_of_it() {
    let (t, root, real_root) = setup();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(t.path().join("secret.txt"), root.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(t.path().join("other"), root.join("linkdir")).unwrap();
        for v in ["/link.txt", "/linkdir/secret.txt"] {
            assert_inside(&real_root, resolve_static_file(&root, v, false), v);
        }
    }
    let _ = (&t, &root);
}

#[test]
fn a_null_byte_and_invalid_utf8_resolve_to_nothing() {
    let (_t, root, _real) = setup();
    assert_eq!(resolve_static_file(&root, "/index.html%00.png", true), None);
    assert_eq!(resolve_static_file(&root, "/%ff%fe", true), None);
}

#[test]
fn a_real_file_inside_the_root_still_serves() {
    // The control: without this, every assertion above would pass on a resolver that returns None for everything.
    let (_t, root, real_root) = setup();
    let index = resolve_static_file(&root, "/", false).expect("/ maps to index.html");
    assert_eq!(index, real_root.join("index.html"));
    let asset = resolve_static_file(&root, "/assets/app.js", false).expect("a real asset serves");
    assert_eq!(asset, real_root.join("assets/app.js"));
    let dir = resolve_static_file(&root, "/assets", false).expect("a directory serves its own index");
    assert_eq!(dir, real_root.join("assets/index.html"));
    // SPA fallback for an unknown path, and never for a token-protected one.
    assert_eq!(resolve_static_file(&root, "/session/abc", true), Some(real_root.join("index.html")));
    assert_eq!(resolve_static_file(&root, "/api/v1/unknown", true), None);
    assert_eq!(resolve_static_file(&root, "/session/abc", false), None);
}
