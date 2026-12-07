import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'host_services.dart';

/// ChatGPT-account sign-in hub wiring (BE contract final, 2026-12-02):
/// `provider.auth.chatgpt.begin {redirectUri?}` ->
///   {authorizeUrl, state, redirectUri, expiresInSec, loopback};
///   the engine hosts the loopback listener, so the shell OMITS redirectUri
///   and uses the returned one for display and the paste fallback.
/// `.poll {state}` -> {status: done|error, code, error}; the shell polls
///   every ~1s while a flow is pending, and once more when the app returns to
///   the foreground with the flow still pending (a backgrounded isolate runs
///   no timers, so the periodic poll cannot notice a callback that landed
///   while the user was in the browser). Errors arrive as "<code>: text"
///   with codes chatgpt.network / denied / expired / invalidState /
///   notEntitled / listenerUnavailable / failed.
/// `.complete {state, callback}` (manual paste fallback) ->
///   {signedIn, planUsageGranted, email, expiresAt, message};
/// `.status` -> {signedIn, ..., pending};
/// `.signOut` -> {signedIn:false, remoteRevoked}.
///
/// RPC names ride the app's HostRpcArgs as `host/provider.auth.chatgpt/<method>`
/// (channel split at the last dot; flagged to Main for confirmation if the hub
/// splits at `provider.auth`). The channel is an `FnChannel`
/// (reev-hub/src/lib.rs:254), so every call sends `params: [opts]` - one options
/// object as the first argument - and an object payload is refused with
/// `proto.invalidPayload: params must be an argument array` before the handler.
/// `.begin`, `.status` and `.signOut` take no options, so they send `[]`.

class ChatGptAuthState {
  const ChatGptAuthState({
    this.step = ReevSignInStep.start,
    this.signedIn = false,
    this.email,
    this.planUsageGranted = false,
    this.authorizeUrl,
    this.redirectUri,
    this.flowState,
    this.pasteOpen = false,
    this.pasteError = false,
    this.copied = false,
    this.errorMessage,
    this.errorCode,
    this.errorDetails,
    this.expiresAt,
  });
  final ReevSignInStep step;
  final bool signedIn;
  final String? email;
  final bool planUsageGranted;
  final String? authorizeUrl;
  final String? redirectUri;
  final String? flowState;
  final bool pasteOpen;
  final bool pasteError;
  final bool copied;
  final String? errorMessage;
  final String? errorCode;
  final String? errorDetails;
  final DateTime? expiresAt;

  ChatGptAuthState copy({
    ReevSignInStep? step,
    bool? signedIn,
    String? email,
    bool? pasteOpen,
    bool? pasteError,
    bool? copied,
    String? errorMessage,
    String? errorCode,
    String? errorDetails,
    String? authorizeUrl,
    String? redirectUri,
    String? flowState,
    bool? planUsageGranted,
  }) =>
      ChatGptAuthState(
        step: step ?? this.step,
        signedIn: signedIn ?? this.signedIn,
        email: email ?? this.email,
        planUsageGranted: planUsageGranted ?? this.planUsageGranted,
        authorizeUrl: authorizeUrl ?? this.authorizeUrl,
        redirectUri: redirectUri ?? this.redirectUri,
        flowState: flowState ?? this.flowState,
        pasteOpen: pasteOpen ?? this.pasteOpen,
        pasteError: pasteError ?? this.pasteError,
        copied: copied ?? this.copied,
        errorMessage: errorMessage,
        errorCode: errorCode,
        errorDetails: errorDetails,
        expiresAt: expiresAt,
      );
}

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};

class ChatGptAuthController extends Notifier<ChatGptAuthState> {
  Timer? _poll;

  /// Flow deadline from begin's expiresInSec (600s fallback on resume).
  DateTime? _deadline;

  @override
  ChatGptAuthState build() {
    ref.onDispose(() => _poll?.cancel());
    unawaited(_loadStatus());
    return const ChatGptAuthState();
  }

  HostRpcArgs? get _rpc => ref.read(hostRpcArgsProvider);

  Future<void> _loadStatus() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final m = _asMap(await rpc('host/provider.auth.chatgpt/status', const []));
      final rawPending = m['pending'];
      final pending = _asMap(rawPending);
      if (m['signedIn'] == true) {
        state = state.copy(
            step: ReevSignInStep.success,
            signedIn: true,
            email: m['email'] as String?,
            planUsageGranted: m['planUsageGranted'] == true);
      } else if (pending.isNotEmpty) {
        // A flow is already in flight (e.g. after an app restart): resume
        // waiting on it. No expiresInSec survives a restart; fall back to
        // the contract's 600s window from now.
        _deadline = DateTime.now().add(const Duration(seconds: 600));
        state = state.copy(
            step: ReevSignInStep.waiting,
            authorizeUrl: pending['authorizeUrl'] as String?,
            redirectUri: pending['redirectUri'] as String?,
            flowState: pending['state'] as String?);
        _startPolling();
      } else if (rawPending is num && rawPending > 0) {
        // A hub that answers a count says a flow exists but not which one, so
        // there is nothing to poll with and nothing to show. Reading it as
        // "nothing pending" left the user on the start screen with a sign-in
        // running behind it; refuse out loud instead.
        state = state.copy(
            step: ReevSignInStep.error,
            errorCode: 'chatgpt.pendingUnreadable',
            errorDetails:
                'status reported $rawPending sign-in(s) in progress but not the flow to resume: '
                'this hub cannot hand a pending sign-in back, start again');
      }
    } catch (_) {
      // Method missing / hub unreachable: stay at start.
    }
  }

  /// begin -> returns the URL the shell opens in the browser. The shell
  /// omits redirectUri per the final contract; the engine's loopback
  /// listener address comes back in the response.
  Future<String?> begin() async {
    final rpc = _rpc;
    if (rpc == null) return null;
    state = state.copy(step: ReevSignInStep.starting);
    try {
      final m = _asMap(await rpc('host/provider.auth.chatgpt/begin', const []));
      final url = m['authorizeUrl'] as String?;
      if (url == null) {
        state = state.copy(
            step: ReevSignInStep.error,
            errorDetails: 'provider.auth.chatgpt.begin: no authorizeUrl');
        return null;
      }
      final expires = m['expiresInSec'];
      _deadline = DateTime.now().add(
          Duration(seconds: expires is num ? expires.toInt() : 600));
      state = state.copy(
          step: ReevSignInStep.waiting,
          authorizeUrl: url,
          redirectUri: m['redirectUri'] as String?,
          flowState: m['state'] as String?);
      _startPolling();
      return url;
    } catch (e) {
      state = state.copy(
          step: ReevSignInStep.error,
          // The localized title says it failed; the hub text (English, may be
          // a raw TransportError) stays behind "Technical details".
          errorDetails: 'provider.auth.chatgpt.begin: $e');
      return null;
    }
  }

  void _startPolling() {
    _poll?.cancel();
    _poll = Timer.periodic(const Duration(seconds: 1), (t) async {
      final rpc = _rpc;
      final flow = state.flowState;
      if (rpc == null || flow == null) {
        t.cancel();
        return;
      }
      await _pollOnce(rpc, flow);
    });
  }

  /// One poll of the pending flow; the periodic timer calls this every second.
  /// Returns true while the flow is still pending.
  Future<bool> _pollOnce(HostRpcArgs rpc, String flow) async {
    final dl = _deadline;
    if (dl != null && DateTime.now().isAfter(dl)) {
      _poll?.cancel();
      state = state.copy(
          step: ReevSignInStep.error,
          errorCode: 'chatgpt.expired',
          errorDetails: 'chatgpt.expired: flow deadline passed');
      return false;
    }
    try {
      final m = _asMap(
          await rpc('host/provider.auth.chatgpt/poll', [{'state': flow}]));
      final status = m['status'] as String?;
      if (status == 'done') {
        _poll?.cancel();
        await _finishDone();
        return false;
      } else if (status == 'error') {
        _poll?.cancel();
        final code = m['code'] as String? ?? 'chatgpt.failed';
        final text = (m['error'] as String? ?? '').trim();
        state = state.copy(
            step: ReevSignInStep.error,
            errorCode: code,
            // Localized per-code message up top; the machine code + hub
            // text stay behind "Technical details".
            errorDetails: text.isEmpty ? code : '$code: $text');
        return false;
      }
      // Any other/absent status: still pending.
    } catch (_) {
      // Transient: stay pending.
    }
    return state.step == ReevSignInStep.waiting;
  }

  /// The app came back to the foreground with a flow pending: poll once, now.
  /// The loopback listener answers the browser and the token is written while
  /// the app is in the background, but a backgrounded isolate runs no timers,
  /// so the periodic poll cannot be what notices the finished sign-in. A
  /// resume with no flow pending does nothing and sends no request.
  Future<void> resumeCheck() async {
    if (state.step != ReevSignInStep.waiting) return;
    final rpc = _rpc;
    final flow = state.flowState;
    if (rpc == null || flow == null) return;
    if (await _pollOnce(rpc, flow)) {
      // Still pending: re-arm. The old timer may not have survived the pause.
      _startPolling();
    }
  }

  /// poll said done: confirm via status for the email/plan, then succeed.
  Future<void> _finishDone() async {
    final rpc = _rpc;
    if (rpc != null) {
      try {
        final m =
            _asMap(await rpc('host/provider.auth.chatgpt/status', const []));
        if (m['signedIn'] == true) {
          state = state.copy(
              step: ReevSignInStep.success,
              signedIn: true,
              email: m['email'] as String?,
              planUsageGranted: m['planUsageGranted'] == true);
          return;
        }
      } catch (_) {
        // Fall through: the engine already reported done.
      }
    }
    state = state.copy(step: ReevSignInStep.success, signedIn: true);
  }

  /// Paste-URL fallback: the full redirect URL the browser landed on.
  Future<void> complete(String callback) async {
    final rpc = _rpc;
    final flow = state.flowState;
    if (rpc == null || flow == null) return;
    state = state.copy(step: ReevSignInStep.completing);
    try {
      final m = _asMap(await rpc('host/provider.auth.chatgpt/complete', [
        {'state': flow, 'callback': callback}
      ]));
      if (m['signedIn'] == true) {
        _poll?.cancel();
        state = state.copy(
            step: ReevSignInStep.success,
            signedIn: true,
            email: m['email'] as String?,
            planUsageGranted: m['planUsageGranted'] == true);
      } else {
        state = state.copy(
            step: ReevSignInStep.waiting,
            pasteError: true,
            errorDetails: 'complete: signedIn=false ${m['message'] ?? ''}'.trim());
      }
    } catch (e) {
      state = state.copy(
          step: ReevSignInStep.waiting, pasteError: true, errorDetails: '$e');
    }
  }

  Future<void> signOut() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      await rpc('host/provider.auth.chatgpt/signOut', const []);
    } catch (_) {
      // Best effort; the status refresh below reflects the truth.
    }
    state = const ChatGptAuthState();
  }

  void cancelFlow() {
    _poll?.cancel();
    state = ChatGptAuthState(signedIn: state.signedIn, email: state.email);
  }

  void togglePaste() => state = state.copy(pasteOpen: !state.pasteOpen);
  void markCopied() => state = state.copy(copied: true);
}

final chatGptAuthProvider =
    NotifierProvider<ChatGptAuthController, ChatGptAuthState>(
        ChatGptAuthController.new);

/// Localized message for a poll error code (BE contract 2026-12-02).
/// Unknown codes and chatgpt.failed return null: the generic
/// [ReevSignInLabels.errorTitle] covers them.
String? signInErrorMessageForCode(ReevL10n r, String? code) {
  switch (code) {
    case 'chatgpt.network':
      return r.signInErrorNetwork;
    case 'chatgpt.denied':
      return r.signInErrorDenied;
    case 'chatgpt.expired':
      return r.signInErrorExpired;
    case 'chatgpt.invalidState':
      return r.signInErrorInvalidState;
    case 'chatgpt.notEntitled':
      return r.signInErrorNotEntitled;
    case 'chatgpt.listenerUnavailable':
      return r.signInErrorListenerUnavailable;
    default:
      return null;
  }
}

/// Labels for [ReevSignIn] from reev_l10n (c8888448, signIn* keys). The
/// paste hint shows the loopback address returned by begin when available.
ReevSignInLabels signInLabels(ReevL10n r, String provider,
        {String? redirectUri}) =>
    ReevSignInLabels(
      startTitle: r.signInStartTitle(provider),
      startBody: r.signInStartBody,
      startAction: r.signInStartAction(provider),
      startingTitle: r.signInStartingTitle,
      waitingTitle: r.signInWaitingTitle(provider),
      waitingBody: r.signInWaitingBody,
      loopbackCaption: r.signInLoopbackCaption,
      openAgain: r.signInOpenAgain,
      copyLink: r.signInCopyLink,
      linkCopied: r.signInLinkCopied,
      pasteToggle: r.signInPasteToggle,
      pasteTitle: r.signInPasteTitle,
      pasteBody: r.signInPasteBody,
      pasteHint: '${redirectUri ?? 'http://127.0.0.1:1455/auth/callback'}?code=...',
      pasteSubmit: r.signInPasteSubmit,
      completingTitle: r.signInCompletingTitle,
      successTitle: r.signInSuccessTitle,
      successBody: r.signInSuccessBody,
      doneAction: r.signInDone,
      errorTitle: r.signInErrorTitle,
      errorDetailsLabel: r.signInErrorDetails,
      retryAction: r.signInRetry,
      cancelAction: r.screensCancel,
      progressLabel: r.signInProgress,
    );
