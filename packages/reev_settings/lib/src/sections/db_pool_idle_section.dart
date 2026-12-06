/// The 2P pool idle-window row: how long a warm database connection may sit unused before the worker
/// closes it.
///
/// The worker reads `dbPoolIdleMinutes` from the settings file at every idle check, default 90,
/// accepted 0..=1440, 0 = never close
/// (backend/crates/reev-services/src/db_profile.rs:10, backend/crates/reev-protocol/src/settings_file.rs:292).
/// This row is the only way a person can change it, and it is written against the hub route rather
/// than a local pref, because a row that stores a number nothing reads is a shell.
///
/// Three rules, each from a failure that has bitten before:
///   - the number shown is what the FILE holds. After a save the field is refilled from the route's
///     answer, not from what was typed, so a hub that stored something else cannot hide behind the
///     field.
///   - a value that is the worker's default is labelled as a default, and 0 is labelled as "never
///     closes", because 0 minutes and 90 minutes are different promises to a person.
///   - a number outside the range is refused with the range, never clamped, and when the route is not
///     there the row says it cannot save right now instead of snapping back silently.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/db_pool_idle_wire.dart';
import 'common.dart';

class DbPoolIdleSection extends StatefulWidget {
  const DbPoolIdleSection({super.key, required this.scope});

  final SectionScope scope;

  @override
  State<DbPoolIdleSection> createState() => _DbPoolIdleSectionState();
}

class _DbPoolIdleSectionState extends State<DbPoolIdleSection> {
  final _controller = TextEditingController();
  bool _loading = true;
  bool _saving = false;

  /// One line under the field: the saved state, the default state, a refusal, or "cannot save right
  /// now". Null means nothing to say.
  String? _note;
  bool _noteIsError = false;

  DbPoolIdleWire? get _wire => widget.scope.env.dbPoolIdleWire;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  /// The note for a value the route reported, in the order that keeps a fault from looking like a
  /// decision.
  ({String? text, bool isError}) _noteFor(DbPoolIdleValue v) {
    final l = widget.scope.l;
    if (v.fault != null)
      return (text: l.settingsDbPoolIdleIgnored, isError: true);
    if (v.isDefault) {
      return (
        text: l.settingsDbPoolIdleDefaultLabel('${v.minutes}'),
        isError: false,
      );
    }
    if (v.neverCloses) {
      return (text: l.settingsDbPoolIdleNeverClosesLabel, isError: false);
    }
    return (text: l.commonSaved, isError: false);
  }

  void _apply(DbPoolIdleValue v) {
    final n = _noteFor(v);
    setState(() {
      _loading = false;
      _saving = false;
      _controller.text = '${v.minutes}';
      _note = n.text;
      _noteIsError = n.isError;
    });
  }

  Future<void> _load() async {
    final wire = _wire;
    if (wire == null) return;
    try {
      final v = await wire(null);
      if (!mounted) return;
      _apply(v);
    } on DbPoolIdleRejected {
      if (!mounted) return;
      setState(() => _loading = false);
    } on DbPoolIdleUnavailable {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _note = widget.scope.l.settingsDbPoolIdleCannotSave;
        _noteIsError = true;
      });
    }
  }

  Future<void> _save() async {
    final wire = _wire;
    if (wire == null || _saving) return;
    final typed = int.tryParse(_controller.text.trim());
    // Only a non-number is refused here. The range belongs to the route, which answers 400 with the
    // range and the value it refused; a client-side range would be a second opinion that can disagree
    // with the file.
    if (typed == null) {
      setState(() {
        _note = widget.scope.l.settingsDbPoolIdleInvalidNumber(
          '$dbPoolIdleMinMinutes',
          '$dbPoolIdleMaxMinutes',
        );
        _noteIsError = true;
      });
      return;
    }
    setState(() {
      _saving = true;
      _note = null;
      _noteIsError = false;
    });
    try {
      final v = await wire(typed);
      if (!mounted) return;
      _apply(v);
    } on DbPoolIdleRejected catch (e) {
      if (!mounted) return;
      setState(() {
        _saving = false;
        _note = e.message.isEmpty
            ? widget.scope.l.settingsDbPoolIdleInvalidNumber(
                '${e.min}',
                '${e.max}',
              )
            : e.message;
        _noteIsError = true;
      });
    } on DbPoolIdleUnavailable {
      if (!mounted) return;
      setState(() {
        _saving = false;
        // Never silently revert: say it did not save.
        _note = widget.scope.l.settingsDbPoolIdleCannotSave;
        _noteIsError = true;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final wire = _wire;
    // No route at all (desktop, a fixture, no hub): no row. A control with nowhere to write is not a
    // control, and an empty gap where one would be is worse than nothing.
    if (wire == null) return const SizedBox.shrink();
    final colors = context.colors;
    final t = context.typography;
    final note = _note;
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: colors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            widget.scope.l.settingsDbPoolIdleTitle,
            style: t.base.copyWith(
              color: colors.foreground,
              fontWeight: FontWeight.w500,
            ),
          ),
          const SizedBox(height: 4),
          Text(
            widget.scope.l.settingsDbPoolIdleSubtitle,
            style: t.sm.copyWith(color: colors.foregroundSubtle, height: 1.4),
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              SizedBox(
                width: 96,
                child: TextField(
                  key: const Key('db-pool-idle-field'),
                  controller: _controller,
                  enabled: !_loading && !_saving,
                  keyboardType: TextInputType.number,
                  textInputAction: TextInputAction.done,
                  onSubmitted: (_) => _save(),
                  onEditingComplete: _save,
                  decoration: const InputDecoration(
                    isDense: true,
                    border: OutlineInputBorder(),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              Text(
                widget.scope.l.commonUnitMinutes,
                style: t.sm.copyWith(color: colors.foregroundSubtle),
              ),
              const Spacer(),
              if (_saving)
                SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(
                    strokeWidth: 2,
                    color: colors.foregroundSubtle,
                  ),
                )
              else
                TextButton(
                  key: const Key('db-pool-idle-save'),
                  onPressed: _loading ? null : _save,
                  child: Text(widget.scope.l.commonSave),
                ),
            ],
          ),
          if (note != null) ...[
            const SizedBox(height: 6),
            Text(
              note,
              key: const Key('db-pool-idle-note'),
              style: t.xs.copyWith(
                color: _noteIsError
                    ? colors.destructive
                    : colors.foregroundSubtle,
              ),
            ),
          ],
        ],
      ),
    );
  }
}
