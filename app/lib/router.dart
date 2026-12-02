import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import 'l10n/app_localization.dart';
import 'screens/placeholder.dart';
import 'screens/review_screen.dart';
import 'screens/session_screen.dart';
import 'screens/sign_in_screen.dart';
import 'screens/subagents_screen.dart';
import 'screens/settings_screen.dart';
import 'shell/slots.dart';
import 'shell/workspace_shell.dart';

abstract final class Routes {
  static const home = '/';
  static const settings = '/settings';
  static const subagents = '/subagents';
  static const signInChatGpt = '/signin/chatgpt';
  static String review(String turnId, {String? sessionId}) =>
      '/review/$turnId${sessionId == null ? '' : '?sessionId=${Uri.encodeComponent(sessionId)}'}';

  /// Delta-39/40: review the session's latest turn (hub resolves it when
  /// turnId is omitted from host/review/turnSummary).
  static String reviewSession(String sessionId) =>
      '/review?sessionId=${Uri.encodeComponent(sessionId)}';
  static String session(String id) => '/session/$id';
  static String diff(String path) => '/diff/${Uri.encodeComponent(path)}';
}

final rootKey = GlobalKey<NavigatorState>(debugLabel: 'root');

GoRouter buildRouter({String initialLocation = Routes.home}) => GoRouter(
      navigatorKey: rootKey,
      initialLocation: initialLocation,
      routes: [
        ShellRoute(
          builder: (c, s, child) =>
              WorkspaceShell(path: s.uri.path, child: child),
          routes: [
            GoRoute(
              path: Routes.home,
              builder: (c, s) =>
                  ReevSlotsScope.of(c).home?.call(c) ??
                  SlotPlaceholder(c.r.appWorkspace),
            ),
            GoRoute(
              path: Routes.settings,
              builder: (c, s) =>
                  ReevSlotsScope.of(c).settings?.call(c) ??
                  const SettingsScreen(),
            ),
            GoRoute(
              path: '/review/:turnId',
              builder: (c, s) => ReviewScreen(
                  turnId: s.pathParameters['turnId']!,
                  sessionId: s.uri.queryParameters['sessionId']),
            ),
            GoRoute(
              path: '/review',
              builder: (c, s) => ReviewScreen(
                  turnId: null,
                  sessionId: s.uri.queryParameters['sessionId']),
            ),
            GoRoute(
              path: Routes.subagents,
              builder: (c, s) => const SubagentsScreen(),
            ),
            GoRoute(
              path: Routes.signInChatGpt,
              builder: (c, s) => const SignInScreen(),
            ),
            GoRoute(
              path: '/session/:id',
              builder: (c, s) {
                final id = s.pathParameters['id']!;
                return ReevSlotsScope.of(c).session?.call(c, id) ??
                    SessionScreen(sessionId: id);
              },
            ),
            GoRoute(
              path: '/diff/:path',
              builder: (c, s) {
                final p = Uri.decodeComponent(s.pathParameters['path']!);
                return ReevSlotsScope.of(c).diff?.call(c, p) ??
                    SlotPlaceholder(p);
              },
            ),
          ],
        ),
      ],
    );
