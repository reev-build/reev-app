use reev_snapshots::*;
use std::fs;
use std::path::PathBuf;

fn setup(cfg: Config) -> (tempfile::TempDir, PathBuf, SnapshotStore) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    let st = SnapshotStore::open(&d.path().join("st"), cfg).unwrap();
    (d, root, st)
}
fn snap(st: &mut SnapshotStore, root: &std::path::Path, paths: &[&str]) -> SnapshotId {
    let ps: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t", workspace_root: root, paths: &ps, label: None }).unwrap().id
}

#[test]
fn turn_summary_counts_lines_kinds_and_flags() {
    let (_d, root, mut st) = setup(Config { max_file_bytes: 200, ..Default::default() });
    fs::write(root.join("mod.rs"), "a\nb\nc\nd\n").unwrap();
    fs::write(root.join("gone.txt"), "1\n2\n").unwrap();
    fs::write(root.join("same.txt"), "x\n").unwrap();
    fs::write(root.join("img.bin"), [0u8, 1, 2, 3]).unwrap();
    fs::write(root.join("huge.txt"), "h".repeat(500)).unwrap();
    snap(&mut st, &root, &["mod.rs", "gone.txt", "same.txt", "img.bin", "huge.txt", "new.rs"]);
    fs::write(root.join("mod.rs"), "a\nB\nc\nd\ne\nf\n").unwrap(); // -1 (b) +3 (B,e,f)
    fs::remove_file(root.join("gone.txt")).unwrap();
    fs::write(root.join("img.bin"), [9u8, 9, 0]).unwrap();
    fs::write(root.join("huge.txt"), "changed").unwrap();
    fs::write(root.join("new.rs"), "l1\nl2\nl3\n").unwrap();
    let s = st.turn_summary("s", "t").unwrap().unwrap();
    let f = |p: &str| s.files.iter().find(|x| x.path == p).unwrap().clone();
    assert_eq!((f("mod.rs").kind, f("mod.rs").added, f("mod.rs").removed), (ChangeKind::Modified, Some(3), Some(1)));
    assert_eq!((f("gone.txt").kind, f("gone.txt").removed), (ChangeKind::Deleted, Some(2)));
    assert_eq!(f("same.txt").kind, ChangeKind::Unchanged);
    assert!(f("img.bin").binary && f("img.bin").added.is_none() && f("img.bin").kind == ChangeKind::Modified);
    let h = f("huge.txt");
    assert_eq!(h.kind, ChangeKind::Unknown);
    assert!(h.oversize && h.skipped_reason.as_deref().unwrap().starts_with("larger than"));
    assert_eq!((f("new.rs").kind, f("new.rs").added), (ChangeKind::Added, Some(3)));
    assert_eq!(s.changed_files, 5);
    assert_eq!((s.added, s.removed), (6, 3));
    assert_eq!(s.binary_files, 1);
    assert_eq!(s.unmeasured_files, 1);
    assert!(st.turn_summary("s", "nope").unwrap().is_none());
}

#[test]
fn turn_diff_is_a_unified_diff_and_respects_cap() {
    let (_d, root, mut st) = setup(Config::default());
    fs::write(root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let id = snap(&mut st, &root, &["a.txt", "b.txt"]);
    fs::write(root.join("a.txt"), "one\n2\nthree\n").unwrap();
    fs::write(root.join("b.txt"), "new file\n").unwrap();
    let (d, trunc) = st.turn_diff(id, 10_000).unwrap();
    assert!(!trunc);
    assert!(d.contains("--- a/a.txt\n+++ b/a.txt"), "{d}");
    assert!(d.contains("-two\n+2"));
    assert!(d.contains("--- /dev/null\n+++ b/b.txt"));
    let (small, trunc) = st.turn_diff(id, 60).unwrap();
    assert!(trunc && small.len() <= 60);
}

// Secrets are assembled at runtime so no literal credential-shaped strings live in the source.
fn aws() -> String { format!("{}{}", "AKIA", "IOSFODNN7EXAMPLE") }
fn gh() -> String { format!("{}{}", "ghp_", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8") }
fn ant() -> String { format!("{}{}", "sk-ant-", "api03-Zx9Qw8Er7Ty6Ui5Op4As3Df2Gh1Jk") }
fn oai() -> String { format!("{}{}", "sk-proj-", "Zx9Qw8Er7Ty6Ui5Op4As3Df2Gh1JkLmNbVc") }

#[test]
fn scan_text_finds_known_patterns_and_redacts() {
    let text = format!("let a = \"{}\";\ntoken: {}\nkey={}\nnote {}\n", aws(), gh(), ant(), oai());
    let f = scan_text(&text);
    let kinds: Vec<&str> = f.iter().map(|x| x.kind).collect();
    assert!(kinds.contains(&"aws-access-key") && kinds.contains(&"github-token") && kinds.contains(&"anthropic-key") && kinds.contains(&"openai-key"), "{kinds:?}");
    for x in &f {
        assert!(!x.redacted.contains(&aws()[4..]) && !x.redacted.contains(&gh()[8..]), "{x:?}");
        assert!(x.redacted.contains('…'));
    }
    assert_eq!(f.iter().find(|x| x.kind == "aws-access-key").unwrap().line, 1);
}

#[test]
fn private_keys_jwt_and_generic_assignments() {
    let pk = format!("-----BEGIN {} KEY-----", "RSA PRIVATE");
    assert_eq!(scan_text(&pk)[0].kind, "private-key");
    let jwt = format!("{}.{}.{}", "eyJhbGciOiJIUzI1NiJ9", "eyJzdWIiOiIxMjM0NTY3ODkwIn0", "dBjftJeZ4CVPmB92K27uhbUJU1p1rwW1gFWFOEjXk");
    assert_eq!(scan_text(&jwt)[0].kind, "jwt");
    let generic = format!("password = \"{}\"", "Zx9Qw8Er7Ty6Ui5Op4As");
    assert_eq!(scan_text(&generic)[0].kind, "generic-secret-assignment");
}

#[test]
fn placeholders_and_normal_code_are_not_flagged() {
    let clean = "api_key = \"your_api_key_here_please\"\npassword = \"aaaaaaaaaaaaaaaaaaaa\"\nlet token = next_token();\nsk-short\nconst KEY_LEN: usize = 32;\n";
    assert!(scan_text(clean).is_empty(), "{:?}", scan_text(clean));
}

#[test]
fn scan_diff_only_looks_at_added_lines_and_names_the_file() {
    let diff = format!(
        "--- a/cfg.env\n+++ b/cfg.env\n@@ -1,2 +1,2 @@\n-OLD={}\n+NEW={}\n context {}\n+++ not a header but content\n",
        aws(), gh(), ant()
    );
    let f = scan_diff(&diff);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].kind, "github-token");
    assert_eq!(f[0].file.as_deref(), Some("cfg.env"));
    assert_eq!(f[0].line, 5);
}

#[test]
fn end_to_end_turn_diff_then_secret_scan_blocks_leak() {
    let (_d, root, mut st) = setup(Config::default());
    fs::write(root.join("app.env"), "A=1\n").unwrap();
    let id = snap(&mut st, &root, &["app.env"]);
    fs::write(root.join("app.env"), format!("A=1\nKEY={}\n", aws())).unwrap();
    let (diff, _) = st.turn_diff(id, 100_000).unwrap();
    let f = scan_diff(&diff);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].file.as_deref(), Some("app.env"));
}
