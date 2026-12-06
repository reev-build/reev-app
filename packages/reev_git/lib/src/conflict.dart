import 'package:flutter/foundation.dart';

import 'controllers.dart';
import 'strings.dart';

/// How a conflict hunk was (or will be) resolved.
enum GitConflictChoice { ours, theirs, both, manual }

/// One conflicted file. `hunkCount` / `resolvedCount` come from the service.
class GitConflictFile {
  const GitConflictFile({
    required this.path,
    required this.hunkCount,
    this.resolvedCount = 0,
  });
  final String path;
  final int hunkCount;
  final int resolvedCount;
  bool get isResolved => hunkCount > 0 && resolvedCount >= hunkCount;
}

/// One conflict hunk. Texts are the raw hunk bodies (no markers).
class GitConflictHunk {
  const GitConflictHunk({
    required this.index,
    required this.oursText,
    required this.theirsText,
    this.baseText,
    this.oursLabel = '',
    this.theirsLabel = '',
    this.choice,
    this.manualText,
  });
  final int index;
  final String oursText;
  final String theirsText;
  final String? baseText;

  /// Branch or ref names shown above each side ("HEAD", "feature/x").
  final String oursLabel;
  final String theirsLabel;
  final GitConflictChoice? choice;
  final String? manualText;

  GitConflictHunk withChoice(GitConflictChoice c, {String? manual}) =>
      GitConflictHunk(
        index: index,
        oursText: oursText,
        theirsText: theirsText,
        baseText: baseText,
        oursLabel: oursLabel,
        theirsLabel: theirsLabel,
        choice: c,
        manualText: manual,
      );
}

/// Service contract for conflict resolution. This file is the spec: the four
/// methods below are `host/git/listConflicts`, `getConflictHunks`,
/// `resolveHunk` and `markResolved`, served by `services/git_conflict.rs`.
/// Kept separate from [GitService] so hosts without the backend can omit it.
abstract interface class GitConflictService {
  Future<List<GitConflictFile>> listConflicts(String workspacePath);

  Future<List<GitConflictHunk>> getConflictHunks(
    String workspacePath,
    String path,
  );

  /// Records the choice for one hunk. [manualText] is required for
  /// [GitConflictChoice.manual] and ignored otherwise.
  Future<void> resolveHunk(
    String workspacePath,
    String path,
    int hunkIndex,
    GitConflictChoice choice, {
    String? manualText,
  });

  /// Writes the merged file and stages it. Fails when a hunk is unresolved.
  Future<void> markResolved(String workspacePath, String path);
}

class GitConflictController extends ChangeNotifier {
  GitConflictController({
    required this.service,
    required this.workspacePath,
    required this.strings,
    required this.toast,
  });
  final GitConflictService service;
  final String workspacePath;
  GitStrings strings;
  final GitToast toast;

  bool loading = false;
  bool busy = false;
  String? errorMessage;
  List<GitConflictFile> files = const [];
  String? openPath;
  List<GitConflictHunk> hunks = const [];
  bool _disposed = false;

  bool get allHunksResolved =>
      hunks.isNotEmpty && hunks.every((h) => h.choice != null);

  void _notify() {
    if (!_disposed) notifyListeners();
  }

  String _err(Object e) =>
      strings.t('git.conflict.error', {'error': gitErrorMessage(e)});

  Future<void> refresh() async {
    loading = true;
    errorMessage = null;
    _notify();
    try {
      files = await service.listConflicts(workspacePath);
    } catch (e) {
      errorMessage = _err(e);
    } finally {
      loading = false;
      _notify();
    }
  }

  Future<void> open(String path) async {
    openPath = path;
    hunks = const [];
    loading = true;
    errorMessage = null;
    _notify();
    try {
      hunks = await service.getConflictHunks(workspacePath, path);
    } catch (e) {
      errorMessage = _err(e);
    } finally {
      loading = false;
      _notify();
    }
  }

  void close() {
    openPath = null;
    hunks = const [];
    errorMessage = null;
    _notify();
  }

  Future<void> choose(
    int hunkIndex,
    GitConflictChoice choice, {
    String? manualText,
  }) async {
    final path = openPath;
    if (path == null || busy) return;
    busy = true;
    errorMessage = null;
    _notify();
    try {
      await service.resolveHunk(
        workspacePath,
        path,
        hunkIndex,
        choice,
        manualText: manualText,
      );
      hunks = [
        for (final h in hunks)
          h.index == hunkIndex ? h.withChoice(choice, manual: manualText) : h,
      ];
    } catch (e) {
      if (isConflictStale(e)) {
        busy = false;
        await open(path);
        errorMessage = strings.t('git.conflict.reloaded');
        _notify();
        return;
      }
      errorMessage = _err(e);
    } finally {
      busy = false;
      _notify();
    }
  }

  Future<bool> markResolved() async {
    final path = openPath;
    if (path == null || busy || !allHunksResolved) return false;
    busy = true;
    errorMessage = null;
    _notify();
    try {
      await service.markResolved(workspacePath, path);
      files = await service.listConflicts(workspacePath);
      openPath = null;
      hunks = const [];
      busy = false;
      _notify();
      return true;
    } catch (e) {
      busy = false;
      if (isConflictStale(e)) {
        await open(path);
        errorMessage = strings.t('git.conflict.reloaded');
        _notify();
        return false;
      }
      errorMessage = _err(e);
      _notify();
      return false;
    }
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

/// Hub `git` channel call: `(method, params) -> decoded JSON result`. Errors
/// come back as thrown exceptions carrying the `git.conflict.error` message.
typedef GitChannelCall =
    Future<Object?> Function(String method, Map<String, Object?> params);

/// [GitConflictService] over the hub git channel (GIT_CONFLICT_API v1:
/// listConflicts, getConflictHunks, resolveHunk, markResolved). Choices live
/// in server session state until markResolved; the server drops them when the
/// file changes on disk.
class GitConflictChannelService implements GitConflictService {
  GitConflictChannelService(this.call);
  final GitChannelCall call;

  @override
  Future<List<GitConflictFile>> listConflicts(String workspacePath) async {
    final r = await call('listConflicts', {'workspacePath': workspacePath});
    return [
      for (final m in (r as List? ?? const []).cast<Map<String, Object?>>())
        GitConflictFile(
          path: m['path'] as String,
          hunkCount: (m['hunkCount'] as num?)?.toInt() ?? 0,
          resolvedCount: (m['resolvedCount'] as num?)?.toInt() ?? 0,
        ),
    ];
  }

  @override
  Future<List<GitConflictHunk>> getConflictHunks(
    String workspacePath,
    String path,
  ) async {
    final r = await call('getConflictHunks', {
      'workspacePath': workspacePath,
      'path': path,
    });
    return [
      for (final m in (r as List? ?? const []).cast<Map<String, Object?>>())
        GitConflictHunk(
          index: (m['index'] as num).toInt(),
          oursText: m['oursText'] as String? ?? '',
          theirsText: m['theirsText'] as String? ?? '',
          baseText: m['baseText'] as String?,
          oursLabel: m['oursLabel'] as String? ?? '',
          theirsLabel: m['theirsLabel'] as String? ?? '',
          choice: _choiceFromWire(m['choice'] as String?),
          manualText: m['manualText'] as String?,
        ),
    ];
  }

  @override
  Future<void> resolveHunk(
    String workspacePath,
    String path,
    int hunkIndex,
    GitConflictChoice choice, {
    String? manualText,
  }) async {
    await call('resolveHunk', {
      'workspacePath': workspacePath,
      'path': path,
      'hunkIndex': hunkIndex,
      'choice': choice.name,
      if (choice == GitConflictChoice.manual) 'manualText': manualText ?? '',
    });
  }

  @override
  Future<void> markResolved(String workspacePath, String path) async {
    await call('markResolved', {'workspacePath': workspacePath, 'path': path});
  }
}

GitConflictChoice? _choiceFromWire(String? s) {
  for (final c in GitConflictChoice.values) {
    if (c.name == s) return c;
  }
  return null;
}

/// The backend drops its session choices when the file changed on disk after
/// getConflictHunks; the UI must reload the file instead of showing a dead end.
bool isConflictStale(Object e) =>
    gitErrorMessage(e).contains('changed on disk since getConflictHunks');
