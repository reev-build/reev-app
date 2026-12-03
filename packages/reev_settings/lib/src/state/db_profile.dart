/// Remote Database (2P Mode) profile bundle: the hub `host/db-profile/*`
/// wire shape (get/save answer the same bundle). The password is write-only
/// and never part of the bundle.
class DbProfile {
  const DbProfile({
    this.host = '',
    this.port = 1433,
    this.username = '',
    this.database = '',
    this.encrypt = true,
  });
  final String host;
  final int port;
  final String username;
  final String database;
  final bool encrypt;
}

class DbAvailability {
  const DbAvailability({
    this.profileFile = false,
    this.secretReady = false,
    this.available = false,
    this.visible = false,
  });
  final bool profileFile, secretReady, available, visible;
}

class DbLastTest {
  const DbLastTest({
    required this.ok,
    this.latencyMs,
    this.serverVersion,
    this.error,
    this.at,
  });
  final bool ok;
  final int? latencyMs;
  final String? serverVersion;
  final String? error;
  final String? at;

  static DbLastTest? fromJson(Object? j) {
    if (j is! Map) return null;
    return DbLastTest(
      ok: j['ok'] == true,
      latencyMs: (j['latencyMs'] as num?)?.round(),
      serverVersion: j['serverVersion'] as String?,
      error: j['error'] as String?,
      at: j['at']?.toString(),
    );
  }
}

class DbProfileBundle {
  const DbProfileBundle({
    this.profile,
    this.systemPrompt = '',
    this.availability = const DbAvailability(),
    this.lastTest,
  });
  final DbProfile? profile;
  final String systemPrompt;
  final DbAvailability availability;
  final DbLastTest? lastTest;

  /// Maps a `host/db-profile/get|save` result or `db-profile/onDidChange`
  /// payload. Tolerant of missing fields.
  static DbProfileBundle fromJson(Object? json) {
    final m = json is Map ? json : const {};
    final p = m['profile'];
    final a = m['availability'] is Map ? m['availability'] as Map : const {};
    return DbProfileBundle(
      profile: p is Map
          ? DbProfile(
              host: (p['host'] ?? '').toString(),
              port: (p['port'] as num?)?.toInt() ?? 1433,
              username: (p['username'] ?? '').toString(),
              database: (p['database'] ?? '').toString(),
              encrypt: p['encrypt'] != false,
            )
          : null,
      systemPrompt: (m['systemPrompt'] ?? '').toString(),
      availability: DbAvailability(
        profileFile: a['profileFile'] == true,
        secretReady: a['secretReady'] == true,
        available: a['available'] == true,
        visible: a['visible'] == true,
      ),
      lastTest: DbLastTest.fromJson(m['lastTest']),
    );
  }
}

/// What the form submits. [password] blank = keep the stored secret.
class DbProfileDraft {
  const DbProfileDraft({
    required this.host,
    required this.port,
    required this.username,
    required this.database,
    required this.encrypt,
    this.password = '',
    this.systemPrompt = '',
  });
  final String host, username, database, password, systemPrompt;
  final int port;
  final bool encrypt;
}
