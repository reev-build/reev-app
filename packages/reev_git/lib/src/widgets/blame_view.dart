import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../blame.dart';
import '../strings.dart';
import 'common.dart';

/// Blame for one file, grouped by commit. Each group has a 44 px header
/// (hash, author, time, subject) that opens the commit; code rows are at least
/// [lineHeight] tall and wrap when a line is longer than the pane, and are
/// always LTR. A color bar per commit marks the run.
class GitBlameView extends StatelessWidget {
  const GitBlameView({
    super.key,
    required this.controller,
    required this.strings,
    this.onOpenCommit,
    this.lineHeight = 20,
  });
  final GitBlameController controller;
  final GitStrings strings;
  final void Function(String hash)? onOpenCommit;
  final double lineHeight;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final colors = context.colors;
        final t = context.typography;
        if (controller.loading) {
          return const Center(child: CircularProgressIndicator());
        }
        if (controller.errorMessage != null) {
          return Padding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
            child: Text(
              controller.errorMessage!,
              style: t.base.copyWith(
                color: reevLegibleOn(
                  colors.destructive,
                  colors.surface,
                  colors.foreground,
                ),
              ),
            ),
          );
        }
        if (controller.groups.isEmpty) {
          return Center(
            child: Text(
              strings.t('git.blame.empty'),
              style: t.base.copyWith(color: colors.foregroundSubtle),
            ),
          );
        }
        final groups = controller.groups;
        return ListView.builder(
          itemCount: groups.length + (controller.truncated ? 1 : 0),
          itemBuilder: (context, i) {
            if (i == groups.length) {
              return Padding(
                padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
                child: Text(
                  strings.t('git.blame.truncated', {
                    'n': strings.number(controller.maxLines),
                  }),
                  style: t.sm.copyWith(color: colors.foregroundSubtle),
                ),
              );
            }
            return _Group(
              g: groups[i],
              strings: strings,
              lineHeight: lineHeight,
              onOpen: onOpenCommit,
            );
          },
        );
      },
    );
  }
}

Color _barColor(BuildContext context, String hash) {
  final h = hash.codeUnits.fold<int>(7, (a, c) => (a * 31 + c) & 0xFFFF);
  return HSLColor.fromAHSL(1, (h % 360).toDouble(), 0.5, 0.5).toColor();
}

class _Group extends StatelessWidget {
  const _Group({
    required this.g,
    required this.strings,
    required this.lineHeight,
    required this.onOpen,
  });
  final GitBlameGroup g;
  final GitStrings strings;
  final double lineHeight;
  final void Function(String hash)? onOpen;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final short = g.hash.length > 7 ? g.hash.substring(0, 7) : g.hash;
    final bar = g.uncommitted
        ? colors.foregroundSubtlest
        : _barColor(context, g.hash);
    final title = g.uncommitted
        ? strings.t('git.blame.uncommitted')
        : [short, g.author].where((e) => e.isNotEmpty).join('  ');
    final sub = [
      if (g.authoredAtMs != null) strings.commitTime(g.authoredAtMs),
      if (g.summary.isNotEmpty) g.summary,
    ].join('  ');
    final canOpen = onOpen != null && !g.uncommitted;
    final header = Container(
      constraints: const BoxConstraints(minHeight: 44),
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s3,
        vertical: ReevSpacing.s1,
      ),
      decoration: BoxDecoration(
        color: colors.surface,
        border: BorderDirectional(start: BorderSide(color: bar, width: 3)),
      ),
      child: g.continued
          ? Align(
              alignment: AlignmentDirectional.centerStart,
              child: GitCode(
                '$short  …',
                mono: true,
                style: t.sm.copyWith(color: colors.foregroundSubtle),
              ),
            )
          : Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                GitCode(
                  title,
                  mono: true,
                  style: t.sm.copyWith(fontWeight: FontWeight.w600),
                ),
                if (sub.isNotEmpty)
                  GitBidiText(
                    sub,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.sm.copyWith(color: colors.foregroundSubtle),
                  ),
              ],
            ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (canOpen)
          Semantics(
            button: true,
            label: strings.t('git.blame.openCommit', {'hash': short}),
            excludeSemantics: true,
            child: ReevFocusRing(
              child: InkWell(onTap: () => onOpen!(g.hash), child: header),
            ),
          )
        else
          header,
        Directionality(
          textDirection: TextDirection.ltr,
          child: Column(
            children: [
              for (var i = 0; i < g.lines.length; i++)
                Container(
                  // A code line wraps rather than clipping at the pane edge:
                  // the same file in the code tab wraps, and a line that is
                  // silently cut cannot be told apart from the line's end. The
                  // commit bar is the row's start border, so it follows the
                  // row's height instead of a fixed one.
                  constraints: BoxConstraints(minHeight: lineHeight),
                  decoration: BoxDecoration(
                    border: BorderDirectional(
                      start: BorderSide(color: bar, width: 3),
                    ),
                  ),
                  child: IntrinsicHeight(
                    child: Row(
                      // The content centres in a row that grew to fit a wrapped
                      // line; the number does not. Each number belongs to its
                      // own commit, so a number floating beside the middle of a
                      // four-line block would misattribute which commit wrote
                      // which line, and the gutter has to stay a column of
                      // numbers aligned to line starts.
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        SizedBox(
                          width: 44,
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              Padding(
                                padding: const EdgeInsetsDirectional.only(
                                  end: ReevSpacing.s2,
                                ),
                                child: Text(
                                  '${g.startLine + i}',
                                  textAlign: TextAlign.end,
                                  style: t.monoBase.copyWith(
                                    color: colors.foregroundSubtlest,
                                  ),
                                ),
                              ),
                            ],
                          ),
                        ),
                        Expanded(
                          child: Align(
                            alignment: AlignmentDirectional.centerStart,
                            child: Text(
                              g.lines[i],
                              style: t.monoBase.copyWith(
                                color: colors.foreground,
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }
}
