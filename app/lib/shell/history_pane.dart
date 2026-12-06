import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

/// The controller lifecycle the two git-graph tabs share: one
/// [GitGraphController] for the workspace, first page loaded once, strings
/// kept in step with the locale, disposed with the tab.
class GitGraphTab extends ConsumerStatefulWidget {
  const GitGraphTab({
    super.key,
    required this.workspacePath,
    required this.service,
    required this.builder,
  });

  final String workspacePath;
  final GitService service;
  final Widget Function(BuildContext context, GitGraphController controller)
  builder;

  @override
  ConsumerState<GitGraphTab> createState() => _GitGraphTabState();
}

class _GitGraphTabState extends ConsumerState<GitGraphTab> {
  GitGraphController? _controller;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final c = _controller;
    if (c == null) {
      // Strings and the toast need a context, so the controller is built
      // here rather than in a field initializer.
      _controller = GitGraphController(
        service: widget.service,
        workspacePath: widget.workspacePath,
        strings: GitStrings.of(context),
        toast: (m) => showGitToast(context, m),
      )..loadInitial();
    } else {
      c.strings = GitStrings.of(context);
    }
  }

  @override
  void dispose() {
    _controller?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = _controller;
    if (c == null) return const SizedBox.shrink();
    return widget.builder(context, c);
  }
}

/// The repository's commit history, as a side-pane tab.
///
/// The states are the package's, not new ones: a failed read renders as a
/// destructive notice carrying the service's own message (never as an empty
/// list), loading is a spinner, and an empty history says it is empty.
class HistoryPane extends StatelessWidget {
  const HistoryPane({
    super.key,
    required this.workspacePath,
    required this.service,
  });

  final String workspacePath;
  final GitService service;

  @override
  Widget build(BuildContext context) => ColoredBox(
    color: context.colors.background,
    child: GitGraphTab(
      workspacePath: workspacePath,
      service: service,
      builder: (_, c) => GitHistoryView(controller: c),
    ),
  );
}
