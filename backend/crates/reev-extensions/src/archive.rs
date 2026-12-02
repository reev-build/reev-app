//! tar.gz for skill/plugin sync: safe relative paths, regular files and directories only, bounded extraction.
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use std::{fs, io::{Read, Write}, path::{Component, Path, PathBuf}};

pub const BLOCK: usize = 512;

/// `unsafe sync path` unless the path is a plain relative path with no `.`/`..`/empty parts, backslashes or drive letters.
pub fn normalize_rel(path: &str) -> Result<String, String> {
    let n = path.replace('\\', "/");
    let n = n.trim_start_matches('/').trim_end_matches('/').to_string();
    let bad = n.is_empty() || path.starts_with('/') || path.contains('\\') || path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic()
        || n.split('/').any(|p| p.is_empty() || p == "." || p == "..");
    if bad { Err(format!("unsafe sync path: {path}")) } else { Ok(n) }
}

pub fn resolve_within(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let n = normalize_rel(rel)?;
    let p = root.join(&n);
    if p.components().any(|c| matches!(c, Component::ParentDir)) || !p.starts_with(root) || p == root { return Err(format!("unsafe sync path: {rel}")) }
    Ok(p)
}

fn octal(buf: &mut [u8], v: u64) { let s = format!("{:0width$o}\0", v, width = buf.len() - 1); buf.copy_from_slice(s.as_bytes()); }

fn header(path: &str, size: u64, dir: bool, exec: bool) -> Result<[u8; BLOCK], String> {
    let mut h = [0u8; BLOCK];
    let (prefix, name) = if path.len() <= 100 { ("", path) } else {
        let i = path.char_indices().filter(|(_, c)| *c == '/').map(|(i, _)| i).filter(|i| *i <= 155 && path.len() - i - 1 <= 100).next_back().ok_or("path too long for archive")?;
        (&path[..i], &path[i + 1..])
    };
    h[..name.len()].copy_from_slice(name.as_bytes());
    octal(&mut h[100..108], if dir || exec { 0o755 } else { 0o644 });
    octal(&mut h[108..116], 0);
    octal(&mut h[116..124], 0);
    octal(&mut h[124..136], size);
    octal(&mut h[136..148], 0);
    h[148..156].copy_from_slice(b"        ");
    h[156] = if dir { b'5' } else { b'0' };
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    let sum: u32 = h.iter().map(|b| *b as u32).sum();
    let s = format!("{:06o}\0 ", sum);
    h[148..156].copy_from_slice(s.as_bytes());
    Ok(h)
}

fn add(out: &mut Vec<u8>, src: &Path, arc: &str, depth: usize, seen: &mut Vec<PathBuf>) -> Result<(), String> {
    if depth > 12 { return Ok(()) }
    let canon = fs::canonicalize(src).map_err(|e| e.to_string())?;
    let md = fs::metadata(&canon).map_err(|e| e.to_string())?; // follows symlinks
    if md.is_dir() {
        if seen.contains(&canon) { return Ok(()) }
        seen.push(canon.clone());
        out.extend_from_slice(&header(&format!("{arc}/"), 0, true, false)?);
        let mut kids: Vec<_> = fs::read_dir(&canon).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        kids.sort();
        for k in kids {
            if k == ".git" || k == "node_modules" { continue }
            add(out, &src.join(&k), &format!("{arc}/{k}"), depth + 1, seen)?;
        }
    } else if md.is_file() {
        let data = fs::read(&canon).map_err(|e| e.to_string())?;
        #[cfg(unix)] let exec = { use std::os::unix::fs::PermissionsExt; md.permissions().mode() & 0o111 != 0 };
        #[cfg(not(unix))] let exec = false;
        out.extend_from_slice(&header(arc, data.len() as u64, false, exec)?);
        out.extend_from_slice(&data);
        out.resize(out.len().div_ceil(BLOCK) * BLOCK, 0);
    }
    Ok(())
}

/// entries: (source path, archive path).
pub fn create(entries: &[(PathBuf, String)]) -> Result<Vec<u8>, String> {
    let mut tar = vec![];
    for (src, arc) in entries { add(&mut tar, src, &normalize_rel(arc)?, 0, &mut vec![])?; }
    tar.extend_from_slice(&[0u8; BLOCK * 2]);
    let mut gz = GzEncoder::new(vec![], Compression::default());
    gz.write_all(&tar).map_err(|e| e.to_string())?;
    gz.finish().map_err(|e| e.to_string())
}

#[derive(Debug)]
pub enum ExtractError { SizeLimit { actual: u64, max: u64 }, Other(String) }
impl From<String> for ExtractError { fn from(s: String) -> Self { ExtractError::Other(s) } }

fn field(h: &[u8], a: usize, b: usize) -> String { String::from_utf8_lossy(&h[a..b]).trim_matches(|c| c == '\0' || c == ' ').to_string() }

/// Extract into `target`. Only regular files and directories. Total file bytes are capped; the decompressed stream
/// is read with a hard limit so a gzip bomb cannot expand past the cap (plus header overhead).
pub fn extract(archive: &[u8], target: &Path, max_extracted: u64) -> Result<u64, ExtractError> {
    fs::create_dir_all(target).map_err(|e| e.to_string())?;
    let dec = GzDecoder::new(archive);
    let mut r = dec.take(max_extracted.saturating_mul(2).saturating_add(64 * 1024 * 1024).min(max_extracted + 8 * 1024 * 1024).max(max_extracted + 1024 * 1024));
    let mut total = 0u64;
    loop {
        let mut h = [0u8; BLOCK];
        match r.read_exact(&mut h) { Ok(()) => {}, Err(_) => break }
        if h.iter().all(|b| *b == 0) { break }
        let size = u64::from_str_radix(&field(&h, 124, 136), 8).map_err(|_| "invalid archive entry size".to_string())?;
        let flag = h[156];
        let name = field(&h, 0, 100);
        let prefix = field(&h, 345, 500);
        let full = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let path = resolve_within(target, &normalize_rel(&full)?)?;
        let padded = size.div_ceil(BLOCK as u64) * BLOCK as u64;
        match flag {
            b'5' => { std::io::copy(&mut (&mut r).take(padded), &mut std::io::sink()).map_err(|e| e.to_string())?; fs::create_dir_all(&path).map_err(|e| e.to_string())?; }
            b'0' | 0 => {
                total += size;
                if total > max_extracted { return Err(ExtractError::SizeLimit { actual: total, max: max_extracted }) }
                let mut data = vec![0u8; size as usize];
                r.read_exact(&mut data).map_err(|_| "truncated archive entry".to_string())?;
                std::io::copy(&mut (&mut r).take(padded - size), &mut std::io::sink()).map_err(|e| e.to_string())?;
                if let Some(p) = path.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
                fs::write(&path, &data).map_err(|e| e.to_string())?;
                #[cfg(unix)] if u32::from_str_radix(&field(&h, 100, 108), 8).unwrap_or(0) & 0o111 != 0 { use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o755)); }
            }
            // pax headers (GitHub codeload tarballs start with a `g` global header), GNU long-name records and
            // links carry no file content we install: skip their data blocks instead of failing the archive.
            b'g' | b'x' | b'L' | b'K' | b'1' | b'2' => { std::io::copy(&mut (&mut r).take(padded), &mut std::io::sink()).map_err(|e| e.to_string())?; }
            other => return Err(ExtractError::Other(format!("unsupported archive entry type: {}", other as char))),
        }
    }
    Ok(total)
}
