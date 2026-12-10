/// Personalization: the person's own standing instructions, as one document.
///
/// The file is `<files>/.zcode/AGENTS.md`, and the engine puts it first in every session's system prompt
/// (`instr_glue.rs::project_instructions` -> `reev_extensions::instructions::load_order`), so what is
/// saved here is what the next session reads. A session already running keeps the text it started with;
/// that is the engine's rule, not this widget's, and the description says so.
///
/// Four rules the widget follows, each from a failure that has bitten this shape of screen:
///   - a read that failed is not an empty document. The editor does not exist until a read has
///     succeeded: an editor with a blank baseline is one save away from overwriting a file the person
///     never saw. A failed read shows the reason and a retry, never an empty field.
///   - the counter and the cap count the same thing: UTF-8 bytes, not characters. The route enforces
///     the cap; this widget only refuses to offer a save it knows will be refused, and shows the size
///     it is counting.
///   - the save is explicit, and the baseline moves only when the route says the file holds the text.
///     The wire compares what was sent with what the file holds and throws when they differ, so a 200
///     that wrote nothing shows up as a failed save with the text still in the editor.
///   - with no route at all (web, desktop, a fixture) there is no editor: a control with nowhere to
///     write is not a control. The section says where the editor lives instead.
library;

import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/user_instructions_wire.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// The editor's fixed minimum height. The field grows past it as the document does; a document
/// editor that starts four lines tall makes a long file feel like a mistake.
const _editorMinHeight = 220.0;

enum _Phase { loading, ready, failed, noRoute }

class PersonalizationSection extends StatefulWidget {
  const PersonalizationSection({super.key, required this.scope});

  final SectionScope scope;

  @override
  State<PersonalizationSection> createState() => _PersonalizationSectionState();
}

class _PersonalizationSectionState extends State<PersonalizationSection> {
  final _controller = TextEditingController();
  _Phase _phase = _Phase.loading;

  /// What the file holds, as the last read or save reported it. The editor is dirty when the text
  /// differs from this; nothing else makes it dirty.
  String _baseline = '';
  int _maxBytes = 100 * 1024;
  bool _saving = false;

  /// One line under the editor: saved, a refusal, a save that did not land, or "cannot save right
  /// now". Null means nothing to say.
  String? _note;
  bool _noteIsError = false;

  UserInstructionsWire? get _wire => widget.scope.env.userInstructionsWire;

  @override
  void initState() {
    super.initState();
    if (_wire == null) {
      _phase = _Phase.noRoute;
    } else {
      _load();
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final wire = _wire;
    if (wire == null) return;
    setState(() {
      _phase = _Phase.loading;
      _note = null;
      _noteIsError = false;
    });
    try {
      final doc = await wire(null);
      if (!mounted) return;
      setState(() {
        _phase = _Phase.ready;
        _baseline = doc.content;
        _controller.text = doc.content;
        _maxBytes = doc.maxBytes;
      });
    } on UserInstructionsRejected catch (e) {
      if (!mounted) return;
      setState(() {
        _phase = _Phase.failed;
        _note = e.message.isEmpty
            ? widget.scope.l.settingsPersonalizationLoadFailed
            : e.message;
        _noteIsError = true;
      });
    } on UserInstructionsUnavailable {
      if (!mounted) return;
      setState(() {
        _phase = _Phase.failed;
        _note = widget.scope.l.settingsPersonalizationLoadFailed;
        _noteIsError = true;
      });
    } on UserInstructionsNotLanded {
      // A read cannot fail this way; if a future wire routes a read through it, it is still a failed
      // read rather than an empty document.
      if (!mounted) return;
      setState(() {
        _phase = _Phase.failed;
        _note = widget.scope.l.settingsPersonalizationLoadFailed;
        _noteIsError = true;
      });
    }
  }

  int get _bytes => utf8.encode(_controller.text).length;
  bool get _overLimit => _bytes > _maxBytes;
  bool get _dirty => _phase == _Phase.ready && _controller.text != _baseline;
  bool get _canSave => _dirty && !_overLimit && !_saving;

  Future<void> _save() async {
    final wire = _wire;
    if (wire == null || !_canSave) return;
    final sent = _controller.text;
    setState(() {
      _saving = true;
      _note = null;
      _noteIsError = false;
    });
    try {
      final doc = await wire(sent);
      if (!mounted) return;
      setState(() {
        _saving = false;
        // The file's text, not the typed one: the route read the file back and the wire compared it,
        // so these are the same string or the wire would have thrown.
        _baseline = doc.content;
        _controller.text = doc.content;
        _maxBytes = doc.maxBytes;
        _note = widget.scope.l.settingsPersonalizationSaved;
        _noteIsError = false;
      });
    } on UserInstructionsNotLanded catch (e) {
      if (!mounted) return;
      setState(() {
        _saving = false;
        _note = widget.scope.l.settingsPersonalizationSaveNotLanded(
          '${e.expectedBytes}',
          '${e.storedBytes}',
        );
        _noteIsError = true;
      });
    } on UserInstructionsRejected catch (e) {
      if (!mounted) return;
      setState(() {
        _saving = false;
        _note = e.code == 'user_instructions_too_large'
            ? widget.scope.l.settingsPersonalizationSizeOverLimit
            : (e.message.isEmpty
                  ? widget.scope.l.settingsPersonalizationSaveFailed
                  : e.message);
        _noteIsError = true;
      });
    } on UserInstructionsUnavailable {
      if (!mounted) return;
      setState(() {
        _saving = false;
        _note = widget.scope.l.settingsPersonalizationCannotSave;
        _noteIsError = true;
      });
    }
  }

  void _cancel() {
    setState(() {
      _controller.text = _baseline;
      _note = null;
      _noteIsError = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    if (_phase == _Phase.noRoute) {
      return Text(
        l.settingsPersonalizationLocalOnly,
        style: t.base.copyWith(color: c.foregroundSubtle),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          l.settingsPersonalizationDescription,
          style: t.base.copyWith(color: c.foregroundSubtle),
        ),
        const SizedBox(height: 12),
        if (_phase == _Phase.loading)
          Text(
            l.settingsPersonalizationLoading,
            style: t.base.copyWith(color: c.foregroundSubtle),
          )
        else if (_phase == _Phase.failed)
          Row(
            children: [
              Expanded(
                child: Text(
                  _note ?? l.settingsPersonalizationLoadFailed,
                  style: t.base.copyWith(color: c.destructive),
                ),
              ),
              SettingsPillButton(label: l.commonRetry, onPressed: _load),
            ],
          )
        else ...[
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: _editorMinHeight),
            child: ReevTextField(
              controller: _controller,
              hint: l.settingsPersonalizationPlaceholder,
              maxLines: null,
              mobileInputSafe: false,
              onChanged: (_) => setState(() {}),
            ),
          ),
          const SizedBox(height: 8),
          Row(
            children: [
              Expanded(
                child: Text(
                  _overLimit
                      ? l.settingsPersonalizationSizeOverLimit
                      : (_dirty
                            ? l.settingsPersonalizationDirty
                            : (_note ?? '')),
                  style: t.sm.copyWith(
                    color: _overLimit || _noteIsError
                        ? c.destructive
                        : c.foregroundSubtle,
                  ),
                ),
              ),
              const SizedBox(width: 8),
              Text(
                l.settingsPersonalizationSizeCount(
                  _kiloBytes(_bytes),
                  _kiloBytes(_maxBytes),
                ),
                style: t.sm.copyWith(
                  color: _overLimit ? c.destructive : c.foregroundSubtle,
                ),
              ),
            ],
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              SettingsPillButton(
                label: l.commonSave,
                primary: true,
                onPressed: _canSave ? _save : null,
              ),
              const SizedBox(width: 8),
              SettingsPillButton(
                label: l.commonCancel,
                onPressed: _dirty && !_saving ? _cancel : null,
              ),
            ],
          ),
          if (_note != null && _noteIsError) ...[
            const SizedBox(height: 8),
            Text(_note!, style: t.sm.copyWith(color: c.destructive)),
          ],
        ],
      ],
    );
  }
}

/// Bytes as the reference's counter words them: rounded up to whole KB, so a file one byte over a
/// kilobyte boundary does not read as if it were under it.
String _kiloBytes(int bytes) => '${(bytes / 1024).ceil()} KB';
