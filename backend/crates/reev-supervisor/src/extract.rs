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
            ar.unpack(dest)?;
            Ok(())
        })();
        // The staging tar is 450 MiB on a phone; it never outlives this call, success or not.
        let _ = fs::remove_file(&staging);
        result
    }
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
