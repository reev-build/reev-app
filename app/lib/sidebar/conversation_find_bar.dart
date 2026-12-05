import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/search_strings.dart';
import 'conversation_find.dart';

/// Find bar for one open conversation: the field, the position counter, next
/// and previous, and one honest note.
///
/// The note is the part that matters. Rows matched inside rendered markdown or
/// a text renderer this app does not own are marked as a whole row rather than
/// highlighted in place, and when folding means the offsets no longer point at
/// the typed text there is no mark at all. Saying that once, plainly, is better
/// than a highlight that lands in the wrong place or a silent nothing.
class ConversationFindBar extends StatefulWidget {
  const ConversationFindBar({
    super.key,
    required this.controller,
    required this.onClose,
  });

  final ConversationFindController controller;
  final VoidCallback onClose;

  @override
  State<ConversationFindBar> createState() => _ConversationFindBarState();
}

class _ConversationFindBarState extends State<ConversationFindBar> {
  final _field = TextEditingController();

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onChanged);
  }

  @override
  void dispose() {
    widget.controller.removeListener(_onChanged);
    _field.dispose();
    super.dispose();
  }

  void _onChanged() {
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final s = SearchStrings.of(context);
    final c = widget.controller;
    final colors = context.colors;
    final subtle = context.typography.sm.copyWith(color: colors.foregroundSubtle);
    final total = c.matches.length;
    final position = total == 0 ? 0 : c.activeIndex + 1;
    final counter = total == 0
        ? ''
        : c.truncated
            ? '$position/$total+'
            : '$position/$total';
    return Container(
      padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 12, 8),
      decoration: BoxDecoration(
        color: colors.background,
        border: Border(bottom: BorderSide(color: colors.foreground.withValues(alpha: 0.08))),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(
                child: ReevTextField(
                  key: const ValueKey('find.input'),
                  controller: _field,
                  hint: s.findPlaceholder,
                  onChanged: c.updateQuery,
                ),
              ),
              if (counter.isNotEmpty) ...[
                const SizedBox(width: 8),
                Text(counter, style: subtle),
              ],
              TextButton(
                key: const ValueKey('find.previous'),
                onPressed: total == 0 ? null : c.previous,
                child: Text(s.findPrevious),
              ),
              TextButton(
                key: const ValueKey('find.next'),
                onPressed: total == 0 ? null : c.next,
                child: Text(s.findNext),
              ),
              TextButton(
                key: const ValueKey('find.close'),
                onPressed: widget.onClose,
                child: Text(s.findClose),
              ),
            ],
          ),
          if (c.searching)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: 2),
              child: Text(s.searching, style: subtle),
            ),
          if (c.noResults)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: 2),
              child: Text(s.findNoResults, style: subtle),
            ),
          if (c.failed)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: 2),
              child: Text(s.unavailableFailed, style: subtle),
            ),
          if (total > 0)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: 2),
              child: Text(s.findNotInPlace, style: subtle),
            ),
        ],
      ),
    );
  }
}
