

/// One workspace fact from the `controller/workspaces` topic.
class WorkspaceFact {
  const WorkspaceFact({
    required this.workspacePath,
    this.workspaceIdentity,
    this.sourceServerId,
    this.serverDisplayName,
    this.remoteSessionId,
    this.sourceAvailability = 'offline',
    this.connectionState = 'disconnected',
  });

  factory WorkspaceFact.fromJson(Map<String, dynamic> j) => WorkspaceFact(
        workspacePath: j['workspacePath'] as String,
        workspaceIdentity: j['workspaceIdentity'] as String?,
        sourceServerId: j['sourceServerId'] as String?,
        serverDisplayName: j['serverDisplayName'] as String?,
        remoteSessionId: j['remoteSessionId'] as String?,
        sourceAvailability: (j['sourceAvailability'] as String?) ?? 'offline',
        connectionState: (j['connectionState'] as String?) ?? 'disconnected',
      );

  final String workspacePath;
  final String? workspaceIdentity;
  final String? sourceServerId;
  final String? serverDisplayName;
  final String? remoteSessionId;
  final String sourceAvailability; // online | offline
  final String connectionState; // connecting|online|closing|failed|disconnected|reconnecting

  /// `workspaceIdentity.trim() || workspacePath`. This is the `workspaceId` for createSession
  /// and the `sessions-index/<workspaceId>` topic.
  String get workspaceKey {
    final i = workspaceIdentity?.trim();
    return (i == null || i.isEmpty) ? workspacePath : i;
  }

  /// Identity minus the trailing `:<path>` (e.g. `remote:ssh:dev`), or null for local workspaces.
  String? get authority {
    final i = workspaceIdentity?.trim();
    if (i == null || i.isEmpty) return null;
    final suffix = ':$workspacePath';
    if (i.endsWith(suffix) && i.length > suffix.length) return i.substring(0, i.length - suffix.length);
    return null;
  }

  /// ComposerScope `host`: the remote authority or `local`.
  String get host => authority ?? 'local';

  bool get isOnline => sourceAvailability == 'online';
}

