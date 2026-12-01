import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import 'l10n/app_localization.dart';
import 'screens/placeholder.dart';
import 'screens/session_screen.dart';
import 'screens/settings_screen.dart';
import 'shell/slots.dart';
import 'shell/workspace_shell.dart';

abstract final class Routes {
  static const home = '/';
  static const settings = '/settings';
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
