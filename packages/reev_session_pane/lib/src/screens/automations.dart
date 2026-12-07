import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'screen_scaffold.dart';
import 'screen_strings.dart';

/// The six frequencies the reference offers, in its order
/// (settings/AutomationEditView.tsx:166).
enum ScheduleFrequency { hourly, daily, weekdays, weekly, monthly, custom }

/// A schedule is a frequency plus the 5-field cron expression the host
/// scheduler stores (`scheduler::normalize` keeps `{"cron", "tzOffsetMin"}`).
/// The four simple frequencies build their expression from hour/minute/weekday.
/// Monthly and custom carry one verbatim, because that is the only way a
/// monthly or an arbitrary schedule can reach the host at all.
class AutomationSchedule {
  const AutomationSchedule(this.frequency,
      {this.hour = 9,
      this.minute = 0,
      this.weekday = DateTime.monday,
      this.cronExpr = '',
      this.other});

  /// null when the stored schedule is a shape the six frequencies cannot
  /// express: a one-shot `runAt` or an `intervalMin`. The editor then selects no
  /// chip and the row says what the automation actually is, rather than
  /// selecting one that lies; saving puts the stored shape back byte for byte.
  final ScheduleFrequency? frequency;

  /// The stored schedule this client could not reduce, kept so the label can
  /// name it and a save can put it back unchanged.
  final Map<String, dynamic>? other;
  final int hour;
  final int minute;

  /// DateTime.monday..sunday, used by weekly.
  final int weekday;

  /// The expression kept verbatim: always set for [ScheduleFrequency.custom],
  /// and for a stored expression this client could not reduce to one of the
  /// other five, so a schedule the host accepts is never silently rewritten.
  final String cronExpr;

  /// Day of month a monthly schedule fires on, taken from [cronExpr] so that
  /// changing the time keeps the day a stored automation was saved with.
  int get dayOfMonth {
    final f = cronExpr.trim().split(RegExp(r'\s+'));
    if (f.length != 5) return 1;
    return int.tryParse(f[2]) ?? 1;
  }

  /// The expression sent to the host. Custom carries its text verbatim;
  /// monthly is rebuilt from hour/minute plus the day of month it was stored
  /// with, so editing the time cannot silently move a monthly automation to a
  /// different day.
  String get cron => switch (frequency) {
        ScheduleFrequency.hourly => '$minute * * * *',
        ScheduleFrequency.daily => '$minute $hour * * *',
        ScheduleFrequency.weekdays => '$minute $hour * * 1-5',
        ScheduleFrequency.weekly => '$minute $hour * * ${weekday % 7}',
        ScheduleFrequency.monthly => '$minute $hour $dayOfMonth * *',
        ScheduleFrequency.custom => cronExpr,
        null => '',
      };

  /// Reduce a stored 5-field expression to a frequency. Anything not one of
  /// the five simple shapes - several weekdays, a step, a month, a malformed
  /// string - stays [ScheduleFrequency.custom] with the text kept, so a bad
  /// expression degrades to something the user can see and edit rather than
  /// throwing.
  static AutomationSchedule fromCron(String expr) {
    final text = expr.trim();
    AutomationSchedule custom() =>
        AutomationSchedule(ScheduleFrequency.custom, cronExpr: text);
    final f = text.split(RegExp(r'\s+'));
    if (f.length != 5) return custom();
    final minute = int.tryParse(f[0]);
    final hour = int.tryParse(f[1]);
    final dom = f[2];
    final dow = f[4];
    if (f[3] != '*') return custom();
    if (f[1] == '*' && minute != null) {
      return AutomationSchedule(ScheduleFrequency.hourly, minute: minute);
    }
    if (minute == null || hour == null) return custom();
    if (dom == '*' && dow == '*') {
      return AutomationSchedule(ScheduleFrequency.daily,
          hour: hour, minute: minute);
    }
    if (dom == '*' && dow == '1-5') {
      return AutomationSchedule(ScheduleFrequency.weekdays,
          hour: hour, minute: minute);
    }
    if (dom == '*' && dow.length == 1 && int.tryParse(dow) != null) {
      final d = int.parse(dow);
      return AutomationSchedule(ScheduleFrequency.weekly,
          hour: hour, minute: minute, weekday: d == 0 ? 7 : d);
    }
    if (dow == '*' && int.tryParse(dom) != null) {
      return AutomationSchedule(ScheduleFrequency.monthly,
          hour: hour, minute: minute, cronExpr: text);
    }
    return custom();
  }

  String label(ScreenStrings s, {DateTime? now}) {
    final f = frequency;
    if (f == null) {
      final at = other?['runAt'];
      if (at is num) {
        final when = DateTime.fromMillisecondsSinceEpoch(at.toInt());
        return '${s.t('once')} ${s.when(now ?? DateTime.now(), when)}';
      }
      final every = other?['intervalMin'];
      if (every is num) return s.t('everyN', {'n': '${every.toInt()}'});
      return s.t('custom');
    }
    final hm =
        '${hour.toString().padLeft(2, '0')}:${minute.toString().padLeft(2, '0')}';
    return switch (f) {
      ScheduleFrequency.hourly => s.t('every'),
      ScheduleFrequency.daily => '${s.t('daily2')} $hm',
      ScheduleFrequency.weekdays => '${s.t('weekdays')} $hm',
      ScheduleFrequency.weekly => '${s.t(const [
          'mon',
          'tue',
          'wed',
          'thu',
          'fri',
          'sat',
          'sun'
        ][weekday - 1])} $hm',
      ScheduleFrequency.monthly => dayOfMonth == 1
          ? '${s.t('monthly')} $hm'
          : '${s.t('monthly')} $dayOfMonth $hm',
      ScheduleFrequency.custom => '${s.t('custom')} $cron',
    };
  }
}

class Automation {
  const Automation({
    required this.id,
    required this.name,
    required this.prompt,
    required this.schedule,
    this.enabled = true,
    this.budgetUsd = 1,
    this.profile = 'default',
    this.lastRunAt,
    this.lastStatus,
    this.nextRunAt,
    this.missedRuns = 0,
  });
  final String id;
  final String name;
  final String prompt;
  final AutomationSchedule schedule;
  final bool enabled;
  final double budgetUsd;
  final String profile;

  /// Facts reported by the scheduler. null = never ran / not scheduled.
  final DateTime? lastRunAt;
  final ReevRunStatus? lastStatus;
  final DateTime? nextRunAt;

  /// Runs that were due but did not start (device off, no network).
  final int missedRuns;

  Automation copyWith(
          {String? name,
          String? prompt,
          AutomationSchedule? schedule,
          bool? enabled,
          double? budgetUsd,
          String? profile}) =>
      Automation(
        id: id,
        name: name ?? this.name,
        prompt: prompt ?? this.prompt,
        schedule: schedule ?? this.schedule,
        enabled: enabled ?? this.enabled,
        budgetUsd: budgetUsd ?? this.budgetUsd,
        profile: profile ?? this.profile,
        lastRunAt: lastRunAt,
        lastStatus: lastStatus,
        nextRunAt: nextRunAt,
        missedRuns: missedRuns,
      );
}

class AutomationTemplate {
  const AutomationTemplate(
      {required this.id,
      required this.name,
      required this.description,
      required this.prompt,
      required this.schedule});
  final String id;
  final String name;
  final String description;
  final String prompt;
  final AutomationSchedule schedule;
}

enum InboxKind { approval, result, failure }

class InboxItem {
  const InboxItem(
      {required this.id,
      required this.automationName,
      required this.kind,
      required this.at,
      this.body = '',
      this.command,
      this.diff,
      this.read = false});
  final String id;
  final String automationName;
  final InboxKind kind;
  final DateTime at;
  final String body;

  /// Exact command the run wants to execute (approval items).
  final String? command;

  /// Exact unified diff the run wants to apply (approval items).
  final String? diff;
  final bool read;
}

/// Scheduler settings (scheduler channel `settings`): maxConcurrent is
/// clamped 1..2 and quiet hours 0..23 by the hub, mirrored here.
class AutomationQuietHours {
  const AutomationQuietHours(
      {required this.startHour, required this.endHour, this.tzOffsetMin = 0});
  final int startHour;
  final int endHour;
  final int tzOffsetMin;
}

class AutomationSettings {
  const AutomationSettings(
      {this.maxConcurrent = 1, this.muted = false, this.quietHours});
  final int maxConcurrent;
  final bool muted;
  final AutomationQuietHours? quietHours;

  AutomationSettings copyWith(
          {int? maxConcurrent,
          bool? muted,
          AutomationQuietHours? quietHours,
          bool clearQuietHours = false}) =>
      AutomationSettings(
          maxConcurrent: (maxConcurrent ?? this.maxConcurrent).clamp(1, 2),
          muted: muted ?? this.muted,
          quietHours: clearQuietHours ? null : quietHours ?? this.quietHours);

  /// Wire payload for scheduler `settings`.
  Map<String, Object?> toWire() => {
        'maxConcurrent': maxConcurrent.clamp(1, 2),
        'muted': muted,
        if (quietHours != null)
          'quietHours': {
            'startHour': quietHours!.startHour,
            'endHour': quietHours!.endHour,
            'tzOffsetMin': quietHours!.tzOffsetMin,
          },
      };
}

class AutomationsData {
  const AutomationsData(
      {this.automations = const [],
      this.inbox = const [],
      this.runs = const [],
      this.templates = const [],
      this.profiles = const ['default']});
  final List<Automation> automations;
  final List<InboxItem> inbox;
  final List<(Automation, ReevAutomationRun)> runs;
  final List<AutomationTemplate> templates;
  final List<String> profiles;
  int get unread => inbox.where((i) => !i.read).length;
}

abstract class AutomationsSource {
  Future<AutomationsData> load();
  Future<void> save(Automation a);
  Future<void> setEnabled(String id, bool enabled);
  Future<void> markRead(String inboxId);

  /// Scheduler `delete{id}`. The automation and its history go away; the
  /// UI confirms first.
  Future<void> delete(String id);

  /// Scheduler settings read / write (`settings{maxConcurrent,muted,quietHours}`).
  Future<AutomationSettings> loadSettings();
  Future<void> saveSettings(AutomationSettings settings);

  /// Approve or deny a pending item. The exact command/diff shown to the
  /// user is what runs on approve.
  Future<void> decide(String inboxId, {required bool approve});
}

class MockAutomationsSource implements AutomationsSource {
  MockAutomationsSource(
      {this.fail = false, this.empty = false, this.ar = false, DateTime? now})
      : now = now ?? DateTime(2026, 12, 2, 10, 30) {
    _data = empty
        ? const AutomationsData(templates: _tpl)
        : (ar ? _seedAr() : _seed());
  }
  final bool fail;
  final bool empty;
  final bool ar;
  final DateTime now;
  late AutomationsData _data;
  final log = <String>[];
  AutomationSettings settings = const AutomationSettings();

  static const _tpl = [
    AutomationTemplate(
        id: 'tp1',
        name: 'Daily test run',
        description: 'Run the test suite and report failures',
        prompt: 'Run the full test suite and summarize failures.',
        schedule: AutomationSchedule(ScheduleFrequency.daily, hour: 8)),
    AutomationTemplate(
        id: 'tp2',
        name: 'Weekly dependency check',
        description: 'List outdated packages',
        prompt: 'Check for outdated dependencies and list them.',
        schedule: AutomationSchedule(ScheduleFrequency.weekly, hour: 9)),
  ];

  AutomationsData _seedAr() {
    final a1 = Automation(
      id: 'a1',
      name: 'فحص البناء الليلي',
      prompt: 'ابنِ التطبيق وأبلغ عن الأخطاء.',
      schedule: const AutomationSchedule(ScheduleFrequency.daily, hour: 2),
      lastRunAt: now.subtract(const Duration(hours: 8)),
      lastStatus: ReevRunStatus.success,
      nextRunAt: DateTime(now.year, now.month, now.day + 1, 2),
      missedRuns: 2,
    );
    const a2 = Automation(
        id: 'a2',
        name:
            'فحص أسبوعي للتبعيات القديمة مع اسم طويل جدا يجب أن يلتف إلى سطر ثان',
        prompt: 'افحص التبعيات.',
        schedule: AutomationSchedule(ScheduleFrequency.weekly),
        enabled: false,
        lastStatus: ReevRunStatus.failed);
    return AutomationsData(
      automations: [a1, a2],
      templates: const [
        AutomationTemplate(
            id: 'tp1',
            name: 'تشغيل الاختبارات يوميا',
            description: 'تشغيل الاختبارات والإبلاغ عن الإخفاقات',
            prompt: 'شغّل جميع الاختبارات ولخّص الإخفاقات.',
            schedule: AutomationSchedule(ScheduleFrequency.daily, hour: 8)),
        AutomationTemplate(
            id: 'tp2',
            name: 'فحص التبعيات أسبوعيا',
            description: 'عرض الحزم القديمة',
            prompt: 'افحص التبعيات القديمة واعرضها.',
            schedule: AutomationSchedule(ScheduleFrequency.weekly, hour: 9)),
      ],
      profiles: const ['افتراضي', 'للقراءة فقط', 'وصول كامل'],
      runs: [
        (
          a1,
          const ReevAutomationRun(
              status: ReevRunStatus.success,
              timeLabel: '02:00',
              durationLabel: '3 د 12 ث',
              summary: 'نجح البناء')
        ),
        (
          a2,
          const ReevAutomationRun(
              status: ReevRunStatus.failed,
              timeLabel: 'الاثنين 09:00',
              durationLabel: '1 د 04 ث',
              summary: 'فشل تنزيل الحزم')
        ),
      ],
      inbox: [
        InboxItem(
            id: 'i1',
            automationName: 'فحص البناء الليلي',
            kind: InboxKind.approval,
            at: now.subtract(const Duration(minutes: 12)),
            body: 'تريد حذف ذاكرة البناء المؤقتة',
            command: 'rm -rf build/ .dart_tool/ && flutter pub get'),
        InboxItem(
            id: 'i2',
            automationName: 'فحص البناء الليلي',
            kind: InboxKind.approval,
            at: now.subtract(const Duration(minutes: 40)),
            body: 'تريد تطبيق إصلاح',
            diff:
                '--- a/lib/main.dart\n+++ b/lib/main.dart\n@@ -1,3 +1,3 @@\n-const port = 8080;\n+const port = 8081;\n void main() {}'),
        InboxItem(
            id: 'i3',
            automationName: 'فحص أسبوعي للتبعيات',
            kind: InboxKind.failure,
            at: now.subtract(const Duration(days: 1)),
            body: 'فشل تنزيل الحزم',
            read: true),
      ],
    );
  }

  AutomationsData _seed() {
    final a1 = Automation(
      id: 'a1',
      name: 'Nightly build check',
      prompt: 'Build the app and report errors.',
      schedule: const AutomationSchedule(ScheduleFrequency.daily, hour: 2),
      lastRunAt: now.subtract(const Duration(hours: 8)),
      lastStatus: ReevRunStatus.success,
      nextRunAt: DateTime(now.year, now.month, now.day + 1, 2),
      missedRuns: 2,
    );
    const a2 = Automation(
        id: 'a2',
        name:
            'Weekly dependency check with a long name that has to wrap to a second line',
        prompt: 'Check deps.',
        schedule: AutomationSchedule(ScheduleFrequency.weekly),
        enabled: false,
        lastStatus: ReevRunStatus.failed);
    return AutomationsData(
      automations: [a1, a2],
      templates: _tpl,
      profiles: const ['default', 'read-only', 'full access'],
      runs: [
        (
          a1,
          ReevAutomationRun(
              status: ReevRunStatus.success,
              timeLabel: '02:00',
              durationLabel: '3m 12s',
              summary: 'Build passed')
        ),
        (
          a2,
          ReevAutomationRun(
              status: ReevRunStatus.failed,
              timeLabel: 'Mon 09:00',
              durationLabel: '1m 04s',
              summary: 'pub get failed')
        ),
      ],
      inbox: [
        InboxItem(
            id: 'i1',
            automationName: 'Nightly build check',
            kind: InboxKind.approval,
            at: now.subtract(const Duration(minutes: 12)),
            body: 'Wants to delete build caches',
            command: 'rm -rf build/ .dart_tool/ && flutter pub get'),
        InboxItem(
            id: 'i2',
            automationName: 'Nightly build check',
            kind: InboxKind.approval,
            at: now.subtract(const Duration(minutes: 40)),
            body: 'Wants to apply a fix',
            diff:
                '--- a/lib/main.dart\n+++ b/lib/main.dart\n@@ -1,3 +1,3 @@\n-const port = 8080;\n+const port = 8081;\n void main() {}'),
        InboxItem(
            id: 'i3',
            automationName: 'Weekly dependency check',
            kind: InboxKind.failure,
            at: now.subtract(const Duration(days: 1)),
            body: 'pub get failed',
            read: true),
      ],
    );
  }

  @override
  Future<AutomationsData> load() async {
    if (fail) throw StateError('offline');
    return _data;
  }

  @override
  Future<void> save(Automation a) async {
    log.add('save:${a.id}');
    final l = [..._data.automations];
    final i = l.indexWhere((x) => x.id == a.id);
    i < 0 ? l.add(a) : l[i] = a;
    _data = AutomationsData(
        automations: l,
        inbox: _data.inbox,
        runs: _data.runs,
        templates: _data.templates,
        profiles: _data.profiles);
  }

  @override
  Future<void> setEnabled(String id, bool enabled) async {
    log.add('enabled:$id:$enabled');
    await save(_data.automations
        .firstWhere((a) => a.id == id)
        .copyWith(enabled: enabled));
  }

  @override
  Future<void> markRead(String inboxId) async => log.add('read:$inboxId');

  @override
  Future<void> delete(String id) async {
    log.add('delete:$id');
    _data = AutomationsData(
        automations: [
          for (final x in _data.automations)
            if (x.id != id) x
        ],
        inbox: _data.inbox,
        runs: [
          for (final r in _data.runs)
            if (r.$1.id != id) r
        ],
        templates: _data.templates,
        profiles: _data.profiles);
  }

  @override
  Future<AutomationSettings> loadSettings() async => settings;

  @override
  Future<void> saveSettings(AutomationSettings s) async {
    log.add('settings:${s.maxConcurrent}:${s.muted}');
    settings = s.copyWith(maxConcurrent: s.maxConcurrent);
  }

  @override
  Future<void> decide(String inboxId, {required bool approve}) async {
    log.add('${approve ? 'approve' : 'deny'}:$inboxId');
    _data = AutomationsData(
      automations: _data.automations,
      runs: _data.runs,
      templates: _data.templates,
      profiles: _data.profiles,
      inbox: [
        for (final i in _data.inbox)
          if (i.id != inboxId) i
      ],
    );
  }
}

/// Automations page: segmented Automations | Inbox (with unread badge).
class AutomationsScreen extends StatefulWidget {
  const AutomationsScreen({super.key, required this.source, DateTime? now,
      this.workflowsTab, this.workflowsTabLabel})
      : _now = now;
  final AutomationsSource source;

  /// Body of an optional third tab, injected by the app (app/lib/router.dart) so this package
  /// keeps no riverpod or hub dependency. Absent means the screen is exactly the two-tab
  /// Automations | Inbox page it has always been.
  final Widget? workflowsTab;

  /// That tab's label, from the app's own l10n table. Both or neither.
  final String? workflowsTabLabel;
  final DateTime? _now;
  @override
  State<AutomationsScreen> createState() => _AutomationsScreenState();
}

class _AutomationsScreenState extends State<AutomationsScreen> {
  ReevViewState _state = ReevViewState.loading;
  AutomationsData _d = const AutomationsData();
  int _tab = 0;
  bool get _hasWorkflows =>
      widget.workflowsTab != null && widget.workflowsTabLabel != null;
  DateTime get _now => widget._now ?? DateTime.now();

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final d = await widget.source.load();
      if (!mounted) return;
      setState(() {
        _d = d;
        _state = d.automations.isEmpty && d.inbox.isEmpty
            ? ReevViewState.empty
            : ReevViewState.content;
      });
    } catch (_) {
      if (mounted) setState(() => _state = ReevViewState.error);
    }
  }

  /// Honest next-run text: never invents a time for paused or unscheduled items.
  String _nextLabel(ScreenStrings s, Automation a) {
    final parts = <String>[];
    if (!a.enabled) {
      parts.add(s.t('paused'));
    } else if (a.nextRunAt != null) {
      parts.add(s.t('nextAt', {'when': s.when(_now, a.nextRunAt!)}));
    }
    parts.add(a.lastRunAt == null
        ? s.t('neverRun')
        : s.t('lastAt', {'when': s.when(_now, a.lastRunAt!)}));
    if (a.missedRuns > 0) parts.add(s.t('missed', {'n': a.missedRuns}));
    return parts.join(' - ');
  }

  Future<void> _edit(Automation? a, {AutomationTemplate? tpl}) async {
    final saved = await showModalBottomSheet<bool>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      showDragHandle: true,
      backgroundColor: context.colors.background,
      builder: (_) => AutomationEditor(
          source: widget.source,
          existing: a,
          template: tpl,
          profiles: _d.profiles),
    );
    if (saved == true) _load();
  }

  Future<void> _openInbox(InboxItem i) async {
    if (!i.read) widget.source.markRead(i.id);
    if (i.kind == InboxKind.approval) {
      final done = await showModalBottomSheet<bool>(
        context: context,
        isScrollControlled: true,
        useSafeArea: true,
        showDragHandle: true,
        backgroundColor: context.colors.background,
        builder: (_) => ApprovalSheet(source: widget.source, item: i),
      );
      if (done == true) _load();
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    final c = context.colors;
    final unread = _d.unread;
    return ScreenScaffold(
      title: s.t('autoTitle'),
      backLabel: s.t('back'),
      actions: [
        // The add button edits automations; it has nothing to do on the workflows tab.
        if (_tab != 2)
        Semantics(
          button: true,
          label: s.t('newAuto'),
          excludeSemantics: true,
          child: IconButton(
            key: const Key('auto-new'),
            tooltip: s.t('newAuto'),
            constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
            icon: const Icon(Icons.add),
            onPressed: () => _edit(null),
          ),
        ),
      ],
      body: Column(children: [
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(
              ReevSpacing.s4, 0, ReevSpacing.s4, ReevSpacing.s2),
          child: _tabRow(context, s, unread),
        ),
        Expanded(
          child: _tab == 2
              ? widget.workflowsTab!
              : _tab == 0
              ? ReevAutomationsView(
                  state: _state,
                  automations: [
                    for (final a in _d.automations)
                      ReevAutomation(
                          id: a.id,
                          name: a.name,
                          subtitle: '${a.schedule.label(s, now: _now)} - ${_nextLabel(s, a)}',
                          enabled: a.enabled,
                          lastStatus: a.lastStatus),
                  ],
                  runs: [for (final r in _d.runs) r.$2],
                  emptyTitle: s.t('autoEmpty'),
                  errorTitle: s.t('autoError'),
                  historyLabel: s.t('history'),
                  retryLabel: s.t('retry'),
                  offlineLabel: s.t('offline'),
                  editLabel: s.t('edit'),
                  runLabels: s.runLabels,
                  onRetry: _load,
                  onEdit: (id) =>
                      _edit(_d.automations.firstWhere((a) => a.id == id)),
                  onToggle: (id) async {
                    final a = _d.automations.firstWhere((a) => a.id == id);
                    await widget.source.setEnabled(id, !a.enabled);
                    _load();
                  },
                )
              : _inbox(context, s, c),
        ),
        if (_tab == 0 && _d.templates.isNotEmpty)
          SafeArea(
            top: false,
            child: SingleChildScrollView(
              key: const Key('templates-row'),
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s4, vertical: 4),
              child: Row(children: [
                for (final t in _d.templates)
                  Padding(
                    padding:
                        const EdgeInsetsDirectional.only(end: ReevSpacing.s2),
                    child: ReevButton(
                        key: Key('tpl-${t.id}'),
                        label: t.name,
                        size: ReevButtonSize.compact,
                        variant: ReevButtonVariant.secondary,
                        icon: const Icon(Icons.auto_awesome_outlined, size: 14),
                        onPressed: () => _edit(null, tpl: t)),
                  ),
              ]),
            ),
          ),
      ]),
    );
  }

  /// The segmented row. With two pills it is exactly the row this page has always had; with the
  /// third (a phrase, not a word) the row takes a fixed height and every pill stretches to it, so
  /// the long label wraps at a smaller size instead of leaving one pill taller than its neighbours.
  Widget _tabRow(BuildContext context, ScreenStrings s, int unread) {
    final row = Row(
      crossAxisAlignment:
          _hasWorkflows ? CrossAxisAlignment.stretch : CrossAxisAlignment.center,
      children: [
        Expanded(
            child: _Tab(
                key: const Key('tab-automations'),
                label: s.t('tabAutomations'),
                selected: _tab == 0,
                onTap: () => setState(() => _tab = 0))),
        const SizedBox(width: ReevSpacing.s2),
        Expanded(
          child: _Tab(
            key: const Key('tab-inbox'),
            label: s.t('tabInbox'),
            semanticLabel: unread > 0
                ? '${s.t('tabInbox')}, ${s.t('inboxUnread', {'n': unread})}'
                : s.t('tabInbox'),
            selected: _tab == 1,
            badge: unread,
            onTap: () => setState(() => _tab = 1),
          ),
        ),
        if (_hasWorkflows) ...[
          const SizedBox(width: ReevSpacing.s2),
          Expanded(
            child: _Tab(
              key: const Key('tab-workflows'),
              label: widget.workflowsTabLabel!,
              selected: _tab == 2,
              dense: true,
              onTap: () => setState(() => _tab = 2),
            ),
          ),
        ],
      ],
    );
    return _hasWorkflows ? SizedBox(height: 56, child: row) : row;
  }

  Widget _inbox(BuildContext context, ScreenStrings s, ReevColors c) {
    final ty = context.typography;
    if (_d.inbox.isEmpty) {
      return ReevEmptyState(
          icon: Icons.inbox_outlined,
          illustration: const ReevPanda(breathing: true),
          title: s.t('inboxEmpty'));
    }
    return ListView.builder(
      key: const Key('inbox-list'),
      padding:
          const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s4),
      itemCount: _d.inbox.length,
      itemBuilder: (context, index) {
        final i = _d.inbox[index];
        return Semantics(
            button: true,
            label:
                '${i.automationName}. ${_kindLabel(s, i.kind)}. ${i.body}${i.read ? '' : ', ${s.t('inboxUnread', {
                        'n': 1
                      })}'}',
            excludeSemantics: true,
            onTap: () => _openInbox(i),
            child: InkWell(
              key: Key('inbox-${i.id}'),
              onTap: () => _openInbox(i),
              child: ConstrainedBox(
                constraints:
                    const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
                child: Padding(
                  padding: const EdgeInsetsDirectional.symmetric(
                      vertical: ReevSpacing.s2),
                  child: Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        SizedBox(
                          width: 12,
                          height: 22,
                          child: i.read
                              ? null
                              : Align(
                                  child: DecoratedBox(
                                      decoration: BoxDecoration(
                                          color: c.primary,
                                          shape: BoxShape.circle),
                                      child:
                                          const SizedBox(width: 8, height: 8))),
                        ),
                        const SizedBox(width: ReevSpacing.s2),
                        Expanded(
                          child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(i.automationName,
                                    style: ty.base.copyWith(
                                        color: c.foreground,
                                        fontWeight: i.read
                                            ? FontWeight.w400
                                            : FontWeight.w600)),
                                Text(
                                    '${_kindLabel(s, i.kind)} - ${s.when(_now, i.at)}',
                                    style: ty.xs
                                        .copyWith(color: c.foregroundSubtle)),
                                if (i.body.isNotEmpty)
                                  Text(i.body,
                                      style: ty.xs.copyWith(
                                          color: c.foregroundSubtlest)),
                              ]),
                        ),
                        if (i.kind == InboxKind.approval)
                          Icon(Icons.chevron_right,
                              size: 20, color: c.foregroundSubtle),
                      ]),
                ),
              ),
            ),
          );
      },
    );
  }

  String _kindLabel(ScreenStrings s, InboxKind k) => s.t(switch (k) {
        InboxKind.approval => 'approvalNeeded',
        InboxKind.result => 'resultReady',
        InboxKind.failure => 'runFailed',
      });
}

class _Tab extends StatelessWidget {
  const _Tab(
      {super.key,
      required this.label,
      required this.selected,
      required this.onTap,
      this.badge = 0,
      this.semanticLabel,
      this.dense = false});
  final String label;
  final String? semanticLabel;
  final bool selected;
  final int badge;

  /// A pill whose label is a phrase rather than a word: smaller type, two lines at most, so it
  /// wraps inside the row's fixed height instead of making its own pill taller than its
  /// neighbours.
  final bool dense;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      button: true,
      selected: selected,
      label: semanticLabel ?? label,
      excludeSemantics: true,
      onTap: onTap,
      child: Material(
        color: selected ? c.primary : c.input,
        shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(22),
            side: BorderSide(color: selected ? c.primary : c.border)),
        child: InkWell(
          borderRadius: BorderRadius.circular(22),
          onTap: onTap,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 44),
            child: Center(
              child: Row(mainAxisSize: MainAxisSize.min, children: [
                Flexible(
                    child: Text(label,
                        textAlign: TextAlign.center,
                        maxLines: dense ? 2 : null,
                        overflow: dense ? TextOverflow.ellipsis : null,
                        style: (dense
                                ? context.typography.caption
                                : context.typography.base)
                            .copyWith(
                                color: selected
                                    ? c.primaryForeground
                                    : c.foreground))),
                if (badge > 0) ...[
                  const SizedBox(width: ReevSpacing.s2),
                  DecoratedBox(
                    key: const Key('inbox-badge'),
                    decoration: BoxDecoration(
                        color: c.destructive,
                        borderRadius: BorderRadius.circular(10)),
                    child: Padding(
                      padding: const EdgeInsetsDirectional.symmetric(
                          horizontal: 6, vertical: 1),
                      child: Text('$badge',
                          textDirection: TextDirection.ltr,
                          style: context.typography.xs
                              .copyWith(color: Colors.white)),
                    ),
                  ),
                ],
              ]),
            ),
          ),
        ),
      ),
    );
  }
}

/// Create/edit sheet: name, prompt, schedule, budget and profile.
class AutomationEditor extends StatefulWidget {
  const AutomationEditor(
      {super.key,
      required this.source,
      this.existing,
      this.template,
      this.profiles = const ['default'],
      this.now});
  final AutomationsSource source;

  /// The clock this editor renders against, or the real one. It exists because the stored-shape
  /// line below ("Once Tomorrow 09:00") is a calendar-day comparison, so a screen with one clock and
  /// a line with another can disagree about the same instant. The app injects nothing and both
  /// halves are `DateTime.now()` there, so this is the seam a test needs, not a behaviour change.
  final DateTime? now;
  final Automation? existing;
  final AutomationTemplate? template;
  final List<String> profiles;
  @override
  State<AutomationEditor> createState() => _AutomationEditorState();
}

class _AutomationEditorState extends State<AutomationEditor> {
  late final _name = TextEditingController(
      text: widget.existing?.name ?? widget.template?.name ?? '');
  late final _prompt = TextEditingController(
      text: widget.existing?.prompt ?? widget.template?.prompt ?? '');
  late final _budget = TextEditingController(
      text: (widget.existing?.budgetUsd ?? 1).toStringAsFixed(2));
  late final _cron = TextEditingController(
      text: widget.existing?.schedule.cronExpr ??
          widget.template?.schedule.cronExpr ??
          '');
  late AutomationSchedule _sched = widget.existing?.schedule ??
      widget.template?.schedule ??
      const AutomationSchedule(ScheduleFrequency.daily);
  late String _profile = widget.existing?.profile ?? widget.profiles.first;
  bool _submitted = false;

  @override
  void dispose() {
    _name.dispose();
    _prompt.dispose();
    _budget.dispose();
    _cron.dispose();
    super.dispose();
  }

  double? get _budgetVal => double.tryParse(_budget.text.trim());

  /// A 5-field expression of numbers, steps, ranges and lists. The host owns
  /// the grammar (`sched::is_valid_cron_expr`) and answers "bad cron"; this
  /// only keeps a clearly wrong field from being sent at all.
  bool get _cronValid {
    final f = _cron.text.trim().split(RegExp(r'\s+'));
    return f.length == 5 &&
        f.every((x) => RegExp(r'^[0-9*/,\-]+$').hasMatch(x));
  }

  /// Switching frequency keeps the time. The expression is kept only where it
  /// means something: on custom, and on monthly when the stored schedule was
  /// already monthly, so its day of month survives a time change.
  AutomationSchedule _pick(ScheduleFrequency f) => AutomationSchedule(f,
      hour: _sched.hour,
      minute: _sched.minute,
      weekday: _sched.weekday,
      cronExpr: f == ScheduleFrequency.custom
          ? _cron.text.trim()
          : (f == ScheduleFrequency.monthly &&
                  _sched.frequency == ScheduleFrequency.monthly
              ? _sched.cronExpr
              : ''));

  Future<void> _save() async {
    setState(() => _submitted = true);
    if (_name.text.trim().isEmpty ||
        _prompt.text.trim().isEmpty ||
        _budgetVal == null) {
      return;
    }
    if (_sched.frequency == ScheduleFrequency.custom && !_cronValid) return;
    final schedule = _sched.frequency == ScheduleFrequency.custom
        ? AutomationSchedule(ScheduleFrequency.custom,
            cronExpr: _cron.text.trim())
        : _sched;
    final base = widget.existing;
    await widget.source.save(Automation(
      id: base?.id ?? 'new-${DateTime.now().microsecondsSinceEpoch}',
      name: _name.text.trim(),
      prompt: _prompt.text.trim(),
      schedule: schedule,
      budgetUsd: _budgetVal!,
      profile: _profile,
      enabled: base?.enabled ?? true,
    ));
    if (mounted) Navigator.pop(context, true);
  }

  Future<void> _delete() async {
    final s = ScreenStrings.of(context);
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        key: const Key('auto-delete-dialog'),
        title: Text(s.t('deleteAuto')),
        content: Text(s.t('deleteAutoBody')),
        actions: [
          TextButton(
              key: const Key('auto-delete-cancel'),
              onPressed: () => Navigator.pop(ctx, false),
              child: Text(s.t('cancel'))),
          TextButton(
              key: const Key('auto-delete-confirm'),
              onPressed: () => Navigator.pop(ctx, true),
              child: Text(s.t('delete'))),
        ],
      ),
    );
    if (ok != true) return;
    await widget.source.delete(widget.existing!.id);
    if (mounted) Navigator.pop(context, true);
  }

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    final c = context.colors;
    final ty = context.typography;
    String? err(bool bad, String key) => _submitted && bad ? s.t(key) : null;
    return SingleChildScrollView(
      padding: EdgeInsetsDirectional.only(
          start: ReevSpacing.s4,
          end: ReevSpacing.s4,
          bottom: MediaQuery.viewInsetsOf(context).bottom + ReevSpacing.s4),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Semantics(
            header: true,
            child: Text(
                widget.existing == null ? s.t('newAuto') : s.t('editAuto'),
                style: ty.lg.copyWith(color: c.foreground))),
        const SizedBox(height: ReevSpacing.s3),
        TextField(
            key: const Key('auto-name'),
            controller: _name,
            decoration: InputDecoration(
                labelText: s.t('name'),
                errorText: err(_name.text.trim().isEmpty, 'nameRequired'))),
        const SizedBox(height: ReevSpacing.s3),
        TextField(
            key: const Key('auto-prompt'),
            controller: _prompt,
            minLines: 2,
            maxLines: 6,
            decoration: InputDecoration(
                labelText: s.t('prompt'),
                errorText: err(_prompt.text.trim().isEmpty, 'promptRequired'))),
        const SizedBox(height: ReevSpacing.s4),
        ScreenSectionTitle(s.t('schedule')),
        Wrap(spacing: ReevSpacing.s2, runSpacing: ReevSpacing.s2, children: [
          for (final f in ScheduleFrequency.values)
            _Choice(
              key: Key('sched-${f.name}'),
              label: switch (f) {
                ScheduleFrequency.hourly => s.t('every'),
                ScheduleFrequency.daily => s.t('daily2'),
                ScheduleFrequency.weekdays => s.t('weekdays'),
                ScheduleFrequency.weekly => s.t('weekly'),
                ScheduleFrequency.monthly => s.t('monthly'),
                ScheduleFrequency.custom => s.t('custom'),
              },
              selected: _sched.frequency == f,
              onTap: () => setState(() => _sched = _pick(f)),
            ),
        ]),
        if (_sched.frequency == null) ...[
          const SizedBox(height: ReevSpacing.s2),
          Text(_sched.label(s, now: widget.now),
              key: const Key('sched-stored'),
              style: ty.xs.copyWith(color: c.foregroundSubtle)),
        ],
        if (_sched.frequency == ScheduleFrequency.custom) ...[
          const SizedBox(height: ReevSpacing.s2),
          TextField(
            key: const Key('auto-cron'),
            controller: _cron,
            textDirection: TextDirection.ltr,
            decoration: InputDecoration(
                labelText: s.t('cronExpr'),
                hintText: '0 9 * * 1-5',
                errorText: err(!_cronValid, 'cronInvalid')),
            onChanged: (_) =>
                setState(() => _sched = _pick(ScheduleFrequency.custom)),
          ),
        ] else if (_sched.frequency != null &&
            _sched.frequency != ScheduleFrequency.hourly) ...[
          const SizedBox(height: ReevSpacing.s2),
          ReevButton(
            key: const Key('sched-time'),
            label:
                '${s.t('time')}: ${_sched.hour.toString().padLeft(2, '0')}:${_sched.minute.toString().padLeft(2, '0')}',
            variant: ReevButtonVariant.secondary,
            icon: const Icon(Icons.schedule, size: 16),
            onPressed: () async {
              final t = await showTimePicker(
                  context: context,
                  initialTime:
                      TimeOfDay(hour: _sched.hour, minute: _sched.minute));
              if (t != null) {
                setState(() => _sched = AutomationSchedule(_sched.frequency,
                    hour: t.hour,
                    minute: t.minute,
                    weekday: _sched.weekday,
                    cronExpr: _sched.cronExpr));
              }
            },
          ),
        ],
        const SizedBox(height: ReevSpacing.s4),
        TextField(
          key: const Key('auto-budget'),
          controller: _budget,
          keyboardType: const TextInputType.numberWithOptions(decimal: true),
          textDirection: TextDirection.ltr,
          decoration: InputDecoration(
              labelText: s.t('budget'),
              errorText: err(_budgetVal == null, 'budgetInvalid')),
        ),
        const SizedBox(height: ReevSpacing.s4),
        ScreenSectionTitle(s.t('profile')),
        Wrap(spacing: ReevSpacing.s2, runSpacing: ReevSpacing.s2, children: [
          for (final p in widget.profiles)
            _Choice(
                key: Key('profile-$p'),
                label: p,
                selected: p == _profile,
                onTap: () => setState(() => _profile = p)),
        ]),
        if (widget.existing != null) ...[
          const SizedBox(height: ReevSpacing.s4),
          ReevButton(
              key: const Key('auto-delete'),
              label: s.t('deleteAuto'),
              variant: ReevButtonVariant.destructive,
              onPressed: _delete),
        ],
        const SizedBox(height: ReevSpacing.s6),
        Row(children: [
          Expanded(
              child: ReevButton(
                  key: const Key('auto-cancel'),
                  label: s.t('cancel'),
                  variant: ReevButtonVariant.ghost,
                  onPressed: () => Navigator.pop(context, false))),
          const SizedBox(width: ReevSpacing.s2),
          Expanded(
              child: ReevButton(
                  key: const Key('auto-save'),
                  label: s.t('save'),
                  onPressed: _save)),
        ]),
      ]),
    );
  }
}

class _Choice extends StatelessWidget {
  const _Choice(
      {super.key,
      required this.label,
      required this.selected,
      required this.onTap});
  final String label;
  final bool selected;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      button: true,
      selected: selected,
      inMutuallyExclusiveGroup: true,
      label: label,
      excludeSemantics: true,
      onTap: onTap,
      child: Material(
        color: selected ? c.primary : c.input,
        shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(22),
            side: BorderSide(color: selected ? c.primary : c.border)),
        child: InkWell(
          borderRadius: BorderRadius.circular(22),
          onTap: onTap,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 44, minWidth: 44),
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s4),
              child: Center(
                  widthFactor: 1,
                  child: Text(label,
                      style: context.typography.base.copyWith(
                          color:
                              selected ? c.primaryForeground : c.foreground))),
            ),
          ),
        ),
      ),
    );
  }
}

/// Approve/deny sheet. Shows the exact command or diff that will run; the
/// text is selectable, LTR and mono, never summarized.
class ApprovalSheet extends StatelessWidget {
  const ApprovalSheet({super.key, required this.source, required this.item});
  final AutomationsSource source;
  final InboxItem item;

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    final c = context.colors;
    final ty = context.typography;
    final exact = item.command ?? item.diff ?? '';
    final isDiff = item.command == null;
    return SingleChildScrollView(
      padding: const EdgeInsetsDirectional.fromSTEB(
          ReevSpacing.s4, 0, ReevSpacing.s4, ReevSpacing.s4),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Semantics(
            header: true,
            child: Text(s.t('approvalNeeded'),
                style: ty.lg.copyWith(color: c.foreground))),
        const SizedBox(height: ReevSpacing.s1),
        Text(s.t('fromAuto', {'name': item.automationName}),
            style: ty.base.copyWith(color: c.foregroundSubtle)),
        if (item.body.isNotEmpty)
          Text(item.body, style: ty.base.copyWith(color: c.foreground)),
        const SizedBox(height: ReevSpacing.s3),
        ScreenSectionTitle(isDiff ? s.t('exactDiff') : s.t('exactCommand')),
        ScreenCard(
          padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
          child: Semantics(
            label: '${isDiff ? s.t('exactDiff') : s.t('exactCommand')}: $exact',
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 280),
              child: SingleChildScrollView(
                child: Directionality(
                  textDirection: TextDirection.ltr,
                  child: Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: SelectableText(exact,
                        key: const Key('approval-exact'),
                        style: ty.monoBase.copyWith(color: c.foreground)),
                  ),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: ReevSpacing.s4),
        Row(children: [
          Expanded(
            child: ReevButton(
              key: const Key('approval-deny'),
              label: s.t('deny'),
              variant: ReevButtonVariant.ghost,
              onPressed: () async {
                await source.decide(item.id, approve: false);
                if (context.mounted) Navigator.pop(context, true);
              },
            ),
          ),
          const SizedBox(width: ReevSpacing.s2),
          Expanded(
            child: ReevButton(
              key: const Key('approval-approve'),
              label: s.t('approve'),
              onPressed: () async {
                await source.decide(item.id, approve: true);
                ReevHaptics.fire(ReevHapticKind.medium);
                if (context.mounted) Navigator.pop(context, true);
              },
            ),
          ),
        ]),
      ]),
    );
  }
}
