import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'host_services.dart';

/// Startup session restore (Main 2026-12-02): on app start call
/// `oauth restoreCachedSessionState` and route "reauthentication-required"
/// (e.g. reason jwt-expired) to a re-login prompt. Fixture:
/// rpc-fixtures oauth/restoreCachedSessionState.json; the hub dispatch adds
/// signed-out / authenticated+userInfo / reauthentication-required.
enum SessionRestoreStatus { idle, ok, reauthRequired }

class SessionRestoreState {
  const SessionRestoreState(this.status, {this.reason, this.email});
  final SessionRestoreStatus status;
  final String? reason;
  final String? email;
}

class SessionRestore extends Notifier<SessionRestoreState> {
  @override
  SessionRestoreState build() {
    final rpc = ref.watch(hostRpcProvider);
    if (rpc == null) return const SessionRestoreState(SessionRestoreStatus.idle);
    unawaited(_check(rpc));
    return const SessionRestoreState(SessionRestoreStatus.idle);
  }

  Future<void> _check(HostRpc rpc) async {
    try {
      // params is an argument array on this channel (rpc-fixtures
      // oauth/restoreCachedSessionState.json: "params": []).
      final res = await rpc('host/oauth/restoreCachedSessionState', const {
        'args': [],
      });
      if (res is! Map) return;
      final status = '${res['status'] ?? ''}';
      if (status == 'reauthentication-required') {
        state = SessionRestoreState(SessionRestoreStatus.reauthRequired,
            reason: res['reason'] as String?,
            email: res['email'] as String?);
      } else {
        state = const SessionRestoreState(SessionRestoreStatus.ok);
      }
    } catch (_) {
      // Hub without the oauth dispatch: nothing to restore.
    }
  }

  /// User dismissed the prompt; do not nag again this run.
  void dismiss() => state = const SessionRestoreState(SessionRestoreStatus.ok);
}

final sessionRestoreProvider =
    NotifierProvider<SessionRestore, SessionRestoreState>(SessionRestore.new);
