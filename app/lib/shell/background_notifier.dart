import 'dart:async';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart'
    show ScaffoldMessenger, SnackBar, SnackBarAction;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' show KvStore, kvStoreProvider;

import 'package:reev_l10n/reev_l10n.dart';

import '../l10n/app_localization.dart';
import '../screens/active_composer_base.dart';
import 'busy_aggregator.dart';
import 'demo.dart' show kReevDemo;
import 'host_services.dart';
import 'host_terminal.dart' show hostEventsProvider, hostConnectionStatesProvider;
import 'notifications_center.dart';
import 'notifications_feed.dart';
import 'pending_approvals.dart';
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

/// The catalog copy for a notification, from the live locale. One function so
/// the Dart-side poster and the Kotlin service's copy can never drift.
BackgroundNotifyText backgroundNotifyText(ReevL10n r) => BackgroundNotifyText(
      approvalTitle: r.notificationPermissionRequired,
      approvalBody: r.notificationTaskWaiting,
      doneTitle: r.notificationCompleted,
      doneBody: r.notificationCompletedBody,
    );

/// Pure policy: posts a system notification for a NEW approval request or a
/// completed task while the app is not in the foreground, and decides when the
/// foreground service may stop. Inputs are pushed in; the channel is injected.
class BackgroundNotifier {
  BackgroundNotifier({
    required this.channel,
    required this.text,
    this.idleStopAfter,
    this.busy,
    this.post = true,
    DateTime Function()? clock,
  }) : _now = clock ?? DateTime.now;

  final ReevRuntimeChannel channel;

  /// False: never post from Dart. The native ReevNotifyListener (service
  /// side) is the single notification path; Dart keeps dedupe state only.
  final bool post;
  BackgroundNotifyText Function() text;

  /// Null disables idle auto-stop (default until a run-busy signal is wired:
  /// stopping the service while a task runs would kill the hub mid-run).
  final Duration? idleStopAfter;
  final DateTime Function() _now;

  /// Any session with control.phase == "running" or a pending interaction.
  /// Required for idle-stop; null means "unknown", which never stops.
  final bool Function()? busy;
  Timer? _idleTimer;

  /// Starts the 1-minute idle check. No-op while [idleStopAfter] or [busy] is
  /// null (idle-stop stays disabled until both are supplied).
  void startIdleTimer() {
    if (idleStopAfter == null || busy == null) return;
    _idleTimer ??= Timer.periodic(const Duration(minutes: 1), (_) {
      unawaited(tickIdle(busy: busy!()));
    });
  }

  void dispose() => _idleTimer?.cancel();

  bool foreground = true;
  final Set<String> _seenApprovals = {};
  final Set<String> _notified = {};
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
    final fresh = ids.difference(_seenApprovals).difference(_notified);
    _seenApprovals
      ..clear()
      ..addAll(ids);
    _notified.removeWhere((i) => !ids.contains(i) && !_eventOnly.contains(i));
    if (foreground || fresh.isEmpty || !post) return;
    _notified.addAll(fresh);
    final t = text();
    // One notification per batch keeps the shade quiet.
    try {
      await channel.notify(ReevNotifyKind.approval,
          id: _nextId++, title: t.approvalTitle, text: t.approvalBody);
    } catch (_) {}
  }

  final Set<String> _eventOnly = {};

  /// `approvalNeeded` hub event (or the JNI notifier callback). Deduped
  /// against the pending-approvals path by interaction id.
  Future<void> onApprovalEvent(String interactionId) async {
    if (interactionId.isEmpty || !_notified.add(interactionId)) return;
    _eventOnly.add(interactionId);
    if (foreground || !post) return;
    final t = text();
    try {
      await channel.notify(ReevNotifyKind.approval,
          id: _nextId++, title: t.approvalTitle, text: t.approvalBody);
    } catch (_) {}
  }

  /// `runCompleted` hub event. Interrupted runs stay silent (the user stopped
  /// them); success and error notify.
  Future<void> onRunCompletedEvent(String phase) async {
    if (phase == 'completedInterrupted') return;
    await onTaskCompleted();
  }

  Future<void> onTaskCompleted() async {
    if (foreground || !post) return;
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

/// Idle-stop default once enabled (Main/integrator): 30 minutes with no
/// running session and no pending interaction. Disabled for now.
const kIdleStopAfter = Duration(minutes: 30);
const kIdleStopEnabled = true;

/// Notification posting is native-only (ReevNotifyListener in the service).
const kDartNotifyPosts = false;

/// Restarts the embedded runtime and reconnects with the fresh {port, token}.
/// Null when the connection is not the embedded hub. Overridden by
/// ReevBootstrap; the ProviderScope there is keyed on uri|token, so a new
/// endpoint rebuilds the whole connected tree (clean reconnect).
final runtimeRestartProvider = Provider<Future<void> Function()?>((_) => null);

const notifPromptedKey = 'reev.notifications.prompted.v1';

/// What the ask returned, recorded under [notifPromptedKey]. The old build wrote `'1'` before
/// asking; any value there still counts as "already asked", so an install that carries the old
/// `'1'` is not asked a second time.
const notifGrantedRecord = 'granted';
const notifDeniedRecord = 'denied';

/// Asks for POST_NOTIFICATIONS at most once, and records what the ask actually returned.
///
/// The record is written after the ask returns, never before it. The old order marked the app as
/// having asked while the dialog was still on screen, so a dismissal, a refusal and a grant all
/// left the same `'1'` behind: nothing downstream could tell them apart, and the app could not
/// tell that it had never been answered at all. An ask that throws records nothing, so the next
/// launch asks again rather than assuming an answer nobody gave.
///
/// Returns the value recorded now, or null when nothing was recorded: already asked, or the
/// permission is already granted - a grant needs no record, because the OS is the record.
Future<String?> promptNotificationsOnce({
  required KvStore kv,
  required ReevRuntimeChannel ch,
}) async {
  if (kv.getItem(notifPromptedKey) != null) return null;
  if (await ch.notificationsPermission()) return null;
  final granted = await ch.requestNotificationsPermission();
  final record = granted ? notifGrantedRecord : notifDeniedRecord;
  kv.setItem(notifPromptedKey, record);
  return record;
}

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
  NotificationsFeed? _feed;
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
    _n?.dispose();
    unawaited(_feed?.dispose());
    if (_active) WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  Future<void> _prompt() async {
    final KvStore? kv = ref.read(kvStoreProvider);
    if (kv == null) return;
    final ch = ref.read(reevRuntimeChannelProvider);
    try {
      final record = await promptNotificationsOnce(kv: kv, ch: ch);
      if (record == notifDeniedRecord) _offerNotificationSettings(ch);
    } catch (_) {}
  }

  /// Android will not show the permission prompt a second time, so a person who
  /// has just tapped no would otherwise never hear about it again. This is the
  /// one moment they are known to be looking at the app: say what is off and
  /// offer the page that turns it on. Dismissing it costs nothing - the settings
  /// row says the same thing for as long as the OS keeps the permission off.
  void _offerNotificationSettings(ReevRuntimeChannel ch) {
    if (!mounted) return;
    final messenger = ScaffoldMessenger.maybeOf(context);
    if (messenger == null) return;
    final r = context.r;
    messenger.showSnackBar(SnackBar(
      content: Text(r.notificationDeniedHint),
      action: SnackBarAction(
        label: r.notificationOpenSettings,
        onPressed: () => unawaited(ch.openNotificationSettings()),
      ),
    ));
  }

  /// Locale the service was last told about, so a rebuild that is not a
  /// locale change does not repeat the call.
  String? _stringsLocale;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _pushNotificationStrings();
  }

  /// The Kotlin service posts notifications while the Flutter engine is
  /// detached, so it cannot read the app's translations: hand it the catalog
  /// copy at startup and again whenever the locale changes. Same four strings
  /// the Dart poster uses, plus the running title, the stop action label and
  /// the three channel names it renames.
  void _pushNotificationStrings() {
    if (!_active) return;
    final locale = Localizations.localeOf(context).toLanguageTag();
    if (_stringsLocale == locale) return;
    _stringsLocale = locale;
    final r = context.r;
    final t = backgroundNotifyText(r);
    unawaited(ref.read(reevRuntimeChannelProvider).setNotificationStrings(
          runningTitle: r.notificationRunningTitle,
          stopLabel: r.notificationStopLabel,
          approvalTitle: t.approvalTitle,
          approvalBody: t.approvalBody,
          doneTitle: t.doneTitle,
          doneBody: t.doneBody,
          channelRun: r.notificationChannelRun,
          channelApproval: r.notificationChannelApproval,
          channelDone: r.notificationChannelDone,
        ));
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState s) {
    _n?.onLifecycle(s);
    // Idle-stopped while backgrounded: the old socket is dead and the port
    // and token change on restart, so restart and reconnect on return.
    if (_n?.takeRestartRequest() ?? false) {
      final restart = ref.read(runtimeRestartProvider);
      if (restart != null) unawaited(restart());
    }
  }

  BackgroundNotifier _notifier(BuildContext context) =>
      _n ??= (BackgroundNotifier(
        channel: ref.read(reevRuntimeChannelProvider),
        idleStopAfter: kIdleStopEnabled ? kIdleStopAfter : null,
        busy: () => ref.read(appBusyProvider),
        post: kDartNotifyPosts,
        text: () => backgroundNotifyText(context.r),
      )..startIdleTimer());

  @override
  Widget build(BuildContext context) {
    if (!_active) return widget.child;
    final rpc = ref.watch(hostRpcProvider);
    if (rpc != null && _feed == null) {
      final n = _notifier(context);
      _feed = NotificationsFeed(
        rpc: rpc,
        events: ref.read(hostEventsProvider),
        connectionStates: ref.read(hostConnectionStatesProvider),
        onApprovalNeeded: (e) {
          n.onApprovalEvent(e.interactionId);
          // The notifications channel is the only place the app is told a request is waiting AND what
          // answers it offered, so it is what feeds the row's Allow and Deny. The ids ride through
          // untouched: resolve_interaction refuses any id that request did not offer.
          ref.read(pendingApprovalsProvider.notifier).upsert(PendingApproval(
                sessionId: e.sessionId,
                interactionId: e.interactionId,
                toolName: e.toolName,
                title: e.title,
                options: e.options,
              ));
        },
        // Answered here, from the notification, or by the request's own timeout: the row goes with it.
        onApprovalResolved: (_, id) =>
            ref.read(pendingApprovalsProvider.notifier).remove(id),
        onRunCompleted: (e) => n.onRunCompletedEvent(e.phase),
      );
      unawaited(_feed!.subscribe());
    }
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
