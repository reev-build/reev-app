import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'theme.dart';

/// Reference OffPeakCreateTaskCard: this replaces the tool row entirely rather
/// than sitting under it. Moon icon in a 40px rounded square, the task title or
/// "Idle-time task" when the task carries none, a status line, and an outline
/// button to the idle-time tab. With no handler the button is drawn at 50%
/// opacity and does nothing - which is this package's state, since no route to
/// that screen is reachable from here.
class OffPeakTaskCard extends StatelessWidget {
  final String title;
  final String statusLine;
  final String openLabel;
  final VoidCallback? onOpen;
  const OffPeakTaskCard({
    super.key,
    required this.title,
    required this.statusLine,
    required this.openLabel,
    this.onOpen,
  });

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final button = Opacity(
      opacity: onOpen == null ? 0.5 : 1,
      child: ReevButton(
          label: openLabel,
          size: ReevButtonSize.compact,
          onPressed: onOpen),
    );
    Widget headFor(bool narrow) => Row(children: [
      Container(
        width: 40,
        height: 40,
        decoration: BoxDecoration(
            color: c.panel, borderRadius: BorderRadius.circular(12)),
        child: Icon(Icons.bedtime_outlined, size: 20, color: c.subtle),
      ),
      const SizedBox(width: 12),
      Expanded(
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(title,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style:
                  TextStyle(color: c.foreground, fontWeight: FontWeight.w500)),
          const SizedBox(height: 2),
          Text(statusLine,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(color: c.subtle)),
        ]),
      ),
      if (!narrow) ...[const SizedBox(width: 8), button],
    ]);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: ReevFakeGlass(
        borderRadius: BorderRadius.circular(20),
        padding: const EdgeInsets.all(12),
        // Same breakpoint as the automation card: below 480 the button goes
        // under the text so the status line keeps its full width.
        child: LayoutBuilder(builder: (context, box) {
          final narrow = box.maxWidth < 480;
          final head = headFor(narrow);
          if (!narrow) return head;
          return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                head,
                const SizedBox(height: 8),
                Align(
                    alignment: AlignmentDirectional.centerEnd, child: button),
              ]);
        }),
      ),
    );
  }
}
