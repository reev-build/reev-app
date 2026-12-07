/// Run save slots, ported from project-workflow/WorkflowRunSaveControls.tsx,
/// WorkflowRunPaneSaveSlots.tsx, components/workflow-timeline/
/// {WorkflowSavePopover,WorkflowSaveFields}.tsx.
///
/// Two slots behind ONE controller: leading = "Saved" chip (a fact about the
/// file, neutral not green), trailing = "Save" / "Run again" (only when
/// [canSave]: read-only + gray gates open, run completed). The anchored
/// popover of the desktop original is a bottom sheet here (INFERRED mobile
/// mapping). The launch dialog is a closed seam ([onRequestLaunch]) owned by
/// the saved-workflows (settings) lane; without it a launch runs directly
/// with the args the run used.
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/workflow_run_save.dart';

typedef WorkflowRunSaveSlotsBuilder = Widget Function(
    BuildContext context, Widget? leading, Widget? trailing);

/// Launch dialog seam: the saved-workflows lane shows its arg form and calls
/// [submit] with the collected args. Return when the dialog is closed.
typedef WorkflowLaunchDialogRequest = Future<void> Function(
  BuildContext context,
  SavedWorkflowEntry entry,
  Map<String, Object?>? initialArgs,
  Future<SavedWorkflowLaunchError?> Function(Map<String, Object?> args) submit,
);

const _nameProbeDebounce = Duration(milliseconds: 320);

class WorkflowRunSaveSlots extends StatefulWidget {
  const WorkflowRunSaveSlots({
    super.key,
    required this.controller,
    required this.builder,
    this.canSave = false,
    this.runName,
    this.sendLead,
    this.hub,
    this.onRequestLaunch,
    this.verbWord = true,
    required this.runId,
  });

  final WorkflowRunSaveController controller;
  final WorkflowRunSaveSlotsBuilder builder;

  /// Both gates open (read-only + gray release) AND the run completed.
  final bool canSave;
  final String? runName;
  final Future<void> Function(String text)? sendLead;
  final SavedWorkflowHub? hub;
  final WorkflowLaunchDialogRequest? onRequestLaunch;

  /// Pane side-sheet header buttons always carry the word (original
  /// verbWord:"never"); on a narrow card the verb collapses to an icon.
  final bool verbWord;

  /// run_id the lead message carries: the only durable link between this run
  /// and the definition the model saves under its own name.
  final String runId;

  @override
  State<WorkflowRunSaveSlots> createState() => _WorkflowRunSaveSlotsState();
}

class _WorkflowRunSaveSlotsState extends State<WorkflowRunSaveSlots> {
  String? _announcement;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_rebuild);
  }

  @override
  void didUpdateWidget(WorkflowRunSaveSlots old) {
    super.didUpdateWidget(old);
    if (!identical(old.controller, widget.controller)) {
      old.controller.removeListener(_rebuild);
      widget.controller.addListener(_rebuild);
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_rebuild);
    super.dispose();
  }

  void _rebuild() {
    if (mounted) setState(() {});
  }

  Future<void> _runAgain() async {
    final c = widget.controller;
    final entry = c.entry;
    if (entry == null || c.launching) return;
    final hasArgs = entry.args != null && entry.args!.isNotEmpty;
    // Global scope always opens the dialog: "run in" is the user's choice.
    if ((hasArgs || entry.scope == SavedWorkflowScope.global) &&
        widget.onRequestLaunch != null) {
      c.clearLaunchError();
      await widget.onRequestLaunch!(
          context, entry, c.runArgs, (args) => c.launch(entry, args));
      return;
    }
    final err = await c.launch(entry, c.runArgs ?? const {});
    if (err != null && mounted) {
      final s = PaneStrings.of(context);
      ScaffoldMessenger.maybeOf(context)?.showSnackBar(SnackBar(
          content: Text(s.t(
              'workflowsHubLaunchError${_camel(err.reasonKey ?? err.reason.name)}'))));
    }
  }

  Future<void> _openSave() async {
    final c = widget.controller;
    final saved = await showReevSheet<WorkflowsSaveResult>(
      context: context,
      builder: (_) => WorkflowSaveSheet(
        runName: widget.runName,
        runId: widget.runId,
        controller: c,
        sendLead: widget.sendLead,
      ),
    );
    if (saved != null && saved.ok && mounted) {
      final s = PaneStrings.of(context);
      setState(() => _announcement = s.t(
          saved.scope == SavedWorkflowScope.global
              ? 'chatToolCallWorkflowSaveRunAnnounceGlobal'
              : 'chatToolCallWorkflowSaveRunAnnounceProject'));
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = widget.controller;
    final entry = c.entry;
    final hub = widget.hub;
    final leading = entry == null
        ? null
        : WorkflowRunSavedChip(
            label: s.t('chatToolCallWorkflowSaveRunChip'),
            hint:
                hub == null ? null : s.t('chatToolCallWorkflowSaveRunChipHint'),
            onOpen: hub == null
                ? null
                : () => hub.openWorkflow(name: entry.name, scope: entry.scope),
          );
    Widget? trailing;
    if (widget.canSave) {
      final saving = entry == null;
      final label = saving
          ? s.t('chatToolCallWorkflowSaveRunAction')
          : c.launching
              ? s.t('chatToolCallWorkflowSaveRunStarting')
              : s.t('chatToolCallWorkflowSaveRunRunAgain');
      trailing = Row(mainAxisSize: MainAxisSize.min, children: [
        ReevButton(
          key: Key(saving ? 'workflow-save-open' : 'workflow-save-run-again'),
          label: label,
          variant: ReevButtonVariant.ghost,
          size: ReevButtonSize.compact,
          icon: c.launching
              ? const SizedBox(
                  width: 14,
                  height: 14,
                  child: CircularProgressIndicator(strokeWidth: 2))
              : Icon(saving ? Icons.save_outlined : Icons.play_arrow_rounded,
                  size: 14),
          onPressed: c.launching ? null : (saving ? _openSave : _runAgain),
        ),
        // Saved once: the chip appears silently, so screen readers are told.
        Semantics(
          key: const Key('workflow-save-announcement'),
          liveRegion: true,
          label: _announcement ?? '',
          child: const SizedBox.shrink(),
        ),
      ]);
    }
    return widget.builder(context, leading, trailing);
  }
}

String _camel(String snake) => snake
    .split('_')
    .map((p) => p.isEmpty ? p : p[0].toUpperCase() + p.substring(1))
    .join();

/// "Saved" chip: pending-question chip shape, neutral surface fill.
class WorkflowRunSavedChip extends StatelessWidget {
  const WorkflowRunSavedChip(
      {super.key, required this.label, this.hint, this.onOpen});
  final String label;
  final String? hint;
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final chip = Container(
      key: const Key('workflow-saved-chip'),
      padding:
          const EdgeInsetsDirectional.only(start: 6, end: 8, top: 2, bottom: 2),
      decoration: BoxDecoration(
        color: colors.surface,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        Icon(Icons.check_rounded, size: 12, color: colors.foregroundSubtle),
        const SizedBox(width: 4),
        Text(label,
            style: TextStyle(
                fontSize: 12,
                fontWeight: FontWeight.w500,
                color: colors.foregroundSubtle)),
      ]),
    );
    if (onOpen == null) return chip;
    return Semantics(
      button: true,
      label: hint ?? label,
      excludeSemantics: true,
      onTap: onOpen,
      child: InkWell(
        borderRadius: BorderRadius.circular(999),
        onTap: onOpen,
        // 44dp hit area around the 20dp visual chip.
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Center(widthFactor: 1, child: chip),
        ),
      ),
    );
  }
}

/// The save sheet: lead button (primary path, by value), a hairline, then
/// the three fields serving both paths, one consequence line and the direct
/// save button.
class WorkflowSaveSheet extends StatefulWidget {
  const WorkflowSaveSheet(
      {super.key,
      required this.controller,
      required this.runId,
      this.runName,
      this.sendLead});
  final WorkflowRunSaveController controller;
  final String runId;
  final String? runName;
  final Future<void> Function(String text)? sendLead;

  @override
  State<WorkflowSaveSheet> createState() => _WorkflowSaveSheetState();
}

class _WorkflowSaveSheetState extends State<WorkflowSaveSheet> {
  late WorkflowSaveDraft _draft;
  late final TextEditingController _name;
  late final TextEditingController _desc;
  bool _taken = false;
  bool _shadowing = false;
  ({String reason, String? detail})? _failure;
  bool _sending = false;
  Timer? _timer;

  WorkflowRunSaveController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    _draft = initialWorkflowSaveDraft(
        runName: widget.runName,
        scope: c.scopeLocked ? SavedWorkflowScope.project : null);
    _name = TextEditingController(text: _draft.name);
    _desc = TextEditingController(text: _draft.description);
    c.addListener(_rebuild);
    _scheduleProbe();
  }

  @override
  void dispose() {
    _timer?.cancel();
    c.removeListener(_rebuild);
    _name.dispose();
    _desc.dispose();
    super.dispose();
  }

  void _rebuild() {
    if (mounted) setState(() {});
  }

  String get _trimmed => _draft.name.trim();
  bool get _nameInvalid =>
      _trimmed.isNotEmpty && !isValidSavedWorkflowNameText(_trimmed);
  bool get _canDirectSave =>
      !c.directSaveUnsupported &&
      _trimmed.isNotEmpty &&
      !_nameInvalid &&
      !c.saving;

  void _update(WorkflowSaveDraft next) {
    final probeChanged =
        next.name.trim() != _draft.name.trim() || next.scope != _draft.scope;
    setState(() {
      _draft = next;
      _failure = null;
    });
    if (probeChanged) _scheduleProbe();
  }

  /// Both scopes asked together: the target decides "overwrite", the other
  /// decides "shadowing". A new name or scope voids the old answer first.
  void _scheduleProbe() {
    _timer?.cancel();
    setState(() {
      _taken = false;
      _shadowing = false;
    });
    final name = _trimmed;
    if (c.directSaveUnsupported ||
        name.isEmpty ||
        !isValidSavedWorkflowNameText(name)) {
      return;
    }
    final scope = _draft.scope;
    final other = scope == SavedWorkflowScope.global
        ? SavedWorkflowScope.project
        : SavedWorkflowScope.global;
    _timer = Timer(_nameProbeDebounce, () async {
      final res = await Future.wait([
        c.checkNameTaken(name, scope),
        c.scopeLocked ? Future.value(false) : c.checkNameTaken(name, other),
      ]);
      if (!mounted || name != _trimmed || scope != _draft.scope) return;
      setState(() {
        _taken = res[0];
        _shadowing = res[1];
      });
    });
  }

  Future<void> _lead() async {
    if (widget.sendLead == null || _sending || c.saving) return;
    setState(() => _sending = true);
    try {
      await widget.sendLead!(buildWorkflowSaveRequestPrompt(
        locale: Localizations.localeOf(context).languageCode,
        runId: widget.runId,
        runName: widget.runName,
        name: _trimmed,
        scope: _draft.scope,
        description: _draft.description,
      ));
      if (mounted) Navigator.of(context).pop();
    } catch (_) {
      if (mounted) setState(() => _sending = false);
    }
  }

  Future<void> _directSave() async {
    if (!_canDirectSave) return;
    setState(() => _failure = null);
    try {
      final result = await c.save(WorkflowRunSaveSubmit(
        name: _trimmed,
        scope: _draft.scope,
        // Empty description falls back to the name: the hub card line is never empty.
        description: _draft.description.trim().isEmpty
            ? _trimmed
            : _draft.description.trim(),
        overwrite: _taken,
      ));
      if (!mounted) return;
      if (result.ok) {
        Navigator.of(context).pop(result);
        return;
      }
      if (result.reason == 'target_exists') {
        setState(() => _taken = true);
        return;
      }
      setState(() => _failure =
          (reason: result.reason ?? 'generic', detail: result.detail));
    } catch (e) {
      if (mounted) setState(() => _failure = (reason: 'generic', detail: '$e'));
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final mono = context.typography.monoBase;
    final path = savedWorkflowPathPreview(
        _draft.scope, _trimmed.isEmpty ? '\u2026' : _trimmed);
    final submitLabel = c.saving
        ? s.t('chatToolCallWorkflowSaveRunSubmitSaving')
        : _taken
            ? s.t('chatToolCallWorkflowSaveRunSubmitOverwrite')
            : s.t('chatToolCallWorkflowSaveRunSubmit');
    final hasLead = widget.sendLead != null;
    return ReevSheet(
      title: Text(s.t('chatToolCallWorkflowSaveRunTitle')),
      child: ConstrainedBox(
        constraints:
            BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.7),
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              if (hasLead) ...[
                ReevButton(
                  key: const Key('workflow-save-lead'),
                  label: s.t(_sending
                      ? 'chatToolCallWorkflowSaveRunLeadSending'
                      : 'chatToolCallWorkflowSaveRunLead'),
                  expand: true,
                  icon: _sending
                      ? const SizedBox(
                          width: 14,
                          height: 14,
                          child: CircularProgressIndicator(strokeWidth: 2))
                      : const Icon(Icons.auto_awesome, size: 14),
                  onPressed: (_sending || c.saving) ? null : _lead,
                ),
                const SizedBox(height: 6),
                Text(
                  s.t('chatToolCallWorkflowSaveRunLeadHint') +
                      (c.directSaveUnsupported
                          ? ' ${s.t('chatToolCallWorkflowSaveRunLeadUnsupported')}'
                          : ''),
                  style: TextStyle(
                      fontSize: 13,
                      height: 1.3,
                      color: colors.foregroundSubtle),
                ),
              ],
              if (!c.directSaveUnsupported) ...[
                if (hasLead) ...[
                  const SizedBox(height: 10),
                  Row(children: [
                    Expanded(child: Container(height: 1, color: colors.border)),
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 8),
                      child: Text(s.t('chatToolCallWorkflowSaveRunOr'),
                          style: TextStyle(
                              fontSize: 12, color: colors.foregroundSubtlest)),
                    ),
                    Expanded(child: Container(height: 1, color: colors.border)),
                  ]),
                ],
                const SizedBox(height: 10),
                _label(s.t('chatToolCallWorkflowSaveRunName'), colors),
                const SizedBox(height: 4),
                // The suffix is a fact, not input: the extension is fixed by the
                // path. Beside the field (not over it) so RTL never overlaps the
                // LTR file name.
                Row(children: [
                  Expanded(
                    child: ReevTextField(
                      key: const Key('workflow-save-name'),
                      controller: _name,
                      autofocus: true,
                      hint: s.t('chatToolCallWorkflowSaveRunNamePlaceholder'),
                      onChanged: (v) => _update(_draft.copyWith(name: v)),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    child: Text('.dwf.ts',
                        style: mono.copyWith(
                            fontSize: 12, color: colors.foregroundSubtlest)),
                  ),
                ]),
                const SizedBox(height: 4),
                Text(
                  s.t(_nameInvalid
                      ? 'chatToolCallWorkflowSaveRunNameInvalid'
                      : 'chatToolCallWorkflowSaveRunNameHelper'),
                  key: const Key('workflow-save-name-helper'),
                  style: TextStyle(
                      fontSize: 12,
                      color: _nameInvalid
                          ? colors.destructive
                          : colors.foregroundSubtlest),
                ),
                const SizedBox(height: 10),
                _label(s.t('chatToolCallWorkflowSaveScopeLabel'), colors),
                const SizedBox(height: 4),
                for (final scope in SavedWorkflowScope.values)
                  _ScopeTile(
                    key: Key('workflow-save-scope-${scope.name}'),
                    label: s.t(scope == SavedWorkflowScope.global
                        ? 'chatToolCallWorkflowSaveScopeGlobal'
                        : 'chatToolCallWorkflowSaveScopeProject'),
                    icon: scope == SavedWorkflowScope.global
                        ? Icons.public
                        : Icons.folder_outlined,
                    selected: _draft.scope == scope,
                    enabled: !(c.scopeLocked || c.saving),
                    onTap: () => _update(_draft.copyWith(scope: scope)),
                  ),
                if (c.scopeLocked)
                  Padding(
                    padding: const EdgeInsets.only(top: 4),
                    child: Text(
                        s.t('chatToolCallWorkflowSaveRunScopeRemoteOnly'),
                        style: TextStyle(
                            fontSize: 12, color: colors.foregroundSubtlest)),
                  ),
                const SizedBox(height: 10),
                _label(s.t('chatToolCallWorkflowSaveRunDescription'), colors),
                const SizedBox(height: 4),
                ReevTextField(
                  key: const Key('workflow-save-description'),
                  controller: _desc,
                  maxLines: 3,
                  onChanged: (v) => _update(_draft.copyWith(description: v)),
                ),
                const SizedBox(height: 4),
                Text(s.t('chatToolCallWorkflowSaveRunDescriptionHelper'),
                    style: TextStyle(
                        fontSize: 12, color: colors.foregroundSubtlest)),
                const SizedBox(height: 10),
                _consequence(s, colors, mono, path),
                const SizedBox(height: 10),
                Align(
                  alignment: AlignmentDirectional.centerEnd,
                  child: ReevButton(
                    key: const Key('workflow-save-submit'),
                    label: submitLabel,
                    variant: ReevButtonVariant.ghost,
                    icon: c.saving
                        ? const SizedBox(
                            width: 14,
                            height: 14,
                            child: CircularProgressIndicator(strokeWidth: 2))
                        : null,
                    onPressed: _canDirectSave ? _directSave : null,
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _label(String t, dynamic colors) =>
      Text(t, style: TextStyle(fontSize: 13, color: colors.foregroundSubtle));

  /// One slot, three-way: agent rejection, then overwrite warning, then the
  /// consequence sentence. Shadowing is appended to the last two (shadowing
  /// and overwrite are different facts).
  Widget _consequence(
      PaneStrings s, dynamic colors, TextStyle mono, String path) {
    final shadow = _shadowing
        ? s.t('chatToolCallWorkflowSaveRunShadowing').replaceAll(
            '{text}',
            s.t(_draft.scope == SavedWorkflowScope.global
                ? 'chatToolCallWorkflowSaveScopeHiddenByProject'
                : 'chatToolCallWorkflowSaveScopeHidesGlobal'))
        : null;
    final f = _failure;
    if (f != null) {
      return Semantics(
        liveRegion: true,
        child: Column(
          key: const Key('workflow-save-failure'),
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(s.t('chatToolCallWorkflowSaveRunError${_camel(f.reason)}'),
                style: TextStyle(fontSize: 12, color: colors.warning)),
            if (f.detail != null)
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: Text(f.detail!,
                    maxLines: 6,
                    overflow: TextOverflow.ellipsis,
                    style: mono.copyWith(
                        fontSize: 12, color: colors.foregroundSubtle)),
              ),
          ],
        ),
      );
    }
    if (_taken) {
      return Container(
        key: const Key('workflow-save-overwrite'),
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
        decoration: BoxDecoration(
          color: colors.warning.withValues(alpha: 0.1),
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: colors.warning.withValues(alpha: 0.4)),
        ),
        child: Text(
          s.t('chatToolCallWorkflowSaveRunOverwrite') +
              (shadow == null ? '' : ' $shadow'),
          style: TextStyle(
              fontSize: 13, height: 1.3, color: colors.foregroundSubtle),
        ),
      );
    }
    // The path is a technical value: monospace, LTR island, spliced into the
    // sentence (the string engine only takes strings).
    const slot = '\u0000';
    final parts = s
        .t('chatToolCallWorkflowSaveRunConsequence')
        .replaceAll('{path}', slot)
        .split(slot);
    return Text.rich(
      TextSpan(
        style: TextStyle(
            fontSize: 13, height: 1.3, color: colors.foregroundSubtle),
        children: [
          TextSpan(text: parts.first),
          TextSpan(
              text: '\u2066$path\u2069',
              style:
                  mono.copyWith(fontSize: 12, color: colors.foregroundSubtle)),
          TextSpan(text: parts.length > 1 ? parts[1] : ''),
          if (shadow != null) TextSpan(text: ' $shadow'),
        ],
      ),
      key: const Key('workflow-save-consequence'),
    );
  }
}

class _ScopeTile extends StatelessWidget {
  const _ScopeTile({
    super.key,
    required this.label,
    required this.icon,
    required this.selected,
    required this.enabled,
    required this.onTap,
  });
  final String label;
  final IconData icon;
  final bool selected;
  final bool enabled;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      selected: selected,
      enabled: enabled,
      label: label,
      excludeSemantics: true,
      onTap: enabled ? onTap : null,
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: enabled ? onTap : null,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Opacity(
            opacity: enabled ? 1 : 0.5,
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 10),
              margin: const EdgeInsets.only(bottom: 4),
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(12),
                border: Border.all(
                    color: selected ? colors.primary : colors.border,
                    width: selected ? 1.5 : 1),
              ),
              child: Row(children: [
                Icon(icon, size: 14, color: colors.foregroundSubtle),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(label,
                      softWrap: true,
                      style: TextStyle(fontSize: 14, color: colors.foreground)),
                ),
                if (selected)
                  Icon(Icons.check_rounded, size: 16, color: colors.primary),
              ]),
            ),
          ),
        ),
      ),
    );
  }
}
