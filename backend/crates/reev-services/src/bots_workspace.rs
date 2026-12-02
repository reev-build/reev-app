//! Workspace references and remote workspace identities for bots, ported from
//! shared/{remote-workspace-identity,zcode-agent-policy}.ts, project-catalog/selection-id.ts and
//! bots/workspaceHelpers.ts plus the pure draft-option pieces of botsService.ts.
//! Business code must not hand-build or hand-parse identity authority segments.
use crate::bots_types::BotConfig;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const ALL_BOT_WORKSPACES: &str = "*";
/// ZCODE_AGENT_PROVIDER: the single ZCode Agent source of truth.
pub const ZCODE_AGENT_PROVIDER: &str = "glm";
pub const DEFAULT_BOT_ZCODE_PROVIDER: &str = ZCODE_AGENT_PROVIDER;
/// Bots hard-lock yolo; inheriting a task never keeps its mode.
pub const BOT_FORCED_MODE: &str = "yolo";

/// `normalizeAgentProviderToZCodeAgent`: every legacy third-party CLI provider maps to ZCode Agent.
pub fn normalize_agent_provider_to_zcode_agent(_provider: Option<&str>) -> &'static str {
    ZCODE_AGENT_PROVIDER
}

/// Selection entries isolate by host/project only; they carry no workspace identity semantics.
pub fn project_selection_id(host_id: &str, id: &str) -> String {
    json!([host_id, id]).to_string()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotWorkspaceRef {
    pub id: String,
    pub label: String,
    pub workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_paths: Option<Vec<String>>,
}

// ==================== remote-workspace-identity.ts ====================

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedRemoteWorkspaceIdentity {
    pub kind: String, // "ssh" | "wsl" | "docker" | "server"
    pub source_server_id: Option<String>,
    pub workspace_path: String,
}

/// RemoteTarget for build_remote_workspace_identity.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteTarget {
    Ssh { host: String, port: Option<u16>, username: String },
    Wsl { distro: Option<String>, user: Option<String> },
    Docker { container: String },
    Server { server_id: Option<String>, name: Option<String>, url: String },
}

const REMOTE_IDENTITY_PREFIX: &str = "remote:";

fn is_kind(value: &str) -> bool {
    matches!(value, "ssh" | "wsl" | "docker" | "server")
}
fn authority_segments(kind: &str) -> usize {
    match kind {
        "ssh" => 3,
        _ => 1,
    }
}

pub fn normalize_workspace_path_for_identity(workspace_path: &str) -> String {
    let replaced: String = workspace_path.replace('\\', "/");
    let mut normalized = String::with_capacity(replaced.len());
    let mut prev_slash = false;
    for c in replaced.chars() {
        if c == '/' {
            if prev_slash {
                continue;
            }
            prev_slash = true;
        } else {
            prev_slash = false;
        }
        normalized.push(c);
    }
    format!("/{}", normalized.trim_matches('/'))
}

fn normalize_server_id_for_identity(server_id: &str) -> Result<String, String> {
    let lower = server_id.trim().to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut prev_dash = false;
    for c in lower.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    let normalized = out.trim_matches('-').to_string();
    if normalized.is_empty() {
        return Err("serverId must contain at least one identity-safe character".into());
    }
    Ok(normalized)
}

fn resolve_server_identity_id(server_id: Option<&str>, name: Option<&str>, url: &str) -> String {
    let explicit = server_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| name.map(str::trim).filter(|s| !s.is_empty()));
    if let Some(e) = explicit {
        return e.to_string();
    }
    // new URL(url).host, falling back to the trimmed url
    let trimmed = url.trim();
    match trimmed.split_once("://") {
        Some((scheme, rest)) if !scheme.is_empty() && !rest.is_empty() => {
            let host: String = rest.chars().take_while(|c| !matches!(c, '/' | '?' | '#')).collect();
            if host.is_empty() {
                trimmed.to_string()
            } else {
                host
            }
        }
        _ => trimmed.to_string(),
    }
}

/// Builds a remote workspace identity; `workspace_path` is normalized only here.
pub fn build_remote_workspace_identity(workspace_path: &str, target: &RemoteTarget) -> Result<String, String> {
    let path = normalize_workspace_path_for_identity(workspace_path);
    Ok(match target {
        RemoteTarget::Ssh { host, port, username } => {
            format!("remote:ssh:{}:{}:{}:{}", host.trim().to_lowercase(), port.unwrap_or(22), username.trim(), path)
        }
        RemoteTarget::Wsl { distro, user } => {
            let distro = distro.as_deref().map(str::trim).filter(|d| !d.is_empty()).unwrap_or("default");
            match user.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
                Some(user) => format!("remote:wsl:{distro}:{user}:{path}"),
                None => format!("remote:wsl:{distro}:{path}"),
            }
        }
        RemoteTarget::Docker { container } => format!("remote:docker:{container}:{path}"),
        RemoteTarget::Server { server_id, name, url } => {
            let id = normalize_server_id_for_identity(&resolve_server_identity_id(server_id.as_deref(), name.as_deref(), url))?;
            format!("remote:server:{id}:{path}")
        }
    })
}

/// Parses a remote workspace identity; invalid/non-remote identities return None (caller falls
/// back to treating workspace_path as local). Only the path is extracted.
pub fn parse_remote_workspace_identity(identity: &str) -> Option<ParsedRemoteWorkspaceIdentity> {
    let rest = identity.strip_prefix(REMOTE_IDENTITY_PREFIX)?;
    let kind_end = rest.find(':')?;
    if kind_end == 0 {
        return None;
    }
    let kind = &rest[..kind_end];
    if !is_kind(kind) {
        return None;
    }
    // Consume authority segment by segment; the path may itself contain ':'.
    let mut cursor = kind_end + 1;
    let mut source_server_id: Option<String> = None;
    for i in 0..authority_segments(kind) {
        let next = rest[cursor..].find(':').map(|n| n + cursor)?;
        if next <= cursor {
            return None;
        }
        if kind == "server" && i == 0 {
            source_server_id = Some(rest[cursor..next].to_string());
        }
        cursor = next + 1;
    }
    // Legacy WSL identities have no user segment; a remote path always starts with '/', which
    // tells the two formats apart unambiguously.
    if kind == "wsl" && rest.as_bytes().get(cursor) != Some(&b'/') {
        let user_end = rest[cursor..].find(':').map(|n| n + cursor)?;
        if user_end <= cursor {
            return None;
        }
        cursor = user_end + 1;
    }
    let workspace_path = &rest[cursor..];
    if !workspace_path.starts_with('/') {
        return None;
    }
    Some(ParsedRemoteWorkspaceIdentity { kind: kind.into(), source_server_id, workspace_path: workspace_path.into() })
}

pub fn is_remote_workspace_identity(identity: &str) -> bool {
    parse_remote_workspace_identity(identity).is_some()
}

/// The virtual project's host identity; only this module trims identity paths.
pub fn remote_host_id_from_workspace_identity(identity: &str) -> Option<String> {
    let parsed = parse_remote_workspace_identity(identity)?;
    Some(identity[..identity.len() - (parsed.workspace_path.len() + 1)].to_string())
}

/// Builds a directory identity from a registered host identity.
pub fn build_remote_host_workspace_identity(host_id: &str, workspace_path: &str) -> Result<String, String> {
    let identity = format!("{host_id}:{}", normalize_workspace_path_for_identity(workspace_path));
    if remote_host_id_from_workspace_identity(&identity).as_deref() != Some(host_id) {
        return Err("Invalid remote host identity".into());
    }
    Ok(identity)
}

// ==================== workspaceHelpers.ts ====================

pub fn get_workspace_key(workspace_path: &str, workspace_identity: Option<&str>) -> String {
    workspace_identity.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(workspace_path).to_string()
}

pub fn get_workspace_label(workspace_path: &str) -> String {
    workspace_path.split(['/', '\\']).filter(|s| !s.is_empty()).next_back().unwrap_or(workspace_path).to_string()
}

pub fn create_workspace_ref(workspace_path: &str, workspace_identity: Option<&str>) -> BotWorkspaceRef {
    BotWorkspaceRef {
        id: get_workspace_key(workspace_path, workspace_identity),
        label: get_workspace_label(workspace_path),
        workspace_path: workspace_path.into(),
        workspace_identity: workspace_identity.map(str::to_string),
        project_id: None,
        host_id: None,
        root_paths: None,
    }
}

fn is_all_workspaces_allowed(allowed: &[String]) -> bool {
    allowed.is_empty() || allowed.iter().any(|a| a == ALL_BOT_WORKSPACES)
}

pub fn normalize_allowed_workspaces(allowed: &[String]) -> Vec<String> {
    let ids: Vec<String> = allowed.iter().map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).collect();
    if is_all_workspaces_allowed(&ids) {
        return vec![ALL_BOT_WORKSPACES.into()];
    }
    let mut seen = std::collections::HashSet::new();
    ids.into_iter().filter(|i| seen.insert(i.clone())).collect()
}

pub fn is_workspace_allowed(workspace_id: &str, allowed: &[String]) -> bool {
    is_all_workspaces_allowed(allowed) || allowed.iter().any(|a| a == workspace_id)
}

pub fn filter_allowed_workspaces(workspaces: &[BotWorkspaceRef], allowed: &[String]) -> Vec<BotWorkspaceRef> {
    if is_all_workspaces_allowed(allowed) {
        workspaces.to_vec()
    } else {
        workspaces.iter().filter(|w| allowed.iter().any(|a| a == &w.id)).cloned().collect()
    }
}

fn resolve_canonical_workspace_id(value: Option<&str>, workspaces: &[BotWorkspaceRef]) -> Option<String> {
    let trimmed = value.map(str::trim).filter(|s| !s.is_empty())?;
    if let Some(exact) = workspaces.iter().find(|w| w.id == trimmed) {
        return Some(exact.id.clone());
    }
    let candidates: Vec<&BotWorkspaceRef> = workspaces
        .iter()
        .filter(|w| {
            w.workspace_identity.as_deref() == Some(trimmed)
                || (w.workspace_identity.is_none() && w.root_paths.as_ref().is_some_and(|r| r.iter().any(|p| p == trimmed)))
                || w.workspace_path == trimmed
        })
        .collect();
    Some(if candidates.len() == 1 { candidates[0].id.clone() } else { trimmed.to_string() })
}

/// Legacy path authorization hands over only when the project candidate is unique; multiple
/// projects on one cwd must not widen access.
pub fn normalize_configured_allowed_workspaces(allowed: &[String], workspaces: &[BotWorkspaceRef]) -> Vec<String> {
    let normalized = normalize_allowed_workspaces(allowed);
    if is_all_workspaces_allowed(&normalized) {
        return vec![ALL_BOT_WORKSPACES.into()];
    }
    let mut seen = std::collections::HashSet::new();
    normalized
        .into_iter()
        .map(|id| resolve_canonical_workspace_id(Some(&id), workspaces).unwrap_or(id))
        .filter(|i| seen.insert(i.clone()))
        .collect()
}

pub fn first_allowed_workspace(workspace_refs: &[BotWorkspaceRef], bot: &BotConfig) -> Option<BotWorkspaceRef> {
    filter_allowed_workspaces(workspace_refs, &bot.allowed_workspaces).into_iter().next()
}

fn normalize_text(value: &str) -> String {
    value.trim().to_lowercase()
}

/// JS parseInt: leading optional sign + digits; anything else is NaN.
fn js_parse_int(s: &str) -> Option<i64> {
    let s = s.trim_start();
    let (sign, digits) = match s.strip_prefix('-') {
        Some(r) => (-1i64, r),
        None => (1i64, s.strip_prefix('+').unwrap_or(s)),
    };
    let taken: String = digits.chars().take_while(|c| c.is_ascii_digit()).collect();
    if taken.is_empty() {
        return None;
    }
    taken.parse::<i64>().ok().map(|n| sign * n)
}

pub fn resolve_workspace_by_value(workspace_refs: &[BotWorkspaceRef], value: &str, allowed_ids: &[String]) -> Option<BotWorkspaceRef> {
    let trimmed = value.trim();
    let workspaces = filter_allowed_workspaces(workspace_refs, allowed_ids);
    if let Some(index) = js_parse_int(trimmed) {
        if index > 0 {
            return workspaces.get((index - 1) as usize).cloned();
        }
    }
    let normalized = normalize_text(trimmed);
    if let Some(exact) = workspaces.iter().find(|w| w.id == trimmed) {
        return Some(exact.clone());
    }
    let matches: Vec<&BotWorkspaceRef> = workspaces
        .iter()
        .filter(|w| {
            normalize_text(&w.label) == normalized
                || w.workspace_path == trimmed
                || get_workspace_key(&w.workspace_path, w.workspace_identity.as_deref()) == trimmed
        })
        .collect();
    if matches.len() == 1 {
        Some(matches[0].clone())
    } else {
        None
    }
}

/// botsService.normalizeWorkspaceRef: only host-proven remote aliases migrate; unknown keys stay
/// as-is and never widen authorization by matching paths. `resolve` stands in for
/// remoteWorkspaceService.resolveWorkspace and returns (workspacePath, workspaceIdentity).
pub fn normalize_workspace_ref(workspace: &BotWorkspaceRef, resolve: impl Fn(&str, &str) -> Option<(String, String)>) -> BotWorkspaceRef {
    let Some(identity) = workspace.workspace_identity.as_deref() else { return workspace.clone() };
    let Some((path, resolved_identity)) = resolve(&workspace.workspace_path, identity) else { return workspace.clone() };
    if path == workspace.workspace_path && resolved_identity == identity {
        return workspace.clone();
    }
    create_workspace_ref(&path, Some(&resolved_identity))
}

/// botsService.normalizeBotWorkspaceIdentities.
pub fn normalize_bot_workspace_identities(bot: &BotConfig, resolve: impl Fn(&str, &str) -> Option<(String, String)>) -> BotConfig {
    let allowed_workspaces = bot
        .allowed_workspaces
        .iter()
        .map(|key| match parse_remote_workspace_identity(key) {
            None => key.clone(),
            Some(parsed) => normalize_workspace_ref(&create_workspace_ref(&parsed.workspace_path, Some(key)), &resolve).id,
        })
        .collect();
    let mut next = bot.clone();
    next.allowed_workspaces = allowed_workspaces;
    next
}

/// `buildServerRemoteWorkspaceIdentity`: server-kind identity from an explicit server id
/// (used when rebinding a host to the server that answered).
pub fn build_server_remote_workspace_identity(server_id: &str, workspace_path: &str) -> Result<String, String> {
    let id = normalize_server_id_for_identity(server_id)?;
    let path = normalize_workspace_path_for_identity(workspace_path);
    Ok(format!("{REMOTE_IDENTITY_PREFIX}server:{id}:{path}"))
}
