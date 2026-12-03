import 'dart:async';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../l10n/strings.dart';
import '../model/rows.dart';
import 'bidi.dart';

/// "Thought · a few seconds" row of the old app: round glyph, semibold
/// label, grey duration; tap expands the reasoning text under a left rule.
/// Duration: closed rows read [ReasoningRow.durationMs] (optional, o125),
/// absent -> "a few seconds"; while streaming the label ticks locally from
/// [ReasoningRow.createdAt].
class ThoughtRow extends StatefulWidget {
  const ThoughtRow({super.key, required this.row});
  final ReasoningRow row;
  @override
  State<ThoughtRow> createState() => _ThoughtRowState();
}

class _ThoughtRowState extends State<ThoughtRow> {
  bool _open = false;
  Timer? _tick;

  @override
  void initState() {
    super.initState();
    _sync();
  }

  @override
  void didUpdateWidget(ThoughtRow old) {
    super.didUpdateWidget(old);
    _sync();
  }

  void _sync() {
    final want = widget.row.streaming && widget.row.createdAt != null;
    if (want && _tick == null) {
      _tick = Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) setState(() {});
      });
    } else if (!want) {
      _tick?.cancel();
      _tick = null;
    }
  }

  @override
  void dispose() {
    _tick?.cancel();
    super.dispose();
  }

  String _duration(PaneStrings s) {
    final r = widget.row;
    int? secs;
    if (r.streaming && r.createdAt != null) {
      secs = DateTime.now().difference(r.createdAt!).inSeconds;
    } else if (r.durationMs != null) {
      secs = (r.durationMs! / 1000).round();
    }
    if (secs == null || secs < 1) return s.t('thoughtFewSeconds');
    if (secs == 1) return s.t('thoughtOneSecond');
    return s.t('thoughtSeconds').replaceAll('{n}', '$secs');
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final sub = colors.foregroundSubtle;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Semantics(
        button: true,
        expanded: _open,
        child: InkWell(
          key: const Key('thought-row'),
          onTap: () => setState(() => _open = !_open),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 44),
            child: Row(children: [
              Icon(Icons.psychology_outlined, size: 16, color: sub),
              const SizedBox(width: 8),
              Text(s.t('thought'),
                  style: TextStyle(
                      color: sub, fontSize: 14, fontWeight: FontWeight.w600)),
              const SizedBox(width: 8),
              Flexible(
                child: Text('·  ${_duration(s)}',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(color: sub, fontSize: 14)),
              ),
            ]),
          ),
        ),
      ),
      if (_open && widget.row.text.isNotEmpty)
        Container(
          margin: const EdgeInsetsDirectional.only(start: 8, bottom: 8),
          padding: const EdgeInsetsDirectional.only(start: 12),
          decoration: BoxDecoration(
              border: BorderDirectional(
                  start: BorderSide(color: colors.border, width: 2))),
          child: AutoDirText(widget.row.text,
              style: TextStyle(color: sub, fontSize: 14, height: 1.5)),
        ),
    ]);
  }
}
