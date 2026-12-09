/// The AskUserQuestion auto-resolution row: whether a question the agent asked answers itself once the
/// clock runs out.
///
/// The engine reads the switch from `<files>/agent/settings.json` (default on) and this row is the only
/// way a person can change it. It is written against the hub route rather than a local pref, because a
/// switch stored on the device is a switch the engine never sees - and one stored in a different file
/// than the engine boots from is a switch that silently comes back on at the next start.
///
/// Three rules the widget follows, each from a failure that has bitten this row:
///   - the switch shows what the FILE holds, never what was tapped. The value only moves when the
///     route answers, so a write that did not land cannot look landed.
///   - a failed write leaves the control where it was and says so. A switch that snaps back with no
///     message is indistinguishable from a bug, and a switch that stays put on a failed write is the
///     app telling him something happened that did not.
///   - with no route at all (desktop, a fixture, no hub) there is no row: a control with nowhere to
///     write is not a control.
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/ask_auto_resolution_wire.dart';
import '../widgets/parts.dart';
import 'common.dart';

class AskAutoResolutionRow extends StatefulWidget {
  const AskAutoResolutionRow({super.key, required this.scope});

  final SectionScope scope;

  @override
  State<AskAutoResolutionRow> createState() => _AskAutoResolutionRowState();
}

class _AskAutoResolutionRowState extends State<AskAutoResolutionRow> {
  /// The file's value, and null until the route has said what that is. Nothing is drawn as chosen
  /// before then, and the switch cannot be moved.
  bool? _enabled;
  bool _saving = false;

  /// One line under the row when the route could not be read or could not be written. Null means
  /// nothing to say.
  String? _note;
  bool _noteIsError = false;

  AskAutoResolutionWire? get _wire => widget.scope.env.askAutoResolutionWire;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    final wire = _wire;
    if (wire == null) return;
    try {
      final v = await wire(null);
      if (!mounted) return;
      setState(() {
        _enabled = v.enabled;
        _note = null;
        _noteIsError = false;
      });
    } on AskAutoResolutionRejected catch (e) {
      if (!mounted) return;
      setState(() {
        _note = e.message.isEmpty
            ? widget.scope.l.settingsDbSaveFailed
            : e.message;
        _noteIsError = true;
      });
    } on AskAutoResolutionUnavailable {
      if (!mounted) return;
      setState(() {
        // The switch stays where it is (unknown) rather than showing the default as if it were
        // the file's answer.
        _note = widget.scope.l.settingsDbSaveFailed;
        _noteIsError = true;
      });
    } catch (_) {
      // Anything else the wire throws is the same answer: nothing was read. Caught here so no
      // failure escapes into the zone with the control still claiming a value.
      if (!mounted) return;
      setState(() {
        _note = widget.scope.l.settingsDbSaveFailed;
        _noteIsError = true;
      });
    }
  }

  Future<void> _write(bool want) async {
    final wire = _wire;
    if (wire == null || _saving || _enabled == null) return;
    setState(() {
      _saving = true;
      _note = null;
      _noteIsError = false;
    });
    try {
      final v = await wire(want);
      if (!mounted) return;
      setState(() {
        _saving = false;
        // The file's value, not the tapped one: the route echoes what it stored.
        _enabled = v.enabled;
      });
    } on AskAutoResolutionRejected catch (e) {
      if (!mounted) return;
      setState(() {
        _saving = false;
        // Never move the control on a refusal: it stays on the file's last known value.
        _note = e.message.isEmpty
            ? widget.scope.l.settingsDbSaveFailed
            : e.message;
        _noteIsError = true;
      });
    } on AskAutoResolutionUnavailable {
      if (!mounted) return;
      setState(() {
        _saving = false;
        _note = widget.scope.l.settingsDbSaveFailed;
        _noteIsError = true;
      });
    } catch (_) {
      // The same answer as a refusal: the write did not land, the control does not move, and the
      // row says so. Caught here because the callback below hands this future to the framework as
      // fire-and-forget, and an error escaping there would be invisible on a disposed row.
      if (!mounted) return;
      setState(() {
        _saving = false;
        _note = widget.scope.l.settingsDbSaveFailed;
        _noteIsError = true;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    // No route at all: no row. A control with nowhere to write is not a control.
    if (_wire == null) return const SizedBox.shrink();
    final colors = context.colors;
    final t = context.typography;
    final l = widget.scope.l;
    final note = _note;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SettingsRow(
          label: l.settingsAskUserQuestionAutoResolution,
          description: l.settingsAskUserQuestionAutoResolutionDescription,
          // `SettingsSwitch` directly rather than the `switchControl` helper: the helper's third
          // parameter is a non-nullable ValueChanged, so it cannot express a disabled switch, and
          // widening a shared helper for one row would push this row's case onto every caller.
          // What matters here is exactly that the switch does nothing before the file has been read
          // and while a write is in flight, so it is genuinely disabled then. The wrapper is
          // fire-and-forget only because `_write` never completes with an error: every outcome,
          // including a throw it did not name, sets the failure state and leaves the switch on the
          // file's last value before the future ends.
          control: SettingsSwitch(
            label: l.settingsAskUserQuestionAutoResolution,
            value: _enabled ?? false,
            onChanged: _enabled == null || _saving
                ? null
                : (v) => unawaited(_write(v)),
          ),
        ),
        // The note sits under the row rather than in its detail slot so the row keeps the same
        // label-and-switch line it has when there is nothing to say.
        if (note != null)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(18, 0, 18, 10),
            child: Text(
              note,
              key: const Key('ask-auto-resolution-note'),
              style: t.xs.copyWith(
                color: _noteIsError
                    ? colors.destructive
                    : colors.foregroundSubtle,
              ),
            ),
          ),
      ],
    );
  }
}
