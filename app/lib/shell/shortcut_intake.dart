import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:reev_state/reev_state.dart';

import '../router.dart';
import '../screens/active_composer_base.dart';
import '../sidebar/sidebar.dart' show sanitizeSessionTitle;
import 'app_state.dart';
import 'services.dart' show draftSessionProvider;

/// Android launcher quick actions.
///
/// Two kinds, one channel (`reev/shortcuts`, Kotlin:
/// ai.reev.runtime.ReevShortcutPlugin):
///   - static shortcuts in app/src/main/res/xml/shortcuts.xml, launched with
///     the extra `reev.action` = one of [ShortcutAction];
///   - dynamic shortcuts for the recent tasks, pushed from here
///     ([ReevShortcutChannel.setRecentTasks]) and launched with
///     `reev.action=open_session` plus `reev.session=<id>`.
///
/// Everything maps onto routes and behaviour the app already has: no deep
/// links, no second navigation system.
abstract final class ShortcutAction {
  /// Home composer with a cleared draft (the header "new task" behaviour).
  static const newTask = 'new_task';

  /// The session last opened in the app (route /session/<id>).
  static const lastTask = 'last_session';

  /// Pending permission/input requests (route /notifications).
  static const approvals = 'approvals';

  /// One named task, from a dynamic shortcut.
  static const openSession = 'open_session';
}

/// kv key of the session last opened; the "last task" shortcut resumes it.
const lastSessionKey = 'reev.shortcut.lastSession.v1';

/// How many recent tasks the launcher offers. The three static shortcuts plus
/// these fit the five a launcher shows; dynamic shortcuts rank above static, so
/// the top of the list is the work the user was just in.
const kRecentShortcutCount = 2;

/// One launcher request: which action, and the task it names (dynamic
/// shortcuts only).
class ShortcutRequest {
  const ShortcutRequest(this.action, {this.sessionId});

  final String action;
  final String? sessionId;

  /// Native sends {action, session?}; a bare string is accepted too, so an
  /// older native side cannot break the intake.
  static ShortcutRequest? parse(Object? raw) {
    if (raw is String) return raw.isEmpty ? null : ShortcutRequest(raw);
    if (raw is Map) {
      final a = raw['action'];
      if (a is! String || a.isEmpty) return null;
      return ShortcutRequest(a, sessionId: _safeSessionId(raw['session']));
    }
    return null;
  }
}

/// Session ids are the only part of a launcher Intent that reaches a route
/// path (`/session/<id>`), and this activity is exported: any app on the
/// device can send the extra. Same rule as the reference shell
/// (NodeRuntimeSupervisor.isSafeSessionId): [A-Za-z0-9._-], 1..128 chars.
/// Anything else is dropped, so a bad extra opens nothing rather than a
/// mangled route.
String? _safeSessionId(Object? value) {
  if (value is! String || value.isEmpty || value.length > 128) return null;
  for (final c in value.codeUnits) {
    final digit = c >= 0x30 && c <= 0x39;
    final upper = c >= 0x41 && c <= 0x5A;
    final lower = c >= 0x61 && c <= 0x7A;
    if (!digit && !upper && !lower && c != 0x2D && c != 0x5F && c != 0x2E) {
      return null;
    }
  }
  return value;
}

/// A task the launcher can jump to.
class RecentTask {
  const RecentTask(this.id, this.title);
  final String id;
  final String title;
}

/// Dart side of ReevShortcutPlugin.
class ReevShortcutChannel {
  const ReevShortcutChannel([this.ch = const MethodChannel('reev/shortcuts')]);

  final MethodChannel ch;

  /// The request this launch was started with, or null when it was an ordinary
  /// launcher tap. The native side consumes it, so this reads true once.
  /// Missing plugin (tests, desktop) and platform errors read as "no request".
  Future<ShortcutRequest?> takePending() async {
    try {
      return ShortcutRequest.parse(
          await ch.invokeMethod<Object?>('takePendingAction'));
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  /// Warm start: the system delivered a new intent to the live activity.
  void listen(void Function(ShortcutRequest request) onAction) {
    ch.setMethodCallHandler((call) async {
      if (call.method != 'action') return null;
      final r = ShortcutRequest.parse(call.arguments);
      if (r != null) onAction(r);
      return null;
    });
  }

  void stopListening() => ch.setMethodCallHandler(null);

  /// Replaces the dynamic launcher shortcuts with [tasks]. Failures are not
  /// worth surfacing: a rate-limited push keeps the previous set.
  Future<void> setRecentTasks(List<RecentTask> tasks) async {
    try {
      await ch.invokeMethod<void>('setRecentTasks', {
        'tasks': [
          for (final t in tasks) {'id': t.id, 'title': t.title},
        ],
      });
    } on MissingPluginException {
      // Tests and desktop: no launcher to fill.
    } on PlatformException {
      // Rate limited: the previous set stays.
    }
  }
}

final reevShortcutChannelProvider =
    Provider<ReevShortcutChannel>((_) => const ReevShortcutChannel());

/// The tasks the launcher offers: the most recent sessions of the active
/// workspace, newest activity first (the sessions index order).
///
/// Null means "not known yet" (no workspace, or the index is still connecting
/// or in error): the launcher set is then left alone rather than cleared, so a
/// cold start without a hub does not wipe the user's shortcuts.
final recentTasksProvider = Provider<List<RecentTask>?>((ref) {
  final base = ref.watch(activeComposerBaseProvider);
  if (base == null) return null;
  final idx = ref.watch(sessionsIndexProvider(base.workspace));
  if (idx.status == SessionsIndexStatus.connecting ||
      idx.status == SessionsIndexStatus.error) {
    return null;
  }
  final out = <RecentTask>[];
  for (final s in idx.ordered) {
    if (s['archived'] == true) continue;
    final id = '${s['sessionId'] ?? ''}';
    if (id.isEmpty) continue;
    final title = sanitizeSessionTitle('${s['title'] ?? ''}');
    out.add(RecentTask(id, title.isEmpty ? 'Task' : title));
    if (out.length == kRecentShortcutCount) break;
  }
  return out;
});

/// An action that arrived before the shell was ready to act on it.
///
/// A shortcut launch is usually a cold start, so the intent is read while the
/// hub is still listing workspaces; and a runtime restart re-keys the provider
/// scope, disposing the host that read it. Holding the request here (one slot)
/// keeps it across both.
ShortcutRequest? _pendingShortcut;

/// Clears the home draft and re-keys the home composer, then goes home: the
/// header "new task" behaviour (WorkspaceShell onNewTask, SessionScreen
/// onNewTask). Shared here so a shortcut lands on the state a tap lands on.
void startNewTask(WidgetRef ref, GoRouter router) {
  ref.read(chromeProvider.notifier).closeOverlays();
  final base = ref.read(activeComposerBaseProvider);
  if (base != null) {
    ref
        .read(composerDraftProvider(base.scope).notifier)
        .update((d) => ComposerDraft(
              text: '',
              projectId: d.projectId,
              taskGroupId: d.taskGroupId,
              mode: d.mode,
              planEnabled: d.planEnabled,
              modelSelection: d.modelSelection,
            ));
    ref.invalidate(draftSessionProvider);
    ref.read(homeDraftResetProvider.notifier).state++;
  }
  router.go(Routes.home);
}

/// Applies launcher shortcut requests to [router], and keeps the dynamic
/// shortcuts in step with the sessions index.
///
/// Mounted above MaterialApp.router (it navigates the GoRouter instance
/// directly, so it needs no BuildContext). Requests are held until the shell
/// has a composer base: every target (home draft, /session/<id>,
/// /notifications) is built from the active workspace, and a route entered
/// before that exists would render as a placeholder and stay there.
class ShortcutHost extends ConsumerStatefulWidget {
  const ShortcutHost({super.key, required this.router, required this.child});

  final GoRouter router;
  final Widget child;

  @override
  ConsumerState<ShortcutHost> createState() => _ShortcutHostState();
}

class _ShortcutHostState extends ConsumerState<ShortcutHost> {
  late final ReevShortcutChannel _channel;

  /// Last session id written, so re-entering the same session does not rewrite
  /// the kv file on every route change.
  String? _remembered;

  /// Ids of the last dynamic shortcut set pushed, so an unchanged index does
  /// not re-push (the platform rate-limits it).
  String? _pushed;

  @override
  void initState() {
    super.initState();
    _channel = ref.read(reevShortcutChannelProvider);
    _channel.listen(_hold);
    widget.router.routerDelegate.addListener(_rememberSession);
    // Cold launch: read the launch intent after the first frame, so the
    // router's first location is already in place.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _takePending();
      _flush();
      _pushRecents(ref.read(recentTasksProvider));
    });
  }

  @override
  void dispose() {
    widget.router.routerDelegate.removeListener(_rememberSession);
    _channel.stopListening();
    super.dispose();
  }

  Future<void> _takePending() async {
    final request = await _channel.takePending();
    if (request != null && mounted) _hold(request);
  }

  /// Remembers the request and applies it as soon as the shell is ready.
  void _hold(ShortcutRequest request) {
    _pendingShortcut = request;
    _flush();
  }

  /// Unknown actions (a shortcut from a newer build) are dropped: the app just
  /// opens where it was.
  void _flush() {
    final request = _pendingShortcut;
    if (request == null || !mounted) return;
    if (ref.read(activeComposerBaseProvider) == null) return;
    _pendingShortcut = null;
    final action = request.action;
    if (action == ShortcutAction.newTask) {
      startNewTask(ref, widget.router);
    } else if (action == ShortcutAction.lastTask) {
      _openLastTask();
    } else if (action == ShortcutAction.approvals) {
      _open(Routes.notifications);
    } else if (action == ShortcutAction.openSession) {
      final id = request.sessionId;
      if (id != null) _open(Routes.session(id));
    }
  }

  /// Pushes a screen over whatever is showing, the way home opens a task after
  /// its first send: back returns to the app instead of leaving it.
  void _open(String location) {
    final here = widget.router.routerDelegate.currentConfiguration.uri.path;
    if (here == location) return;
    widget.router.push(location);
  }

  /// Last opened session, else home: a first run has nothing to resume, and
  /// home is the composer, the closest honest landing.
  void _openLastTask() {
    final id = ref.read(kvStoreProvider)?.getItem(lastSessionKey);
    if (id == null || id.isEmpty) {
      widget.router.go(Routes.home);
    } else {
      _open(Routes.session(id));
    }
  }

  /// Remembers the session on screen so "last task" can resume it.
  void _rememberSession() {
    final path = widget.router.routerDelegate.currentConfiguration.uri.path;
    if (!path.startsWith('/session/')) return;
    final id = path.substring('/session/'.length);
    if (id.isEmpty || id == _remembered) return;
    _remembered = id;
    ref.read(kvStoreProvider)?.setItem(lastSessionKey, id);
  }

  /// Keeps the launcher's recent-task shortcuts equal to [tasks]; a null list
  /// (index not known yet) leaves whatever the launcher already has.
  void _pushRecents(List<RecentTask>? tasks) {
    if (tasks == null) return;
    final key = tasks.map((t) => t.id).join(',');
    if (key == _pushed) return;
    _pushed = key;
    unawaited(_channel.setRecentTasks(tasks));
  }

  @override
  Widget build(BuildContext context) {
    // The workspace list arrives after the first frame (and again after a
    // runtime restart): apply a held shortcut the moment it does.
    ref.listen(activeComposerBaseProvider, (_, next) {
      if (next != null) _flush();
    });
    // Recent tasks follow the sessions index (new task, new activity, archive).
    ref.listen(recentTasksProvider, (_, next) => _pushRecents(next));
    return widget.child;
  }
}
