//! skill-sync/*: user skill archive export/import for remote sync.
//!
//! Ports skillSyncPath.ts, skillSyncErrors.ts, skillSyncArchive.ts, skillSyncService.ts, the
//! skillDiscoveryWalk.ts scan strategy (shared skill-scan-policy) and
//! remote-sync/remoteSyncWriteAccess.ts. The archive format is ustar + gzip, byte-compatible with
//! the original hand-rolled tar writer. The service is synchronous over `std::fs`; the home
//! directory is injected so tests and sandboxed hosts control the roots.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const SKILL_FILE_NAME: &str = "SKILL.md";
pub const MAX_SKILL_SCAN_DEPTH: u32 = 8;
pub const DEFAULT_MAX_ARCHIVE_BYTES: u64 = 20 * 1024 * 1024;
pub const SKILL_SYNC_SIZE_LIMIT_ERROR_CODE: &str = "SKILL_SYNC_SIZE_LIMIT_EXCEEDED";
const TAR_BLOCK_SIZE: usize = 512;
const TAR_END_BLOCK_BYTES: usize = TAR_BLOCK_SIZE * 2;

const SKILL_SCAN_EXCLUDED_DIRECTORY_NAMES: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    "out",
    "target",
    "vendor",
    "coverage",
    ".cache",
    ".next",
    ".turbo",
    ".venv",
    "__pycache__",
];
const SKILL_DISCOVERY_DOT_DIR_ALLOWLIST: &[&str] = &[".system"];

/// `shouldWalkSkillDirectoryEntry`.
pub fn should_walk_skill_directory_entry(entry_name: &str) -> bool {
    if SKILL_SCAN_EXCLUDED_DIRECTORY_NAMES.contains(&entry_name) {
        return false;
    }
    if !entry_name.starts_with('.') {
        return true;
    }
    SKILL_DISCOVERY_DOT_DIR_ALLOWLIST.contains(&entry_name)
}

// ---------- shared types ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncCandidate {
    pub id: String,
    pub name: String,
    pub directory_name: String,
    pub description: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncCandidateListResult {
    pub candidates: Vec<SkillSyncCandidate>,
    pub max_archive_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncRemoteStatus {
    pub directory_name: String,
    pub exists: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncRemoteStatusResult {
    pub statuses: Vec<SkillSyncRemoteStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncArchiveSkill {
    pub id: String,
    pub name: String,
    pub directory_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncArchiveExportResult {
    #[serde(with = "serde_bytes_like")]
    pub archive: Vec<u8>,
    pub archive_bytes: u64,
    pub skills: Vec<SkillSyncArchiveSkill>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncImportResultItem {
    pub name: String,
    pub directory_name: String,
    pub status: String, // "synced" | "skipped" | "failed"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSyncImportResult {
    pub results: Vec<SkillSyncImportResultItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSyncWriteAccessResult {
    pub ok: bool,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Vec<u8> serializes as a JSON array of numbers in the original (Uint8Array over RPC); keep the
/// same wire shape.
mod serde_bytes_like {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        bytes.serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        Vec::<u8>::deserialize(d)
    }
}

// ---------- errors ----------

#[derive(Debug, Clone, PartialEq)]
pub enum SkillSyncError {
    Message(String),
    /// Stable code + structured data so the UI can render a localized, actionable error per phase.
    SizeLimit { actual_bytes: u64, max_bytes: u64, phase: String },
}

impl SkillSyncError {
    pub fn code(&self) -> Option<&'static str> {
        match self {
            SkillSyncError::SizeLimit { .. } => Some(SKILL_SYNC_SIZE_LIMIT_ERROR_CODE),
            SkillSyncError::Message(_) => None,
        }
    }
}

impl std::fmt::Display for SkillSyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkillSyncError::Message(m) => f.write_str(m),
            SkillSyncError::SizeLimit { actual_bytes, max_bytes, phase } => {
                write!(f, "skill sync size limit exceeded: {actual_bytes}/{max_bytes} ({phase})")
            }
        }
    }
}

impl From<String> for SkillSyncError {
    fn from(s: String) -> Self {
        SkillSyncError::Message(s)
    }
}

impl From<std::io::Error> for SkillSyncError {
    fn from(e: std::io::Error) -> Self {
        SkillSyncError::Message(e.to_string())
    }
}

fn size_limit(actual_bytes: u64, max_bytes: u64, phase: &str) -> SkillSyncError {
    SkillSyncError::SizeLimit { actual_bytes, max_bytes, phase: phase.to_string() }
}

// ---------- paths ----------

/// `normalizeSkillSyncRelativePath`: rejects absolute paths, drive letters, backslashes and any
/// `.`/`..`/empty segment.
pub fn normalize_skill_sync_relative_path(path: &str) -> Result<String, SkillSyncError> {
    normalize_skill_sync_relative_path_labeled(path, "unsafe skill sync path")
}

fn normalize_skill_sync_relative_path_labeled(path: &str, label: &str) -> Result<String, SkillSyncError> {
    let normalized = path.replace('\\', "/");
    let normalized = normalized.trim_start_matches('/').trim_end_matches('/').to_string();
    let is_absolute = Path::new(path).is_absolute() || path.starts_with('/') || path.contains('\\') || is_windows_drive(path);
    if normalized.is_empty()
        || is_absolute
        || normalized.split('/').any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(SkillSyncError::Message(format!("{label}: {path}")));
    }
    Ok(normalized)
}

fn is_windows_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// `resolveSkillSyncPathWithin`: the normalized path must stay strictly inside target_root.
pub fn resolve_skill_sync_path_within(target_root: &Path, path: &str) -> Result<PathBuf, SkillSyncError> {
    resolve_skill_sync_path_within_labeled(target_root, path, "unsafe skill sync path")
}

fn resolve_skill_sync_path_within_labeled(target_root: &Path, path: &str, label: &str) -> Result<PathBuf, SkillSyncError> {
    let normalized = normalize_skill_sync_relative_path_labeled(path, label)?;
    // Path::join with only normalized relative segments cannot escape; mirror the original's
    // resolve()+relative() guard anyway for paths that symlink-resolve differently.
    let target = normalized.split('/').fold(target_root.to_path_buf(), |acc, part| acc.join(part));
    let root_str = target_root.to_string_lossy().to_string();
    let target_str = target.to_string_lossy().to_string();
    let prefix = format!("{root_str}/");
    if !target_str.starts_with(&prefix) {
        return Err(SkillSyncError::Message(format!("{label}: {path}")));
    }
    Ok(target)
}

// ---------- tar + gzip archive ----------

pub struct SkillSyncArchiveEntry {
    pub source_path: PathBuf,
    pub archive_path: String,
}

fn tar_padded_bytes(size: usize) -> usize {
    size.div_ceil(TAR_BLOCK_SIZE) * TAR_BLOCK_SIZE
}

fn normalize_archive_path(path: &str) -> Result<String, SkillSyncError> {
    normalize_skill_sync_relative_path_labeled(path, "unsafe skill archive path")
}

fn resolve_within(target_root: &Path, archive_path: &str) -> Result<PathBuf, SkillSyncError> {
    resolve_skill_sync_path_within_labeled(target_root, archive_path, "unsafe skill archive path")
}

/// `createSkillSyncArchive`: deterministic ustar stream (sorted children), gzip-compressed.
pub fn create_skill_sync_archive(entries: &[SkillSyncArchiveEntry]) -> Result<Vec<u8>, SkillSyncError> {
    let mut parts: Vec<u8> = Vec::new();
    for entry in entries {
        append_tar_entry(&mut parts, &entry.source_path, &normalize_archive_path(&entry.archive_path)?)?;
    }
    parts.extend_from_slice(&vec![0u8; TAR_END_BLOCK_BYTES]);
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&parts)?;
    Ok(encoder.finish()?)
}

fn append_tar_entry(parts: &mut Vec<u8>, source_path: &Path, archive_path: &str) -> Result<(), SkillSyncError> {
    let source_stat = fs::symlink_metadata(source_path)?;
    if source_stat.is_dir() {
        let directory_entry_path = if archive_path.ends_with('/') { archive_path.to_string() } else { format!("{archive_path}/") };
        parts.extend_from_slice(&create_tar_header(&directory_entry_path, mode_bits(&source_stat), mtime_seconds(&source_stat), 0, b'5'));
        let mut children: Vec<_> = fs::read_dir(source_path)?.collect::<Result<Vec<_>, _>>()?;
        children.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        for child in children {
            let name = child.file_name().to_string_lossy().to_string();
            append_tar_entry(parts, &child.path(), &normalize_archive_path(&format!("{archive_path}/{name}"))?)?;
        }
        return Ok(());
    }
    if !source_stat.is_file() {
        return Err(SkillSyncError::Message(format!("unsupported skill archive source: {}", source_path.display())));
    }
    let content = fs::read(source_path)?;
    parts.extend_from_slice(&create_tar_header(archive_path, mode_bits(&source_stat), mtime_seconds(&source_stat), content.len() as u64, b'0'));
    parts.extend_from_slice(&content);
    parts.extend_from_slice(&vec![0u8; tar_padded_bytes(content.len()) - content.len()]);
    Ok(())
}

#[cfg(unix)]
fn mode_bits(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.mode() as u64
}
#[cfg(not(unix))]
fn mode_bits(_meta: &fs::Metadata) -> u64 {
    0o644
}

fn mtime_seconds(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn split_tar_entry_path(entry_path: &str) -> Result<(String, String), SkillSyncError> {
    if entry_path.len() <= 100 {
        return Ok((entry_path.to_string(), String::new()));
    }
    let segments: Vec<&str> = entry_path.split('/').collect();
    for index in (1..segments.len()).rev() {
        let prefix = segments[..index].join("/");
        let name = segments[index..].join("/");
        if prefix.len() <= 155 && name.len() <= 100 {
            return Ok((name, prefix));
        }
    }
    Err(SkillSyncError::Message(format!("skill archive path is too long: {entry_path}")))
}

fn create_tar_header(entry_path: &str, mode: u64, mtime_seconds: u64, size: u64, type_flag: u8) -> [u8; TAR_BLOCK_SIZE] {
    let mut header = [0u8; TAR_BLOCK_SIZE];
    let (name, prefix) = split_tar_entry_path(entry_path).unwrap_or((String::new(), String::new()));
    write_tar_string(&mut header, name.as_bytes(), 0, 100);
    write_tar_octal(&mut header, mode & 0o777, 100, 8);
    write_tar_octal(&mut header, 0, 108, 8);
    write_tar_octal(&mut header, 0, 116, 8);
    write_tar_octal(&mut header, size, 124, 12);
    write_tar_octal(&mut header, mtime_seconds, 136, 12);
    for byte in &mut header[148..156] {
        *byte = 0x20;
    }
    write_tar_string(&mut header, &[type_flag], 156, 1);
    write_tar_string(&mut header, b"ustar", 257, 6);
    write_tar_string(&mut header, b"00", 263, 2);
    write_tar_string(&mut header, b"zcode", 265, 32);
    write_tar_string(&mut header, b"zcode", 297, 32);
    write_tar_string(&mut header, prefix.as_bytes(), 345, 155);
    let checksum: u64 = header.iter().map(|b| *b as u64).sum();
    let encoded = format!("{checksum:06o}");
    write_tar_string(&mut header, &encoded.as_bytes()[encoded.len().saturating_sub(6)..], 148, 6);
    header[154] = 0;
    header[155] = 0x20;
    header
}

fn write_tar_string(buffer: &mut [u8; TAR_BLOCK_SIZE], value: &[u8], offset: usize, length: usize) {
    let take = value.len().min(length);
    buffer[offset..offset + take].copy_from_slice(&value[..take]);
}

fn write_tar_octal(buffer: &mut [u8; TAR_BLOCK_SIZE], value: u64, offset: usize, length: usize) {
    let encoded = format!("{:0width$o}", value, width = length - 1);
    let encoded = &encoded.as_bytes()[encoded.len().saturating_sub(length - 1)..];
    write_tar_string(buffer, encoded, offset, length - 1);
}

fn read_tar_string(buffer: &[u8], offset: usize, length: usize) -> String {
    let slice = &buffer[offset..offset + length];
    let end = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).to_string()
}

fn read_tar_octal(buffer: &[u8], offset: usize, length: usize) -> i64 {
    let raw = read_tar_string(buffer, offset, length);
    let raw = raw.trim();
    if raw.is_empty() {
        0
    } else {
        i64::from_str_radix(raw, 8).unwrap_or(-1)
    }
}

/// `extractSkillSyncArchive`: streams the gunzipped tar into target_dir with an extracted-bytes
/// ceiling; path traversal is rejected through resolveWithin.
pub fn extract_skill_sync_archive(archive: &[u8], target_dir: &Path, max_extracted_bytes: Option<u64>) -> Result<(), SkillSyncError> {
    let target_root = target_dir.to_path_buf();
    fs::create_dir_all(&target_root)?;
    let mut decoder = flate2::read::GzDecoder::new(archive);
    let mut extracted_bytes: u64 = 0;
    loop {
        let mut header = [0u8; TAR_BLOCK_SIZE];
        match read_exact_or_end(&mut decoder, &mut header)? {
            false => break,
            true => {}
        }
        if header.iter().all(|b| *b == 0) {
            // Drain the rest so a trailing gzip member cannot keep inflating in the background.
            let mut sink = Vec::new();
            let _ = decoder.read_to_end(&mut sink);
            break;
        }
        let size = read_tar_octal(&header, 124, 12);
        if size < 0 {
            return Err(SkillSyncError::Message("invalid skill sync archive entry size".to_string()));
        }
        let size = size as u64;
        let type_flag = {
            let flag = read_tar_string(&header, 156, 1);
            if flag.is_empty() {
                "0".to_string()
            } else {
                flag
            }
        };
        let name = read_tar_string(&header, 0, 100);
        let prefix = read_tar_string(&header, 345, 155);
        let entry_path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let archive_path = normalize_archive_path(&entry_path)?;
        let target_path = resolve_within(&target_root, &archive_path)?;
        if type_flag == "5" {
            skip_exactly(&mut decoder, tar_padded_bytes(size as usize) as u64)?;
            fs::create_dir_all(&target_path)?;
            continue;
        }
        if type_flag != "0" && type_flag != "\0" {
            return Err(SkillSyncError::Message(format!("unsupported skill archive entry type: {type_flag}")));
        }
        let next_extracted_bytes = extracted_bytes + size;
        if let Some(max) = max_extracted_bytes {
            if next_extracted_bytes > max {
                return Err(size_limit(next_extracted_bytes, max, "extracted-content"));
            }
        }
        let mut data = vec![0u8; size as usize];
        if read_exact_or_end(&mut decoder, &mut data)? == false && size > 0 {
            return Err(SkillSyncError::Message("truncated skill sync archive entry".to_string()));
        }
        skip_exactly(&mut decoder, (tar_padded_bytes(size as usize) as u64) - size)?;
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target_path, &data)?;
        extracted_bytes = next_extracted_bytes;
    }
    Ok(())
}

/// Reads until the buffer is full; Ok(false) means the stream ended before any byte was read.
fn read_exact_or_end(reader: &mut impl Read, buffer: &mut [u8]) -> Result<bool, SkillSyncError> {
    let mut filled = 0usize;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) => return Err(e.into()),
        }
    }
    if filled == 0 {
        return Ok(false);
    }
    if filled < buffer.len() {
        return Err(SkillSyncError::Message("truncated skill sync archive".to_string()));
    }
    Ok(true)
}

fn skip_exactly(reader: &mut impl Read, mut bytes: u64) -> Result<(), SkillSyncError> {
    let mut scratch = [0u8; 8192];
    while bytes > 0 {
        let take = bytes.min(scratch.len() as u64) as usize;
        match reader.read(&mut scratch[..take]) {
            Ok(0) => return Err(SkillSyncError::Message("truncated skill sync archive".to_string())),
            Ok(n) => bytes -= n as u64,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

// ---------- discovery walk ----------

/// `walkSkillMarkdownPaths`: depth-first, bounded by MAX_SKILL_SCAN_DEPTH; symlinked directories
/// are deduped by realpath so junctions/loops cannot repeat or hang the scan.
pub fn walk_skill_markdown_paths(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, u32)> = vec![(root.to_path_buf(), 0)];
    let mut visited_symlink_targets: HashSet<PathBuf> = HashSet::new();
    while let Some((dir, depth)) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        let mut has_skill_file = false;
        let mut child_directories: Vec<PathBuf> = Vec::new();
        let mut child_symlinks: Vec<PathBuf> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let file_type = entry.file_type();
            if name == SKILL_FILE_NAME && file_type.as_ref().map(|t| !t.is_dir()).unwrap_or(false) {
                has_skill_file = true;
                continue;
            }
            if !should_walk_skill_directory_entry(&name) {
                continue;
            }
            let entry_path = entry.path();
            match file_type {
                Ok(t) if t.is_dir() => child_directories.push(entry_path),
                Ok(t) if t.is_symlink() => child_symlinks.push(entry_path),
                _ => {}
            }
        }
        if has_skill_file {
            out.push(dir.join(SKILL_FILE_NAME));
        }
        if depth >= MAX_SKILL_SCAN_DEPTH {
            continue;
        }
        for child in child_directories {
            stack.push((child, depth + 1));
        }
        for child in child_symlinks {
            // Confirm the target is a directory, then dedupe by realpath.
            match fs::metadata(&child) {
                Ok(meta) if meta.is_dir() => {}
                _ => continue,
            }
            let canonical = fs::canonicalize(&child).unwrap_or_else(|_| child.clone());
            if visited_symlink_targets.insert(canonical) {
                stack.push((child, depth + 1));
            }
        }
    }
    out
}

// ---------- metadata ----------

fn normalize_skill_name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn join_skill_relative_path(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        child.to_string()
    } else {
        format!("{parent}/{child}")
    }
}

fn read_skill_file_or_null(skill_path: &Path) -> Result<Option<String>, SkillSyncError> {
    match fs::read_to_string(skill_path) {
        Ok(content) => Ok(Some(content)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// `parseSkillMetadata`: frontmatter `name` / `description` with a line-scoped YAML subset; the
/// original parses full YAML but only ever reads these two flat string fields.
pub fn parse_skill_metadata(content: &str, fallback_name: &str) -> (String, String) {
    let frontmatter = extract_frontmatter(content);
    let Some(frontmatter) = frontmatter else {
        return (fallback_name.to_string(), String::new());
    };
    let mut name: Option<String> = None;
    let mut description: Option<String> = None;
    for line in frontmatter.lines() {
        if line.starts_with(' ') || line.starts_with('\t') || line.trim_start().starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim().trim_matches('"').trim_matches('\'').to_string();
            match key.trim() {
                "name" => name = Some(value),
                "description" => description = Some(value),
                _ => {}
            }
        }
    }
    let name = name.filter(|n| !n.trim().is_empty()).map(|n| n.trim().to_string()).unwrap_or_else(|| fallback_name.to_string());
    let description = description.map(|d| d.trim().to_string()).unwrap_or_default();
    (name, description)
}

fn extract_frontmatter(content: &str) -> Option<String> {
    let content = content.strip_prefix("---\n").or_else(|| content.strip_prefix("---\r\n"))?;
    let end = content.find("\n---\n").map(|i| i + 1).or_else(|| content.find("\n---\r\n").map(|i| i + 1))?;
    Some(content[..end].to_string())
}

fn create_candidate_id(skill_directory_path: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(skill_directory_path.to_string_lossy().as_bytes());
    format!("{:x}", hasher.finalize())
}

fn compute_recursive_size(path: &Path, visited_directories: &mut HashSet<PathBuf>) -> u64 {
    let path_stat = match fs::symlink_metadata(path) {
        Ok(stat) => stat,
        Err(_) => return 0,
    };
    if path_stat.file_type().is_symlink() {
        let target_stat = match fs::metadata(path) {
            Ok(stat) => stat,
            Err(_) => return 0,
        };
        if target_stat.is_file() {
            return target_stat.len();
        }
        if target_stat.is_dir() {
            return compute_directory_size(path, visited_directories);
        }
        return 0;
    }
    if path_stat.is_file() {
        return path_stat.len();
    }
    if !path_stat.is_dir() {
        return 0;
    }
    compute_directory_size(path, visited_directories)
}

fn compute_directory_size(path: &Path, visited_directories: &mut HashSet<PathBuf>) -> u64 {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !visited_directories.insert(canonical) {
        return 0;
    }
    let children = match fs::read_dir(path) {
        Ok(children) => children,
        Err(_) => return 0,
    };
    children
        .flatten()
        .map(|child| compute_recursive_size(&child.path(), visited_directories))
        .sum()
}

// ---------- write access preflight ----------

/// `checkRemoteSyncDirectoryWriteAccess`: create a marker file with wx semantics and remove it.
pub fn check_remote_sync_directory_write_access(directory_path: &Path) -> RemoteSyncWriteAccessResult {
    let marker_path = directory_path.join(format!(".zcode-sync-preflight-{}-{}", std::process::id(), unique_suffix()));
    let path_string = directory_path.to_string_lossy().to_string();
    let result = (|| -> Result<(), String> {
        fs::create_dir_all(directory_path).map_err(|e| e.to_string())?;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&marker_path)
            .and_then(|mut f| f.write_all(b"ok"))
            .map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&marker_path);
        Ok(())
    })();
    match result {
        Ok(()) => RemoteSyncWriteAccessResult { ok: true, path: path_string, error: None },
        Err(error) => {
            let _ = fs::remove_file(&marker_path);
            RemoteSyncWriteAccessResult { ok: false, path: path_string, error: Some(error) }
        }
    }
}

fn unique_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{nanos:x}")
}

// ---------- service ----------

/// `createSkillSyncService`: home_dir replaces process.env.HOME/USERPROFILE so hosts (and tests)
/// control the `.zcode/skills` and `.agents/skills` roots.
pub struct SkillSyncService {
    home_dir: PathBuf,
    max_archive_bytes: u64,
}

impl SkillSyncService {
    pub fn new(home_dir: PathBuf) -> Self {
        Self { home_dir, max_archive_bytes: DEFAULT_MAX_ARCHIVE_BYTES }
    }

    pub fn with_max_archive_bytes(home_dir: PathBuf, max_archive_bytes: u64) -> Self {
        Self { home_dir, max_archive_bytes }
    }

    fn user_zcode_skill_root(&self) -> PathBuf {
        self.home_dir.join(".zcode").join("skills")
    }

    fn user_agents_skill_root(&self) -> PathBuf {
        self.home_dir.join(".agents").join("skills")
    }

    pub fn list_local_user_skill_candidates(&self) -> Result<SkillSyncCandidateListResult, SkillSyncError> {
        Ok(SkillSyncCandidateListResult { candidates: self.collect_user_skill_candidates()?, max_archive_bytes: self.max_archive_bytes })
    }

    pub fn list_remote_user_skill_statuses(
        &self,
        directory_names: &[String],
        skills: &[(String, String)],
    ) -> Result<SkillSyncRemoteStatusResult, SkillSyncError> {
        let root = self.user_zcode_skill_root();
        let existing_skill_path_by_name = self.collect_user_skill_directory_path_by_name()?;
        // directoryName reaches this service over RPC; restrict it to safe relative paths inside
        // the skills root instead of trusting UI candidates.
        let directory_names: Vec<String> = directory_names
            .iter()
            .map(|name| normalize_skill_sync_relative_path(name))
            .collect::<Result<Vec<_>, _>>()?;
        let requested_skill_name_by_directory: BTreeMap<String, String> = skills
            .iter()
            .map(|(directory, name)| Ok((normalize_skill_sync_relative_path(directory)?, name.clone())))
            .collect::<Result<BTreeMap<_, _>, SkillSyncError>>()?;
        let statuses = directory_names
            .into_iter()
            .map(|directory_name| {
                let path = resolve_skill_sync_path_within(&root, &directory_name)?;
                if path.exists() {
                    return Ok(SkillSyncRemoteStatus { directory_name, exists: true, path: Some(path.to_string_lossy().to_string()) });
                }
                let requested_name = requested_skill_name_by_directory.get(&directory_name);
                let existing_path = requested_name.and_then(|name| existing_skill_path_by_name.get(&normalize_skill_name_key(name)));
                Ok(match existing_path {
                    Some(existing) => SkillSyncRemoteStatus { directory_name, exists: true, path: Some(existing.to_string_lossy().to_string()) },
                    None => SkillSyncRemoteStatus { directory_name, exists: false, path: None },
                })
            })
            .collect::<Result<Vec<_>, SkillSyncError>>()?;
        Ok(SkillSyncRemoteStatusResult { statuses })
    }

    pub fn export_skills_archive(&self, skill_ids: &[String]) -> Result<SkillSyncArchiveExportResult, SkillSyncError> {
        let candidates = self.collect_user_skill_candidates()?;
        let mut selected: Vec<SkillSyncCandidate> = Vec::new();
        for id in skill_ids {
            match candidates.iter().find(|c| &c.id == id) {
                Some(candidate) => selected.push(candidate.clone()),
                None => return Err(SkillSyncError::Message(format!("skill sync candidate not found: {id}"))),
            }
        }
        let mut archive_entries: Vec<SkillSyncArchiveEntry> = Vec::new();
        for candidate in &selected {
            let parent = Path::new(&candidate.path).parent().unwrap_or(Path::new("."));
            let source_path = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
            archive_entries.push(SkillSyncArchiveEntry { source_path, archive_path: candidate.directory_name.clone() });
        }
        let selected_bytes: u64 = selected.iter().map(|c| c.size_bytes).sum();
        if selected_bytes > self.max_archive_bytes {
            return Err(size_limit(selected_bytes, self.max_archive_bytes, "selected-content"));
        }
        let archive = create_skill_sync_archive(&archive_entries)?;
        if archive.len() as u64 > self.max_archive_bytes {
            return Err(size_limit(archive.len() as u64, self.max_archive_bytes, "archive"));
        }
        Ok(SkillSyncArchiveExportResult {
            archive_bytes: archive.len() as u64,
            archive,
            skills: selected
                .iter()
                .map(|c| SkillSyncArchiveSkill { id: c.id.clone(), name: c.name.clone(), directory_name: c.directory_name.clone() })
                .collect(),
        })
    }

    pub fn check_remote_user_skill_write_access(&self) -> RemoteSyncWriteAccessResult {
        check_remote_sync_directory_write_access(&self.user_zcode_skill_root())
    }

    /// importSkillsArchive: overwrite is not supported by the original either.
    pub fn import_skills_archive(&self, archive: &[u8]) -> Result<SkillSyncImportResult, SkillSyncError> {
        if archive.len() as u64 > self.max_archive_bytes {
            return Err(size_limit(archive.len() as u64, self.max_archive_bytes, "archive"));
        }
        self.import_archive(archive)
    }

    fn collect_candidates_in_root(&self, root: &Path) -> Result<Vec<SkillSyncCandidate>, SkillSyncError> {
        if !root.exists() {
            return Ok(Vec::new());
        }
        let mut candidates = Vec::new();
        for skill_path in walk_skill_markdown_paths(root) {
            let directory_path = skill_path.parent().unwrap_or(root).to_path_buf();
            let relative_path = directory_path
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if relative_path.is_empty() {
                continue;
            }
            if let Some(content) = read_skill_file_or_null(&skill_path)? {
                let fallback = directory_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let (name, description) = parse_skill_metadata(&content, &fallback);
                let mut visited = HashSet::new();
                candidates.push(SkillSyncCandidate {
                    id: create_candidate_id(&directory_path),
                    name,
                    directory_name: relative_path,
                    description,
                    path: skill_path.to_string_lossy().to_string(),
                    size_bytes: compute_recursive_size(&directory_path, &mut visited),
                });
            }
        }
        candidates.sort_by(|a, b| a.directory_name.cmp(&b.directory_name));
        Ok(candidates)
    }

    fn collect_covered_skill_directory_names_in_root(&self, root: &Path) -> Result<HashSet<String>, SkillSyncError> {
        let mut directory_names = HashSet::new();
        if !root.exists() {
            return Ok(directory_names);
        }
        let mut stack: Vec<(PathBuf, String, u32)> = vec![(root.to_path_buf(), String::new(), 0)];
        while let Some((directory_path, relative_path, depth)) = stack.pop() {
            if !relative_path.is_empty() && read_skill_file_or_null(&directory_path.join(SKILL_FILE_NAME))?.is_some() {
                directory_names.insert(relative_path.clone());
            }
            if depth >= MAX_SKILL_SCAN_DEPTH {
                continue;
            }
            let entries = match fs::read_dir(&directory_path) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !should_walk_skill_directory_entry(&name) {
                    continue;
                }
                let entry_path = entry.path();
                let is_directory = entry.file_type().map(|t| t.is_dir()).unwrap_or(false)
                    || (entry.file_type().map(|t| t.is_symlink()).unwrap_or(false)
                        && fs::metadata(&entry_path).map(|m| m.is_dir()).unwrap_or(false));
                if !is_directory {
                    continue;
                }
                stack.push((entry_path, join_skill_relative_path(&relative_path, &name), depth + 1));
            }
        }
        Ok(directory_names)
    }

    fn collect_user_skill_candidates(&self) -> Result<Vec<SkillSyncCandidate>, SkillSyncError> {
        let mut seen_skill_realpaths: HashSet<PathBuf> = HashSet::new();
        let zcode_root = self.user_zcode_skill_root();
        let raw_zcode = self.collect_candidates_in_root(&zcode_root)?;
        let zcode_directory_names = self.collect_covered_skill_directory_names_in_root(&zcode_root)?;
        let zcode_skill_name_keys: HashSet<String> = raw_zcode.iter().map(|c| normalize_skill_name_key(&c.name)).collect();
        let zcode_candidates = dedupe_candidates_by_canonical_skill_path(raw_zcode, &mut seen_skill_realpaths);
        let agents_candidates = dedupe_candidates_by_canonical_skill_path(
            self.collect_candidates_in_root(&self.user_agents_skill_root())?
                .into_iter()
                .filter(|candidate| {
                    !zcode_directory_names.contains(&candidate.directory_name)
                        && !zcode_skill_name_keys.contains(&normalize_skill_name_key(&candidate.name))
                })
                .collect(),
            &mut seen_skill_realpaths,
        );
        let mut all: Vec<SkillSyncCandidate> = zcode_candidates.into_iter().chain(agents_candidates).collect();
        all.sort_by(|a, b| a.directory_name.cmp(&b.directory_name));
        Ok(all)
    }

    fn collect_skill_directory_path_by_name(&self, root: &Path) -> Result<BTreeMap<String, PathBuf>, SkillSyncError> {
        let mut result = BTreeMap::new();
        if !root.exists() {
            return Ok(result);
        }
        for skill_path in walk_skill_markdown_paths(root) {
            let Some(content) = read_skill_file_or_null(&skill_path)? else {
                continue;
            };
            let directory_path = skill_path.parent().unwrap_or(root).to_path_buf();
            let fallback = directory_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let (name, _) = parse_skill_metadata(&content, &fallback);
            result.entry(normalize_skill_name_key(&name)).or_insert(directory_path);
        }
        Ok(result)
    }

    fn collect_user_skill_directory_path_by_name(&self) -> Result<BTreeMap<String, PathBuf>, SkillSyncError> {
        let mut result = self.collect_skill_directory_path_by_name(&self.user_zcode_skill_root())?;
        for (name_key, directory_path) in self.collect_skill_directory_path_by_name(&self.user_agents_skill_root())? {
            result.entry(name_key).or_insert(directory_path);
        }
        Ok(result)
    }

    fn import_archive(&self, archive: &[u8]) -> Result<SkillSyncImportResult, SkillSyncError> {
        let target_root = self.user_zcode_skill_root();
        fs::create_dir_all(&target_root)?;
        let temp_root = target_root.join(format!(".sync-tmp-{}", unique_suffix()));
        fs::create_dir_all(&temp_root)?;
        let result = self.import_archive_inner(archive, &target_root, &temp_root);
        let _ = fs::remove_dir_all(&temp_root);
        result
    }

    fn import_archive_inner(&self, archive: &[u8], target_root: &Path, temp_root: &Path) -> Result<SkillSyncImportResult, SkillSyncError> {
        // The archive arrives from the local machine over RPC; extract into a temp directory and
        // validate SKILL.md before copying into the user-level skills root, so path traversal or
        // half-built directories cannot pollute the remote config.
        extract_skill_sync_archive(archive, temp_root, Some(self.max_archive_bytes))?;
        let extracted_skill_directories = collect_extracted_skill_directories(temp_root)?;
        // SkillsService reads both user-level roots; a same-name skill in the compat directory
        // must also skip, or the sync would create a duplicate source under .zcode.
        let mut existing_skill_path_by_name = self.collect_user_skill_directory_path_by_name()?;
        let mut results: Vec<SkillSyncImportResultItem> = Vec::new();
        for (directory_name, source_path) in extracted_skill_directories {
            let target_path = resolve_skill_sync_path_within(target_root, &directory_name)?;
            let fallback = Path::new(&directory_name)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| directory_name.clone());
            let skill_content = read_skill_file_or_null(&source_path.join(SKILL_FILE_NAME))?;
            let Some(skill_content) = skill_content else {
                results.push(SkillSyncImportResultItem {
                    name: fallback,
                    directory_name,
                    status: "failed".to_string(),
                    path: None,
                    error: Some("SKILL.md is missing".to_string()),
                });
                continue;
            };
            let (name, _) = parse_skill_metadata(&skill_content, &directory_name);
            let name_key = normalize_skill_name_key(&name);
            if target_path.exists() {
                results.push(SkillSyncImportResultItem {
                    name,
                    directory_name,
                    status: "skipped".to_string(),
                    path: Some(target_path.to_string_lossy().to_string()),
                    error: None,
                });
                continue;
            }
            if let Some(existing_path) = existing_skill_path_by_name.get(&name_key) {
                results.push(SkillSyncImportResultItem {
                    name,
                    directory_name,
                    status: "skipped".to_string(),
                    path: Some(existing_path.to_string_lossy().to_string()),
                    error: None,
                });
                continue;
            }
            let copy_result = (|| -> Result<(), String> {
                if let Some(parent) = target_path.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                copy_dir_fresh(&source_path, &target_path).map_err(|e| e.to_string())
            })();
            match copy_result {
                Ok(()) => {
                    results.push(SkillSyncImportResultItem {
                        name,
                        directory_name,
                        status: "synced".to_string(),
                        path: Some(target_path.to_string_lossy().to_string()),
                        error: None,
                    });
                    existing_skill_path_by_name.insert(name_key, target_path);
                }
                Err(error) => {
                    results.push(SkillSyncImportResultItem {
                        name,
                        directory_name,
                        status: "failed".to_string(),
                        path: Some(target_path.to_string_lossy().to_string()),
                        error: Some(error),
                    });
                }
            }
        }
        Ok(SkillSyncImportResult { results })
    }
}

fn dedupe_candidates_by_canonical_skill_path(
    candidates: Vec<SkillSyncCandidate>,
    seen_skill_realpaths: &mut HashSet<PathBuf>,
) -> Vec<SkillSyncCandidate> {
    let mut result = Vec::new();
    for candidate in candidates {
        let canonical = fs::canonicalize(&candidate.path).unwrap_or_else(|_| PathBuf::from(&candidate.path));
        if seen_skill_realpaths.insert(canonical) {
            result.push(candidate);
        }
    }
    result
}

/// `cp(source, target, { recursive: true, errorOnExist: true, force: false })`.
fn copy_dir_fresh(source: &Path, target: &Path) -> Result<(), std::io::Error> {
    if target.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("target already exists: {}", target.display())));
    }
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let entry_target = target.join(entry.file_name());
        // Node `cp` defaults to verbatimSymlinks: false - symlinks are DEREFERENCED, so a
        // synced bundle cannot plant a link that later reads outside the synced tree. Classify
        // with fs::metadata (follows links); broken links error like Node's ENOENT.
        let file_type = fs::metadata(entry.path())?.file_type();
        if file_type.is_dir() {
            copy_dir_fresh(&entry.path(), &entry_target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &entry_target)?;
        }
    }
    Ok(())
}

fn collect_extracted_skill_directories(root: &Path) -> Result<Vec<(String, PathBuf)>, SkillSyncError> {
    let mut directories: Vec<(String, PathBuf)> = Vec::new();
    let mut stack: Vec<(PathBuf, String)> = vec![(root.to_path_buf(), String::new())];
    while let Some((directory_path, relative_path)) = stack.pop() {
        if !relative_path.is_empty() && directory_path.join(SKILL_FILE_NAME).exists() {
            directories.push((relative_path.clone(), directory_path.clone()));
        }
        let entries = match fs::read_dir(&directory_path) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) || !should_walk_skill_directory_entry(&name) {
                continue;
            }
            stack.push((entry.path(), join_skill_relative_path(&relative_path, &name)));
        }
    }
    directories.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(directories)
}

#[cfg(test)]
mod copy_deref_tests {
    use super::copy_dir_fresh;
    #[test]
    fn symlinks_are_dereferenced_like_node_cp() {
        let t = tempfile::tempdir().unwrap();
        let source = t.path().join("src");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("real.txt"), b"real").unwrap();
        // link inside the tree -> copied as a regular file with the target's content
        std::os::unix::fs::symlink(source.join("real.txt"), source.join("inner-link.txt")).unwrap();
        // link escaping the tree -> also dereferenced (content copied, no link planted)
        let outside = t.path().join("outside.txt");
        std::fs::write(&outside, b"outside").unwrap();
        std::os::unix::fs::symlink(&outside, source.join("escape-link.txt")).unwrap();
        let target = t.path().join("dst");
        copy_dir_fresh(&source, &target).unwrap();
        for name in ["inner-link.txt", "escape-link.txt"] {
            let p = target.join(name);
            let ft = std::fs::symlink_metadata(&p).unwrap().file_type();
            assert!(!ft.is_symlink(), "{name} must not be recreated as a symlink");
        }
        assert_eq!(std::fs::read(target.join("inner-link.txt")).unwrap(), b"real");
        assert_eq!(std::fs::read(target.join("escape-link.txt")).unwrap(), b"outside");
        // broken links error like Node cp dereferencing an ENOENT target
        std::os::unix::fs::symlink(t.path().join("missing"), source.join("broken.txt")).unwrap();
        let target2 = t.path().join("dst2");
        assert!(copy_dir_fresh(&source, &target2).is_err());
    }
}
