import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_session_pane/reev_session_pane.dart' show AutomationsScreen;
import 'package:reev_settings/reev_settings.dart' show SettingsSectionId;

import 'l10n/app_localization.dart';
import 'page_transitions.dart';
import 'screens/placeholder.dart';
import 'screens/active_composer_base.dart';
import 'screens/diff_screen.dart';
import 'screens/marketplace_screen.dart';
import 'screens/review_screen.dart';
import 'screens/session_screen.dart';
import 'screens/sign_in_screen.dart';
import 'screens/subagents_screen.dart';
import 'screens/settings_screen.dart';
import 'shell/host_services.dart' show hostRpcProvider;
import 'shell/marketplace_hub.dart'
    show HubAutomationsSource, runDurationLabel, runTimeLabel;
import 'shell/saved_workflows_section.dart';
import 'shell/notifications_center.dart';
import 'shell/slots.dart';
import 'shell/workspace_shell.dart';

abstract final class Routes {
  static const home = '/';
  static const settings = '/settings';
  static const settingsModels = '/settings?section=models';
  static const settingsArchives = '/settings?section=archives';
  static const subagents = '/subagents';
  static const settingsAutomations = '/settings?section=automations';
  static const settingsPlugins = '/settings?section=plugins';
  static const marketplace = '/marketplace';
  static const automations = '/automations';
  static const signInChatGpt = '/signin/chatgpt';
  static const notifications = '/notifications';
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
            slideRoute(
              path: Routes.home,
              builder: (c, s) =>
                  ReevSlotsScope.of(c).home?.call(c) ??
                  SlotPlaceholder(c.r.appWorkspace),
            ),
            slideRoute(
              path: Routes.settings,
              builder: (c, s) =>
                  ReevSlotsScope.of(c).settings?.call(c) ??
                  SettingsScreen(
                    initialSection: s.uri.queryParameters['section'] == 'models'
                        ? SettingsSectionId.modelProvider
                        : SettingsSectionId.parse(
                            s.uri.queryParameters['section']),
                  ),
            ),
            slideRoute(
              path: '/review/:turnId',
              builder: (c, s) => ReviewScreen(
                  turnId: s.pathParameters['turnId']!,
                  sessionId: s.uri.queryParameters['sessionId']),
            ),
            slideRoute(
              path: '/review',
              builder: (c, s) => ReviewScreen(
                  turnId: null,
                  sessionId: s.uri.queryParameters['sessionId']),
            ),
            slideRoute(
              path: Routes.notifications,
              builder: (c, s) {
                final base = ProviderScope.containerOf(c)
                    .read(activeComposerBaseProvider);
                final ws = base?.workspace;
                if (ws == null) return const SlotPlaceholder('notifications');
                return NotificationsScreen(workspace: ws);
              },
            ),
            slideRoute(
              path: Routes.marketplace,
              builder: (c, s) => const MarketplaceScreen(),
            ),
            slideRoute(
              path: Routes.automations,
              builder: (c, s) {
                final cont = ProviderScope.containerOf(c);
                // A workflow archive is read per workspace path, so with no workspace open there
                // is nothing to list and the tab is not offered: the same null the notifications
                // route below treats as a placeholder.
                final ws = cont.read(activeComposerBaseProvider)?.workspace;
                return AutomationsScreen(
                  source: HubAutomationsSource(
                    () => cont.read(hostRpcProvider),
                    () => cont.read(activeComposerBaseProvider)?.workspace.path,
                    // The run history's time in the screen's own language: an Arabic row
                    // with a left-to-right ISO stamp in it is the defect this replaces.
                    formatRunTime: (at) => runTimeLabel(at,
                        locale: Localizations.localeOf(c).languageCode),
                    // Same l10n, same place: the duration's unit words are the app's
                    // own workflows.hub.time.duration ids, not a second lookup.
                    formatRunDuration: (ms) => runDurationLabel(ms, l10n: c.r),
                  ),
                  workflowsTab:
                      ws == null ? null : SavedWorkflowsSection(workspace: ws),
                  workflowsTabLabel: ws == null ? null : c.r.workflowsHubSectionTitle,
                );
              },
            ),
            slideRoute(
              path: Routes.subagents,
              builder: (c, s) => const SubagentsScreen(),
            ),
            slideRoute(
              path: Routes.signInChatGpt,
              builder: (c, s) => const SignInScreen(),
            ),
            slideRoute(
              path: '/session/:id',
              builder: (c, s) {
                final id = s.pathParameters['id']!;
                // Keyed by session: without the key the same State is reused
                // when the route goes from one chat to another, its controller
                // (built in initState) stays on the session it started with,
                // and the screen keeps drawing that transcript - the tapped
                // chat subscribes but is never shown (device report 22:07
                // Dec 5). app/test/session_switch_test.dart pins it.
                return ReevSlotsScope.of(c).session?.call(c, id) ??
                    SessionScreen(key: ValueKey(id), sessionId: id);
              },
            ),
            slideRoute(
              path: '/diff/:path',
              builder: (c, s) {
                final p = Uri.decodeComponent(s.pathParameters['path']!);
                return ReevSlotsScope.of(c).diff?.call(c, p) ??
                    DiffScreen(path: p);
              },
            ),
          ],
        ),
      ],
    );
