//! Preview artifact extraction (`conversation-preview-artifacts.ts`) and
//! share capabilities narrowing (`conversation-share.ts`). Finds shareable
//! file references in assistant text (citations, markdown links, file URLs,
//! delimited and bare paths), turns them into preview candidates bounded by
//! the workspace and the turn's file changes, and narrows the server's
//! capabilities wire shape to the enums this build knows.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

// ── capabilities ──

pub const ARTIFACT_TYPES: [&str; 8] = [
    "pdf", "pptx", "docx", "xlsx", "image", "html", "md", "text",
];
pub const ACCESS_MODES: [&str; 3] = ["private", "public_readonly", "public_importable"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllowedArtifactWire {
    #[serde(rename = "type")]
    pub type_: String,
    pub extensions: Vec<String>,
    pub mime_types: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilitiesWire {
    pub schema_version: u64,
    pub access_modes: Vec<String>,
    pub allowed_artifacts: Vec<AllowedArtifactWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_block_versions: Option<serde_json::Value>,
    pub ttl_ms: u64,
    pub max_rows: u64,
    pub max_payload_bytes: u64,
    pub max_artifact_count: u64,
    pub max_artifact_bytes: u64,
    pub max_total_artifact_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AllowedArtifact {
    #[serde(rename = "type")]
    pub type_: String,
    pub extensions: Vec<String>,
    pub mime_types: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Capabilities {
    pub schema_version: u64,
    pub access_modes: Vec<String>,
    pub allowed_artifacts: Vec<AllowedArtifact>,
    pub ttl_ms: u64,
    pub max_rows: u64,
    pub max_payload_bytes: u64,
    pub max_artifact_count: u64,
    pub max_artifact_bytes: u64,
    pub max_total_artifact_bytes: u64,
    /// Server-advertised content block versions ({type: version}); the workflow
    /// snapshot collector reads `workflow` (v2 unlocks text previews).
    pub content_block_versions: Option<serde_json::Value>,
}

/// Drop artifact types and access modes this build cannot produce or select;
/// the dropped values are returned for logging (a newer server must not kill
/// capability discovery for older clients).
pub fn narrow_capabilities(
    wire: &CapabilitiesWire,
) -> (Capabilities, Vec<String>, Vec<String>) {
    let mut supported = vec![];
    let mut unsupported_types: Vec<String> = vec![];
    for entry in &wire.allowed_artifacts {
        if ARTIFACT_TYPES.contains(&entry.type_.as_str()) {
            supported.push(AllowedArtifact {
                type_: entry.type_.clone(),
                extensions: entry.extensions.clone(),
                mime_types: entry.mime_types.clone(),
            });
        } else if !unsupported_types.contains(&entry.type_) {
            unsupported_types.push(entry.type_.clone());
        }
    }
    let mut modes = vec![];
    let mut unsupported_modes: Vec<String> = vec![];
    for mode in &wire.access_modes {
        if ACCESS_MODES.contains(&mode.as_str()) {
            modes.push(mode.clone());
        } else if !unsupported_modes.contains(mode) {
            unsupported_modes.push(mode.clone());
        }
    }
    (
        Capabilities {
            schema_version: wire.schema_version,
            access_modes: modes,
            allowed_artifacts: supported,
            ttl_ms: wire.ttl_ms,
            max_rows: wire.max_rows,
            max_payload_bytes: wire.max_payload_bytes,
            max_artifact_count: wire.max_artifact_count,
            max_artifact_bytes: wire.max_artifact_bytes,
            max_total_artifact_bytes: wire.max_total_artifact_bytes,
            content_block_versions: wire.content_block_versions.clone(),
        },
        unsupported_types,
        unsupported_modes,
    )
}

// ── preview file types ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewFileType {
    pub extension: &'static str,
    pub kind: &'static str,
    pub mime_type: &'static str,
    pub artifact_type: &'static str,
}

const PREVIEW_FILE_TYPES: &[PreviewFileType] = &[
    PreviewFileType { extension: ".md", kind: "markdown", mime_type: "text/markdown", artifact_type: "md" },
    PreviewFileType { extension: ".html", kind: "html", mime_type: "text/html", artifact_type: "html" },
    PreviewFileType { extension: ".htm", kind: "html", mime_type: "text/html", artifact_type: "html" },
    PreviewFileType { extension: ".docx", kind: "docx", mime_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document", artifact_type: "docx" },
    PreviewFileType { extension: ".xlsx", kind: "xlsx", mime_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", artifact_type: "xlsx" },
    PreviewFileType { extension: ".pptx", kind: "pptx", mime_type: "application/vnd.openxmlformats-officedocument.presentationml.presentation", artifact_type: "pptx" },
    PreviewFileType { extension: ".pdf", kind: "pdf", mime_type: "application/pdf", artifact_type: "pdf" },
    // MEDIA_PREVIEW_FORMATS (media-preview.ts)
    PreviewFileType { extension: ".mp4", kind: "video", mime_type: "video/mp4", artifact_type: "video" },
    PreviewFileType { extension: ".mov", kind: "video", mime_type: "video/quicktime", artifact_type: "video" },
    PreviewFileType { extension: ".webm", kind: "video", mime_type: "video/webm", artifact_type: "video" },
    PreviewFileType { extension: ".m4v", kind: "video", mime_type: "video/x-m4v", artifact_type: "video" },
    PreviewFileType { extension: ".mp3", kind: "audio", mime_type: "audio/mpeg", artifact_type: "audio" },
    PreviewFileType { extension: ".wav", kind: "audio", mime_type: "audio/wav", artifact_type: "audio" },
    PreviewFileType { extension: ".m4a", kind: "audio", mime_type: "audio/mp4", artifact_type: "audio" },
    PreviewFileType { extension: ".ogg", kind: "audio", mime_type: "audio/ogg", artifact_type: "audio" },
    PreviewFileType { extension: ".opus", kind: "audio", mime_type: "audio/opus", artifact_type: "audio" },
    PreviewFileType { extension: ".flac", kind: "audio", mime_type: "audio/flac", artifact_type: "audio" },
    PreviewFileType { extension: ".weba", kind: "audio", mime_type: "audio/webm", artifact_type: "audio" },
];

/// The original table is `ends_with` matched and .html before .htm would
/// never matter, but keep the exact first-match semantics.
pub fn get_preview_file_type(path: &str) -> Option<&'static PreviewFileType> {
    let normalized = clean_path(path).to_lowercase();
    PREVIEW_FILE_TYPES
        .iter()
        .find(|d| normalized.ends_with(d.extension))
}

pub const PREVIEW_CARD_CANDIDATE_LIMIT: usize = 15;
pub const PREVIEW_CARD_VISIBLE_LIMIT: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFileReference {
    pub start: usize,
    pub end: usize,
    pub kind: &'static str,
    pub path: String,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFileChange {
    pub path: String,
    pub state: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewArtifactCandidate {
    pub artifact_type: &'static str,
    pub display_name: String,
    pub mime_type: &'static str,
    pub preview_kind: &'static str,
    pub product_turn_id: String,
    pub source_kind: &'static str,
    pub source_ref: String,
    pub requires_file_changes: bool,
}

fn normalize_slashes(path: &str) -> String {
    path.replace('\\', "/")
}

fn clean_path(path: &str) -> String {
    let trimmed = path.trim();
    let no_trailing = trimmed
        .trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | '!' | '?' | '，' | '。' | '！' | '？' | '；' | '：' | '、'));
    // Strip a trailing :line or :line:col suffix.
    let re = Regex::new(r":\d+(?::\d+)?$").unwrap();
    re.replace(no_trailing, "").to_string()
}

/// JS decodeURI: percent-decode into UTF-8; on any error return the input.
fn decode_path(path: &str) -> String {
    fn hex(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let bytes = path.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let decoded = if bytes[i] == b'%' {
            match (bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
                (Some(h), Some(l)) => Some(h * 16 + l),
                _ => None,
            }
        } else {
            None
        };
        if let Some(b) = decoded {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| path.to_string())
}

/// Minimal file: URL parsing (the only scheme that reaches this).
fn parse_file_url_path(value: &str) -> Option<String> {
    let _rest = value
        .get(..7)
        .filter(|p| p.eq_ignore_ascii_case("file://"))?;
    let rest = &value[7..];
    let (host, pathname) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let pathname = decode_path(pathname);
    if pathname.starts_with('/') {
        let b = pathname.as_bytes();
        if b.len() >= 4 && b[1].is_ascii_alphabetic() && b[2] == b':' && b[3] == b'/' {
            return Some(pathname[1..].to_string());
        }
    }
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return Some(format!("//{host}{pathname}"));
    }
    Some(pathname)
}

fn is_absolute_path(path: &str) -> bool {
    path.starts_with('/')
        || path.starts_with("\\\\")
        || {
            let b = path.as_bytes();
            b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'/' || b[2] == b'\\')
        }
}

fn normalize_relative_path(path: &str) -> Option<String> {
    let mut segments: Vec<&str> = vec![];
    let slashed = normalize_slashes(path);
    for segment in slashed.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            if segments.is_empty() {
                return None;
            }
            segments.pop();
            continue;
        }
        segments.push(segment);
    }
    Some(segments.join("/"))
}

fn normalize_absolute_path(path: &str) -> String {
    let normalized = normalize_slashes(path);
    let mut collapsed = String::with_capacity(normalized.len());
    let mut last_slash = false;
    for c in normalized.chars() {
        if c == '/' {
            if last_slash {
                continue;
            }
            last_slash = true;
        } else {
            last_slash = false;
        }
        collapsed.push(c);
    }
    let prefix = collapsed.starts_with('/');
    let mut segments: Vec<&str> = vec![];
    for segment in collapsed.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            segments.pop();
            continue;
        }
        segments.push(segment);
    }
    format!("{}{}", if prefix { "/" } else { "" }, segments.join("/"))
}

pub fn resolve_preview_path(workspace_path: &str, raw_path: &str) -> Option<String> {
    let cleaned = clean_path(raw_path);
    if cleaned.is_empty() {
        return None;
    }
    // Shell home-relative display paths are not stable preview references.
    if cleaned.starts_with("~/") || cleaned.starts_with("~\\") {
        return None;
    }
    let file_path = if cleaned.len() >= 7 && cleaned[..7].eq_ignore_ascii_case("file://") {
        parse_file_url_path(&cleaned)?
    } else {
        cleaned
    };
    if is_absolute_path(&file_path) {
        return Some(normalize_absolute_path(&file_path));
    }
    let relative = normalize_relative_path(&file_path)?;
    let workspace = normalize_absolute_path(workspace_path);
    let workspace = workspace.trim_end_matches('/');
    Some(format!("{workspace}/{relative}"))
}

fn get_path_leaf(path: &str) -> String {
    let normalized = normalize_slashes(path);
    let normalized = normalized.trim_end_matches('/');
    normalized
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
        .to_string()
}

fn is_inside_workspace(path: &str, workspace_path: &str) -> bool {
    let p = normalize_absolute_path(path);
    let p = p.trim_end_matches('/');
    let w = normalize_absolute_path(workspace_path);
    let w = w.trim_end_matches('/');
    p == w || p.starts_with(&format!("{w}/"))
}

fn ranges_overlap(start: usize, end: usize, ranges: &[(usize, usize)]) -> bool {
    ranges
        .iter()
        .any(|&(s, e)| start < e && end > s)
}

fn read_directive_parameter<'a>(parameters: &'a str, name: &str) -> Option<String> {
    let re = Regex::new(&format!(r#"(?i){}\s*=\s*["']([^"']+)["']"#, regex::escape(name))).ok()?;
    let caps = re.captures(parameters)?;
    let value = caps.get(1)?.as_str().trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

pub fn extract_preview_file_references(
    content: &str,
    workspace_path: &str,
) -> Vec<PreviewFileReference> {
    if content.trim().is_empty() {
        return vec![];
    }
    let mut references: Vec<PreviewFileReference> = vec![];
    let mut protected: Vec<(usize, usize)> = vec![];

    let add_reference = |raw: &str, start: usize, end: usize,
                             references: &mut Vec<PreviewFileReference>| {
        if let Some(path) = resolve_preview_path(workspace_path, raw) {
            if let Some(definition) = get_preview_file_type(&path) {
                references.push(PreviewFileReference {
                    start,
                    end,
                    kind: definition.kind,
                    path,
                    raw: raw.to_string(),
                });
            }
        }
    };

    let exts = r"(?:md|html?|docx|xlsx|pptx|pdf|mp4|mov|webm|m4v|mp3|wav|m4a|ogg|opus|flac|weba)";
    let citation_re = Regex::new(r"(?i):{1,2}zcode-file-citation\{([^}]*)\}").unwrap();
    let link_re = Regex::new(r"\[([^\]\n]*)\]\(([^)\n]+)\)").unwrap();
    let file_url_re =
        Regex::new(r#"(?i)\bfile://[^\s<>()\]`\"'*，。！？；：、]+"#).unwrap();
    let delimited_re = Regex::new(&format!(
        r#"(?i)([`"'])([^`"'\r\n]+?\.{exts}(?::\d+(?::\d+)?)?)([`"'])"#
    ))
    .unwrap();
    // (?x) verbose mode ignores whitespace, including inside character
    // classes, so literal spaces in the classes are written as \x20. The
    // pattern is built from fragments because it contains quotes.
    let path_pattern = format!(
        concat!(

            r#"(?ix)(?:^|[\s()\x60',.;:!?，。！？；：、\"])"#,
            r#"((?:(?:\.{{1,2}}[\\/]|[a-zA-Z]:[\\/]|/|[\p{{L}}\p{{N}}\p{{M}}\p{{S}}_.@()-]+[\\/])"#,
            r#"[\p{{L}}\p{{N}}\p{{M}}\p{{S}}_.@()\x20-]+?(?:[\\/][\p{{L}}\p{{N}}\p{{M}}\p{{S}}_.@()\x20-]+?)*"#,
            r#"|[\p{{L}}\p{{N}}\p{{M}}\p{{S}}_.@()-]+)"#,
            r#"\.{exts}(?::\d+(?::\d+)?)?)"#,
            // The Rust regex crate has no lookahead: the trailing
            // delimiter is consumed into the match and group 1's span is
            // the real path. The search loop below resumes at group 1's
            // end so the consumed delimiter can still bound the next path.
            r#"(?:$|[\s)\x60',.;:!?，。！？；：、\"])"#
        ),
        exts = exts
    );
    let path_re = Regex::new(&path_pattern).unwrap();

    for caps in citation_re.captures_iter(content) {
        let whole = caps.get(0).unwrap();
        let (start, end) = (whole.start(), whole.end());
        protected.push((start, end));
        let params = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let Some(raw_path) = read_directive_parameter(params, "path") else {
            continue;
        };
        let artifact_kind = read_directive_parameter(params, "artifact_kind")
            .map(|k| k.to_lowercase());
        let path = resolve_preview_path(workspace_path, &raw_path);
        let definition = path.as_deref().and_then(get_preview_file_type);
        let citation_kind = definition
            .map(|d| d.kind)
            .filter(|k| matches!(*k, "docx" | "xlsx" | "pptx" | "pdf" | "video" | "audio"));
        let expected_kind = match artifact_kind.as_deref() {
            Some("document") => Some("docx"),
            Some("presentation") => Some("pptx"),
            Some("workbook") => Some("xlsx"),
            _ => None,
        };
        if let (Some(path), Some(kind)) = (path, citation_kind) {
            if expected_kind.is_none() || expected_kind == Some(kind) {
                references.push(PreviewFileReference {
                    start,
                    end,
                    kind,
                    path,
                    raw: raw_path,
                });
            }
        }
    }

    for caps in link_re.captures_iter(content) {
        let whole = caps.get(0).unwrap();
        let (start, end) = (whole.start(), whole.end());
        if ranges_overlap(start, end, &protected) {
            continue;
        }
        protected.push((start, end));
        let href = caps
            .get(2)
            .map(|m| m.as_str())
            .unwrap_or("")
            .trim()
            .trim_start_matches('<')
            .trim_end_matches('>');
        add_reference(href, start, end, &mut references);
    }

    for m in file_url_re.find_iter(content) {
        let (start, end) = (m.start(), m.end());
        if ranges_overlap(start, end, &protected) {
            continue;
        }
        protected.push((start, end));
        let raw = clean_path(m.as_str());
        add_reference(&raw, start, end, &mut references);
    }

    for caps in delimited_re.captures_iter(content) {
        // The Rust regex crate has no backreferences: check the quotes match.
        if caps.get(1).map(|m| m.as_str()) != caps.get(3).map(|m| m.as_str()) {
            continue;
        }
        let whole = caps.get(0).unwrap();
        let (full_start, full_end) = (whole.start(), whole.end());
        if ranges_overlap(full_start, full_end, &protected) {
            continue;
        }
        protected.push((full_start, full_end));
        let raw = caps.get(2).map(|m| m.as_str()).unwrap_or("").trim();
        if raw.is_empty() {
            continue;
        }
        let inner = caps.get(2).unwrap();
        add_reference(raw, inner.start(), inner.end(), &mut references);
    }

    let mut pos = 0;
    while pos < content.len() {
        let Some(caps) = path_re.captures_at(content, pos) else { break };
        let Some(raw_m) = caps.get(1) else { break };
        let raw = raw_m.as_str();
        if !raw.is_empty() && !ranges_overlap(raw_m.start(), raw_m.end(), &protected) {
            add_reference(raw, raw_m.start(), raw_m.end(), &mut references);
        }
        pos = if raw_m.end() > pos { raw_m.end() } else { pos + 1 };
    }

    // Deduplicate by normalized path, keeping the latest reference.
    references.sort_by(|l, r| r.start.cmp(&l.start).then(r.end.cmp(&l.end)));
    let mut seen = HashSet::new();
    references.retain(|r| seen.insert(normalize_absolute_path(&r.path)));
    references.reverse();
    references
}

pub fn build_preview_artifact_candidates_from_references(
    references: &[PreviewFileReference],
    product_turn_id: &str,
    workspace_path: &str,
    file_changes: Option<&[PreviewFileChange]>,
    enforce_workspace_boundary: bool,
) -> Vec<PreviewArtifactCandidate> {
    let resolve_change = |path: &str| {
        normalize_absolute_path(
            &resolve_preview_path(workspace_path, path).unwrap_or_else(|| path.to_string()),
        )
    };
    let changes = file_changes.unwrap_or(&[]);
    let active: HashSet<String> = changes
        .iter()
        .filter(|c| c.state.as_deref() != Some("reverted"))
        .map(|c| resolve_change(&c.path))
        .collect();
    let reverted: HashSet<String> = changes
        .iter()
        .filter(|c| c.state.as_deref() == Some("reverted"))
        .map(|c| resolve_change(&c.path))
        .collect();

    let mut sorted: Vec<&PreviewFileReference> = references.iter().collect();
    sorted.sort_by(|l, r| r.start.cmp(&l.start).then(r.end.cmp(&l.end)));
    let mut seen = HashSet::new();
    let mut out = vec![];
    for reference in sorted {
        let Some(definition) = get_preview_file_type(&reference.path) else {
            continue;
        };
        let normalized = normalize_absolute_path(&reference.path);
        if enforce_workspace_boundary && !is_inside_workspace(&normalized, workspace_path) {
            continue;
        }
        let requires_file_changes =
            reference.kind == "markdown" || reference.kind == "html";
        if requires_file_changes && (!active.contains(&normalized) || reverted.contains(&normalized))
        {
            continue;
        }
        if !seen.insert(normalized) {
            continue;
        }
        out.push(PreviewArtifactCandidate {
            artifact_type: definition.artifact_type,
            display_name: get_path_leaf(&reference.path),
            mime_type: definition.mime_type,
            preview_kind: definition.kind,
            product_turn_id: product_turn_id.to_string(),
            source_kind: "assistant_preview_card",
            source_ref: reference.path.clone(),
            requires_file_changes,
        });
        if out.len() >= PREVIEW_CARD_CANDIDATE_LIMIT {
            break;
        }
    }
    out
}

pub fn build_preview_artifact_candidates(
    assistant_text: &str,
    product_turn_id: &str,
    workspace_path: &str,
    file_changes: Option<&[PreviewFileChange]>,
) -> Vec<PreviewArtifactCandidate> {
    let references = extract_preview_file_references(assistant_text, workspace_path);
    build_preview_artifact_candidates_from_references(
        &references,
        product_turn_id,
        workspace_path,
        file_changes,
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrows_capabilities_and_reports_drops() {
        let wire = CapabilitiesWire {
            schema_version: 1,
            access_modes: vec!["private".into(), "public_readonly".into(), "future_mode".into()],
            allowed_artifacts: vec![
                AllowedArtifactWire {
                    type_: "pdf".into(),
                    extensions: vec![".pdf".into()],
                    mime_types: vec!["application/pdf".into()],
                },
                AllowedArtifactWire {
                    type_: "hologram".into(),
                    extensions: vec![".holo".into()],
                    mime_types: vec!["application/x-holo".into()],
                },
            ],
            content_block_versions: None,
            ttl_ms: 86_400_000,
            max_rows: 10_000,
            max_payload_bytes: 10_000_000,
            max_artifact_count: 20,
            max_artifact_bytes: 5_000_000,
            max_total_artifact_bytes: 50_000_000,
        };
        let (caps, types, modes) = narrow_capabilities(&wire);
        assert_eq!(caps.access_modes, vec!["private", "public_readonly"]);
        assert_eq!(caps.allowed_artifacts.len(), 1);
        assert_eq!(types, vec!["hologram"]);
        assert_eq!(modes, vec!["future_mode"]);
    }

    #[test]
    fn resolves_paths_against_workspace() {
        assert_eq!(
            resolve_preview_path("/w/space", "docs/a.md").as_deref(),
            Some("/w/space/docs/a.md")
        );
        assert_eq!(
            resolve_preview_path("/w/space", "./docs/../b.md:12").as_deref(),
            Some("/w/space/b.md")
        );
        assert_eq!(
            resolve_preview_path("/w/space", "file:///abs/c.pdf").as_deref(),
            Some("/abs/c.pdf")
        );
        assert_eq!(
            resolve_preview_path("/w/space", "file:///C:/win/d.pdf").as_deref(),
            Some("C:/win/d.pdf")
        );
        assert!(resolve_preview_path("/w/space", "~/home/e.md").is_none());
        assert!(resolve_preview_path("/w/space", "../escape.md").is_none());
    }

    #[test]
    fn extracts_references_in_priority_order() {
        let text = concat!(
            "See :zcode-file-citation{path=\"out/report.pdf\"} ",
            "and [the doc](docs/guide.md) ",
            "plus file:///w/space/raw/data.xlsx, ",
            "then `scripts/build.sh` and plain notes.txt and final summary.pptx."
        );
        let refs = extract_preview_file_references(text, "/w/space");
        let kinds: Vec<&str> = refs.iter().map(|r| r.kind).collect();
        assert!(kinds.contains(&"pdf"), "{kinds:?}");
        assert!(kinds.contains(&"markdown"), "{kinds:?}");
        assert!(kinds.contains(&"xlsx"), "{kinds:?}");
        assert!(kinds.contains(&"pptx"), "{kinds:?}");
        // .sh and .txt are not preview types.
        assert!(!refs.iter().any(|r| r.path.ends_with(".sh")));
        assert!(!refs.iter().any(|r| r.path.ends_with(".txt")));
        // A citation whose artifact_kind maps to a different kind is
        // rejected (document -> docx, workbook -> xlsx, presentation -> pptx).
        let bad = extract_preview_file_references(
            ":zcode-file-citation{path=\"out/report.pdf\" artifact_kind=\"workbook\"}",
            "/w",
        );
        assert!(bad.is_empty());
        let bad = extract_preview_file_references(
            ":zcode-file-citation{path=\"out/report.pdf\" artifact_kind=\"document\"}",
            "/w",
        );
        assert!(bad.is_empty());
        let good = extract_preview_file_references(
            ":zcode-file-citation{path=\"out/report.docx\" artifact_kind=\"document\"}",
            "/w",
        );
        assert_eq!(good.len(), 1);
        assert_eq!(good[0].kind, "docx");
    }

    #[test]
    fn candidates_require_file_changes_for_markdown() {
        let text = "Wrote [notes](docs/notes.md) and [deck](deck.pptx).";
        let none = build_preview_artifact_candidates(text, "pt1", "/w", None);
        // markdown needs an active file change; pptx does not.
        assert_eq!(none.len(), 1);
        assert_eq!(none[0].preview_kind, "pptx");
        let with_changes = build_preview_artifact_candidates(
            text,
            "pt1",
            "/w",
            Some(&[PreviewFileChange {
                path: "docs/notes.md".into(),
                state: None,
            }]),
        );
        assert_eq!(with_changes.len(), 2);
        // Reverted changes do not count.
        let reverted = build_preview_artifact_candidates(
            text,
            "pt1",
            "/w",
            Some(&[PreviewFileChange {
                path: "docs/notes.md".into(),
                state: Some("reverted".into()),
            }]),
        );
        assert_eq!(reverted.len(), 1);
    }

    #[test]
    fn candidates_enforce_workspace_boundary() {
        let text = "see [outside](/etc/secret.pdf)";
        let out = build_preview_artifact_candidates(text, "pt1", "/w", None);
        assert!(out.is_empty());
        let refs = extract_preview_file_references(text, "/w");
        let out = build_preview_artifact_candidates_from_references(&refs, "pt1", "/w", None, false);
        assert_eq!(out.len(), 1);
    }
}
