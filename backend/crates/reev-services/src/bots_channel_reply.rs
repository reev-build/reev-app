//! shared/src/channel-mention.ts + services/src/bots/channelMentionResolver.ts: typed channel
//! reply schemas (request/host-request/result), resolveChannelReplyParts, and
//! resolveChannelMentionNames. Names are queries only; identities come from Host-trusted
//! content parts and the provider member directory.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::bots_types::ChannelContentPart;

const MAX_CANDIDATES: usize = 10;

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

fn tail16(s: &str, n: usize) -> String {
    let u: Vec<u16> = s.encode_utf16().collect();
    String::from_utf16_lossy(&u[u.len().saturating_sub(n)..])
}

/// Approximates NFKC without unicode tables: fullwidth ASCII forms and ideographic/nbsp spaces
/// fold to ASCII (the mention-name cases). Shared shape with bots_reply's resolver.
fn nfkc_lite(n: &str) -> String {
    n.chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            '\u{3000}' | '\u{00A0}' => ' ',
            _ => c,
        })
        .collect()
}
fn normalize_name(n: &str) -> String {
    nfkc_lite(n).trim().to_lowercase()
}

fn valid_open_id(t: &str) -> bool {
    t.len() <= 128 && t.strip_prefix("ou_").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

// ---------- zcode-protocol/trace.ts ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ZcodeProtocolTrace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traceparent: Option<String>,
}

impl ZcodeProtocolTrace {
    pub fn validate(&self) -> Result<(), String> {
        for v in [&self.trace_id, &self.parent_id, &self.span_id, &self.traceparent].into_iter().flatten() {
            if v.is_empty() {
                return Err("trace fields must be non-empty".into());
            }
        }
        Ok(())
    }
}

// ---------- reply part schemas ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ChannelReplyPart {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "mention", rename_all = "camelCase")]
    Mention { ref_id: String },
    #[serde(rename = "mentionName", rename_all = "camelCase")]
    MentionName { name: String, #[serde(default, skip_serializing_if = "Option::is_none")] candidate_ref: Option<String> },
}

impl ChannelReplyPart {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ChannelReplyPart::Text { text } => {
                if len16(text) > 2000 {
                    return Err("reply text part too long".into());
                }
            }
            ChannelReplyPart::Mention { ref_id } => {
                if ref_id.is_empty() || len16(ref_id) > 200 {
                    return Err("mention refId invalid".into());
                }
            }
            ChannelReplyPart::MentionName { name, candidate_ref } => {
                if name.trim().is_empty() || len16(name) > 200 {
                    return Err("mentionName invalid".into());
                }
                if let Some(r) = candidate_ref {
                    if r.is_empty() || len16(r) > 200 {
                        return Err("candidateRef invalid".into());
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn validate_reply_parts(parts: &[ChannelReplyPart]) -> Result<(), String> {
    if parts.is_empty() || parts.len() > 50 {
        return Err("parts: 1-50 required".into());
    }
    parts.iter().try_for_each(ChannelReplyPart::validate)
}

// ---------- request schemas ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChannelReplyRequest {
    pub task_id: String,
    pub input_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization_id: Option<String>,
    pub tool_call_id: String,
    pub parts: Vec<ChannelReplyPart>,
}

impl ChannelReplyRequest {
    pub fn validate(&self) -> Result<(), String> {
        if self.task_id.is_empty() || self.input_id.is_empty() || self.tool_call_id.is_empty() {
            return Err("taskId/inputId/toolCallId required".into());
        }
        if self.authorization_id.as_deref() == Some("") {
            return Err("authorizationId must be non-empty".into());
        }
        validate_reply_parts(&self.parts)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChannelReplyHostRequest {
    pub task_id: String,
    pub input_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization_id: Option<String>,
    pub tool_call_id: String,
    pub parts: Vec<ChannelReplyPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<ZcodeProtocolTrace>,
    pub workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_session_id: Option<String>,
}

impl ChannelReplyHostRequest {
    pub fn validate(&self) -> Result<(), String> {
        if self.task_id.is_empty() || self.input_id.is_empty() || self.tool_call_id.is_empty() {
            return Err("taskId/inputId/toolCallId required".into());
        }
        if self.authorization_id.as_deref() == Some("") {
            return Err("authorizationId must be non-empty".into());
        }
        if self.workspace_path.is_empty() {
            return Err("workspacePath required".into());
        }
        if let Some(trace) = &self.trace {
            trace.validate()?;
        }
        validate_reply_parts(&self.parts)
    }
}

// ---------- result schemas ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ChannelDeliveryResult {
    pub status: String, // "sent" | "failed" | "unknown" | "invalidated"
    pub delivery_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ChannelDeliveryResult {
    pub fn validate(&self) -> Result<(), String> {
        if !["sent", "failed", "unknown", "invalidated"].contains(&self.status.as_str()) {
            return Err("delivery status invalid".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelMentionCandidate {
    pub r#ref: String,
    pub name: String,
    pub label: String,
    pub kind: String, // "user" | "bot" | "unknown"
}

impl ChannelMentionCandidate {
    pub fn validate(&self) -> Result<(), String> {
        if len16(&self.r#ref) > 200 || len16(&self.name) > 200 || len16(&self.label) > 250 {
            return Err("candidate field too long".into());
        }
        if !["user", "bot", "unknown"].contains(&self.kind.as_str()) {
            return Err("candidate kind invalid".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelMentionUnresolved {
    pub name: String,
    pub reason: String, // "ambiguous" | "not_found" | "unavailable" | "selection_expired"
    pub candidates: Vec<ChannelMentionCandidate>,
    pub truncated: bool,
}

impl ChannelMentionUnresolved {
    pub fn validate(&self) -> Result<(), String> {
        if len16(&self.name) > 200 {
            return Err("unresolved name too long".into());
        }
        if !["ambiguous", "not_found", "unavailable", "selection_expired"].contains(&self.reason.as_str()) {
            return Err("unresolved reason invalid".into());
        }
        if self.candidates.len() > MAX_CANDIDATES {
            return Err("candidates: max 10".into());
        }
        self.candidates.iter().try_for_each(ChannelMentionCandidate::validate)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelMentionClarification {
    pub status: String, // always "needs_clarification"
    pub unresolved: Vec<ChannelMentionUnresolved>,
}

impl ChannelMentionClarification {
    pub fn new(unresolved: Vec<ChannelMentionUnresolved>) -> Self {
        Self { status: "needs_clarification".into(), unresolved }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.status != "needs_clarification" {
            return Err("clarification status invalid".into());
        }
        if self.unresolved.is_empty() || self.unresolved.len() > 50 {
            return Err("unresolved: 1-50 required".into());
        }
        self.unresolved.iter().try_for_each(ChannelMentionUnresolved::validate)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChannelReplyResult {
    Delivery(ChannelDeliveryResult),
    Clarification(ChannelMentionClarification),
}

// ---------- channelContentText + resolveChannelReplyParts ----------

/// channelContentText: text parts verbatim, mentions as `@name`.
pub fn channel_content_text(parts: &[ChannelContentPart]) -> String {
    parts
        .iter()
        .map(|part| match part {
            ChannelContentPart::Text(t) => t.text.clone(),
            ChannelContentPart::Mention(m) => format!("@{}", m.name),
        })
        .collect()
}

fn mention_of(part: &ChannelContentPart) -> Option<&crate::bots_types::MentionPart> {
    match part {
        ChannelContentPart::Mention(m) => Some(m),
        _ => None,
    }
}

/// resolveChannelReplyParts: only Host-verified conversation input supplies refs; the model never
/// provides platform IDs directly.
pub fn resolve_channel_reply_parts(parts: &[ChannelReplyPart], source: &[ChannelContentPart]) -> Result<Vec<ChannelContentPart>, String> {
    let mut targets: BTreeMap<&str, &crate::bots_types::MentionPart> = BTreeMap::new();
    for part in source {
        let Some(target) = mention_of(part) else { continue };
        crate::bots_types::validate_content_parts(std::slice::from_ref(part))?;
        if let Some(previous) = targets.get(target.ref_id.as_str()) {
            if *previous != target {
                return Err("Conflicting channel mention reference".into());
            }
        }
        targets.insert(target.ref_id.as_str(), target);
    }
    validate_reply_parts(parts)?;
    let mut resolved: Vec<ChannelContentPart> = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            ChannelReplyPart::Text { text } => resolved.push(ChannelContentPart::Text(crate::bots_types::TextPart { text: text.clone() })),
            ChannelReplyPart::MentionName { .. } => return Err("Channel mention name must be resolved by Host".into()),
            ChannelReplyPart::Mention { ref_id } => {
                let Some(target) = targets.get(ref_id.as_str()) else {
                    return Err("Unknown channel mention reference".into());
                };
                resolved.push(ChannelContentPart::Mention((*target).clone()));
            }
        }
    }
    let text = channel_content_text(&resolved);
    if text.trim().is_empty() || len16(&text) > 2000 {
        return Err("Channel reply must contain 1–2000 characters".into());
    }
    Ok(resolved)
}

// ---------- channelMentionResolver.ts ----------

/// Outcome of resolving model-provided names against trusted nodes and the provider directory.
#[derive(Debug, Clone, PartialEq)]
pub enum ChannelMentionResolution {
    Parts(Vec<ChannelContentPart>),
    Clarification(ChannelMentionClarification),
}

/// resolveChannelMentionNames. `members`: targetId -> display name from the provider directory;
/// None means the directory lookup failed (candidates then never resolve). `name_candidates` are
/// authorized native nodes from earlier clarification rounds.
pub fn resolve_channel_mention_names(
    parts: &[ChannelReplyPart],
    trusted: &[ChannelContentPart],
    members: Option<&BTreeMap<String, String>>,
    scope: &str,
    channel: &str,
    name_candidates: &[ChannelContentPart],
) -> Result<ChannelMentionResolution, String> {
    let mut nodes: Vec<crate::bots_types::MentionPart> =
        trusted.iter().chain(name_candidates).filter_map(mention_of).cloned().collect();
    if let Some(members) = members {
        for (target_id, name) in members {
            // channelMentionSchema.safeParse: skip directory entries that fail validation.
            if name.is_empty() || len16(name) > 200 || !valid_open_id(target_id) {
                continue;
            }
            nodes.push(crate::bots_types::MentionPart {
                ref_id: "directory".into(),
                name: name.clone(),
                channel: channel.into(),
                target_id: target_id.clone(),
                id_type: "open_id".into(),
                entity_type: "user".into(),
            });
        }
    }
    let mut resolved: Vec<ChannelContentPart> = Vec::new();
    let mut unresolved: Vec<ChannelMentionUnresolved> = Vec::new();
    for part in parts {
        let ChannelReplyPart::MentionName { name, candidate_ref } = part else {
            // 按原语义解析可信 ref，不把模型提供的名字当成 ref/平台 ID。
            match part {
                ChannelReplyPart::Text { text } => resolved.push(ChannelContentPart::Text(crate::bots_types::TextPart { text: text.clone() })),
                other => resolved.extend(resolve_channel_reply_parts(std::slice::from_ref(other), trusted)?),
            }
            continue;
        };
        let query = normalize_name(name);
        let mut by_id: BTreeMap<String, &crate::bots_types::MentionPart> = BTreeMap::new();
        for node in &nodes {
            if node.channel == channel && !query.is_empty() && normalize_name(&node.name).contains(&query) {
                by_id.insert(node.target_id.clone(), node);
            }
        }
        let candidates: Vec<(&crate::bots_types::MentionPart, String)> = by_id
            .into_iter()
            .map(|(target_id, node)| {
                let hash = Sha256::digest(json!([scope, target_id]).to_string().as_bytes());
                (node, format!("name:{}", hash.iter().map(|b| format!("{b:02x}")).collect::<String>()))
            })
            .collect();
        let exact: Vec<&(&crate::bots_types::MentionPart, String)> =
            candidates.iter().filter(|(node, _)| normalize_name(&node.name) == query).collect();
        let automatic = if exact.len() == 1 {
            Some(exact[0])
        } else if candidates.len() == 1 {
            Some(&candidates[0])
        } else {
            None
        };
        let selected = match candidate_ref {
            Some(reference) => candidates.iter().find(|(_, r)| r == reference),
            None => automatic,
        };
        // 查询失败不能将不完整候选当成唯一匹配。
        if members.is_some() {
            if let Some((node, r)) = selected {
                let mut node = (*node).clone();
                node.ref_id = r.clone();
                resolved.push(ChannelContentPart::Mention(node));
                continue;
            }
        }
        // 收集全部失败项，不在首个失败处返回。
        let reason = if members.is_none() {
            "unavailable"
        } else if candidate_ref.is_some() {
            "selection_expired"
        } else if !candidates.is_empty() {
            "ambiguous"
        } else {
            "not_found"
        };
        let candidates_out: Vec<ChannelMentionCandidate> = if members.is_some() {
            candidates
                .iter()
                .take(MAX_CANDIDATES)
                .map(|(node, r)| ChannelMentionCandidate {
                    r#ref: r.clone(),
                    name: node.name.clone(),
                    kind: node.entity_type.clone(),
                    label: format!("{} ({}, …{})", node.name, node.entity_type, tail16(&node.target_id, 6)),
                })
                .collect()
        } else {
            vec![]
        };
        unresolved.push(ChannelMentionUnresolved { name: name.clone(), reason: reason.into(), candidates: candidates_out, truncated: candidates.len() > MAX_CANDIDATES });
    }
    Ok(if unresolved.is_empty() {
        ChannelMentionResolution::Parts(resolved)
    } else {
        ChannelMentionResolution::Clarification(ChannelMentionClarification::new(unresolved))
    })
}
