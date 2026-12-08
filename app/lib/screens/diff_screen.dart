import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'package:reev_screens/reev_screens.dart';

import '../l10n/app_localization.dart';
import '../router.dart' show Routes;
import 'git_screen.dart' show UnimplementedGitService;
import '../shell/diff_pane.dart';
import '../shell/side_pane_tabs.dart';

/// `/diff/:path`: one file's diff as a route of its own.
///
/// It mounts the same [DiffPane] the side-pane tab mounts, over the same
/// [gitServiceProvider], so a diff link reads exactly as the tab does instead
/// of falling through to a placeholder.
///
/// A link carries a path and nothing else, so the source is the working tree
/// (unstaged): the difference a file has when nobody has said otherwise. The
/// pane's own source menu is what stages, branches or last-turn reading is for.
class DiffScreen extends ConsumerWidget {
  const DiffScreen({super.key, required this.path});

  /// Absolute path of the file, as [GitFileChange.path] carries it.
  final String path;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ws = ref.watch(activeWorkspacePathProvider);
    return Scaffold(
      backgroundColor: context.colors.background,
      appBar: AppBar(
        title: Text(context.r.diffTitle),
        // A diff link can land as the app's first screen (bootstrap's demo
        // route does exactly that), where there is nothing to pop back to.
        // Without this the only way out is the system back button, which
        // leaves the app.
        leading: Navigator.of(context).canPop()
            ? null
            : IconButton(
                icon: const Icon(Icons.close),
                tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
                onPressed: () => context.go(Routes.home),
              ),
      ),
      body: SafeArea(
        child: ws == null
            ? Center(
                child: Padding(
                  padding: const EdgeInsets.all(24),
                  child: Text(
                    ScreensL10n.of(context).sidePaneNoWorkspace,
                    textAlign: TextAlign.center,
                    style: context.typography.sm
                        .copyWith(color: context.colors.foregroundSubtle),
                  ),
                ),
              )
            : DiffPane(
                path: path,
                changeSource: GitChangeSourceId.unstaged,
                workspacePath: ws,
                service: ref.watch(gitServiceProvider) ??
                    const UnimplementedGitService(),
              ),
      ),
    );
  }
}
