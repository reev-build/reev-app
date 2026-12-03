import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';

/// Inline model + reasoning-effort override for a read-only subagent profile
/// (built-in or plugin). Saves on change, rolls back on error, and offers the
/// default entry first, which clears the override (reference:
/// SubagentModelOverrideControl in SubagentsSection.tsx).
class SubagentModelOverride extends StatefulWidget {
  const SubagentModelOverride({
    super.key,
    required this.agent,
    required this.models,
    required this.loading,
    required this.onChange,
  });
  final SubagentItem agent;
  final List<SubagentModelChoice> models;
  final bool loading;

  /// Returns an error text, or null on success.
  final Future<String?> Function(SubagentModelSel? sel) onChange;

  @override
  State<SubagentModelOverride> createState() => _SubagentModelOverrideState();
}

class _SubagentModelOverrideState extends State<SubagentModelOverride> {
  late SubagentModelSel? _sel = widget.agent.modelOverride;
  bool _pending = false;
  String? _error;

  @override
  void didUpdateWidget(SubagentModelOverride old) {
    super.didUpdateWidget(old);
    if (old.agent.modelOverride != widget.agent.modelOverride && !_pending) {
      _sel = widget.agent.modelOverride;
    }
  }

  static const _inherit = '';

  /// The hub sends bare level ids ("low", "high"); labels come from the
  /// existing thought-level strings, raw id when unknown.
  static String levelLabel(ReevL10n l, String v) => switch (v) {
    'minimal' => l.chatToolbarThoughtLevelValueMinimal,
    'low' => l.chatToolbarThoughtLevelValueLow,
    'medium' => l.chatToolbarThoughtLevelValueMedium,
    'high' => l.chatToolbarThoughtLevelValueHigh,
    'xhigh' => l.chatToolbarThoughtLevelValueXhigh,
    'max' => l.chatToolbarThoughtLevelValueMax,
    _ => v,
  };
  String _key(String p, String m) => '$p\u0000$m';

  SubagentModelChoice? _choice(SubagentModelSel? s) {
    if (s == null) return null;
    for (final m in widget.models) {
      if (m.providerId == s.providerId && m.modelId == s.modelId) return m;
    }
    return null;
  }

  Future<void> _persist(SubagentModelSel? next) async {
    if (_pending) return;
    final prev = _sel;
    setState(() {
      _sel = next;
      _pending = true;
      _error = null;
    });
    String? err;
    try {
      err = await widget.onChange(next);
    } catch (e) {
      err = '$e';
    }
    if (!mounted) return;
    setState(() {
      _pending = false;
      if (err != null) {
        _sel = prev; // rollback
        _error = err;
      }
    });
  }

  void _pickModel(String v) {
    if (v == _inherit) {
      if (_sel != null) _persist(null);
      return;
    }
    final i = v.indexOf('\u0000');
    final pid = v.substring(0, i), mid = v.substring(i + 1);
    if (_sel?.providerId == pid && _sel?.modelId == mid) return;
    final c = widget.models.cast<SubagentModelChoice?>().firstWhere(
      (m) => m!.providerId == pid && m.modelId == mid,
      orElse: () => null,
    );
    // The control shows the model's registry default level, so persist the
    // same value (never a level the UI shows but the selection lacks).
    final level = c == null || c.levels.isEmpty ? null : c.pickDefaultLevel();
    _persist(SubagentModelSel(pid, mid, level));
  }

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    final cur = _sel;
    final choice = _choice(cur);
    final stale = cur != null && choice == null && !widget.loading;
    final curKey = cur == null ? _inherit : _key(cur.providerId, cur.modelId);
    final options = <({String value, String label})>[
      (value: _inherit, label: l.settingsSubagentsModelDefaultMain),
      for (final m in widget.models)
        (
          value: _key(m.providerId, m.modelId),
          label: m.providerName.isEmpty ? m.label : '${m.providerName} / ${m.label}',
        ),
      // Override points at a model that is no longer offered: show the
      // select-model hint instead of a stale name.
      if (stale) (value: curKey, label: l.settingsSubagentsModelSelect),
    ];
    final levels = choice?.levels ?? const [];
    Widget? reasoning;
    if (cur != null && choice != null) {
      if (levels.isNotEmpty) {
        final sel = levels.any((x) => x.value == cur.reasoningLevel)
            ? cur.reasoningLevel!
            : choice.pickDefaultLevel();
        reasoning = SettingsSelect<String>(
          key: ValueKey('subagent.reasoning.${widget.agent.name}'),
          value: sel,
          options: [
            // The hub sends the wire level; config's map turns it into the
            // level name the rest of the app shows ("low" -> "minimal").
            for (final x in levels)
              (
                value: x.value,
                label: levelLabel(l, choice.levelMap[x.value] ?? x.value),
              ),
          ],
          width: 132,
          semanticLabel: l.settingsSubagentsFormValidationThoughtLevelUnavailable,
          onChanged: _pending
              ? null
              : (v) {
                  if (v != cur.reasoningLevel) {
                    _persist(SubagentModelSel(cur.providerId, cur.modelId, v));
                  }
                },
        );
      }
    } else if (cur != null && widget.loading) {
      reasoning = const SizedBox(
        width: 20,
        height: 20,
        child: CircularProgressIndicator(strokeWidth: 2),
      );
    }
    final effective = widget.agent.modelSelection;
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(14, 0, 14, 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            spacing: 8,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 260),
                child: SettingsSelect<String>(
                  key: ValueKey('subagent.model.${widget.agent.name}'),
                  value: curKey,
                  options: options,
                  semanticLabel: l.settingsSubagentsFormModelLabel,
                  onChanged: _pending ? null : _pickModel,
                ),
              ),
              ?reasoning,
            ],
          ),
          if (cur == null && effective != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: 4),
              child: Text(
                '\u2066${effective.modelId}\u2069',
                style: t.xs.copyWith(color: c.foregroundSubtle),
              ),
            ),
          if (_error != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: 4),
              child: Text(
                _error!,
                key: ValueKey('subagent.modelError.${widget.agent.name}'),
                style: t.sm.copyWith(color: c.destructive),
              ),
            ),
        ],
      ),
    );
  }
}
