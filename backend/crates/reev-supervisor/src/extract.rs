//! Rootfs extraction in-process: xz + tar, pure Rust, no device binaries.
//!
//! Why not the device's own tools: the APK ships no busybox/tar/xz, and Android's toybox has no
//! xz. Why not the reference's route (busybox tar): BusyBox tar cannot create hardlinks from this
//! rootfs, which is why the reference rewrites the archive to break them before embedding it. The
//! `tar` crate handles hardlinks and symlinks, so the shipped archive is the upstream one,
//! unmodified, and its sha256 is the upstream sha256.
//!
//! Peak disk during a first boot: the archive (86 MiB) + a decompressed staging tar (~450 MiB) +
//! the candidate tree (454 MiB). The staging tar is removed as soon as it has been unpacked, so
//! the steady state is archive + tree.
use crate::rootfs::Extractor;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::Path;

pub struct RustExtractor;

impl Extractor for RustExtractor {
    fn extract(&self, archive: &Path, dest: &Path) -> io::Result<()> {
        // Staging file next to the candidate tree (same filesystem, so no cross-device move) and
        // named after it, so a crashed extraction leaves something the next run can recognise.
        let staging = dest.with_extension("tar");
        let result = (|| -> io::Result<()> {
            {
                let input = File::open(archive)?;
                let mut input = BufReader::with_capacity(1 << 20, input);
                let out = File::create(&staging)?;
                let mut out = BufWriter::with_capacity(1 << 20, out);
                lzma_rs::xz_decompress(&mut input, &mut out)
                    .map_err(|e| io::Error::other(format!("xz decompress failed: {e}")))?;
                // BufWriter flushes on drop, but an explicit flush turns a full disk into an error
                // here rather than inside `unpack`, where it would look like a corrupt archive.
                use std::io::Write;
                out.flush()?;
            }
            let mut ar = tar::Archive::new(BufReader::with_capacity(1 << 20, File::open(&staging)?));
            ar.set_preserve_permissions(true);
            ar.set_preserve_mtime(true);
            // Entry by entry rather than `ar.unpack`: hard links need a fallback the tar crate does not have, and
            // an unpack failure has to name the reason, not only the path (see `error_chain`).
            for entry in ar.entries()? {
                let mut entry = entry?;
                let path = entry.path()?.into_owned();
                if entry.header().entry_type().is_hard_link() {
                    let link = entry.link_name()?.ok_or_else(|| {
                        io::Error::other(format!("hard link `{}` names no target", path.display()))
                    })?.into_owned();
                    materialize_hard_link(dest, &path, &link, true)?;
                } else {
                    entry
                        .unpack_in(dest)
                        .map_err(|e| io::Error::new(e.kind(), error_chain(&e)))?;
                }
            }
            Ok(())
        })();
        // The staging tar is 450 MiB on a phone; it never outlives this call, success or not.
        let _ = fs::remove_file(&staging);
        result
    }
}


/// The full cause chain of an error, so an unpack failure never reads "failed to unpack `X`" with the reason
/// dropped. The tar crate puts the entry path in the top message and the actual io error one level down; on a
/// phone that level is the whole diagnosis (a refused `link`, a full disk, a name too long), and it was being
/// thrown away.
fn error_chain(e: &io::Error) -> String {
    let mut out = e.to_string();
    let mut src = std::error::Error::source(e);
    while let Some(s) = src {
        out.push_str(": ");
        out.push_str(&s.to_string());
        src = s.source();
    }
    out
}

/// A relative archive path as a path that cannot escape `dest`: no root, no `..`, no prefix.
fn inside(rel: &Path) -> io::Result<std::path::PathBuf> {
    let mut out = std::path::PathBuf::new();
    for c in rel.components() {
        match c {
            std::path::Component::Normal(p) => out.push(p),
            std::path::Component::CurDir => {}
            _ => {
                return Err(io::Error::other(format!(
                    "archive path `{}` leaves the extraction root",
                    rel.display()
                )))
            }
        }
    }
    Ok(out)
}

/// Materialise one hard-link entry: link where the filesystem allows it, copy where it does not.
///
/// The shipped archive carries exactly one hard link, `usr/bin/perl5.40.1` -> `usr/bin/perl`, and that is the
/// entry that fails to install on the phone. A sandboxed app's data directory can refuse `link()` outright, and
/// the tree needs the same bytes, not the shared inode, so a refused link falls back to a copy instead of
/// failing the whole 90 MB extraction. `allow_link` exists so the fallback can be tested directly: a filesystem
/// that refuses links cannot be simulated in-process, and a test that never takes the copy path would pass with
/// the fallback deleted.
fn materialize_hard_link(dest: &Path, path: &Path, link: &Path, allow_link: bool) -> io::Result<()> {
    let target = dest.join(inside(link)?);
    let out = dest.join(inside(path)?);
    if allow_link {
        let mut linked = fs::hard_link(&target, &out);
        if let Err(e) = &linked {
            if e.kind() == io::ErrorKind::AlreadyExists {
                let _ = fs::remove_file(&out);
                linked = fs::hard_link(&target, &out);
            }
        }
        if linked.is_ok() {
            return Ok(());
        }
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(&target, &out).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!(
                "hard link `{}` to `{}` could be neither linked nor copied: {e}",
                out.display(),
                target.display()
            ),
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Build a tiny .tar.xz at test time. The `tar` crate can write; xz compression comes from the
    /// system `xz` binary (present on every CI image and dev box), so the repository carries no
    /// binary fixture and the test still exercises the real decode path. Skipped, not failed, where
    /// `xz` is missing.
    fn fixture(dir: &Path) -> Option<std::path::PathBuf> {
        let tar_path = dir.join("tiny.tar");
        {
            let mut b = tar::Builder::new(File::create(&tar_path).unwrap());
            let body = b"reev\n";
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, "hello.txt", &body[..]).unwrap();
            b.finish().unwrap();
        }
        let xz_path = dir.join("tiny.tar.xz");
        let ok = std::process::Command::new("xz")
            .arg("-c")
            .arg(&tar_path)
            .stdout(File::create(&xz_path).unwrap())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return None;
        }
        Some(xz_path)
    }

    #[test]
    fn unpacks_a_real_xz_archive() {
        let t = tempfile::tempdir().unwrap();
        let Some(archive) = fixture(t.path()) else {
            eprintln!("xz not available - skipping");
            return;
        };
        let dest = t.path().join("candidate");
        fs::create_dir_all(&dest).unwrap();
        RustExtractor.extract(&archive, &dest).unwrap();
        assert!(dest.join("hello.txt").is_file());
        assert_eq!(fs::read_to_string(dest.join("hello.txt")).unwrap().trim(), "reev");
        // the staging tar never outlives the call
        assert!(!dest.with_extension("tar").exists());
    }

    /// The real shipped archive, when it is on disk (REEV_ROOTFS_ARCHIVE=/path/to/debian-rootfs.tar.xz).
    /// Not a fixture: the defect this exists for is one entry in the real Debian tree.
    #[test]
    fn the_real_archive_unpacks() {
        let Ok(path) = std::env::var("REEV_ROOTFS_ARCHIVE") else {
            eprintln!("REEV_ROOTFS_ARCHIVE not set - skipping the real-archive check");
            return;
        };
        let t = tempfile::tempdir().unwrap();
        let dest = t.path().join("candidate");
        fs::create_dir_all(&dest).unwrap();
        match RustExtractor.extract(std::path::Path::new(&path), &dest) {
            Ok(()) => {
                assert!(dest.join("usr/bin/perl").is_file());
                assert!(dest.join("usr/bin/perl5.40.1").is_file());
                assert_eq!(
                    fs::read(dest.join("usr/bin/perl")).unwrap(),
                    fs::read(dest.join("usr/bin/perl5.40.1")).unwrap(),
                    "the hard link's content must match its target"
                );
            }
            Err(e) => panic!("extract failed: {e}"),
        }
    }

    /// A hard-link entry must come out as a file with the target's bytes - on a filesystem that links and on one
    /// that refuses to. The second half is the phone's case: delete the copy fallback and this fails.
    #[test]
    fn a_hard_link_entry_is_materialised_even_where_link_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("perl");
        fs::write(&src, b"#!/usr/bin/perl\n").unwrap();
        let linked = t.path().join("perl5.40.1");

        materialize_hard_link(t.path(), Path::new("perl5.40.1"), Path::new("perl"), true).unwrap();
        assert_eq!(fs::read(&linked).unwrap(), fs::read(&src).unwrap(), "linked: same bytes");

        fs::remove_file(&linked).unwrap();
        materialize_hard_link(t.path(), Path::new("perl5.40.1"), Path::new("perl"), false).unwrap();
        assert_eq!(fs::read(&linked).unwrap(), b"#!/usr/bin/perl\n", "refused link: copied, same bytes");

        // A link name that leaves the extraction root is refused rather than followed.
        let err = materialize_hard_link(t.path(), Path::new("escape"), Path::new("../../etc/passwd"), true)
            .unwrap_err()
            .to_string();
        assert!(err.contains("leaves the extraction root"), "{err}");
    }

    /// An unpack failure names the entry and the reason. The defect this pins: the tar crate puts the entry in
    /// the top message and the io error one level down, and only the top message was being printed, so the phone
    /// reported "failed to unpack <path>" with no errno.
    #[test]
    fn an_unpack_failure_names_the_entry_and_the_reason() {
        let t = tempfile::tempdir().unwrap();
        let tar_path = t.path().join("bad.tar");
        {
            let mut b = tar::Builder::new(File::create(&tar_path).unwrap());
            let body = b"file\n";
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, "a", &body[..]).unwrap();
            // "a" is a regular file now, so an entry beneath it cannot be created.
            let mut h2 = tar::Header::new_gnu();
            h2.set_size(body.len() as u64);
            h2.set_mode(0o644);
            h2.set_cksum();
            b.append_data(&mut h2, "a/b", &body[..]).unwrap();
            b.finish().unwrap();
        }
        let archive = t.path().join("bad.tar.xz");
        let ok = std::process::Command::new("xz")
            .arg("-c")
            .arg(&tar_path)
            .stdout(File::create(&archive).unwrap())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("xz not available - skipping");
            return;
        }
        let dest = t.path().join("candidate");
        fs::create_dir_all(&dest).unwrap();
        let err = RustExtractor.extract(&archive, &dest).unwrap_err().to_string();
        assert!(err.contains("a/b"), "names the entry: {err}");
        assert!(err.contains("os error") || err.contains("Not a directory"), "names the reason: {err}");
    }

    #[test]
    fn a_corrupt_archive_is_an_error_and_leaves_no_staging_file() {
        let t = tempfile::tempdir().unwrap();
        let archive = t.path().join("rootfs.tar.xz");
        let mut f = File::create(&archive).unwrap();
        f.write_all(b"not an xz archive").unwrap();
        drop(f);
        let dest = t.path().join("candidate");
        fs::create_dir_all(&dest).unwrap();
        assert!(RustExtractor.extract(&archive, &dest).is_err());
        assert!(!dest.with_extension("tar").exists());
    }
}
