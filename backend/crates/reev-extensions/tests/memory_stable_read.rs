use reev_extensions::memory_stable_read::*;
use std::os::unix::fs::symlink;

#[test]
fn reads_regular_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.md");
    std::fs::write(&p, "hello").unwrap();
    let (c, t) = read_stable("a.md", &p, || Ok(())).unwrap();
    assert_eq!(c, "hello");
    assert!(t > 1e9);
}
#[test]
fn rejects_symlink_and_dir() {
    let d = tempfile::tempdir().unwrap();
    let t = d.path().join("t.md");
    std::fs::write(&t, "x").unwrap();
    let l = d.path().join("l.md");
    symlink(&t, &l).unwrap();
    assert_eq!(read_stable("l.md", &l, || Ok(())).unwrap_err().code, "notRegularFile");
    assert_eq!(read_stable("d", d.path(), || Ok(())).unwrap_err().code, "notRegularFile");
}
#[test]
fn limit_and_validate_and_swap() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("big.md");
    std::fs::write(&p, vec![b'a'; (PREVIEW_MAX_BYTES + 1) as usize]).unwrap();
    assert_eq!(read_stable("big.md", &p, || Ok(())).unwrap_err().code, PREVIEW_LIMIT_EXCEEDED);
    let q = d.path().join("q.md");
    std::fs::write(&q, "ok").unwrap();
    assert_eq!(read_stable("q.md", &q, || Err("outside".into())).unwrap_err().code, "invalidPath");
    // file replaced after the handle is open (during validation) -> changed
    let q2 = q.clone();
    let e = read_stable("q.md", &q, move || { std::fs::write(&q2, "changed-longer").unwrap(); Ok(()) }).unwrap_err();
    assert_eq!(e.code, FILE_CHANGED);
}
