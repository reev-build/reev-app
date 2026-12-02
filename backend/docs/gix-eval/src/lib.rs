//! Evaluation prototype: git "temp tree" capture and tree diff with gix (pure Rust, no git binary).
use gix::bstr::{BString, ByteSlice};
use gix::object::tree::EntryKind;
use std::path::Path;

pub type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Freeze the workspace into a tree object written to the repo's object database. Does not touch the
/// user's index or refs. Honours .gitignore / info/exclude; tracked files stay tracked even when ignored.
pub fn capture_tree(ws: &Path) -> Res<(String, usize)> {
    let repo = gix::discover(ws)?;
    let workdir = repo.workdir().ok_or("bare repository")?.to_path_buf();
    let index = repo.index_or_empty()?;
    let mut excl = repo.excludes(&index, None, gix::worktree::stack::state::ignore::Source::WorktreeThenIdMappingIfNotSkipped)?;
    let mut editor = repo.edit_tree(gix::ObjectId::empty_tree(repo.object_hash()))?;
    let mut n = 0usize;
    let mut done: std::collections::HashSet<BString> = Default::default();
    let mut stack = vec![ws.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let abs = e.path();
            let Ok(rel) = abs.strip_prefix(&workdir) else { continue };
            if rel.components().next().map(|c| c.as_os_str() == ".git").unwrap_or(false) || rel.file_name().map(|n| n == ".git").unwrap_or(false) {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            let is_dir = ft.is_dir();
            let ignored = excl.at_path(rel, Some(if is_dir { gix::index::entry::Mode::DIR } else { gix::index::entry::Mode::FILE }))?.is_excluded();
            if is_dir {
                if !ignored {
                    stack.push(abs);
                }
                continue;
            }
            let rel_b: BString = gix::path::into_bstr(rel)?.into_owned();
            let tracked = index.entry_by_path(rel_b.as_bstr()).is_some();
            if ignored && !tracked {
                continue;
            }
            add_file(&repo, &mut editor, &abs, rel_b.as_bstr(), &ft)?;
            done.insert(rel_b);
            n += 1;
        }
    }
    // tracked files inside ignored directories are still part of the tree
    let prefix = ws.strip_prefix(&workdir).unwrap_or(Path::new(""));
    for ent in index.entries() {
        let p = ent.path(&index);
        let Ok(pp) = gix::path::from_bstr(p) else { continue };
        if done.contains(p) || !pp.starts_with(prefix) {
            continue;
        }
        let abs = workdir.join(&*pp);
        if let Ok(md) = std::fs::symlink_metadata(&abs) {
            if !md.is_dir() {
                add_file(&repo, &mut editor, &abs, p, &md.file_type())?;
                n += 1;
            }
        }
    }
    let id = editor.write()?;
    Ok((id.to_string(), n))
}

fn add_file(repo: &gix::Repository, ed: &mut gix::object::tree::Editor<'_>, abs: &Path, rel: &gix::bstr::BStr, ft: &std::fs::FileType) -> Res<()> {
    if ft.is_symlink() {
        let t = std::fs::read_link(abs)?;
        let id = repo.write_blob(gix::path::into_bstr(t.as_path())?.as_bytes())?;
        ed.upsert(rel.to_str_lossy().as_ref(), EntryKind::Link, id.detach())?;
        return Ok(());
    }
    let bytes = std::fs::read(abs)?;
    let id = repo.write_blob(&bytes)?;
    #[cfg(unix)]
    let exec = {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(abs)?.permissions().mode() & 0o111 != 0
    };
    #[cfg(not(unix))]
    let exec = false;
    ed.upsert(rel.to_str_lossy().as_ref(), if exec { EntryKind::BlobExecutable } else { EntryKind::Blob }, id.detach())?;
    Ok(())
}

/// (status char, path) for every blob that differs between two trees.
pub fn diff_trees(ws: &Path, a: &str, b: &str) -> Res<Vec<(char, String)>> {
    let repo = gix::discover(ws)?;
    let ta = repo.find_tree(gix::ObjectId::from_hex(a.as_bytes())?)?;
    let tb = repo.find_tree(gix::ObjectId::from_hex(b.as_bytes())?)?;
    let mut out = vec![];
    let mut opts = gix::diff::Options::default();
    opts.track_rewrites(None);
    let changes = repo.diff_tree_to_tree(Some(&ta), Some(&tb), Some(opts))?;
    for c in changes {
        use gix::object::tree::diff::ChangeDetached as C;
        match c {
            C::Addition { location, entry_mode, .. } if entry_mode.is_blob_or_symlink() => out.push(('A', location.to_string())),
            C::Deletion { location, entry_mode, .. } if entry_mode.is_blob_or_symlink() => out.push(('D', location.to_string())),
            C::Modification { location, entry_mode, .. } if entry_mode.is_blob_or_symlink() => out.push(('M', location.to_string())),
            _ => {}
        }
    }
    out.sort();
    Ok(out)
}

pub fn blob(ws: &Path, oid: &str) -> Res<Vec<u8>> {
    let repo = gix::discover(ws)?;
    let b = repo.find_blob(gix::ObjectId::from_hex(oid.as_bytes())?)?;
    let v = b.data.clone();
    Ok(v)
}

/// Keeps the capture + diff + blob code alive in the cdylib for size measurement.
#[no_mangle]
pub extern "C" fn gix_eval_run(path: *const std::ffi::c_char) -> i32 {
    let p = unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy().to_string();
    let wp = Path::new(&p);
    match capture_tree(wp) {
        Ok((t, n)) => match diff_trees(wp, &t, &t) {
            Ok(d) => (d.len() + n) as i32 + blob(wp, &t).map(|b| b.len() as i32).unwrap_or(0),
            Err(_) => -2,
        },
        Err(_) => -1,
    }
}
