import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'budget_text.dart';
import 'common.dart';

/// Spending budget card, rendered under the Usage stats (same structure as
/// DbProfileSection: stateful, listens to the controller, hooks return an
/// error text or null). Shows the current limit and spend, sets or removes
/// the limit, and approves an overrun once the hard stop has fired.
class BudgetSection extends StatefulWidget {
  const BudgetSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<BudgetSection> createState() => _BudgetSectionState();
}

class _BudgetSectionState extends State<BudgetSection> {
  final _limit = TextEditingController();
  UsageBudget? _seen;
  bool _busy = false;
  bool _invalid = false;
  String? _msg;
  bool _msgOk = false;

  SettingsController get _c => widget.scope.c;

  @override
  void initState() {
    super.initState();
    _c.addListener(_sync);
    _seed(_c.budget);
  }

  @override
  void dispose() {
    _c.removeListener(_sync);
    _limit.dispose();
    super.dispose();
  }

  /// Seeded once from the first budget; later reads refresh the status only
  /// and never overwrite what the user is typing.
  void _sync() {
    if (_seen == null && _c.budget != null) _seed(_c.budget);
    if (mounted) setState(() {});
  }

  void _seed(UsageBudget? b) {
    _seen = b;
    final v = b?.limitUsd;
    _limit.text = v == null ? '' : _trim(v);
  }

  static String _trim(double v) =>
      v == v.roundToDouble() ? v.toStringAsFixed(0) : v.toString();

  Future<void> _run(Future<String?> Function() job, String okText) async {
    setState(() {
      _busy = true;
      _msg = null;
    });
    final err = await job();
    if (!mounted) return;
    setState(() {
      _busy = false;
      _msgOk = err == null;
      _msg = err ?? okText;
    });
  }

  Future<void> _save() async {
    final h = _c.onBudgetSet;
    if (h == null) return;
    final v = double.tryParse(_limit.text.trim());
    if (v == null || v <= 0) {
      setState(() => _invalid = true);
      return;
    }
    setState(() => _invalid = false);
    await _run(() => h(v), widget.scope.l.settingsBudgetSaved);
  }

  Future<void> _remove() async {
    final h = _c.onBudgetSet;
    if (h == null) return;
    final ok = widget.scope.l.settingsBudgetSaved;
    setState(() => _invalid = false);
    await _run(() => h(null), ok);
    if (mounted && _msgOk) _limit.clear();
  }

  Future<void> _approve() async {
    final h = _c.onBudgetApprove;
    if (h == null) return;
    final l = widget.scope.l;
    final loc = BudgetLocal.of(context);
    setState(() {
      _busy = true;
      _msg = null;
    });
    final r = await h();
    if (!mounted) return;
    setState(() {
      _busy = false;
      _msgOk = r.error == null;
      // The daily sentence states a fact read after the approve (a daily row
      // approved in a fresh budget.get). If that re-read failed (null), fall
      // back to what the warning already told the user before the tap.
      final daily = r.dailyLifted ?? (_c.budget?.approveLiftsDaily ?? false);
      _msg = r.error ?? (daily ? loc.dailyLifted : l.settingsBudgetApproved);
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final loc = BudgetLocal.of(context);
    final c = context.colors;
    final t = context.typography;
    final b = _c.budget;
    if (b == null && _c.budgetLoad.phase != LoadPhase.ready) {
      // Not loaded or channel missing: say so, never show "no limit".
      return SettingsLoadStateBody(load: _c.budgetLoad);
    }
    if (b == null) {
      return Text(l.settingsBudgetUnavailable, style: t.sm.copyWith(color: c.foregroundSubtle));
    }
    final spentText = b.spentUsd == null ? '-' : formatUsd(b.spentUsd!);
    final limitText = b.limitUsd == null ? l.settingsBudgetNoLimit : formatUsd(b.limitUsd!);
    return Column(
      key: const ValueKey('budget-section'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SettingsSubheading(title: l.settingsBudgetTitle),
        const SizedBox(height: 8),
        Text(l.settingsBudgetDescription, style: t.sm.copyWith(color: c.foregroundSubtle, height: 1.4)),
        const SizedBox(height: 12),
        SettingsGroupCard(
          children: [
            SettingsRow(
              wide: true,
              label: l.settingsBudgetCurrentLimit,
              description: '${l.settingsBudgetSpent}: $spentText',
              control: Text(
                limitText,
                key: const ValueKey('budget-limit-text'),
                style: t.base.copyWith(color: c.foreground, fontWeight: FontWeight.w600),
              ),
            ),
            if (b.blocking || b.overrunApproved)
              Padding(
                padding: const EdgeInsetsDirectional.symmetric(horizontal: 18, vertical: 10),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(
                      b.blocking
                          ? budgetExceededText(l, BudgetExceeded.from(b))
                          : l.settingsBudgetApprovedNote,
                      key: const ValueKey('budget-status'),
                      style: t.sm.copyWith(
                        color: b.blocking ? c.destructive : c.foregroundSubtle,
                        height: 1.4,
                      ),
                    ),
                    if (b.blocking && _c.onBudgetApprove != null) ...[
                      if (b.approveLiftsDaily)
                        Padding(
                          padding: const EdgeInsets.only(top: 8),
                          child: Text(
                            loc.dailyLiftWarning,
                            key: const ValueKey('budget-approve-warning'),
                            style: t.sm.copyWith(color: c.foreground, height: 1.4),
                          ),
                        ),
                      const SizedBox(height: 8),
                      Align(
                        alignment: AlignmentDirectional.centerStart,
                        child: SettingsPillButton(
                          key: const ValueKey('budget-approve'),
                          label: l.settingsBudgetApprove,
                          onPressed: _busy ? null : _approve,
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            if (_c.onBudgetSet != null)
              Padding(
                padding: const EdgeInsetsDirectional.symmetric(horizontal: 18, vertical: 10),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(l.settingsBudgetLimitField, style: t.sm.copyWith(color: c.foregroundSubtle)),
                    const SizedBox(height: 6),
                    SettingsTextField(controller: _limit, hint: '10'),
                    if (_invalid)
                      Padding(
                        padding: const EdgeInsets.only(top: 6),
                        child: Text(
                          l.settingsBudgetInvalid,
                          key: const ValueKey('budget-invalid'),
                          style: t.sm.copyWith(color: c.destructive),
                        ),
                      ),
                    const SizedBox(height: 10),
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: [
                        SettingsPillButton(
                          key: const ValueKey('budget-save'),
                          label: l.settingsBudgetSave,
                          onPressed: _busy ? null : _save,
                        ),
                        if (b.hasLimit)
                          SettingsPillButton(
                            key: const ValueKey('budget-remove'),
                            label: l.settingsBudgetRemove,
                            onPressed: _busy ? null : _remove,
                          ),
                      ],
                    ),
                    if (_msg != null)
                      Padding(
                        padding: const EdgeInsets.only(top: 8),
                        child: Text(
                          _msg!,
                          key: const ValueKey('budget-msg'),
                          style: t.sm.copyWith(color: _msgOk ? c.foregroundSubtle : c.destructive),
                        ),
                      ),
                  ],
                ),
              ),
          ],
        ),
      ],
    );
  }
}
