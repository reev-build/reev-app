import 'dart:async';

import 'package:flutter/services.dart';

/// Dart client for the Kotlin foreground-service plugin (`reev/runtime`).
/// The FGS owns the hub on Android; the endpoint {port, token} only travels
/// over this in-process channel. Never log or persist the token.
class ReevRuntimeEndpoint {
  const ReevRuntimeEndpoint(this.port, this.token);
  final int port;
  final String token;
  Uri get wsUri => Uri.parse('ws://127.0.0.1:$port');
}

enum ReevNotifyKind { approval, done }

class RuntimeStartState {
  const RuntimeStartState(this.state, this.error, {this.stoppedByUser = false});
  final String state;
  final String? error;

  /// True when the user stopped the hub from the notification. Always present
  /// natively and cleared by any start. A stopped hub still reports
  /// [state] as `starting` - there is no endpoint and no error - so read this
  /// BEFORE the state or a deliberate stop looks like a slow start.
  final bool stoppedByUser;
}

/// Why the hub is not up, as a kind the UI can branch on. [RuntimeStartResult.error]
/// stays the human diagnostic; the kinds are never merged into one failure state.
///
/// Boundary: these are start-time kinds only. A hub that comes up and then dies has an endpoint,
/// so none of these applies to it; that case belongs to ConnectionSupervisor (the lost strip).
enum HubStartFailure {
  /// Native side recorded a failure (state `failed`): the service said why.
  failed,

  /// No endpoint and no recorded failure inside the wait: the hub may still be
  /// starting, or wedged. Distinct from [failed]: retrying is reasonable, and
  /// the reason is a timeout rather than a native message.
  timedOut,

  /// The service could not be started at all (PlatformException, for example
  /// START_FAILED when Android refuses a foreground-service start).
  platform,

  /// No `reev/runtime` plugin on this build (tests, desktop).
  pluginMissing,
}

class RuntimeStartResult {
  const RuntimeStartResult(this.endpoint, this.error, {this.failure});
  final ReevRuntimeEndpoint? endpoint;
  final String? error;

  /// Null exactly when [endpoint] is non-null.
  final HubStartFailure? failure;
}

class ReevRuntimeChannel {
  ReevRuntimeChannel([MethodChannel? ch])
      : _ch = ch ?? const MethodChannel('reev/runtime');
  final MethodChannel _ch;

  Future<void> start() => _ch.invokeMethod<void>('start');
  Future<void> stop() => _ch.invokeMethod<void>('stop');

  Future<ReevRuntimeEndpoint?> endpoint() async {
    final m = await _ch.invokeMapMethod<String, Object?>('endpoint');
    if (m == null) return null;
    final port = m['port'];
    final token = m['token'];
    if (port is! int || token is! String || token.isEmpty) return null;
    return ReevRuntimeEndpoint(port, token);
  }

  /// Native hub state: starting | ready | failed | crashed (+ why). A missing
  /// plugin reads as ready (tests, desktop); a platform error as failed.
  Future<RuntimeStartState> startState() async {
    try {
      final m = await _ch.invokeMapMethod<String, Object?>('startState');
      return RuntimeStartState('${m?['state'] ?? 'starting'}',
          m?['error'] as String?, stoppedByUser: m?['stoppedByUser'] == true);
    } on MissingPluginException {
      return const RuntimeStartState('ready', null);
    } on PlatformException catch (e) {
      return RuntimeStartState('failed', '${e.code}: ${e.message}');
    }
  }

  /// Stops the hub and deletes the app's local data (all of filesDir except
  /// reev_prefs.json, and the cache). True when everything was removed.
  Future<bool> resetLocalState() async =>
      await _ch.invokeMethod<bool>('resetLocalState') ?? false;

  /// Starts the service and waits for RUNTIME_READY (endpoint non-null).
  /// The result carries either the endpoint or WHY there is none: the native
  /// failure the service recorded, a START_FAILED platform error, or a timeout.
  ///
  /// [isForeground] makes the wait count foreground time only. A first boot the
  /// user backgrounds must not spend its budget on a screen nobody is looking
  /// at: a wall-clock deadline turns "I switched away for twenty seconds" into
  /// "the hub did not start", which is a lie whenever the hub came up while the
  /// app was away. Null keeps the wall-clock behaviour (tests, desktop).
  Future<RuntimeStartResult> startAndWaitResult({
    Duration timeout = const Duration(seconds: 20),
    Duration poll = const Duration(milliseconds: 150),
    void Function(String phase)? onProgress,
    bool Function()? isForeground,
  }) async {
    try {
      await start();
      // 'service-started' the moment the foreground service is up, before the
      // engine answers: the launch splash reports the step it is actually on.
      onProgress?.call('service-started');
      final foreground = isForeground ?? () => true;
      var spent = Duration.zero;
      var last = DateTime.now();
      var wasForeground = foreground();
      var tick = 0;
      var reportedInterrupted = false;
      while (true) {
        final e = await endpoint();
        if (e != null) return RuntimeStartResult(e, null);
        // Fail fast on a recorded native failure (about every 0.5 s of polling).
        if (tick++ % 3 == 0) {
          final st = await startState();
          if (st.state == 'failed') {
            return RuntimeStartResult(null, st.error ?? 'hub start failed',
                failure: HubStartFailure.failed);
          }
          // The previous process died while unpacking the sandbox: the plugin
          // can tell, because the half-built tree is still on disk. Say it once,
          // so the launch log names what happened instead of showing a slow start.
          if (st.state == 'interrupted' && !reportedInterrupted) {
            reportedInterrupted = true;
            onProgress?.call('interrupted-previous');
          }
        }
        if (spent >= timeout) break;
        await Future<void>.delayed(poll);
        final now = DateTime.now();
        final fg = foreground();
        final step = now.difference(last);
        // Charge a step only when the app was in the foreground on both sides of
        // it and the step is short: a long step means the process was frozen or
        // suspended, which is not time the wait spent in front of the user.
        if (wasForeground && fg && step <= const Duration(seconds: 1)) {
          spent += step;
        }
        wasForeground = fg;
        last = now;
      }
      final st = await startState();
      final failed = st.state == 'failed';
      return RuntimeStartResult(
          null,
          failed
              ? (st.error ?? 'hub start failed')
              : 'hub did not become ready within ${timeout.inSeconds}s',
          failure: failed ? HubStartFailure.failed : HubStartFailure.timedOut);
    } on PlatformException catch (e) {
      return RuntimeStartResult(null, '${e.code}: ${e.message}',
          failure: HubStartFailure.platform);
    } on MissingPluginException {
      return const RuntimeStartResult(null, 'runtime plugin missing',
          failure: HubStartFailure.pluginMissing);
    }
  }

  /// Null on any failure (see [startAndWaitResult] for the reason).
  Future<ReevRuntimeEndpoint?> startAndWait({
    Duration timeout = const Duration(seconds: 20),
    Duration poll = const Duration(milliseconds: 150),
  }) async =>
      (await startAndWaitResult(timeout: timeout, poll: poll)).endpoint;

  /// Tells the foreground service whether a run is active, which is what the
  /// wake lock hangs on: true acquires (native caps one acquire at 20 minutes,
  /// so callers re-send at least every 10), false releases. Never fatal - on
  /// tests and desktop there is no service, and a missed call only costs the
  /// lock, never the run.
  Future<void> setRunActive(bool active) async {
    try {
      await _ch.invokeMethod<void>('setRunActive', {'active': active});
    } on MissingPluginException {
      // Tests and desktop: there is no service to hold a lock.
    } on PlatformException {
      // Non-fatal: the run continues, it just may not survive the screen off.
    }
  }

  Future<void> setSecure(bool on) =>
      _ch.invokeMethod<void>('setSecure', {'on': on});

  /// Generic, localized text only. No command text, URLs or secrets.
  Future<void> notify(ReevNotifyKind kind,
          {required int id, required String title, required String text}) =>
      _ch.invokeMethod<void>('notify', {
        'kind': kind.name,
        'id': id,
        'title': title,
        'text': text,
      });

  /// Localized catalog copy for the Kotlin service, which posts
  /// notifications while the Flutter engine is detached and therefore cannot
  /// read the app's translations itself. Every field is optional on the native
  /// side; each is capped at 120 chars there, and the service falls back to
  /// its own English string resources when this was never called (the bug this
  /// closes). Send it at startup and on every locale change.
  Future<void> setNotificationStrings({
    required String runningTitle,
    required String stopLabel,
    required String approvalTitle,
    required String approvalBody,
    required String doneTitle,
    required String doneBody,
    required String channelRun,
    required String channelApproval,
    required String channelDone,
  }) async {
    String? cap(String v) {
      final t = v.trim();
      if (t.isEmpty) return null;
      return t.length <= 120 ? t : t.substring(0, 120);
    }

    try {
      await _ch.invokeMethod<void>('setNotificationStrings', {
        if (cap(runningTitle) != null) 'runningTitle': cap(runningTitle),
        if (cap(stopLabel) != null) 'stopLabel': cap(stopLabel),
        if (cap(approvalTitle) != null) 'approvalTitle': cap(approvalTitle),
        if (cap(approvalBody) != null) 'approvalBody': cap(approvalBody),
        if (cap(doneTitle) != null) 'doneTitle': cap(doneTitle),
        if (cap(doneBody) != null) 'doneBody': cap(doneBody),
        if (cap(channelRun) != null) 'channelRun': cap(channelRun),
        if (cap(channelApproval) != null) 'channelApproval': cap(channelApproval),
        if (cap(channelDone) != null) 'channelDone': cap(channelDone),
      });
    } on MissingPluginException {
      // Tests and desktop: there is no service to tell.
    } on PlatformException {
      // Non-fatal: the service keeps its own string resources.
    }
  }

  Future<bool> notificationsPermission() async =>
      await _ch.invokeMethod<bool>('notificationsPermission') ?? false;
  Future<bool> requestNotificationsPermission() async =>
      await _ch.invokeMethod<bool>('requestNotificationsPermission') ?? false;

  /// Opens the system notification settings for this app. This is the route back after a deny: Android does
  /// not show the POST_NOTIFICATIONS prompt a second time, so the system page is the only place the switch
  /// can be turned on. True when a settings screen started; false without the plugin (tests, desktop) or when
  /// the device has no activity to open.
  Future<bool> openNotificationSettings() async {
    try {
      return await _ch.invokeMethod<bool>('openNotificationSettings') ?? false;
    } on MissingPluginException {
      return false;
    } on PlatformException {
      return false;
    }
  }

  /// All-files access (MANAGE_EXTERNAL_STORAGE). Without the plugin (tests,
  /// desktop) there is nothing to ask for, so it reads as granted.
  Future<bool> hasAllFilesAccess() async {
    try {
      return await _ch.invokeMethod<bool>('hasAllFilesAccess') ?? false;
    } on MissingPluginException {
      return true;
    } on PlatformException {
      return false;
    }
  }

  /// Opens the system grant screen; returns the state at call time. Re-check
  /// [hasAllFilesAccess] when the app resumes.
  Future<bool> requestAllFilesAccess() async {
    try {
      return await _ch.invokeMethod<bool>('requestAllFilesAccess') ?? false;
    } on MissingPluginException {
      return true;
    } on PlatformException {
      return false;
    }
  }

  /// Hands one file to another app (chooser, content:// URI with a read
  /// grant). False when nothing can open it. Without the plugin: false.
  Future<bool> openExternal(String path) async {
    try {
      return await _ch.invokeMethod<bool>('openExternal', {'path': path}) ?? false;
    } on MissingPluginException {
      return false;
    } on PlatformException {
      return false;
    }
  }

  /// Puts one file in front of the system share sheet (ACTION_SEND, the same
  /// content:// URI and read grant as [openExternal]). False when the platform
  /// cannot take it, the file is absent or empty, or there is no plugin.
  Future<bool> shareExternal(String path, {String? mime, String? subject}) async {
    try {
      return await _ch.invokeMethod<bool>('shareExternal', {
            'path': path,
            if (mime != null) 'mime': mime,
            if (subject != null) 'subject': subject,
          }) ??
          false;
    } on MissingPluginException {
      return false;
    } on PlatformException {
      return false;
    }
  }

  /// System folder picker. Null = cancelled. Throws [PlatformException]
  /// (UNSUPPORTED_FOLDER, BUSY, NO_ACTIVITY) or [MissingPluginException].
  Future<String?> pickFolder() async {
    final m = await _ch.invokeMapMethod<String, Object?>('pickFolder');
    final p = m?['path'];
    return p is String && p.isNotEmpty ? p : null;
  }
}
