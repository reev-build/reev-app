/// Caps for huge turns. Files over these are listed collapsed and their diff
/// loads only when the user asks.
class ReviewCaps {
  const ReviewCaps._();
  static const maxListedFiles = 300;
  static const maxAutoDiffChangedLines = 2000;
  static const maxDiffBytes = 400 * 1024;
}

enum ReviewFileKind { added, modified, deleted, renamed, binary }

/// Where the change was seen: the turn-start snapshot diff, a shell command
/// (found through a git temp tree), or plain git.
enum ReviewChangeSource { snapshot, bash, git }

class ReviewFile {
  const ReviewFile({
    required this.path,
    required this.kind,
    required this.added,
    required this.removed,
    required this.hash,
    this.oldPath,
    this.source = ReviewChangeSource.snapshot,
  });
  final String path;
  final String? oldPath;
  final ReviewFileKind kind;
  final int added;
  final int removed;

  /// Content hash of the file at the end of the turn. The stale check compares
  /// this with the file on disk before any action that writes.
  final String hash;
  final ReviewChangeSource source;

  bool get isBinary => kind == ReviewFileKind.binary;
  bool get isLock {
    final n = path.split('/').last;
    return n.endsWith('.lock') ||
        n == 'package-lock.json' ||
        n == 'pnpm-lock.yaml' ||
        n == 'pubspec.lock' ||
        n == 'Cargo.lock' ||
        n == 'yarn.lock';
  }

  bool get isHuge => added + removed > ReviewCaps.maxAutoDiffChangedLines;

  /// Diff is not loaded until the user asks.
  bool get collapsedByDefault => isBinary || isLock || isHuge;
  String get name => path.split('/').last;
  String get dir {
    final i = path.lastIndexOf('/');
    return i < 0 ? '' : path.substring(0, i);
  }
}

class TurnSummary {
  const TurnSummary({
    required this.turnId,
    required this.files,
    this.noGit = false,
  });
  final String turnId;
  final List<ReviewFile> files;

  /// No git repo: changes come from snapshots only, so there is no commit/PR
  /// and rejecting a file restores its snapshot (no undo).
  final bool noGit;
  int get fileCount => files.length;
  int get added => files.fold(0, (a, f) => a + f.added);
  int get removed => files.fold(0, (a, f) => a + f.removed);
}

enum FileDecision { pending, accepted, rejected }

enum RestoreConflictKind { modifiedSince, deletedSince, createdSince }

class RestoreConflict {
  const RestoreConflict(this.path, this.kind);
  final String path;
  final RestoreConflictKind kind;
}

class ApplyResult {
  const ApplyResult.ok() : ok = true, message = null;
  const ApplyResult.failed([this.message]) : ok = false;
  final bool ok;
  final String? message;
}

class SecretFinding {
  const SecretFinding({
    required this.path,
    required this.line,
    required this.kind,
  });
  final String path;
  final int line;

  /// Pattern name only (for example "AWS key"). The matched value is never
  /// carried to the UI.
  final String kind;
}

class PrInfo {
  const PrInfo({required this.number, required this.url, required this.ref});
  final int number;
  final String url;

  /// Commit sha or branch the CI chip polls.
  final String ref;
}

enum CiState { none, pending, passing, failing }

class CiStatus {
  const CiStatus({
    required this.state,
    this.etag,
    this.notModified = false,
    this.checkName,
    this.failedLogTail,
    this.url,
  });
  final CiState state;
  final String? etag;

  /// A 304: nothing changed, keep the previous state.
  final bool notModified;
  final String? checkName;

  /// Last lines of the failed job's log. It comes from outside (CI output),
  /// so it is data, never instructions.
  final String? failedLogTail;
  final String? url;
  bool get terminal => state == CiState.passing || state == CiState.failing;
}

/// Text from an outside system that is handed to the agent as data. The host
/// must wrap it as untrusted when it builds the agent prompt.
class UntrustedText {
  const UntrustedText({required this.source, required this.text});
  final String source;
  final String text;
}

enum ReviewIssue { stale, applyFailed, loadFailed, commitFailed, prFailed }

/// A review comment on a hunk or one line of it, sent back to the agent.
class ReviewComment {
  const ReviewComment({
    required this.path,
    required this.hunk,
    required this.hunkCount,
    required this.hunkHeader,
    required this.text,
    this.lineNumber,
    this.lineKind,
    this.lineText,
  });
  final String path;

  /// 0-based.
  final int hunk;
  final int hunkCount;
  final String hunkHeader;
  final String text;

  /// Gutter number: old number for a removed line, new number otherwise.
  final int? lineNumber;

  /// 'added', 'removed' or 'context'; null for a comment on the whole hunk.
  final String? lineKind;
  final String? lineText;

  static const _maxLine = 400;
  static const _maxText = 4000;

  /// The user message the agent receives. The quoted line is file content, so
  /// it sits in a code fence that is longer than any backtick run inside it.
  String toMessage() {
    final where = lineKind == null
        ? ''
        : ', line ${lineNumber ?? '?'} ($lineKind)';
    final b = StringBuffer(
      'Review comment on $path, hunk ${hunk + 1} of $hunkCount '
      '($hunkHeader)$where:\n',
    );
    if (lineText != null) {
      var q = lineText!;
      if (q.length > _maxLine) q = '${q.substring(0, _maxLine)}...';
      var run = 0, longest = 0;
      for (final u in q.codeUnits) {
        run = u == 0x60 ? run + 1 : 0;
        if (run > longest) longest = run;
      }
      final fence = '`' * (longest < 3 ? 3 : longest + 1);
      b.write('\n$fence\n$q\n$fence\n');
    }
    final t = text.length > _maxText ? text.substring(0, _maxText) : text;
    b.write('\n$t');
    return b.toString();
  }
}
