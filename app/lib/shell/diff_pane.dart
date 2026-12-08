import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'package:reev_screens/reev_screens.dart';

import '../l10n/app_localization.dart';
import 'app_state.dart';
import 'code_theme.dart';
import 'services.dart';
import 'side_pane_drawer.dart';

/// Which diff source a git section is read from.
///
/// The pane's sections are views of the sources git actually serves: an
/// untracked or conflicted file is still a working-tree difference, so it
/// reads from `unstaged`; only staged, branch and last-turn carry a source of
/// their own.
GitChangeSourceId gitSourceForSection(GitChangeSectionId section) =>
    switch (section) {
      GitChangeSectionId.staged => GitChangeSourceId.staged,
      GitChangeSectionId.branch => GitChangeSourceId.branch,
      GitChangeSectionId.lastTurn => GitChangeSourceId.lastTurn,
      GitChangeSectionId.unstaged ||
      GitChangeSectionId.untracked ||
      GitChangeSectionId.conflicted => GitChangeSourceId.unstaged,
    };

/// One file's diff, as a side-pane tab (the original PreviewPane's diff tab).
///
/// It reads through the same [GitService] the git pane reads through and
/// renders through [GitDiffBody], so a file's diff reads the same here and
/// inline in the pane. Loading, binary, truncated and unavailable are that
/// widget's states, not new ones invented here.
class DiffPane extends ConsumerStatefulWidget {
  const DiffPane({
    super.key,
    required this.path,
    required this.changeSource,
    required this.workspacePath,
    required this.service,
    this.onViewCode,
  });

  /// Absolute path of the file, as [GitFileChange.path] carries it.
  final String path;
  final GitChangeSourceId changeSource;
  final String workspacePath;
  final GitService service;

  /// Opens the same file in the code viewer. Null hides the action rather
  /// than showing a button that does nothing.
  final VoidCallback? onViewCode;

  @override
  ConsumerState<DiffPane> createState() => _DiffPaneState();
}

class _DiffPaneState extends ConsumerState<DiffPane> {
  GitDiffResult? _diff;
  bool _loading = true;
  String? _error;

  /// A refresh can land after the tab has moved on (or after a retry);
  /// responses from an older request are dropped rather than shown.
  int _generation = 0;

  @override
  void initState() {
    super.initState();
    _fetch();
  }

  @override
  void didUpdateWidget(DiffPane old) {
    super.didUpdateWidget(old);
    if (old.path != widget.path ||
        old.changeSource != widget.changeSource ||
        old.workspacePath != widget.workspacePath ||
        old.service != widget.service) {
      // A rebuild is already scheduled here, so the fields are set directly.
      _loading = true;
      _error = null;
      _fetch();
    }
  }

  Future<void> _fetch() async {
    final generation = ++_generation;
    try {
      final d = await widget.service.getDiff(
        widget.workspacePath,
        widget.path,
        widget.changeSource,
      );
      if (!mounted || generation != _generation) return;
      setState(() {
        _diff = d;
        _error = null;
        _loading = false;
      });
    } catch (e) {
      if (!mounted || generation != _generation) return;
      setState(() {
        _error = e.toString();
        _loading = false;
      });
    }
  }

  void _reload() {
    setState(() {
      _loading = true;
      _error = null;
    });
    _fetch();
  }

  @override
  Widget build(BuildContext context) {
    // The working tree moving under an open tab re-reads it, the same way the
    // git pane re-pulls on a file-watcher tick.
    ref.listen(workspaceFsTickProvider, (_, _) => _reload());
    final colors = context.colors;
    final t = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 4, 0),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  _fileName(widget.path),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.sm.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              if (widget.onViewCode != null)
                PaneRoundButton(
                  k: 'diffViewCode',
                  icon: Icons.code,
                  label: context.r.codeViewerViewCode,
                  onTap: widget.onViewCode!,
                ),
            ],
          ),
        ),
        Expanded(child: _body(context)),
      ],
    );
  }

  Widget _body(BuildContext context) {
    final strings = GitStrings.of(context);
    final error = _error;
    if (error != null) {
      return ReevEmptyState(
        icon: Icons.error_outline,
        title: strings.t('git.error.title'),
        body: strings.t('git.error.description', {'message': error}),
        action: ReevButton(
          label: ScreensL10n.of(context).screensRetry,
          variant: ReevButtonVariant.secondary,
          onPressed: _reload,
        ),
      );
    }
    return SingleChildScrollView(
      child: GitDiffBody(
        diff: _diff,
        loading: _loading,
        strings: strings,
        // Appearance > Code: the same settings the code viewer follows.
        fontSize: ref.watch(codeFontSizeProvider),
        showLineNumbers: ref.watch(codeShowLineNumbersProvider),
        wrapLongLines: ref.watch(codeWrapLongLinesProvider),
        spanBuilder: codeThemeDiffSpans(activeCodePalette(ref, context)),
      ),
    );
  }

  static String _fileName(String path) {
    final p = path.replaceAll('\\', '/');
    final i = p.lastIndexOf('/');
    return i < 0 ? p : p.substring(i + 1);
  }
}
