import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart' show debugPrint;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

import 'host_services.dart';
import 'mention_hub.dart' show isHubBroadcastEvent;

/// Conversation share (ext delta-41): host/conversation-share/*.
/// - getCapabilities -> {publish, import, accessModes?}
/// - preflight {workspacePath, sessionId, selection:{kind: all|productTurns|rowAnchors}}
/// - publish {title, accessMode, clientRequestId 'share-<uuid>',
///   disclosureAcceptedAt} - the id is REUSED across retries; fault codes
///   3211/3212 retire it (re-preflight with a new id).
/// - publishProgress push events (broadcast channel conversation-share:*)
/// - getPreview {shareCode}, getContinuation
/// importShare returns fault.service.notSupported until ext delta-42; the UI
/// gates import on capabilities.

enum SharePhase { idle, preflighting, ready, publishing, success, failed }

/// The access modes the service accepts (ACCESS_MODES, preview.rs:17).
/// getCapabilities narrows this list per workspace; publish refuses anything
/// outside the narrowed set with feature_disabled, so the sheet offers only the
/// intersection, never a mode of its own invention.
const shareAccessModes = ['private', 'public_readonly', 'public_importable'];

/// Idempotent publish attempt: retry reuses both fields verbatim.
class ShareAttempt {
  const ShareAttempt(this.clientRequestId, [this.disclosureAcceptedAt]);
  final String clientRequestId;

  /// When the user ticked the disclosure checkbox, or null while they have
  /// not. Only [ShareController.acknowledgeDisclosure] sets it: preflight no
  /// longer stamps it, because a timestamp minted before the user saw the
  /// review vouches for a review that never happened.
  final int? disclosureAcceptedAt;

  ShareAttempt withDisclosure(int at) => ShareAttempt(clientRequestId, at);
}

class ShareCapabilities {
  const ShareCapabilities({this.publish = false, this.import = false, this.accessModes = const []});
  final bool publish, import;
  final List<String> accessModes;
}

class ShareState {
  const ShareState({
    this.phase = SharePhase.idle,
    this.capabilities,
    this.preflight,
    this.attempt,
    this.progress,
    this.shareUrl,
    this.shareCode,
    this.error,
  });
  final SharePhase phase;
  final ShareCapabilities? capabilities;

  /// Raw preflight payload, ConversationSharePreflightResult: revision,
  /// logEpoch, capabilitiesFingerprint, blockingIssues, skippableWarnings,
  /// deferredIssues, supportedArtifactTypes, turnResults[] (each with its own
  /// issue lists, productTurnId, turnFingerprint and rowBudget).
  final Map<String, dynamic>? preflight;
  final ShareAttempt? attempt;

  /// Last publishProgress event payload.
  final Map<String, dynamic>? progress;
  final String? shareUrl, shareCode;
  final String? error;

  ShareState copy({
    SharePhase? phase,
    ShareCapabilities? capabilities,
    Object? preflight = _k,
    Object? attempt = _k,
    Object? progress = _k,
    Object? shareUrl = _k,
    Object? shareCode = _k,
    Object? error = _k,
  }) =>
      ShareState(
        phase: phase ?? this.phase,
        capabilities: capabilities ?? this.capabilities,
        preflight: identical(preflight, _k) ? this.preflight : preflight as Map<String, dynamic>?,
        attempt: identical(attempt, _k) ? this.attempt : attempt as ShareAttempt?,
        progress: identical(progress, _k) ? this.progress : progress as Map<String, dynamic>?,
        shareUrl: identical(shareUrl, _k) ? this.shareUrl : shareUrl as String?,
        shareCode: identical(shareCode, _k) ? this.shareCode : shareCode as String?,
        error: identical(error, _k) ? this.error : error as String?,
      );
}

const Object _k = Object();

Map<String, dynamic> _map(Object? o) => o is Map ? o.cast<String, dynamic>() : const {};

ShareCapabilities _caps(Object? o) {
  final m = _map(o);
  return ShareCapabilities(
    publish: m['publish'] == true,
    import: m['import'] == true,
    accessModes: [for (final e in (m['accessModes'] is List ? m['accessModes'] as List : const [])) '$e'],
  );
}

bool _retiresAttempt(Object e) {
  final s = '$e';
  return s.contains('3211') || s.contains('3212');
}

String _newClientRequestId(Random r) {
  final b = List<int>.generate(16, (_) => r.nextInt(256));
  String h(int i) => b[i].toRadixString(16).padLeft(2, '0');
  return 'share-${h(0)}${h(1)}${h(2)}${h(3)}-${h(4)}${h(5)}-${h(6)}${h(7)}-${h(8)}${h(9)}-${h(10)}${h(11)}${h(12)}${h(13)}${h(14)}${h(15)}';
}

final shareProvider = NotifierProvider.family<ShareController, ShareState, (WorkspaceKey, String)>(
    ShareController.new);

class ShareController extends FamilyNotifier<ShareState, (WorkspaceKey, String)> {
  StreamSubscription<Object?>? _sub;
  final _rng = Random.secure();

  @override
  ShareState build((WorkspaceKey, String) arg) {
    ref.onDispose(() => _sub?.cancel());
    try {
      final t = ref.watch(conversationTransportProvider);
      if (t is ReevWsConversationTransport) {
        _sub = t.client.events.listen((e) {
          if (!isHubBroadcastEvent(e, 'conversation-share', 'publishProgress')) return;
          final p = e.payload;
          final d = p is Map ? _map(p['data']) : const <String, dynamic>{};
          if (d.isEmpty) return;
          final a = state.attempt;
          if (a != null && d['clientRequestId'] != null && d['clientRequestId'] != a.clientRequestId) {
            return; // another attempt's progress
          }
          state = state.copy(progress: d);
        });
      }
    } on UnimplementedError {
      // Tests/fixtures without a WS transport.
    }
    unawaited(loadCapabilities());
    return const ShareState();
  }

  HostRpc? get _rpc => ref.read(hostRpcProvider);
  String get _sessionId => arg.$2;
  String get _workspacePath => arg.$1.path;

  Map<String, dynamic> get _base => {'workspacePath': _workspacePath, 'sessionId': _sessionId};

  Future<ShareCapabilities?> loadCapabilities() async {
    final rpc = _rpc;
    if (rpc == null) return null;
    try {
      final caps = _caps(await rpc('host/conversation-share/getCapabilities', _base));
      state = state.copy(capabilities: caps);
      return caps;
    } catch (e) {
      return null; // channel absent pre-delta-41: share action hides
    }
  }

  /// selection kind: all | productTurns | rowAnchors (v1 UI sends 'all').
  Future<bool> preflight({String selection = 'all'}) async {
    final rpc = _rpc;
    if (rpc == null) return false;
    state = state.copy(phase: SharePhase.preflighting, error: null, preflight: null, shareUrl: null, shareCode: null, progress: null);
    try {
      final m = _map(await rpc('host/conversation-share/preflight', {
        ..._base,
        'selection': {'kind': selection},
      }));
      state = state.copy(
        phase: SharePhase.ready,
        preflight: m,
        attempt: ShareAttempt(_newClientRequestId(_rng)),
      );
      return true;
    } catch (e) {
      state = state.copy(phase: SharePhase.failed, error: '$e');
      return false;
    }
  }

  /// Records the user's disclosure acknowledgment at the moment they tick.
  /// One-way for an attempt: the timestamp is what publish sends and what a
  /// retry must reuse verbatim, so a second tick cannot move it.
  void acknowledgeDisclosure() {
    final a = state.attempt;
    if (a == null || a.disclosureAcceptedAt != null) return;
    state = state.copy(attempt: a.withDisclosure(DateTime.now().millisecondsSinceEpoch));
  }

  /// Publish. Retries after a transient failure reuse the same attempt
  /// (idempotent); 3211/3212 retire it - caller re-preflights.
  Future<bool> publish({required String title, required String accessMode}) async {
    final rpc = _rpc;
    final a = state.attempt;
    if (rpc == null || a == null) return false;
    final acknowledgedAt = a.disclosureAcceptedAt;
    // The sheet gates the button on the tick; this guard is the belt.
    if (acknowledgedAt == null) return false;
    state = state.copy(phase: SharePhase.publishing, error: null);
    try {
      final m = _map(await rpc('host/conversation-share/publish', {
        ..._base,
        'title': title,
        'accessMode': accessMode,
        'clientRequestId': a.clientRequestId,
        'disclosureAcceptedAt': acknowledgedAt,
      }));
      state = state.copy(
        phase: SharePhase.success,
        shareUrl: m['url'] as String?,
        shareCode: m['shareCode'] as String?,
      );
      return true;
    } catch (e) {
      // Once per failure, so a support report can name what the hub said even
      // when the sheet shows the generic line.
      debugPrint('[reev.share] publish failed: $e');
      if (_retiresAttempt(e)) {
        // Server confirmed the record is unusable: drop the idempotency key;
        // the UI re-preflights, which mints a fresh attempt.
        state = state.copy(phase: SharePhase.failed, attempt: null, error: '$e');
      } else {
        state = state.copy(phase: SharePhase.failed, error: '$e');
      }
      return false;
    }
  }

  Future<Map<String, dynamic>?> preview(String shareCode) async {
    final rpc = _rpc;
    if (rpc == null) return null;
    return _map(await rpc('host/conversation-share/getPreview', {'shareCode': shareCode}));
  }

  Future<Map<String, dynamic>?> continuation(String shareCode) async {
    final rpc = _rpc;
    if (rpc == null) return null;
    return _map(await rpc('host/conversation-share/getContinuation', {'shareCode': shareCode}));
  }

  void reset() => state = const ShareState();
}
