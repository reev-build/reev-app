import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' show Json, TransportError, WorkspaceKey;

import '../l10n/app_localization.dart';
import 'host_services.dart';
import 'saved_workflow_args_form.dart';
import 'saved_workflows_hub.dart';

/// The launch form, shown before a workflow that declares arguments runs.
///
/// The reference opens this on ANY declared argument (`entry.args && Object.keys(entry.args).length
/// > 0`, SavedWorkflowProjectGroup.tsx:178 @82a618d4), not only on required ones, so the user can override a
/// default. A workflow with no declaration starts straight from the row.
///
/// Layout follows the reference for the reason it was changed there: the argument count comes from
/// the declaration and has no ceiling, so an unbounded middle pushed the title and the buttons out
/// of the viewport. The dialog caps its height, only the middle scrolls, and the middle only takes
/// the remaining space at three or more rows - below that it shrinks to its content.
///
/// Not here, and deliberate: the global-scope "Run in" selector. This app runs the active
/// workspace's archive, so there is no set of targets to choose from; the note names the workspace
/// instead of rendering a selector with one option.
Future<String?> showSavedWorkflowLaunchDialog(
  BuildContext context, {
  required Json workflow,
  required WorkspaceKey workspace,
}) {
  return showDialog<String>(
    context: context,
    builder: (_) => _SavedWorkflowLaunchDialog(workflow: workflow, workspace: workspace),
  );
}

class _SavedWorkflowLaunchDialog extends ConsumerStatefulWidget {
  const _SavedWorkflowLaunchDialog({required this.workflow, required this.workspace});
  final Json workflow;
  final WorkspaceKey workspace;
  @override
  ConsumerState<_SavedWorkflowLaunchDialog> createState() =>
      _SavedWorkflowLaunchDialogState();
}

class _SavedWorkflowLaunchDialogState extends ConsumerState<_SavedWorkflowLaunchDialog> {
  late List<SavedWorkflowArgField> _fields;
  final _controllers = <String, TextEditingController>{};
  final _focus = <String, FocusNode>{};
  final _rowKeys = <String, GlobalKey>{};
  final _scroll = ScrollController();
  Map<String, SavedWorkflowArgError> _errors = const {};
  String? _launchError;
  bool _pending = false;

  @override
  void initState() {
    super.initState();
    final args = widget.workflow['args'];
    _fields = buildSavedWorkflowArgFields(args is Map ? args.cast<String, dynamic>() : null);
    for (final f in _fields) {
      _controllers[f.name] = TextEditingController(text: f.value);
      _focus[f.name] = FocusNode();
      _rowKeys[f.name] = GlobalKey();
    }
  }

  @override
  void dispose() {
    for (final c in _controllers.values) {
      c.dispose();
    }
    for (final f in _focus.values) {
      f.dispose();
    }
    _scroll.dispose();
    super.dispose();
  }

  List<SavedWorkflowArgField> get _current => [
        for (final f in _fields) f.withValue(_controllers[f.name]!.text),
      ];

  Future<void> _submit() async {
    final collected = collectSavedWorkflowArgs(_current);
    if (collected.errors.isNotEmpty) {
      setState(() {
        _errors = collected.errors;
        _launchError = null;
      });
      // Bring the first bad row into view before focusing it: the middle scrolls, so the row and
      // its message can be far outside the viewport and a tap would otherwise change nothing on
      // screen.
      final first = _fields.firstWhere((f) => collected.errors.containsKey(f.name));
      final ctx = _rowKeys[first.name]?.currentContext;
      if (ctx != null) await Scrollable.ensureVisible(ctx, duration: const Duration(milliseconds: 120));
      _focus[first.name]?.requestFocus();
      return;
    }
    final rpc = ref.read(hostRpcArgsProvider);
    setState(() {
      _pending = true;
      _launchError = null;
    });
    try {
      if (rpc == null) throw StateError('host/workflow/start: no transport');
      final launch = await startSavedWorkflow(
        rpc,
        cwd: widget.workspace.path,
        name: '${widget.workflow['name']}',
        scope: '${widget.workflow['scope']}',
        args: collected.args,
      );
      if (!mounted) return;
      Navigator.of(context).pop(launch.message.isEmpty ? launch.runId : launch.message);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _pending = false;
        _launchError = _reason(e);
      });
    }
  }

  /// The host's refusal, unwrapped from the transport. Our host sends a sentence and no reason
  /// code, so the ten `workflowsHubLaunchError*` keys cannot be selected between; the dialog shows
  /// the sentence and falls back to the generic key when there is none.
  String _reason(Object e) {
    if (e is TransportError && e.message.isNotEmpty) return e.message;
    if (e is StateError && e.message.isNotEmpty) return e.message;
    final s = '$e';
    return s.isEmpty ? context.r.workflowsHubLaunchErrorGeneric : s;
  }

  String _errorText(SavedWorkflowArgError e) {
    final r = context.r;
    return switch (e) {
      SavedWorkflowArgError.required => r.workflowsHubLaunchErrorRequired,
      SavedWorkflowArgError.invalidNumber => r.workflowsHubLaunchErrorInvalidNumber,
      SavedWorkflowArgError.invalidJson => r.workflowsHubLaunchErrorInvalidJson,
    };
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final ty = Theme.of(context).textTheme;
    final name = '${widget.workflow['name']}';
    final description = '${widget.workflow['description'] ?? ''}';
    // Three rows is where the middle stops shrinking to its content and takes the space, so a long
    // argument list scrolls instead of pushing the title and the buttons out of the viewport.
    final grows = _fields.length >= 3;

    final middle = ListView(
      controller: _scroll,
      shrinkWrap: true,
      padding: EdgeInsets.zero,
      children: [
        for (final f in _fields)
          Padding(
            key: _rowKeys[f.name],
            padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s3),
            child: _ArgRow(
              field: f,
              controller: _controllers[f.name]!,
              focusNode: _focus[f.name]!,
              error: _errors[f.name] == null ? null : _errorText(_errors[f.name]!),
              onChanged: (_) {
                if (_errors.containsKey(f.name)) {
                  setState(() => _errors = {..._errors}..remove(f.name));
                }
              },
            ),
          ),
      ],
    );

    return Dialog(
      key: const Key('workflow-launch-dialog'),
      insetPadding: const EdgeInsets.all(ReevSpacing.s4),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 480, maxHeight: 640),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // Header, pinned.
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                  ReevSpacing.s4, ReevSpacing.s4, ReevSpacing.s4, ReevSpacing.s2),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(name, style: ty.titleMedium),
                if (description.isNotEmpty)
                  Padding(
                    padding: const EdgeInsetsDirectional.only(top: 2),
                    child: Text(description, style: ty.bodySmall),
                  ),
              ]),
            ),
            // Middle, scrolls only.
            Flexible(
              fit: grows ? FlexFit.loose : FlexFit.loose,
              child: ConstrainedBox(
                key: const Key('workflow-launch-args'),
                constraints: BoxConstraints(minHeight: grows ? 96 : 0),
                child: SingleChildScrollView(
                  controller: _scroll,
                  padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: ReevSpacing.s4),
                  child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [middle]),
                ),
              ),
            ),
            // Footer, pinned.
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                  ReevSpacing.s4, ReevSpacing.s2, ReevSpacing.s4, ReevSpacing.s4),
              child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                Text(r.workflowsHubLaunchNote(widget.workspace.path), style: ty.bodySmall),
                if (_launchError != null)
                  Padding(
                    padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
                    child: Text(_launchError!,
                        key: const Key('workflow-launch-error'),
                        style: ty.bodySmall
                            ?.copyWith(color: Theme.of(context).colorScheme.error)),
                  ),
                const SizedBox(height: ReevSpacing.s3),
                Row(children: [
                  Expanded(
                    child: ReevButton(
                      key: const Key('workflow-launch-cancel'),
                      label: r.workflowsHubLaunchCancel,
                      variant: ReevButtonVariant.secondary,
                      expand: true,
                      onPressed: _pending ? null : () => Navigator.of(context).pop(),
                    ),
                  ),
                  const SizedBox(width: ReevSpacing.s2),
                  Expanded(
                    child: ReevButton(
                      key: const Key('workflow-launch-submit'),
                      label: r.workflowsHubLaunchSubmit,
                      expand: true,
                      onPressed: _pending ? null : _submit,
                    ),
                  ),
                ]),
              ]),
            ),
          ],
        ),
      ),
    );
  }
}

class _ArgRow extends StatelessWidget {
  const _ArgRow({
    required this.field,
    required this.controller,
    required this.focusNode,
    required this.onChanged,
    this.error,
  });
  final SavedWorkflowArgField field;
  final TextEditingController controller;
  final FocusNode focusNode;
  final ValueChanged<String> onChanged;
  final String? error;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final ty = Theme.of(context).textTheme;
    final errorStyle = ty.bodySmall?.copyWith(color: Theme.of(context).colorScheme.error);
    final label = Row(children: [
      Expanded(
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Flexible(child: Text(field.name, style: context.typography.monoBase)),
          if (field.required)
            Padding(
              padding: const EdgeInsetsDirectional.only(start: ReevSpacing.s2),
              child: Text(r.workflowsHubDetailArgsRequired, style: ty.labelSmall),
            ),
        ]),
      ),
      if (field.type == SavedWorkflowArgType.boolean)
        // A switch, not a text input: a boolean has no empty state, so it is always sent.
        Switch(
          key: Key('workflow-launch-arg-${field.name}'),
          value: controller.text == 'true',
          onChanged: (v) {
            controller.text = v ? 'true' : 'false';
            onChanged(controller.text);
          },
        ),
    ]);
    final control = switch (field.type) {
      SavedWorkflowArgType.boolean => const SizedBox.shrink(),
      SavedWorkflowArgType.json => TextField(
          key: Key('workflow-launch-arg-${field.name}'),
          controller: controller,
          focusNode: focusNode,
          maxLines: 5,
          minLines: 3,
          // JSON is a left-to-right token; an RTL paragraph reorders its lines and moves the
          // braces, which reads as a broken value rather than a formatted one.
          textDirection: TextDirection.ltr,
          style: const TextStyle(fontFamily: 'monospace'),
          onChanged: onChanged,
          decoration: const InputDecoration(border: OutlineInputBorder(), isDense: true),
        ),
      SavedWorkflowArgType.number => TextField(
          key: Key('workflow-launch-arg-${field.name}'),
          controller: controller,
          focusNode: focusNode,
          textDirection: TextDirection.ltr,
          keyboardType: const TextInputType.numberWithOptions(decimal: true),
          onChanged: onChanged,
          decoration: const InputDecoration(border: OutlineInputBorder(), isDense: true),
        ),
      SavedWorkflowArgType.string => TextField(
          key: Key('workflow-launch-arg-${field.name}'),
          controller: controller,
          focusNode: focusNode,
          onChanged: onChanged,
          decoration: const InputDecoration(border: OutlineInputBorder(), isDense: true),
        ),
    };
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      label,
      if (field.description != null && field.description!.isNotEmpty)
        Text(field.description!, style: ty.bodySmall),
      if (field.type != SavedWorkflowArgType.boolean)
        Padding(
          padding: const EdgeInsetsDirectional.only(top: 4),
          child: control,
        ),
      if (error != null)
        Padding(
          // Same horizontal inset as the field's own content: the eye compares the error with the
          // text in the field, and flush-to-border reads as a 12px overshoot.
          padding: const EdgeInsetsDirectional.fromSTEB(12, 2, 12, 0),
          child: Text(error!,
              key: Key('workflow-launch-arg-error-${field.name}'), style: errorStyle),
        ),
    ]);
  }
}
