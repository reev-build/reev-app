import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'screen_scaffold.dart';
import 'screen_strings.dart';
import 'package:reev_l10n/reev_l10n.dart';

class ModelUsage {
  const ModelUsage(
      {required this.name,
      required this.costUsd,
      required this.inputTokens,
      required this.outputTokens});
  final String name;
  final double costUsd;
  final int inputTokens;
  final int outputTokens;
  int get tokens => inputTokens + outputTokens;
}

class DayUsage {
  const DayUsage(this.day, this.costUsd);
  final DateTime day;
  final double costUsd;
}

class UsageBudget {
  const UsageBudget(
      {required this.id,
      required this.label,
      required this.spentUsd,
      required this.limitUsd});
  final String id;
  final String label;
  final double spentUsd;
  final double limitUsd;
  double get ratio => limitUsd <= 0 ? 0 : spentUsd / limitUsd;
}

class MobileDataUsage {
  const MobileDataUsage(
      {required this.usedBytes,
      required this.capBytes,
      required this.wifiOnly});
  final int usedBytes;
  final int capBytes;
  final bool wifiOnly;
}

class UsageSnapshot {
  const UsageSnapshot({
    required this.sessionCostUsd,
    required this.models,
    required this.days,
    required this.budgets,
    required this.mobileData,
    this.cacheHitRatio,
    this.recorder = const {},
  });
  final double sessionCostUsd;
  final List<ModelUsage> models;
  final List<DayUsage> days;
  final List<UsageBudget> budgets;
  final MobileDataUsage mobileData;

  /// 0..1, or null when unknown (shown as "--", never as 0%).
  final double? cacheHitRatio;

  /// Recorder metric label to value (already formatted by the source).
  final Map<String, String> recorder;
  int get inputTokens => models.fold(0, (a, m) => a + m.inputTokens);
  int get outputTokens => models.fold(0, (a, m) => a + m.outputTokens);
  bool get isEmpty => models.isEmpty && days.every((d) => d.costUsd == 0);
}

abstract class UsageSource {
  Future<UsageSnapshot> load();
  Future<void> setWifiOnly(bool value);
}

class MockUsageSource implements UsageSource {
  MockUsageSource({this.fail = false, this.empty = false, this.ar = false});
  final bool ar;
  final bool fail;
  final bool empty;
  bool wifiOnly = true;

  @override
  Future<UsageSnapshot> load() async {
    if (fail) throw StateError('offline');
    final base = DateTime(2026, 12, 2);
    if (empty) {
      return UsageSnapshot(
        sessionCostUsd: 0,
        models: const [],
        days: [
          for (var i = 6; i >= 0; i--)
            DayUsage(base.subtract(Duration(days: i)), 0)
        ],
        budgets: const [],
        mobileData: MobileDataUsage(
            usedBytes: 0, capBytes: 1 << 30, wifiOnly: wifiOnly),
      );
    }
    const costs = [1.2, 3.4, 2.1, 5.0, 0.8, 4.2, 4.21];
    return UsageSnapshot(
      sessionCostUsd: 4.21,
      cacheHitRatio: 0.87,
      models: const [
        ModelUsage(
            name: 'glm-4.6',
            costUsd: 3.05,
            inputTokens: 412000,
            outputTokens: 38000),
        ModelUsage(
            name: 'glm-4.5-air',
            costUsd: 1.16,
            inputTokens: 220000,
            outputTokens: 12000),
      ],
      days: [
        for (var i = 0; i < 7; i++)
          DayUsage(base.subtract(Duration(days: 6 - i)), costs[i])
      ],
      budgets: [
        UsageBudget(
            id: 'daily',
            label: ar ? 'الميزانية اليومية' : 'Daily budget',
            spentUsd: 4.21,
            limitUsd: 5),
        UsageBudget(
            id: 'month',
            label: ar ? 'الميزانية الشهرية' : 'Monthly budget',
            spentUsd: 61.4,
            limitUsd: 50),
      ],
      mobileData: MobileDataUsage(
          usedBytes: 312 << 20, capBytes: 1 << 30, wifiOnly: wifiOnly),
      recorder: ar
          ? const {
              'الأحداث': '18,204',
              'المفقود': '0',
              'زمن الاستجابة p95': '41 ms'
            }
          : const {'Events': '18,204', 'Dropped': '0', 'Latency p95': '41 ms'},
    );
  }

  @override
  Future<void> setWifiOnly(bool value) async => wifiOnly = value;
}

const _arShort = ['ن', 'ث', 'ر', 'خ', 'ج', 'س', 'ح']; // Mon..Sun, one letter
const _weekdayKeys = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'];

/// Usage page: session card, per-model breakdown, budgets, mobile data, and
/// the kit's daily chart and recorder metrics.
class UsageScreen extends StatefulWidget {
  const UsageScreen({super.key, required this.source});
  final UsageSource source;
  @override
  State<UsageScreen> createState() => _UsageScreenState();
}

class _UsageScreenState extends State<UsageScreen> {
  ReevViewState _state = ReevViewState.loading;
  UsageSnapshot? _snap;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() => _state = ReevViewState.loading);
    try {
      final v = await widget.source.load();
      if (!mounted) return;
      setState(() {
        _snap = v;
        _state = v.isEmpty ? ReevViewState.empty : ReevViewState.content;
      });
    } catch (_) {
      if (mounted) setState(() => _state = ReevViewState.error);
    }
  }

  Future<void> _wifi(bool v) async {
    await widget.source.setWifiOnly(v);
    final cur = _snap!;
    if (!mounted) return;
    setState(() => _snap = UsageSnapshot(
          sessionCostUsd: cur.sessionCostUsd,
          models: cur.models,
          days: cur.days,
          budgets: cur.budgets,
          cacheHitRatio: cur.cacheHitRatio,
          recorder: cur.recorder,
          mobileData: MobileDataUsage(
              usedBytes: cur.mobileData.usedBytes,
              capBytes: cur.mobileData.capBytes,
              wifiOnly: v),
        ));
  }

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    return ScreenScaffold(
      title: s.t('usageTitle'),
      backLabel: s.t('back'),
      body: ReevStateView(
        state: _state,
        loading: const ReevSkeletonRows(count: 5),
        empty: ReevEmptyState(
          icon: Icons.insights_outlined,
          illustration: const ReevPanda(breathing: true),
          title: s.t('usageEmpty'),
        ),
        error: ReevErrorState(
            title: s.t('usageError'), retryLabel: s.t('retry'), onRetry: _load),
        content: _snap == null
            ? const SizedBox.shrink()
            : _content(context, s, _snap!),
      ),
    );
  }

  Widget _content(BuildContext context, ScreenStrings s, UsageSnapshot v) {
    final c = context.colors;
    final ty = context.typography;
    final totalCost = v.models.fold<double>(0, (a, m) => a + m.costUsd);
    return ListView(
      key: const Key('usage-list'),
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      children: [
        ScreenSectionTitle(s.t('session')),
        ReevUsageSummary(stats: [
          ReevUsageStat(
              label: s.t('cost'),
              value: s.usd(v.sessionCostUsd),
              icon: Icons.payments_outlined),
          ReevUsageStat(
              label: s.t('tokens'),
              value: s.compact(v.inputTokens + v.outputTokens),
              icon: Icons.data_object),
          ReevUsageStat(
              label: s.t('cacheHit'),
              value: v.cacheHitRatio == null
                  ? '--'
                  : percentRun((v.cacheHitRatio! * 100).round()),
              icon: Icons.bolt_outlined),
        ]),
        const SizedBox(height: ReevSpacing.s2),
        ReevRecorderMetrics(rows: [
          ReevUsageStat(label: s.t('input'), value: s.compact(v.inputTokens)),
          ReevUsageStat(label: s.t('output'), value: s.compact(v.outputTokens)),
        ]),
        const SizedBox(height: ReevSpacing.s6),
        ScreenSectionTitle(s.t('models')),
        ScreenCard(
          padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s4, vertical: ReevSpacing.s2),
          child: Column(children: [
            for (var i = 0; i < v.models.length; i++) ...[
              if (i > 0) Divider(height: 1, color: c.border),
              _ModelRow(
                  m: v.models[i],
                  share: totalCost == 0 ? 0 : v.models[i].costUsd / totalCost,
                  s: s),
            ],
          ]),
        ),
        const SizedBox(height: ReevSpacing.s6),
        ScreenSectionTitle(s.t('dailyHeader')),
        ReevUsageBarChart(
          barLabel: s.t('daily'),
          days: [
            for (final d in v.days)
              ReevUsageDay(
                label: s.ar
                    ? _arShort[d.day.weekday - 1]
                    : s.t(_weekdayKeys[d.day.weekday - 1]),
                value: d.costUsd,
                valueLabel: s.usd(d.costUsd),
              ),
          ],
        ),
        if (v.budgets.isNotEmpty) ...[
          const SizedBox(height: ReevSpacing.s6),
          ScreenSectionTitle(s.t('budgets')),
          for (final b in v.budgets) ...[
            _BudgetBar(b: b, s: s),
            const SizedBox(height: ReevSpacing.s2),
          ],
        ],
        const SizedBox(height: ReevSpacing.s4),
        ScreenSectionTitle(s.t('mobileData')),
        ScreenCard(
          child:
              Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(s.t('dataThisMonth'),
                style: ty.xs.copyWith(color: c.foregroundSubtle)),
            const SizedBox(height: ReevSpacing.s1),
            Text(
              '${s.bytes(v.mobileData.usedBytes)} / ${s.bytes(v.mobileData.capBytes)}',
              key: const Key('mobile-data-value'),
              textDirection: TextDirection.ltr,
              style: ty.lg.copyWith(color: c.foreground),
            ),
            const SizedBox(height: ReevSpacing.s2),
            _Bar(
                ratio: v.mobileData.capBytes == 0
                    ? 0
                    : v.mobileData.usedBytes / v.mobileData.capBytes),
            const SizedBox(height: ReevSpacing.s2),
            ConstrainedBox(
              constraints:
                  const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
              child: Row(children: [
                Expanded(
                  child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(s.t('wifiOnly'),
                            style: ty.base.copyWith(color: c.foreground)),
                        Text(s.t('wifiOnlyHint'),
                            style: ty.xs.copyWith(color: c.foregroundSubtle)),
                      ]),
                ),
                ReevSwitch(
                    key: const Key('wifi-only'),
                    value: v.mobileData.wifiOnly,
                    onChanged: _wifi,
                    semanticLabel: s.t('wifiOnly')),
              ]),
            ),
          ]),
        ),
        if (v.recorder.isNotEmpty) ...[
          const SizedBox(height: ReevSpacing.s6),
          ScreenSectionTitle(s.t('recorder')),
          ReevRecorderMetrics(rows: [
            for (final e in v.recorder.entries)
              ReevUsageStat(label: e.key, value: e.value)
          ]),
        ],
        const SizedBox(height: ReevSpacing.s6),
      ],
    );
  }
}

class _ModelRow extends StatelessWidget {
  const _ModelRow({required this.m, required this.share, required this.s});
  final ModelUsage m;
  final double share;
  final ScreenStrings s;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final ty = context.typography;
    return Semantics(
      label: '${m.name}, ${s.usd(m.costUsd)}, ${s.t('share', {
            'pct': (share * 100).round()
          })}',
      excludeSemantics: true,
      child: ConstrainedBox(
        constraints:
            const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
        child: Padding(
          padding:
              const EdgeInsetsDirectional.symmetric(vertical: ReevSpacing.s2),
          child:
              Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Row(children: [
              Expanded(
                  child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: Text(m.name,
                          textDirection: TextDirection.ltr,
                          style: ty.monoBase.copyWith(color: c.foreground)))),
              Text(s.usd(m.costUsd),
                  textDirection: TextDirection.ltr,
                  style: ty.monoBase.copyWith(color: c.foreground)),
            ]),
            const SizedBox(height: ReevSpacing.s1),
            Row(children: [
              Expanded(
                  child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: Text(
                          '${s.compact(m.inputTokens)} / ${s.compact(m.outputTokens)}',
                          textDirection: TextDirection.ltr,
                          style: ty.xs.copyWith(color: c.foregroundSubtle)))),
              Text(s.t('share', {'pct': (share * 100).round()}),
                  style: ty.xs.copyWith(color: c.foregroundSubtle)),
            ]),
            const SizedBox(height: ReevSpacing.s1),
            _Bar(ratio: share),
          ]),
        ),
      ),
    );
  }
}

class _BudgetBar extends StatelessWidget {
  const _BudgetBar({required this.b, required this.s});
  final UsageBudget b;
  final ScreenStrings s;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final ty = context.typography;
    final over = b.ratio > 1;
    final near = !over && b.ratio >= 0.8;
    final tone = over ? c.destructive : (near ? c.warning : c.accent);
    final status = over ? s.t('overBudget') : (near ? s.t('nearBudget') : null);
    return Semantics(
      label: '${b.label}, ${s.t('budgetOf', {
            'spent': s.usd(b.spentUsd),
            'limit': s.usd(b.limitUsd)
          })}${status == null ? '' : ', $status'}',
      excludeSemantics: true,
      child: ScreenCard(
        child:
            Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Row(children: [
            Expanded(
                child: Text(b.label,
                    style: ty.base.copyWith(color: c.foreground))),
            Text('${s.usd(b.spentUsd)} / ${s.usd(b.limitUsd)}',
                textDirection: TextDirection.ltr,
                style: ty.monoBase.copyWith(color: c.foregroundSubtle)),
          ]),
          const SizedBox(height: ReevSpacing.s2),
          _Bar(ratio: b.ratio, color: tone),
          if (status != null) ...[
            const SizedBox(height: ReevSpacing.s2),
            Row(children: [
              Icon(over ? Icons.error_outline : Icons.warning_amber_rounded,
                  size: 14, color: tone),
              const SizedBox(width: ReevSpacing.s1),
              Expanded(child: Text(status, style: ty.xs.copyWith(color: tone))),
            ]),
          ],
        ]),
      ),
    );
  }
}

class _Bar extends StatelessWidget {
  const _Bar({required this.ratio, this.color});
  final double ratio;
  final Color? color;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final r = ratio.clamp(0.0, 1.0);
    return ClipRRect(
      borderRadius: BorderRadius.circular(3),
      child: SizedBox(
        height: 6,
        child: Stack(children: [
          Positioned.fill(child: ColoredBox(color: c.border)),
          FractionallySizedBox(
              alignment: AlignmentDirectional.centerStart,
              widthFactor: r,
              child: ColoredBox(color: color ?? c.accent)),
        ]),
      ),
    );
  }
}
