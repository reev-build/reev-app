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
    this.debianRunnable = false,
    this.debianLockedReason = '',
    this.debianNote = '',
  });
  final bool profileFile, prootPresent, loaderPresent, rootfsInstalled;
  final bool archSupported, sshSupported;

  /// Whether the hub says this build can start the Debian guest, and the sentence explaining a
  /// locked row when it cannot. Both come from one predicate on the hub side so the row, the save
  /// and the default cannot disagree.
  final bool debianRunnable;
  final String debianLockedReason;

  /// The sentence the Debian row shows under its description: the lock reason when the row cannot
  /// be picked, or the guest probe's own words when the row is offered and the guest still does not
  /// start. Empty when there is nothing to say. A failed probe does not lock the row or move the
  /// default - the probe only runs while Debian is selected, so demoting would strand the user.
  final String debianNote;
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
      debianRunnable: m['debianRunnable'] == true,
      debianLockedReason: (m['debianLockedReason'] ?? '').toString(),
      debianNote: (m['debianNote'] ?? m['debianLockedReason'] ?? '').toString(),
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
    this.defaultMode = ExecutionMode.local,
  });
  final ExecutionProfile? profile;

  /// What this device runs until someone chooses otherwise, as the hub computes it: Debian where
  /// it can start, Local otherwise.
  final ExecutionMode defaultMode;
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
      defaultMode: ExecutionMode.parse(m['defaultMode']) ?? ExecutionMode.local,
    );
  }

  /// The Debian row is offered only when the hub says this build can start it. One condition, so
  /// the row cannot be tappable on a build whose save the hub would refuse.
  bool get debianReady => availability.debianRunnable;

  /// The mode the section starts on: the saved choice, or the device default. A saved mode that
  /// cannot run is not shown as chosen - a check mark over an environment that cannot start is the
  /// same false green as a status line that reads ready.
  ExecutionMode get effectiveMode {
    final want = profile?.mode ?? defaultMode;
    if (want == ExecutionMode.localDebian && !debianReady) return ExecutionMode.local;
    return want;
  }
}

/// What the form submits. Only the fields this build can honour.
class ExecutionProfileDraft {
  const ExecutionProfileDraft({required this.mode});
  final ExecutionMode mode;
}
