/// The Claude session scan's wire: the two questions the Migration section asks a host,
/// and the one type both surfaces that ask them share.
///
/// The reference asks them through `useClaudeSessionMigration` and gates the whole section
/// on `isDesktop`. Ours runs on a phone, so the gate is not a platform flag: it is the
/// host's own answer to [SessionMigrationWire.probe]. A phone whose Debian environment has
/// run Claude Code has history to import, and a desktop whose home has none does not, so
/// the platform says nothing a probe cannot say better.
///
/// The scan is a wire and not a second implementation on purpose: the onboarding wizard and
/// this section read the same candidate list from the same call, so a workspace the wizard
/// finds is a workspace the section finds. Two scans would drift the day one of them learned
/// about a new session layout.
///
/// Implemented in the app over the hub (`app/lib/shell/session_migration.dart`), because the
/// package has no transport. A test passes a closure or a fake.
library;

/// What the host answered about the source, before any scan runs.
enum MigrationSupportState {
  /// The host can see a Claude Code session directory; [MigrationSupport.sourceDirectory]
  /// says which one.
  supported,

  /// The host answered, and there is no session directory to scan. Not an error: a device
  /// that never ran Claude Code is the ordinary case, and the section says so once instead
  /// of failing a scan every time it is opened.
  noSource,

  /// No host to ask (the app has no transport, or the call failed). Different from
  /// [noSource] because the sentence to a person is different: nothing was looked at.
  noRoute,
}

class MigrationSupport {
  const MigrationSupport({
    required this.state,
    this.sourceDirectory,
    this.detail,
  });

  final MigrationSupportState state;

  /// The directory the scan will read, when [state] is [MigrationSupportState.supported].
  final String? sourceDirectory;

  /// The host's own words for why it could not look, when it said any.
  final String? detail;
}

/// The activity window the reference's `range` select offers.
enum MigrationRange {
  last7Days('7d'),
  last30Days('30d'),
  last90Days('90d'),
  all('all');

  const MigrationRange(this.wireName);

  /// The value the reference stores and sends; kept so a future host route can take it
  /// verbatim rather than growing a second vocabulary.
  final String wireName;

  /// Null means no window: everything found is in range.
  Duration? get window => switch (this) {
    MigrationRange.last7Days => const Duration(days: 7),
    MigrationRange.last30Days => const Duration(days: 30),
    MigrationRange.last90Days => const Duration(days: 90),
    MigrationRange.all => null,
  };
}

/// One Claude Code session file the scan found, as the import needs it.
///
/// The file is the identity, and the uuid in its name is what makes a second import a skip
/// instead of a duplicate: [sourceIdOf] reads the basename and nothing else, so the same
/// session found by two scans at different times - or listed under a different path - derives
/// the same id, and the host recognises it as already imported.
class MigrationSession {
  const MigrationSession({required this.path, this.lastActiveMs});

  /// Absolute path of the session's `.jsonl` file.
  final String path;

  /// The file's modification time, when the scan could read one.
  final int? lastActiveMs;

  /// The session's own uuid: the file's basename without the extension. Claude Code names
  /// every session file this way, so it survives a rescan and a different working directory.
  String get sourceId => sourceIdOf(path);

  static String sourceIdOf(String path) {
    final name = path.split('/').last;
    return name.endsWith('.jsonl')
        ? name.substring(0, name.length - '.jsonl'.length)
        : name;
  }
}

/// What happened to one session the import was asked for.
enum MigrationImportOutcome { imported, alreadyImported, failed }

/// The host's answer for one session. [alreadyImported] is not a failure: the id was already
/// taken, so nothing was written and nothing was lost.
class MigrationImportResult {
  const MigrationImportResult(this.outcome, {this.detail});

  final MigrationImportOutcome outcome;

  /// Why a failure failed, or the id an import created. Never shown as a success message.
  final String? detail;

  static const already =
      MigrationImportResult(MigrationImportOutcome.alreadyImported);
}

/// One workspace the scan found sessions in.
class MigrationCandidate {
  const MigrationCandidate({
    required this.workspacePath,
    required this.label,
    required this.sessionCount,
    this.lastActiveMs,
    this.sessions = const [],
  });

  /// The workspace the sessions belong to, decoded from the source directory's own name.
  /// It is the identity used for the current-workspace filter, so it is compared against
  /// the active workspace by the same encoding the source used, never by eye.
  final String workspacePath;

  /// The last path segment: a phone row cannot show `/home/someone/work/api`, and the
  /// person recognises the folder by its name.
  final String label;

  final int sessionCount;

  /// Newest session file's modification time. Null when the host could not stat one, which
  /// is a different state from "no activity": the row then says nothing about recency.
  final int? lastActiveMs;

  /// The sessions themselves, which is what an import selects. Empty when the surface only
  /// has counts (a scan that predates the import, or a test fixture): a candidate with no
  /// session identity cannot be imported, and the section does not pretend otherwise.
  final List<MigrationSession> sessions;

  bool get importable => sessions.isNotEmpty;
}

class MigrationScan {
  const MigrationScan({required this.candidates, this.statBudgetSpent = false});

  final List<MigrationCandidate> candidates;

  /// The scan stopped asking for file times at its budget. The newest-activity answer for
  /// the workspaces it did reach is still exact; a workspace it never stat-ed is missing
  /// from a windowed scan rather than shown with a wrong date.
  final bool statBudgetSpent;

  int get sessionTotal =>
      candidates.fold(0, (n, c) => n + c.sessionCount);

  static const empty = MigrationScan(candidates: []);
}

/// The two calls. Null (no wire) is a host the app cannot reach, and both surfaces draw
/// that as "unavailable here" rather than as an empty result.
abstract class SessionMigrationWire {
  /// Can this host see Claude Code history, and where.
  Future<MigrationSupport> probe();

  /// Sessions in [range], optionally only those of [workspacePath]. A null [workspacePath]
  /// is the reference's "All workspaces".
  Future<MigrationScan> scan({
    required MigrationRange range,
    String? workspacePath,
  });

  /// Import one scanned session into [workspacePath].
  ///
  /// The host decides whether the session was new: an id it already holds comes back as
  /// [MigrationImportOutcome.alreadyImported], so a session imported by an earlier run, or
  /// from the onboarding wizard, is a skip rather than a duplicate. Nothing here keeps a
  /// record of what was imported - a second source of truth would drift from the host's.
  Future<MigrationImportResult> importSession(
    MigrationSession session, {
    required String workspacePath,
  });
}

/// The running count of one import run.
///
/// It lives here, not inside the widget, because the two rules it encodes are the ones that
/// can be wrong in a way a person would notice: a session the host already had is a skip and
/// not a failure, and a call that failed does not advance the bar - a percentage that fills
/// for work that did not happen is worse than no percentage.
class MigrationImportTally {
  MigrationImportTally(this.total);

  /// Sessions the run was asked for.
  final int total;

  int imported = 0;
  int skipped = 0;

  /// Completed calls: imported plus already imported. A failure is not completed.
  int done = 0;

  /// One line per failed session, in the order they failed.
  final List<String> failures = <String>[];

  void record(MigrationImportOutcome outcome, {String? detail}) {
    switch (outcome) {
      case MigrationImportOutcome.imported:
        imported++;
        done++;
      case MigrationImportOutcome.alreadyImported:
        skipped++;
        done++;
      case MigrationImportOutcome.failed:
        failures.add(detail ?? '');
    }
  }

  int get percent => total == 0 ? 0 : (done * 100 ~/ total);

  bool get finished => done + failures.length >= total;
}
