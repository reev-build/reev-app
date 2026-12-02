import 'dart:async';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' show KvStore, kvStoreProvider;

import '../l10n/app_localization.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;
import 'demo.dart' show kReevDemo;
import 'notifications_center.dart';
import 'runtime_channel.dart';

final reevRuntimeChannelProvider =
    Provider<ReevRuntimeChannel>((_) => ReevRuntimeChannel());

/// Localized, generic notification copy (catalog keys; never command text).
class BackgroundNotifyText {
  const BackgroundNotifyText({
    required this.approvalTitle,
    required this.approvalBody,
    required this.doneTitle,
    required this.doneBody,
  });
  final String approvalTitle, approvalBody, doneTitle, doneBody;
}

/// Pure policy: posts a system notification for a NEW approval request or a
/// completed task while the app is not in the foreground, and decides when the
/// foreground service may stop. Inputs are pushed in; the channel is injected.
class BackgroundNotifier {
  BackgroundNotifier({
    required this.channel,
    required this.text,
    this.idleStopAfter,
    DateTime Function()? clock,
  }) : _now = clock ?? DateTime.now;

  final ReevRuntimeChannel channel;
  BackgroundNotifyText Function() text;

  /// Null disables idle auto-stop (default until a run-busy signal is wired:
  /// stopping the service while a task runs would kill the hub mid-run).
  final Duration? idleStopAfter;
  final DateTime Function() _now;

  bool foreground = true;
  final Set<String> _seenApprovals = {};
  DateTime? _idleSince;
  int _nextId = 2000;
  bool stoppedForIdle = false;

  void onLifecycle(AppLifecycleState s) {
    final fg = s == AppLifecycleState.resumed;
    if (fg == foreground) return;
    foreground = fg;
    if (fg) {
      _idleSince = null;
    }
  }

  /// All currently pending approval/input request ids. Unseen ids notify once
  /// while backgrounded; ids seen while foreground are marked without notifying.
  Future<void> onPendingApprovals(Set<String> ids) async {
    final fresh = ids.difference(_seenApprovals);
    _seenApprovals
      ..clear()
      ..addAll(ids);
    if (foreground || fresh.isEmpty) return;
    final t = text();
    // One notification per batch keeps the shade quiet.
    try {
      await channel.notify(ReevNotifyKind.approval,
          id: _nextId++, title: t.approvalTitle, text: t.approvalBody);
    } catch (_) {}
  }

  Future<void> onTaskCompleted() async {
    if (foreground) return;
    final t = text();
    try {
      await channel.notify(ReevNotifyKind.done,
          id: _nextId++, title: t.doneTitle, text: t.doneBody);
    } catch (_) {}
  }

  /// Call periodically (and on state changes). Returns true when the service
  /// was stopped because the app sat backgrounded and idle long enough.
  Future<bool> tickIdle({required bool busy}) async {
    final after = idleStopAfter;
    if (after == null || foreground || busy) {
      _idleSince = null;
      return false;
    }
    _idleSince ??= _now();
    if (_now().difference(_idleSince!) < after) return false;
    _idleSince = null;
    stoppedForIdle = true;
    try {
      await channel.stop();
    } catch (_) {}
    return true;
  }

  /// True when the service was idle-stopped and the app came back: the caller
  /// restarts the runtime and reconnects (port and token change on restart).
  bool takeRestartRequest() {
    if (!foreground || !stoppedForIdle) return false;
    stoppedForIdle = false;
    return true;
  }
}

const notifPromptedKey = 'reev.notifications.prompted.v1';

/// Wraps the app: lifecycle + pending approvals -> [BackgroundNotifier], and a
/// one-time POST_NOTIFICATIONS prompt (Android 13+) while in the foreground.
/// Inert off Android, in demo mode and in tests without a plugin.
class ReevBackgroundHost extends ConsumerStatefulWidget {
  const ReevBackgroundHost({super.key, required this.child});
  final Widget child;
  @override
  ConsumerState<ReevBackgroundHost> createState() => _BgState();
}

class _BgState extends ConsumerState<ReevBackgroundHost>
    with WidgetsBindingObserver {
  BackgroundNotifier? _n;
  bool get _active => !kReevDemo && Platform.isAndroid;

  @override
  void initState() {
    super.initState();
    if (!_active) return;
    WidgetsBinding.instance.addObserver(this);
    WidgetsBinding.instance.addPostFrameCallback((_) => _prompt());
  }

  @override
  void dispose() {
    if (_active) WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  Future<void> _prompt() async {
    final KvStore? kv = ref.read(kvStoreProvider);
    if (kv == null || kv.getItem(notifPromptedKey) == '1') return;
    try {
      final ch = ref.read(reevRuntimeChannelProvider);
      if (!await ch.notificationsPermission()) {
        kv.setItem(notifPromptedKey, '1');
        await ch.requestNotificationsPermission();
      }
    } catch (_) {}
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState s) => _n?.onLifecycle(s);

  BackgroundNotifier _notifier(BuildContext context) =>
      _n ??= BackgroundNotifier(
        channel: ref.read(reevRuntimeChannelProvider),
        text: () => BackgroundNotifyText(
          approvalTitle: context.r.notificationPermissionRequired,
          approvalBody: context.r.notificationTaskWaiting,
          doneTitle: context.r.notificationCompleted,
          doneBody: context.r.notificationCompletedBody,
        ),
      );

  @override
  Widget build(BuildContext context) {
    if (!_active) return widget.child;
    final base = ref.watch(activeComposerBaseProvider);
    if (base != null) {
      ref.listen(notificationsCenterProvider(base.workspace), (_, next) {
        _notifier(context)
            .onPendingApprovals({for (final a in next) a.notification.id});
      });
    }
    return widget.child;
  }
}
