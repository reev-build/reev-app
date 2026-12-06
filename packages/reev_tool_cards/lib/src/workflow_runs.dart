import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'theme.dart';

/// One row of the ListWorkflowRuns display payload
/// (reev-services conversation_share/tool_display.rs:517-536): runId, label,
/// labelSource, status, stopReason, ownedByThisSession, possiblyInterrupted,
/// createdAt, updatedAt, spentTokens.
class WorkflowRunRow {
  final String runId, label, status;
  final String? stopReason;
  final bool ownedByThisSession, possiblyInterrupted;
  final int updatedAt, spentTokens;
  const WorkflowRunRow({
    required this.runId,
    required this.label,
    required this.status,
    this.stopReason,
    this.ownedByThisSession = false,
    this.possiblyInterrupted = false,
    this.updatedAt = 0,
    this.spentTokens = 0,
  });
}

String? _str(Object? v) =>
    v is String && v.trim().isNotEmpty ? v.trim() : null;

int _int(Object? v) => v is num ? v.toInt() : 0;

/// Reads the `runs` array out of a display payload. Returns null when the row
/// carries no display at all, which is the caller's signal to fall back to the
/// raw output rather than draw an empty list.
List<WorkflowRunRow>? parseWorkflowRuns(Object? displayRaw) {
  if (displayRaw is! Map) return null;
  final raw = displayRaw['runs'];
  if (raw is! List) return null;
  return [
    for (final r in raw)
      if (r is Map)
        WorkflowRunRow(
          runId: _str(r['runId']) ?? '',
          label: _str(r['label']) ?? '',
          status: _str(r['status']) ?? '',
          stopReason: _str(r['stopReason']),
          ownedByThisSession: r['ownedByThisSession'] == true,
          possiblyInterrupted: r['possiblyInterrupted'] == true,
          updatedAt: _int(r['updatedAt']),
          spentTokens: _int(r['spentTokens']),
        ),
  ];
}

/// Local HH:MM for today, the ISO date when the run is older: a run from
/// last week showing "23:26" hides which day it happened.
/// [formatTime] is the localized clock for a same-day run. Pass one and the
/// row reads like every other time in the app; leave it out and the pure
/// function keeps a fixed 24h shape for tests.
String formatRunTime(int ms, {DateTime? now, String Function(DateTime)? formatTime}) {
  if (ms <= 0) return '';
  final t = DateTime.fromMillisecondsSinceEpoch(ms).toLocal();
  final n = now ?? DateTime.now();
  final sameDay = t.year == n.year && t.month == n.month && t.day == n.day;
  final hhmm =
      '${t.hour.toString().padLeft(2, '0')}:${t.minute.toString().padLeft(2, '0')}';
  // A bare HH:mm with no date is a time the user reads, not a log line, so it
  // takes the localized 12-hour form. The date-bearing branch below stays ISO:
  // there the date is the point and the shape should not move.
  if (sameDay) return formatTime == null ? hhmm : formatTime(t);
  return '${t.year}-${t.month.toString().padLeft(2, '0')}-${t.day.toString().padLeft(2, '0')} $hhmm';
}

String formatTokens(int n) {
  final s = n.toString();
  final b = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    if (i > 0 && (s.length - i) % 3 == 0) b.write(',');
    b.write(s[i]);
  }
  return b.toString();
}

/// One line per run: 6px status dot, status word, stop reason when there is
/// one, the run label in mono with the run id as its tooltip, a bordered
/// "this session" chip, a warning "possibly interrupted", then the mono
/// timestamp and token count. A trailing note row carries the truncation line.
///
/// Rows are pre-formatted by the builder as
/// [colourKey, status, stopReason, label, runId, chip, warn, tail] so this
/// widget holds no localization.
class WorkflowRunsBody extends StatelessWidget {
  final List<List<String>> rows;
  const WorkflowRunsBody({super.key, required this.rows});

  Color _dot(ToolCardColors c, String key) => switch (key) {
        'progress' => c.progress,
        'success' => c.success,
        'destructive' => c.destructive,
        'warning' => c.warning,
        _ => c.subtlest,
      };

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final mono = TextStyle(
        color: c.subtle,
        fontSize: 12,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    return Padding(
      padding: const EdgeInsetsDirectional.only(start: 24, top: 2),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        for (final r in rows)
          if (r.length == 2 && r[0] == 'note')
            Padding(
                padding: const EdgeInsets.only(top: 6),
                child: Text(r[1],
                    style: TextStyle(color: c.subtlest, fontSize: 12)))
          else
            Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: Wrap(
                spacing: 8,
                runSpacing: 4,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Row(mainAxisSize: MainAxisSize.min, children: [
                    Container(
                        width: 6,
                        height: 6,
                        decoration: BoxDecoration(
                            color: _dot(c, r[0]), shape: BoxShape.circle)),
                    const SizedBox(width: 8),
                    Text(r[1], style: TextStyle(color: c.subtle)),
                    if (r[2].isNotEmpty) ...[
                      const SizedBox(width: 6),
                      Text(r[2], style: TextStyle(color: c.subtlest)),
                    ],
                  ]),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 200),
                    child: Tooltip(
                      message: r[4],
                      triggerMode: TooltipTriggerMode.tap,
                      child: Text(r[3],
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          textDirection: TextDirection.ltr,
                          style: mono.copyWith(color: c.foreground)),
                    ),
                  ),
                  if (r[5].isNotEmpty)
                    Container(
                        padding: const EdgeInsets.symmetric(horizontal: 6),
                        decoration: BoxDecoration(
                            border: Border.all(color: c.border),
                            borderRadius: BorderRadius.circular(999)),
                        child: Text(r[5],
                            style: TextStyle(color: c.subtlest, fontSize: 11))),
                  if (r[6].isNotEmpty)
                    Text(r[6],
                        style: TextStyle(color: c.warning, fontSize: 11)),
                  if (r[7].isNotEmpty)
                    Text(r[7],
                        maxLines: 1,
                        textDirection: TextDirection.ltr,
                        style: mono.copyWith(
                            color: c.subtlest, fontSize: 11)),
                ],
              ),
            ),
      ]),
    );
  }
}
