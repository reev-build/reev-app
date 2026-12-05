import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:reev_state/reev_state.dart';

import '../router.dart';
import '../screens/active_composer_base.dart';
import 'app_state.dart';
import 'services.dart' show draftSessionProvider;

/// Android launcher quick actions (static shortcuts, app/src/main/res/xml/
/// shortcuts.xml).
///
/// Each shortcut launches MainActivity with the extra `reev.action`; the value
/// is one of [ShortcutAction] below. They map onto routes and behaviour the app
/// already has: no deep links, no second navigation system. The Kotlin side is
/// ai.reev.runtime.ReevShortcutPlugin (MethodChannel `reev/shortcuts`).
abstract final class ShortcutAction {
  /// Home composer with a cleared draft (the header "new task" behaviour).
  static const newTask = 'new_task';

  /// The session last opened in the app (route /session/<id>).
  static const lastTask = 'last_session';

  /// Pending permission/input requests (route /notifications).
  static const approvals = 'approvals';
}

/// kv key of the session last opened; the "last task" shortcut resumes it.
const lastSessionKey = 'reev.shortcut.lastSession.v1';

/// An action that arrived before the shell was ready to act on it.
///
/// A shortcut launch is usually a cold start, so the intent is read while the
/// hub is still listing workspaces; and a runtime restart re-keys the provider
/// scope, disposing the host that read it. Holding the action here (one slot)
/// keeps it across both.
String? _pendingShortcut;

/// Dart side of ReevShortcutPlugin.
class ReevShortcutChannel {
  const ReevShortcutChannel([this.ch = const MethodChannel('reev/shortcuts')]);

  final MethodChannel ch;

  /// The action this launch was started with, or null when it was an ordinary
  /// launcher tap. The native side consumes it, so this reads true once.
  /// Missing plugin (tests, desktop) and platform errors read as "no action".
  Future<String?> takePending() async {
    try {
      return await ch.invokeMethod<String>('takePendingAction');
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  /// Warm start: the system delivered a new intent to the live activity.
  void listen(void Function(String action) onAction) {
    ch.setMethodCallHandler((call) async {
      final a = call.arguments;
      if (call.method == 'action' && a is String && a.isNotEmpty) onAction(a);
      return null;
    });
  }

  void stopListening() => ch.setMethodCallHandler(null);
}

final reevShortcutChannelProvider =
    Provider<ReevShortcutChannel>((_) => const ReevShortcutChannel());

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

/// Applies launcher shortcut actions to [router].
///
/// Mounted above MaterialApp.router (it navigates the GoRouter instance
/// directly, so it needs no BuildContext). Actions are held until the shell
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

  @override
  void initState() {
    super.initState();
    _channel = ref.read(reevShortcutChannelProvider);
    _channel.listen(_hold);
    widget.router.routerDelegate.addListener(_rememberSession);
    // Cold launch: read the launch intent after the first frame, so the
    // router's first location is already in place.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _takePending();
      _flush();
    });
  }

  @override
  void dispose() {
    widget.router.routerDelegate.removeListener(_rememberSession);
    _channel.stopListening();
    super.dispose();
  }

  Future<void> _takePending() async {
    final action = await _channel.takePending();
    if (action != null && mounted) _hold(action);
  }

  /// Remembers the action and applies it as soon as the shell is ready.
  void _hold(String action) {
    _pendingShortcut = action;
    _flush();
  }

  /// Unknown actions (a shortcut from a newer build) are dropped: the app just
  /// opens where it was.
  void _flush() {
    final action = _pendingShortcut;
    if (action == null || !mounted) return;
    if (ref.read(activeComposerBaseProvider) == null) return;
    _pendingShortcut = null;
    if (action == ShortcutAction.newTask) {
      startNewTask(ref, widget.router);
    } else if (action == ShortcutAction.lastTask) {
      _openLastTask();
    } else if (action == ShortcutAction.approvals) {
      _open(Routes.notifications);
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

  @override
  Widget build(BuildContext context) {
    // The workspace list arrives after the first frame (and again after a
    // runtime restart): apply a held shortcut the moment it does.
    ref.listen(activeComposerBaseProvider, (_, next) {
      if (next != null) _flush();
    });
    return widget.child;
  }
}
