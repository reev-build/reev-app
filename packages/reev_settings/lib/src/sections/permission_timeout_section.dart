/// The permission-timeout row: how long an unanswered permission prompt waits
/// before it denies itself.
///
/// The engine reads `permissionTimeoutSeconds` from the settings file, default
/// 120, accepted range 30-3600 (inproc.rs:11-21). This row is the only way a
/// person can change it, and it is written against the hub route rather than a
/// local pref, because a row that stores a number nothing reads is a shell.
///
/// Three rules the widget follows, each from a failure that has bitten before:
///   - the number shown is what the FILE holds. After a save the field is
///     refilled from the route's answer, not from what was typed, so the file
///     stays the truth and a hub that stored something else cannot hide.
///   - a value that is the engine's default is labelled as a default, not shown
///     as if the person had chosen it. 120-as-default is an absence; 120-as-a-
///     setting is a decision.
///   - a number outside the range is refused with the range, never clamped. And
///     when the route is not there the row says it cannot save right now instead
///     of snapping back silently, because a control that reverts with no message
///     is indistinguishable from a bug.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/permission_timeout_wire.dart';
import 'common.dart';

/// The row's words. Defaults are English and are meant to be replaced by the
/// l10n batch; the placeholders are named so a translation can reorder them.
class PermissionTimeoutStrings {
  const PermissionTimeoutStrings({
    this.title = 'Permission timeout',
    this.subtitle =
        'How long an unanswered permission request waits before it is denied.',
    this.defaultLabel = 'Default: {seconds} seconds',
    this.savedLabel = 'Saved',
    this.saveLabel = 'Save',
    this.invalidRange = 'Enter a whole number from {min} to {max} seconds.',
    this.cannotSave =
        'Cannot save right now. The current timeout is unchanged.',
    this.unit = 'seconds',
  });

  final String title;
  final String subtitle;

  /// Shown under the field when the file has no value of its own.
  final String defaultLabel;
  final String savedLabel;
  final String saveLabel;
  final String invalidRange;
  final String cannotSave;
  final String unit;

  String _fill(String s, Map<String, String> v) =>
      v.entries.fold(s, (out, e) => out.replaceAll('{${e.key}}', e.value));
}

class PermissionTimeoutSection extends StatefulWidget {
  const PermissionTimeoutSection({
    super.key,
    required this.scope,
    this.strings = const PermissionTimeoutStrings(),
  });

  final SectionScope scope;
  final PermissionTimeoutStrings strings;

  @override
  State<PermissionTimeoutSection> createState() =>
      _PermissionTimeoutSectionState();
}

class _PermissionTimeoutSectionState extends State<PermissionTimeoutSection> {
  final _controller = TextEditingController();
  bool _loading = true;
  bool _saving = false;

  /// One line under the field: the saved state, the default state, a refusal, or
  /// "cannot save right now". Null means nothing to say.
  String? _note;
  bool _noteIsError = false;

  PermissionTimeoutWire? get _wire => widget.scope.env.permissionTimeoutWire;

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

  Future<void> _load() async {
    final wire = _wire;
    if (wire == null) return;
    try {
      final v = await wire(null);
      if (!mounted) return;
      setState(() {
        _loading = false;
        _controller.text = '${v.seconds}';
        _note = v.isDefault
            ? widget.strings._fill(widget.strings.defaultLabel, {
                'seconds': '${v.seconds}',
              })
            : widget.strings.savedLabel;
        _noteIsError = false;
      });
    } on PermissionTimeoutRejected {
      if (!mounted) return;
      setState(() => _loading = false);
    } on PermissionTimeoutUnavailable {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _note = widget.strings.cannotSave;
        _noteIsError = true;
      });
    }
  }

  Future<void> _save() async {
    final wire = _wire;
    if (wire == null || _saving) return;
    final text = _controller.text.trim();
    final typed = int.tryParse(text);
    // Only a non-number is refused here. The range belongs to the route: it
    // answers 400 with the range and the value it refused, and that answer is
    // what the row shows. A client-side range would be a second opinion that
    // can disagree with the file.
    if (typed == null) {
      setState(() {
        _note = widget.strings._fill(widget.strings.invalidRange, {
          'min': '$permissionTimeoutMinSeconds',
          'max': '$permissionTimeoutMaxSeconds',
        });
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
      setState(() {
        _saving = false;
        // The file's value, not the typed one: the route echoes what it stored.
        _controller.text = '${v.seconds}';
        _note = v.isDefault
            ? widget.strings._fill(widget.strings.defaultLabel, {
                'seconds': '${v.seconds}',
              })
            : widget.strings.savedLabel;
        _noteIsError = false;
      });
    } on PermissionTimeoutRejected catch (e) {
      if (!mounted) return;
      setState(() {
        _saving = false;
        _note = e.message.isEmpty
            ? widget.strings._fill(widget.strings.invalidRange, {
                'min': '${e.min}',
                'max': '${e.max}',
              })
            : e.message;
        _noteIsError = true;
      });
    } on PermissionTimeoutUnavailable {
      if (!mounted) return;
      setState(() {
        _saving = false;
        // Never silently revert: say it did not save.
        _note = widget.strings.cannotSave;
        _noteIsError = true;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final wire = _wire;
    // No route at all (desktop, a fixture, no hub): no row. A control with
    // nowhere to write is not a control.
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
            widget.strings.title,
            style: t.base.copyWith(
              color: colors.foreground,
              fontWeight: FontWeight.w500,
            ),
          ),
          const SizedBox(height: 4),
          Text(
            widget.strings.subtitle,
            style: t.sm.copyWith(color: colors.foregroundSubtle, height: 1.4),
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              SizedBox(
                width: 96,
                child: TextField(
                  key: const Key('permission-timeout-field'),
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
                widget.strings.unit,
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
                  key: const Key('permission-timeout-save'),
                  onPressed: _loading ? null : _save,
                  child: Text(widget.strings.saveLabel),
                ),
            ],
          ),
          if (note != null) ...[
            const SizedBox(height: 6),
            Text(
              note,
              key: const Key('permission-timeout-note'),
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
