//! gen-ui files adapter tests (files.ts): traversal, symlink, TOCTOU, size cap, fragment check.
use reev_services::gen_ui_files::{assert_gen_ui_fragment, read_gen_ui_document, read_gen_ui_document_with, GEN_UI_HTML_MAX_BYTES};
use serde_json::json;
use std::fs;
use std::path::Path;

fn target(root: &Path, path: &Path) -> serde_json::Value {
    json!({"workspacePath": root.join("ws").to_string_lossy(), "sessionId": "s1", "path": path.to_string_lossy()})
}

fn setup() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("out");
    fs::create_dir_all(root.join("ws/.zcode/gen-ui")).unwrap();
    (t, root)
}

fn write(root: &Path, rel: &str, body: &[u8]) -> std::path::PathBuf {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, body).unwrap();
    p
}

#[test]
fn reads_plain_fragment() {
    let (_t, root) = setup();
    let f = write(&root, "ws/.zcode/gen-ui/chart.html", b"<div>hello</div>");
    let doc = read_gen_ui_document(&target(&root, &f), root.to_str().unwrap()).unwrap();
    assert_eq!(doc.html, "<div>hello</div>");
    assert!(doc.path.ends_with("chart.html"));
}

#[test]
fn rejects_document_level_elements() {
    for bad in [
        "<!doctype html><div/>",
        "<!DOCTYPE html>",
        "<html><div/></html>",
        "<HEAD></HEAD>",
        "</body>",
        "<body class=x>",
    ] {
        assert_eq!(assert_gen_ui_fragment(bad).unwrap_err().to_string(), "Gen UI requires an HTML fragment", "{bad}");
    }
    for ok in ["<div>html</div>", "<span>body of text</span>", "header < x >"] {
        assert!(assert_gen_ui_fragment(ok).is_ok(), "{ok}");
    }
}

#[test]
fn rejects_relative_paths() {
    let (_t, root) = setup();
    let f = write(&root, "ws/.zcode/gen-ui/a.html", b"<div/>");
    // a relative `path` is rejected by genUiPathSchema before the executor-path check (TS order)
    let mut v = target(&root, &f);
    v["path"] = json!("ws/a.html");
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Expected an absolute executor path to a lowercase-hyphenated HTML file"
    );
    // a relative output root passes the schema and hits the executor-path check
    let v = target(&root, &f);
    assert_eq!(read_gen_ui_document(&v, "relative/root").unwrap_err().to_string(), "Invalid executor path");
}

#[test]
fn rejects_traversal_outside_root() {
    let (_t, root) = setup();
    let outside = write(_t.path(), "secret.html", b"<div>secret</div>");
    let v = target(&root, &outside);
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Gen UI file is outside the host output directory"
    );
    // a path containing `..` is rejected by genUiPathSchema before normalization (TS order)
    let tricky = root.join("ws/../ws/.zcode/gen-ui/b.html");
    let v = target(&root, &tricky);
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Expected an absolute executor path to a lowercase-hyphenated HTML file"
    );
    // the root itself as the path is rejected by the schema (no .html basename, TS order)
    let v = target(&root, &root);
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Expected an absolute executor path to a lowercase-hyphenated HTML file"
    );
}

#[test]
fn rejects_symlink_segments() {
    let (_t, root) = setup();
    let real = write(_t.path(), "real/c.html", b"<div/>");
    let link_dir = root.join("ws/linkdir");
    std::os::unix::fs::symlink(real.parent().unwrap(), &link_dir).unwrap();
    let v = target(&root, &link_dir.join("c.html"));
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Gen UI does not read symbolic links"
    );
    // symlink as the final segment
    let inside = write(&root, "ws/.zcode/gen-ui/d.html", b"<div/>");
    let link_file = root.join("ws/.zcode/gen-ui/e.html");
    std::os::unix::fs::symlink(&inside, &link_file).unwrap();
    let v = target(&root, &link_file);
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Gen UI does not read symbolic links"
    );
}

#[test]
fn rejects_oversize_and_non_file() {
    let (_t, root) = setup();
    let big = write(&root, "ws/.zcode/gen-ui/big.html", &vec![b'x'; GEN_UI_HTML_MAX_BYTES + 1]);
    let v = target(&root, &big);
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Gen UI requires a regular file under 5 MB"
    );
    let exact = write(&root, "ws/.zcode/gen-ui/exact.html", &vec![b'x'; GEN_UI_HTML_MAX_BYTES]);
    let v = target(&root, &exact);
    assert!(read_gen_ui_document(&v, root.to_str().unwrap()).is_ok());
    // a directory whose name passes the schema fails the regular-file gate
    let dir = root.join("ws/.zcode/gen-ui/dir.html");
    fs::create_dir_all(&dir).unwrap();
    let v = target(&root, &dir);
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "Gen UI requires a regular file under 5 MB"
    );
}

#[test]
fn rejects_invalid_utf8() {
    let (_t, root) = setup();
    let f = write(&root, "ws/.zcode/gen-ui/bad.html", &[0xff, 0xfe, 0xfd]);
    let v = target(&root, &f);
    assert_eq!(
        read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err().to_string(),
        "The encoded data was not valid for encoding utf-8"
    );
}

#[test]
fn detects_file_swapped_between_lstat_and_open() {
    let (_t, root) = setup();
    let f = write(&root, "ws/.zcode/gen-ui/swap.html", b"<div>one</div>");
    let other = write(&root, "ws/.zcode/gen-ui/other.html", b"<div>two</div>");
    let f2 = f.clone();
    let v = target(&root, &f);
    let err = read_gen_ui_document_with(&v, root.to_str().unwrap(), move || {
        // TOCTOU: atomically replace the target with a different file after the identity lstat.
        fs::rename(&other, &f2).unwrap();
    })
    .unwrap_err();
    assert_eq!(err.to_string(), "Gen UI file changed while opening");
}

#[test]
fn missing_file_surfaces_io_error() {
    let (_t, root) = setup();
    let v = target(&root, &root.join("ws/.zcode/gen-ui/missing.html"));
    let err = read_gen_ui_document(&v, root.to_str().unwrap()).unwrap_err();
    assert!(matches!(err, reev_services::ServiceError::Io(_)));
}
