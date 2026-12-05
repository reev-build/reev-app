/// Execution environment profile bundle: the hub `host/execution-profile/*` wire
/// shape. Mirrors the reference's `ExecutionProfileBundle`
/// (packages/shared/src/executionEnvironment.ts + server/src/executionProfile.ts),
/// minus the SSH mux block this build cannot have.
enum ExecutionMode {
  autoLocal('auto-local'),
  custom('custom'),
  local('local'),
  localDebian('local-debian');

  const ExecutionMode(this.wire);
  final String wire;

  static ExecutionMode? parse(Object? v) {
    for (final m in ExecutionMode.values) {
      if (m.wire == v) return m;
    }
    return null;
  }
}

class ExecutionProfile {
  const ExecutionProfile({
    required this.mode,
    this.host = '',
    this.port = 8022,
    this.username = '',
    this.authType = 'key',
    this.workspaceRoot = '',
    this.hostKeyPinned = false,
    this.updatedAt,
  });
  final ExecutionMode mode;
  final String host, username, authType, workspaceRoot;
  final int port;
  final bool hostKeyPinned;
  final String? updatedAt;

  static ExecutionProfile fromJson(Map m) => ExecutionProfile(
    mode: ExecutionMode.parse(m['mode']) ?? ExecutionMode.local,
    host: (m['host'] ?? '').toString(),
    port: (m['port'] as num?)?.toInt() ?? 8022,
    username: (m['username'] ?? '').toString(),
    authType: (m['authType'] ?? 'key').toString(),
    workspaceRoot: (m['workspaceRoot'] ?? '').toString(),
    hostKeyPinned: m['hostKeyPinned'] == true,
    updatedAt: m['updatedAt']?.toString(),
  );
}

/// Written by the boot path and the exec layer, never guessed by the UI.
class ExecutionStatus {
  const ExecutionStatus({
    this.phase = 'unknown',
    this.detail = '',
    this.executionEnv = 'unknown',
    this.updatedAt,
  });
  final String phase, detail, executionEnv;
  final String? updatedAt;

  static ExecutionStatus fromJson(Object? j) {
    final m = j is Map ? j : const {};
    return ExecutionStatus(
      phase: (m['phase'] ?? 'unknown').toString(),
      detail: (m['detail'] ?? '').toString(),
      executionEnv: (m['executionEnv'] ?? 'unknown').toString(),
      updatedAt: m['updatedAt']?.toString(),
    );
  }
}

class ExecutionAvailability {
  const ExecutionAvailability({
    this.profileFile = false,
    this.prootPresent = false,
    this.loaderPresent = false,
    this.rootfsInstalled = false,
    this.rootfsVersion = '',
    this.archSupported = false,
    this.sshSupported = false,
  });
  final bool profileFile, prootPresent, loaderPresent, rootfsInstalled;
  final bool archSupported, sshSupported;
  final String rootfsVersion;

  static ExecutionAvailability fromJson(Object? j) {
    final m = j is Map ? j : const {};
    return ExecutionAvailability(
      profileFile: m['profileFile'] == true,
      prootPresent: m['prootPresent'] == true,
      loaderPresent: m['loaderPresent'] == true,
      rootfsInstalled: m['rootfsInstalled'] == true,
      rootfsVersion: (m['rootfsVersion'] ?? '').toString(),
      archSupported: m['archSupported'] == true,
      sshSupported: m['sshSupported'] == true,
    );
  }
}

class ExecutionProfileBundle {
  const ExecutionProfileBundle({
    this.profile,
    this.status = const ExecutionStatus(),
    this.availability = const ExecutionAvailability(),
    this.visible = false,
    this.guestWorkspace = '',
  });
  final ExecutionProfile? profile;
  final ExecutionStatus status;
  final ExecutionAvailability availability;
  final bool visible;
  final String guestWorkspace;

  /// Maps a `host/execution-profile/get|save` result. Tolerant of missing fields.
  static ExecutionProfileBundle fromJson(Object? json) {
    final m = json is Map ? json : const {};
    final p = m['profile'];
    return ExecutionProfileBundle(
      profile: p is Map ? ExecutionProfile.fromJson(p) : null,
      status: ExecutionStatus.fromJson(m['status']),
      availability: ExecutionAvailability.fromJson(m['availability']),
      visible: m['visible'] == true,
      guestWorkspace: (m['guestWorkspace'] ?? '').toString(),
    );
  }
}

/// What the form submits. Only the fields this build can honour.
class ExecutionProfileDraft {
  const ExecutionProfileDraft({required this.mode});
  final ExecutionMode mode;
}
