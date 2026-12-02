//! Workspace identity helpers (task-realtime-core.ts `resolveWorkspaceKey`, remote-workspace-identity.ts).

/// `params.workspaceIdentity?.trim() || params.workspacePath` (JS trim semantics).
pub fn resolve_workspace_key(workspace_path: &str, workspace_identity: Option<&str>) -> String {
    match workspace_identity.map(js_trim) {
        Some(t) if !t.is_empty() => t.to_string(),
        _ => workspace_path.to_string(),
    }
}

/// JS `String.prototype.trim` strips Unicode White_Space plus U+FEFF.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}')
}

/// Kind of a remote workspace identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteKind {
    /// SSH host.
    Ssh,
    /// Windows Subsystem for Linux distribution.
    Wsl,
    /// Docker container.
    Docker,
    /// A server registered with the controller.
    Server,
}
/// Result of parsing a remote workspace identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRemoteIdentity {
    /// Remote kind.
    pub kind: RemoteKind,
    /// Source server id, for [`RemoteKind::Server`] identities.
    pub source_server_id: Option<String>,
    /// Path of the workspace on the remote.
    pub workspace_path: String,
}

/// Port of `parseRemoteWorkspaceIdentity`; non-remote or malformed identity gives None.
pub fn parse_remote_workspace_identity(identity: &str) -> Option<ParsedRemoteIdentity> {
    let rest = identity.strip_prefix("remote:")?;
    let kind_end = rest.find(':')?;
    if kind_end == 0 {
        return None;
    }
    let (kind, segs) = match &rest[..kind_end] {
        "ssh" => (RemoteKind::Ssh, 3),
        "wsl" => (RemoteKind::Wsl, 1),
        "docker" => (RemoteKind::Docker, 1),
        "server" => (RemoteKind::Server, 1),
        _ => return None,
    };
    let mut cursor = kind_end + 1;
    let mut source_server_id = None;
    for i in 0..segs {
        let next = cursor + rest[cursor..].find(':')?;
        if next <= cursor {
            return None;
        }
        if kind == RemoteKind::Server && i == 0 {
            source_server_id = Some(rest[cursor..next].to_string());
        }
        cursor = next + 1;
    }
    if kind == RemoteKind::Wsl && !rest[cursor..].starts_with('/') {
        let user_end = cursor + rest[cursor..].find(':')?;
        if user_end <= cursor {
            return None;
        }
        cursor = user_end + 1;
    }
    let path = &rest[cursor..];
    if !path.starts_with('/') {
        return None;
    }
    Some(ParsedRemoteIdentity { kind, source_server_id: source_server_id.filter(|s| !s.is_empty()), workspace_path: path.to_string() })
}

/// Is remote workspace identity.
pub fn is_remote_workspace_identity(identity: &str) -> bool {
    parse_remote_workspace_identity(identity).is_some()
}

/// Host id = identity minus `:<path>`; None for non-remote identities.
pub fn remote_host_id_from_workspace_identity(identity: &str) -> Option<String> {
    let parsed = parse_remote_workspace_identity(identity)?;
    // JS slices UTF-16 units; the path is a suffix of the identity so byte slicing is equivalent.
    Some(identity[..identity.len() - (parsed.workspace_path.len() + 1)].to_string())
}

/// Id of the built-in group that holds tasks created by cron automations.
pub const CRON_DEFAULT_GROUP_ID: &str = "zcode-default-group-cron";
/// Id of the built-in group that holds off-peak tasks.
pub const OFF_PEAK_DEFAULT_GROUP_ID: &str = "zcode-default-group-off-peak";
