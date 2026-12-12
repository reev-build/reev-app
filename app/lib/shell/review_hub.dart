import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

import 'host_services.dart';
import 'mention_hub.dart' show isHubBroadcastEvent;

/// Review UI hub wiring (Main 2026-12-02): channel `review`, 14 methods,
/// riding the app's HostRpc as `host/review/<method>` with a single object
/// argument. turnId is optional since delta-40 (latest turn when omitted);
/// sessionId is an optional
/// tiebreak. There is no latest-turn lookup: the hub answers
/// fault.review.turnNotFound. New turn summaries arrive via the queued
/// `state:turn-summary` broadcast.
///
/// Payload mappings (Main 2026-12-02):
/// - turnSummary files: hash/kind/source/countsKnown; contentHash=hash,
///   hasGitRepo=!noGit, fromShellCommand=source=="bash",
///   binary=kind=="binary", changedLines=added+removed, no lock flag.
/// - hunkPatch SINGULAR {turnId, path, hunk:int} -> {patch}; loop per hunk.
/// - applyPatch/discard -> {ok, message?}.
/// - restoreDryRun -> bare array [{path, kind}].
/// - restore -> {ok, message?, skipped?}.
/// - scanSecrets -> bare array [{path, line, kind}]; a failure disables
///   Commit.
/// - commit -> {hash}.
/// - hasGithubToken -> {available}.
/// - createPullRequest -> {number, url, ref}.
/// - ciStatus -> {state: none|pending|passing|failing, checkName?,
///   failedLogTail?, url?, etag?, notModified?}; 304 keeps the previous.

class ReviewFile {
  const ReviewFile({
    required this.path,
    required this.contentHash,
    required this.kind,
    required this.binary,
    required this.fromShellCommand,
    required this.hasGitRepo,
    required this.countsKnown,
    required this.added,
    required this.removed,
  });
  final String path;
  final String contentHash;
  final String kind;
  final bool binary;
  final bool fromShellCommand;
  final bool hasGitRepo;
  final bool countsKnown;
  final int added;
  final int removed;

  int get changedLines => added + removed;
}

class SecretHit {
  const SecretHit({required this.path, required this.line, required this.kind});
  final String path;
  final int line;
  final String kind;
}

class RestoreEntry {
  const RestoreEntry({required this.path, required this.kind});
  final String path;
  final String kind;
}

enum ReviewCiState { none, pending, passing, failing }

class ReviewCi {
  const ReviewCi({
    this.state = ReviewCiState.none,
    this.checkName,
    this.failedLogTail,
    this.url,
  });
  final ReviewCiState state;
  final String? checkName;
  final String? failedLogTail;
  final String? url;
}

class ReviewState {
  const ReviewState({
    this.loading = true,
    this.notFound = false,
    this.files = const [],
    this.secrets,
    this.secretsFailed = false,
    this.githubTokenAvailable = false,
    this.ci = const ReviewCi(),
    this.busy = false,
    this.lastMessage,
    this.commitHash,
    this.prUrl,
    this.gitAvailable = true,
    this.bashDetection = 'none',
    this.notes = const [],
  });
  final bool loading;
  final bool notFound;
  final List<ReviewFile> files;
  final List<SecretHit>? secrets;
  final bool secretsFailed;
  final bool githubTokenAvailable;
  final ReviewCi ci;
  final bool busy;
  final String? lastMessage;
  final String? commitHash;
  final String? prUrl;

  /// Overlay 84: top-level `noGit` and free-text `notes` from turnSummary.
  /// When git is unavailable the notes carry the reason; the screen shows a
  /// localized banner (the raw note stays here for diagnostics).
  final bool gitAvailable;

  /// `bashDetection` from turnSummary: "git", "manifest" or "none". Manifest mode is what a device
  /// without a git binary gets (reev-snapshots review.rs: bash-made changes have no pre-image), so a
  /// file changed by a command is listed but cannot be previewed or rewound. The banner says that;
  /// `gitAvailable` only says git operations are disabled, which is adjacent and not the same thing.
  final String bashDetection;
  bool get bashChangesNotRewindable => bashDetection == 'manifest';

  final List<String> notes;

  /// Commit stays disabled until a secrets scan succeeded clean.
  bool get canCommit =>
      !busy && secrets != null && secrets!.isEmpty && !secretsFailed;

  ReviewState copy({
    bool? loading,
    bool? notFound,
    List<ReviewFile>? files,
    List<SecretHit>? secrets,
    bool? secretsFailed,
    bool? githubTokenAvailable,
    ReviewCi? ci,
    bool? busy,
    String? lastMessage,
    String? commitHash,
    String? prUrl,
    bool? gitAvailable,
    String? bashDetection,
    List<String>? notes,
  }) =>
      ReviewState(
        loading: loading ?? this.loading,
        notFound: notFound ?? this.notFound,
        files: files ?? this.files,
        secrets: secrets ?? this.secrets,
        secretsFailed: secretsFailed ?? this.secretsFailed,
        githubTokenAvailable:
            githubTokenAvailable ?? this.githubTokenAvailable,
        ci: ci ?? this.ci,
        busy: busy ?? this.busy,
        lastMessage: lastMessage,
        commitHash: commitHash ?? this.commitHash,
        prUrl: prUrl ?? this.prUrl,
        gitAvailable: gitAvailable ?? this.gitAvailable,
        bashDetection: bashDetection ?? this.bashDetection,
        notes: notes ?? this.notes,
      );
}

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};

List<Object?> _asList(Object? v) => v is List ? v : const [];

class ReviewController extends FamilyNotifier<ReviewState, (String?, String?)> {
  StreamSubscription<Object?>? _sub;
  String? _ciEtag;

  @override
  ReviewState build((String?, String?) arg) {
    ref.onDispose(() => _sub?.cancel());
    try {
      final t = ref.watch(conversationTransportProvider);
      if (t is ReevWsConversationTransport) {
        _sub = t.client.events.listen((e) {
          if (isHubBroadcastEvent(e, 'state', 'turn-summary')) {
            unawaited(refresh());
          }
        });
      }
    } on UnimplementedError {
      // Tests/fixtures without a WS transport.
    }
    unawaited(refresh());
    return const ReviewState();
  }

  HostRpc? get _rpc => ref.read(hostRpcProvider);

  Map<String, dynamic> _params([Map<String, dynamic>? extra]) => {
        // Delta-40: turnId optional; the hub resolves the session's latest
        // turn when omitted (sessionId then carries the routing).
        if (arg.$1 != null) 'turnId': arg.$1,
        if (arg.$2 != null) 'sessionId': arg.$2,
        ...?extra,
      };

  Future<void> refresh() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final m = _asMap(await rpc('host/review/turnSummary', _params()));
      final files = _asList(m['files']).map((e) {
        final f = _asMap(e);
        return ReviewFile(
          path: '${f['path'] ?? ''}',
          contentHash: '${f['hash'] ?? ''}',
          kind: '${f['kind'] ?? ''}',
          binary: f['kind'] == 'binary',
          fromShellCommand: f['source'] == 'bash',
          hasGitRepo: f['noGit'] != true,
          countsKnown: f['countsKnown'] == true,
          added: (f['added'] as num?)?.round() ?? 0,
          removed: (f['removed'] as num?)?.round() ?? 0,
        );
      }).toList();
      state = state.copy(
        loading: false,
        files: files,
        gitAvailable: m['noGit'] != true,
        bashDetection: '${m['bashDetection'] ?? 'none'}',
        notes: [for (final n in _asList(m['notes'])) '$n'],
      );
    } catch (e) {
      if ('$e'.contains('fault.review.turnNotFound')) {
        state = state.copy(loading: false, notFound: true, files: const []);
      } else {
        state = state.copy(loading: false, lastMessage: '$e');
      }
    }
    unawaited(_loadAux());
  }

  Future<void> _loadAux() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final tok = _asMap(await rpc('host/review/hasGithubToken', _params()));
      state = state.copy(githubTokenAvailable: tok['available'] == true);
    } catch (_) {}
    await refreshCi();
  }

  /// ETag-aware CI poll: 304 ({notModified:true}) keeps the previous.
  Future<void> refreshCi() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final m = _asMap(await rpc('host/review/ciStatus',
          _params(_ciEtag == null ? null : {'etag': _ciEtag})));
      if (m['notModified'] == true) return;
      _ciEtag = m['etag'] as String?;
      state = state.copy(
          ci: ReviewCi(
        state: switch (m['state']) {
          'pending' => ReviewCiState.pending,
          'passing' => ReviewCiState.passing,
          'failing' => ReviewCiState.failing,
          _ => ReviewCiState.none,
        },
        checkName: m['checkName'] as String?,
        failedLogTail: m['failedLogTail'] as String?,
        url: m['url'] as String?,
      ));
    } catch (_) {}
  }

  /// Patch for ONE hunk of one file (singular endpoint; loop per hunk).
  Future<String?> hunkPatch(String path, int hunk) async {
    final rpc = _rpc;
    if (rpc == null) return null;
    final m = _asMap(await rpc(
        'host/review/hunkPatch', _params({'path': path, 'hunk': hunk})));
    return m['patch'] as String?;
  }

  Future<bool> _simple(String method, String path) async {
    final rpc = _rpc;
    if (rpc == null) return false;
    state = state.copy(busy: true);
    try {
      final m = _asMap(await rpc('host/review/$method', _params({'path': path})));
      state = state.copy(busy: false, lastMessage: m['message'] as String?);
      return m['ok'] == true;
    } catch (e) {
      state = state.copy(busy: false, lastMessage: '$e');
      return false;
    } finally {
      unawaited(refresh());
    }
  }

  Future<bool> applyPatch(String path) => _simple('applyPatch', path);
  Future<bool> discard(String path) => _simple('discard', path);

  Future<List<RestoreEntry>> restoreDryRun() async {
    final rpc = _rpc;
    if (rpc == null) return const [];
    final list = _asList(await rpc('host/review/restoreDryRun', _params()));
    return list
        .map((e) => _asMap(e))
        .map((m) => RestoreEntry(
            path: '${m['path'] ?? ''}', kind: '${m['kind'] ?? ''}'))
        .toList();
  }

  Future<(bool, List<String>)> restore() async {
    final rpc = _rpc;
    if (rpc == null) return (false, const <String>[]);
    state = state.copy(busy: true);
    try {
      final m = _asMap(await rpc('host/review/restore', _params()));
      final skipped =
          _asList(m['skipped']).map((e) => '$e').toList();
      state = state.copy(busy: false, lastMessage: m['message'] as String?);
      return (m['ok'] == true, skipped);
    } catch (e) {
      state = state.copy(busy: false, lastMessage: '$e');
      return (false, const <String>[]);
    } finally {
      unawaited(refresh());
    }
  }

  /// A failed scan DISABLES Commit (fail closed).
  Future<void> scanSecrets() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final list = _asList(await rpc('host/review/scanSecrets', _params()));
      state = state.copy(
          secrets: list
              .map((e) => _asMap(e))
              .map((m) => SecretHit(
                    path: '${m['path'] ?? ''}',
                    line: (m['line'] as num?)?.round() ?? 0,
                    kind: '${m['kind'] ?? ''}',
                  ))
              .toList(),
          secretsFailed: false);
    } catch (_) {
      state = state.copy(secrets: null, secretsFailed: true);
    }
  }

  Future<void> commit() async {
    final rpc = _rpc;
    if (rpc == null || !state.canCommit) return;
    state = state.copy(busy: true);
    try {
      final m = _asMap(await rpc('host/review/commit', _params()));
      state =
          state.copy(busy: false, commitHash: m['hash'] as String?);
    } catch (e) {
      state = state.copy(busy: false, lastMessage: '$e');
    }
  }

  Future<void> createPullRequest() async {
    final rpc = _rpc;
    if (rpc == null) return;
    state = state.copy(busy: true);
    try {
      final m =
          _asMap(await rpc('host/review/createPullRequest', _params()));
      state = state.copy(busy: false, prUrl: m['url'] as String?);
    } catch (e) {
      state = state.copy(busy: false, lastMessage: '$e');
    }
  }
}

final reviewProvider = NotifierProvider.family<ReviewController, ReviewState,
    (String?, String?)>(ReviewController.new);

/// The provider family type, for screens that pass it down to sub-widgets.
typedef ReviewProv = NotifierFamilyProvider<ReviewController, ReviewState, (String?, String?)>;
