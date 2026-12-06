import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';

import 'history_pane.dart';

/// The commit graph, as a side-pane tab.
///
/// Same controller and same four states as history (failed read, loading,
/// empty, list), but drawn as lanes and columns. The table keeps its column
/// widths and scrolls sideways in a narrow pane instead of squeezing them.
class GraphPane extends StatelessWidget {
  const GraphPane({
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
      // The tab already names the graph, so the pane skips its own header.
      builder: (_, c) => GitGraphPane(controller: c, showHeader: false),
    ),
  );
}
