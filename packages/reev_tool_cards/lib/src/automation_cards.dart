import 'dart:convert';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'spec.dart';
import 'theme.dart';

class AutomationSummary {
  final String? id, title, cronExpr;
  final String? ruleUnit;
  final int? ruleInterval;
  final bool? recurring;
  final int? queuePosition;
  const AutomationSummary({
    this.id,
    this.title,
    this.cronExpr,
    this.ruleUnit,
    this.ruleInterval,
    this.recurring,
    this.queuePosition,
  });

  static Map? _asMap(dynamic v) {
    if (v is String) {
      final t = v.trim();
      if (!t.startsWith('{')) return null;
      try {
        v = jsonDecode(t);
      } catch (_) {
        return null;
      }
    }
    return v is Map ? v : null;
  }

  static String? _str(dynamic v) =>
      v is String && v.trim().isNotEmpty ? v.trim() : null;

  /// Mirrors readCronCreateAutomationOutputSummary: needs a title or a cron.
  static AutomationSummary? parseCron(dynamic output) {
    var m = _asMap(output);
    if (m == null) return null;
    m = _asMap(m['automation']) ?? m;
    final title = _str(m['title']);
    final cron = _str(m['cronExpr']) ?? _str(m['cron_expr']);
    if (title == null && cron == null) return null;
    final rule = _asMap(m['scheduleRule']);
    return AutomationSummary(
      id: _str(m['automationId']) ?? _str(m['automation_id']),
      title: title,
      cronExpr: cron,
      ruleUnit: rule != null ? _str(rule['unit']) : null,
      ruleInterval: rule != null && rule['interval'] is num
          ? (rule['interval'] as num).toInt()
          : null,
      recurring: m['recurring'] is bool ? m['recurring'] as bool : null,
    );
  }

  /// Mirrors readOffPeakCreateTaskOutputSummary: needs an offPeakTaskId.
  static AutomationSummary? parseOffPeak(dynamic output) {
    var m = _asMap(output);
    if (m == null) return null;
    m = _asMap(m['task']) ?? m;
    final id = _str(m['offPeakTaskId']);
    if (id == null) return null;
    final q = m['queuePosition'];
    return AutomationSummary(
      id: id,
      title: _str(m['title']),
      queuePosition: q is num && q > 0 ? q.toInt() : null,
    );
  }
}

String _fill(String s, Map<String, Object> v) =>
    v.entries.fold(s, (a, e) => a.replaceAll('{${e.key}}', '${e.value}'));

String _time(ToolStrings l, int h, int m) {
  final h12 = h % 12 == 0 ? 12 : h % 12;
  return '$h12:${m.toString().padLeft(2, '0')} ${l.t(h < 12 ? 'am' : 'pm')}';
}

/// Human schedule for the card. Interval rules win over the cron text (the
/// original passes scheduleRule so "every 50 hours" is not read as ":00").
String describeSchedule(AutomationSummary a, ToolStrings l) {
  if (a.recurring == false) return l.t('schOnce');
  final cron = a.cronExpr;
  if (cron == null) return l.t('autoCreated');
  final f = cron.trim().split(RegExp(r'\s+'));
  if (f.length < 5) return cron;
  final n = a.ruleInterval ?? 1;
  final days = l.t('days').split(',');
  final mi = int.tryParse(f[0]);
  final hr = int.tryParse(f[1]);
  final step = RegExp(r'^\*/(\d+)$');
  final m0 = step.firstMatch(f[0]);
  if (m0 != null && f[1] == '*') {
    return _fill(l.t('schMinutes'), {'n': int.parse(m0.group(1)!)});
  }
  if (mi == null) return cron;
  final mm = mi.toString().padLeft(2, '0');
  if (f[1] == '*' || step.hasMatch(f[1])) {
    final k = step.firstMatch(f[1]);
    final nn = k != null ? int.parse(k.group(1)!) : n;
    return nn > 1
        ? _fill(l.t('schHours'), {'n': nn, 'm': mm})
        : _fill(l.t('schHourly'), {'m': mm});
  }
  if (hr == null) return cron;
  final t = _time(l, hr, mi);
  if (f[2] != '*' && int.tryParse(f[2]) != null) {
    return n > 1
        ? _fill(l.t('schMonths'), {'n': n, 'd': f[2], 't': t})
        : _fill(l.t('schMonthly'), {'d': f[2], 't': t});
  }
  if (f[4] == '1-5') return _fill(l.t('schWeekdays'), {'t': t});
  if (f[4] != '*') {
    final names = f[4]
        .split(',')
        .map((d) => int.tryParse(d))
        .whereType<int>()
        .map((d) => days[d % 7])
        .join(', ');
    if (names.isNotEmpty) {
      return n > 1
          ? _fill(l.t('schWeeks'), {'n': n, 'd': names, 't': t})
          : _fill(l.t('schWeekly'), {'d': names, 't': t});
    }
  }
  return n > 1
      ? _fill(l.t('schDays'), {'n': n, 't': t})
      : _fill(l.t('schDaily'), {'t': t});
}

String describeOffPeak(AutomationSummary a, ToolStrings l) {
  final base = a.queuePosition != null
      ? _fill(l.t('opQueuedAt'), {'n': a.queuePosition!})
      : l.t('opQueued');
  return '$base · ${l.t('opHint')}';
}

/// Static tail card for CronCreate/CronUpdate and OffPeakCreate: icon tile,
/// title + schedule/status line, and a "Go to ..." pill (disabled with no handler).
class AutomationCard extends StatelessWidget {
  final bool offPeak;
  final AutomationSummary summary;
  final void Function(String? id)? onOpen;
  final ToolStrings l10n;
  const AutomationCard({
    super.key,
    required this.summary,
    this.offPeak = false,
    this.onOpen,
    this.l10n = const ToolStrings('en'),
  });

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final l = l10n;
    final title = summary.title ?? l.t(offPeak ? 'opDefault' : 'autoDefault');
    final line =
        offPeak ? describeOffPeak(summary, l) : describeSchedule(summary, l);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: ReevFakeGlass(
        borderRadius: BorderRadius.circular(20),
        padding: const EdgeInsets.all(12),
        child: LayoutBuilder(builder: (context, box) {
          final narrow = box.maxWidth < 480;
          final button = ReevButton(
              label: l.t(offPeak ? 'opOpen' : 'autoOpen'),
              size: ReevButtonSize.compact,
              onPressed: onOpen == null ? null : () => onOpen!(summary.id));
          final head = Row(children: [
            Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(
                  color: c.panel, borderRadius: BorderRadius.circular(12)),
              child: Icon(offPeak ? Icons.nightlight_outlined : Icons.schedule,
                  size: 20, color: c.subtle),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                            color: c.foreground, fontWeight: FontWeight.w500)),
                    const SizedBox(height: 2),
                    Text(line,
                        maxLines: narrow ? 2 : 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(color: c.subtle)),
                  ]),
            ),
            if (!narrow) ...[const SizedBox(width: 8), button],
          ]);
          if (!narrow) return head;
          return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                head,
                const SizedBox(height: 8),
                Align(alignment: AlignmentDirectional.centerEnd, child: button),
              ]);
        }),
      ),
    );
  }
}
