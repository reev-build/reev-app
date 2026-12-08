/// The one Claude Code session scan, over the hub.
///
/// The onboarding wizard and Settings > Migration both read this class: the wizard through
/// its `candidates`/`onScan` props, the section through [SessionMigrationWire]. There is no
/// second implementation, so a workspace one surface finds is a workspace the other finds.
///
/// Where the history is: Claude Code keeps one directory per workspace under
/// `<home>/.claude/projects`, named after the workspace path with `/` written as `-`, and one
/// `.jsonl` file per session inside it. Two host calls answer everything the scan needs, and
/// both already existed before this file: `host/system/info` for the home directory
/// (backend/crates/reev-protocol/src/services/system.rs:285) and `host/file/readdir` /
/// `host/file/stat` for the tree (services/files.rs:566 and :893, the same pair
/// `storage_usage.dart` and `cache_prune.dart` read the app's own directories with).
///
/// Three rules:
///   - a failed probe and an empty home are different answers. `noRoute` means nothing was
///     looked at; `noSource` means the host looked and there is no directory. A section that
///     showed "no sessions" for both would be guessing about a device it never read.
///   - the workspace name is compared to the active workspace by the same encoding Claude
///     Code used, never by eye: `/home/me/api-v2` encodes to `-home-me-api-v2`, and decoding
///     it back is ambiguous because a real path may contain `-`. So the current-workspace
///     filter encodes the active path and compares strings, and only the display label is
///     decoded.
///   - the scan has a stat budget. Each session file costs one `host/file/stat` to learn its
///     time, and a machine with thousands of sessions must not turn opening a settings page
///     into thousands of round trips. When the budget runs out the scan says so
///     ([MigrationScan.statBudgetSpent]) rather than pretending the window is exact.
library;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart' show HostRpc, hostRpcProvider;

/// `<home>/.claude/projects`, the directory Claude Code writes one folder per workspace into.
const claudeProjectsDir = '.claude/projects';

/// How many session files one scan will ask the time of. A workspace with more sessions than
/// this still appears with its full count; only its "last active" answer stops at the budget.
const int kSessionStatBudget = 400;

class ClaudeSessionScan implements SessionMigrationWire {
  ClaudeSessionScan({
    required this.rpc,
    this.clock = DateTime.now,
    this.statBudget = kSessionStatBudget,
  });

  /// Null is a host that cannot be reached at all; the provider below never builds this class
  /// in that case, so the field is required and non-null here.
  final HostRpc rpc;
  final DateTime Function() clock;
  final int statBudget;

  String? _sourceDirectory;

  @override
  Future<MigrationSupport> probe() async {
    final String home;
    try {
      final info = await rpc('host/system/info', const {});
      home = _string((info is Map ? info['homedir'] : null));
      if (home.isEmpty) {
        return const MigrationSupport(
          state: MigrationSupportState.noRoute,
          detail: 'the host did not say where its home directory is',
        );
      }
    } catch (e) {
      // No host to ask. Not the same as a host with no history.
      return MigrationSupport(
        state: MigrationSupportState.noRoute,
        detail: '$e',
      );
    }
    final dir = '$home/$claudeProjectsDir';
    try {
      final stat = await rpc('host/file/stat', {'path': dir});
      final type = stat is Map ? _string(stat['type']) : '';
      if (type != 'directory') {
        return MigrationSupport(
          state: MigrationSupportState.noSource,
          detail: '$dir is not a directory',
        );
      }
    } catch (e) {
      return MigrationSupport(
        state: MigrationSupportState.noSource,
        detail: '$e',
      );
    }
    _sourceDirectory = dir;
    return MigrationSupport(
      state: MigrationSupportState.supported,
      sourceDirectory: dir,
    );
  }

  @override
  Future<MigrationScan> scan({
    required MigrationRange range,
    String? workspacePath,
  }) async {
    final root = _sourceDirectory ?? (await _sourceOf(await probe()));
    if (root == null) return MigrationScan.empty;

    final wanted = workspacePath == null || workspacePath.isEmpty
        ? null
        : _encode(workspacePath);

    final List<Map<String, Object?>> dirs;
    try {
      dirs = await _readdir(root);
    } catch (e) {
      // A projects directory that vanished between the probe and the scan is a scan failure,
      // not an empty result: the person asked a question and nothing answered it.
      throw StateError('$root: $e');
    }

    final now = clock().millisecondsSinceEpoch;
    var stats = 0;
    var budgetSpent = false;
    final found = <MigrationCandidate>[];

    for (final dir in dirs) {
      if (_string(dir['type']) != 'directory') continue;
      final name = _string(dir['name']);
      if (wanted != null && name != wanted) continue;
      final path = _string(dir['path']);
      final List<Map<String, Object?>> files;
      try {
        files = await _readdir(path);
      } catch (_) {
        // A directory that cannot be listed is skipped, not fatal: one unreadable workspace
        // must not hide the rest of the scan.
        continue;
      }
      final sessions = [
        for (final f in files)
          if (_string(f['type']) != 'directory' &&
              _string(f['name']).endsWith('.jsonl'))
            _string(f['path']),
      ];
      if (sessions.isEmpty) continue;

      int? newest;
      for (final session in sessions) {
        if (stats >= statBudget) {
          budgetSpent = true;
          break;
        }
        stats++;
        try {
          final stat = await rpc('host/file/stat', {'path': session});
          final ms = stat is Map ? stat['mtimeMs'] : null;
          if (ms is num) {
            final v = ms.toInt();
            if (newest == null || v > newest) newest = v;
          }
        } catch (_) {
          // A file that vanished between readdir and stat tells us nothing about recency.
        }
      }
      if (!_inRange(range, newest, now)) continue;
      found.add(MigrationCandidate(
        workspacePath: _decode(name),
        label: _label(name),
        sessionCount: sessions.length,
        lastActiveMs: newest,
      ));
    }

    found.sort((a, b) => (b.lastActiveMs ?? 0).compareTo(a.lastActiveMs ?? 0));
    return MigrationScan(candidates: found, statBudgetSpent: budgetSpent);
  }

  Future<String?> _sourceOf(MigrationSupport support) async =>
      support.state == MigrationSupportState.supported
          ? support.sourceDirectory
          : null;

  Future<List<Map<String, Object?>>> _readdir(String path) async {
    final res = await rpc('host/file/readdir', {
      'path': path,
      'includeHidden': true,
    });
    if (res is! List) return const [];
    return [
      for (final e in res)
        if (e is Map) e.cast<String, Object?>(),
    ];
  }

  /// `-home-me-api` for `/home/me/api`: the name Claude Code gives the directory. Only the
  /// separator is rewritten, which is the one rule both directions share.
  static String _encode(String path) => path.replaceAll('/', '-');

  /// Best effort, for display only: `-home-me-api` cannot say whether the workspace was
  /// `/home/me/api` or `/home/me-a/pi`. The filter never uses this.
  static String _decode(String name) =>
      name.startsWith('-') ? name.replaceAll('-', '/') : name;

  /// The last segment, decoded the same way, for a phone-width row.
  static String _label(String name) {
    final parts = _decode(name).split('/').where((p) => p.isNotEmpty);
    return parts.isEmpty ? _decode(name) : parts.last;
  }

  /// Whether a workspace belongs in [range]. A workspace whose newest file could not be timed
  /// is kept only by `All`: excluding it from a window would be a claim the scan cannot make.
  static bool _inRange(MigrationRange range, int? lastActiveMs, int nowMs) {
    final window = range.window;
    if (window == null) return true;
    if (lastActiveMs == null) return false;
    return nowMs - lastActiveMs <= window.inMilliseconds;
  }

  static String _string(Object? v) => v is String ? v : '';
}

/// The scan the app uses. Null when there is no host: both surfaces draw that as
/// "unavailable here", never as an empty list.
final sessionMigrationWireProvider = Provider<SessionMigrationWire?>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  return rpc == null ? null : ClaudeSessionScan(rpc: rpc);
});
