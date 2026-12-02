import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'host_services.dart';

/// ChatGPT-account sign-in hub wiring (Main 2026-12-02):
/// `provider.auth.chatgpt.begin {redirectUri}` ->
///   {authorizeUrl, state, redirectUri, expiresInSec};
/// `.complete {state, callback}` -> {signedIn, planUsageGranted, email,
///   expiresAt, message}; `.status` -> {signedIn, ..., pending};
/// `.signOut` -> {signedIn:false, remoteRevoked}.
///
/// RPC names ride the app's HostRpc as
/// `host/provider.auth.chatgpt/<method>` (channel split at the last dot;
/// flagged to Main for confirmation if the hub splits at `provider.auth`).
/// Loopback redirect: `http://127.0.0.1:http://127.0.0.1:<port>/auth/callbacklt;porthttp://127.0.0.1:<port>/auth/callbackgt;/auth/callback`; a pending flow
/// expires after 600s, which maps to the error step.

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
        errorDetails: errorDetails,
        expiresAt: expiresAt,
      );
}

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};

/// Loopback redirect sent to `begin` (the hub rejects a bare begin with
/// "redirectUri is required"). Same address the paste hint shows; pending
/// BE confirmation of the final value.
const kChatGptRedirectUri = 'http://127.0.0.1:1455/auth/callback';

class ChatGptAuthController extends Notifier<ChatGptAuthState> {
  Timer? _poll;

  @override
  ChatGptAuthState build() {
    ref.onDispose(() => _poll?.cancel());
    unawaited(_loadStatus());
    return const ChatGptAuthState();
  }

  HostRpc? get _rpc => ref.read(hostRpcProvider);

  Future<void> _loadStatus() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final m = _asMap(await rpc('host/provider.auth.chatgpt/status', const {}));
      final pending = _asMap(m['pending']);
      if (m['signedIn'] == true) {
        state = state.copy(
            step: ReevSignInStep.success,
            signedIn: true,
            email: m['email'] as String?,
            planUsageGranted: m['planUsageGranted'] == true);
      } else if (pending.isNotEmpty) {
        // A flow is already in flight (e.g. after an app restart): resume
        // waiting on it.
        state = state.copy(
            step: ReevSignInStep.waiting,
            authorizeUrl: pending['authorizeUrl'] as String?,
            redirectUri: pending['redirectUri'] as String?,
            flowState: pending['state'] as String?);
        _startPolling();
      }
    } catch (_) {
      // Method missing / hub unreachable: stay at start.
    }
  }

  /// begin -> returns the URL the shell opens in the browser.
  Future<String?> begin() async {
    final rpc = _rpc;
    if (rpc == null) return null;
    state = state.copy(step: ReevSignInStep.starting);
    try {
      final m = _asMap(await rpc('host/provider.auth.chatgpt/begin', {'redirectUri': kChatGptRedirectUri}));
      final url = m['authorizeUrl'] as String?;
      if (url == null) {
        state = state.copy(
            step: ReevSignInStep.error,
            errorDetails: 'provider.auth.chatgpt.begin: no authorizeUrl');
        return null;
      }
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
    var waited = 0;
    _poll = Timer.periodic(const Duration(seconds: 5), (t) async {
      waited += 5;
      if (waited >= 600) {
        t.cancel();
        state = state.copy(
            step: ReevSignInStep.error,
            errorDetails: 'oauthFlowExpired');
        return;
      }
      final rpc = _rpc;
      if (rpc == null) return;
      try {
        final m =
            _asMap(await rpc('host/provider.auth.chatgpt/status', const {}));
        if (m['signedIn'] == true) {
          t.cancel();
          state = state.copy(
              step: ReevSignInStep.success,
              signedIn: true,
              email: m['email'] as String?,
              planUsageGranted: m['planUsageGranted'] == true);
        } else if (_asMap(m['pending']).isEmpty) {
          // Pending vanished without a sign-in: the flow died server-side.
          t.cancel();
          state = state.copy(
              step: ReevSignInStep.error,
              errorDetails: 'oauthFlowExpired');
        }
      } catch (_) {
        // Transient: keep polling.
      }
    });
  }

  /// Paste-URL fallback: the full redirect URL the browser landed on.
  Future<void> complete(String callback) async {
    final rpc = _rpc;
    final flow = state.flowState;
    if (rpc == null || flow == null) return;
    state = state.copy(step: ReevSignInStep.completing);
    try {
      final m = _asMap(await rpc(
          'host/provider.auth.chatgpt/complete', {'state': flow, 'callback': callback}));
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
      await rpc('host/provider.auth.chatgpt/signOut', const {});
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

/// Labels for [ReevSignIn] from reev_l10n (c8888448, signIn* keys; the paste
/// hint is the loopback URL itself, so it is supplied by the shell).
ReevSignInLabels signInLabels(ReevL10n r, String provider) => ReevSignInLabels(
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
      pasteHint: 'http://127.0.0.1:1455/auth/callback?code=...',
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
