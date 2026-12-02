/// Port of source/ui/src/mentions/mentionPanelRouting.ts: which panel groups
/// each trigger opens, and the workspace scope sessions are searched in.
library;

enum MentionPanelGroupId { plugins, files, sessions, whiteboards, skills }

/// current-workspace for `@`, same-authority-workspaces for `#`.
enum SessionMentionWorkspaceScope { currentWorkspace, sameAuthorityWorkspaces }

const _contextGroupOrder = [
  MentionPanelGroupId.plugins,
  MentionPanelGroupId.files,
  MentionPanelGroupId.sessions,
  MentionPanelGroupId.whiteboards,
];
const _sessionGroupOrder = [MentionPanelGroupId.sessions];
const _skillGroupOrder = [MentionPanelGroupId.skills];

/// The input trigger only discovers the entry point; it never changes the
/// canonical mention of a picked candidate. `#` and `$` (including input-layer
/// normalized `¥` / `￥`) keep the legacy single-group panel.
List<MentionPanelGroupId> getMentionPanelGroupOrder(String? trigger) {
  if (trigger == '@') return _contextGroupOrder;
  if (trigger == '#') return _sessionGroupOrder;
  if (trigger == r'$') return _skillGroupOrder;
  return const [];
}

/// `@` and `#` share the sessions provider but with different product scope:
/// `#` widens to same-authority workspaces, `@` stays in the current one.
SessionMentionWorkspaceScope getSessionMentionWorkspaceScope(String? trigger) =>
    trigger == '#'
        ? SessionMentionWorkspaceScope.sameAuthorityWorkspaces
        : SessionMentionWorkspaceScope.currentWorkspace;
