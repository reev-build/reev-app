import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart'
    show Json, ResourceArg, TransportError, WorkspaceKey, savedWorkflowsProvider;

import '../l10n/app_localization.dart';
import 'host_services.dart';
import 'saved_workflow_launch_dialog.dart';
import 'saved_workflows_hub.dart';

/// Saved workflows for one workspace: the body of the Automations page's workflows tab.
///
/// One read feeds the whole section. `savedWorkflowsProvider` lists through
/// [SavedWorkflowsHubRepository], which returns both halves of the hub's single `saved` reply -
/// the saved files and the files the hub could not read - so the invalid list below is the other
/// half of the same response, not a second query that could disagree with it.
///
/// Deliberately plain: a row is a name, a description, its argument names and Run. The reference's
/// card grid, last-run badge, detail view, move/delete/promote menu and create-via-chat empty card
/// are not here. `start` returns no session id (workflow_host.rs:448), so Run reports the host's
/// answer instead of switching to the new run the way the reference does.
class SavedWorkflowsSection extends ConsumerWidget {
  const SavedWorkflowsSection({super.key, required this.workspace});

  final WorkspaceKey workspace;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final arg = ResourceArg(workspace);
    final state = ref.watch(savedWorkflowsProvider(arg));
    final notifier = ref.read(savedWorkflowsProvider(arg).notifier);

    if (state.items.isEmpty && state.loading) {
      return const Center(
          key: Key('saved-workflows-loading'), child: CircularProgressIndicator());
    }
    if (state.items.isEmpty && state.error != null) {
      return ReevEmptyState(
        key: const Key('saved-workflows-error'),
        icon: Icons.error_outline,
        title: r.workflowsHubLoadError(state.error!),
        action: ReevButton(
          key: const Key('saved-workflows-retry'),
          label: r.workflowsHubRefresh,
          size: ReevButtonSize.compact,
          variant: ReevButtonVariant.secondary,
          onPressed: notifier.refresh,
        ),
      );
    }
    if (state.items.isEmpty) {
      return ReevEmptyState(
        key: const Key('saved-workflows-empty'),
        icon: Icons.account_tree_outlined,
        title: r.workflowsHubEmptyTitle,
        body: r.workflowsHubEmptyHint,
      );
    }

    final saved = [for (final w in state.items) if (w['invalid'] != true) w];
    final broken = [for (final w in state.items) if (w['invalid'] == true) w];
    final global = [for (final w in saved) if (w['scope'] == 'global') w];
    final project = [for (final w in saved) if (w['scope'] != 'global') w];

    return ListView(
      key: const Key('saved-workflows-list'),
      padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s4, vertical: ReevSpacing.s2),
      children: [
        Row(children: [
          Expanded(
            child: Text(r.workflowsHubSectionTitle,
                key: const Key('saved-workflows-title'),
                style: Theme.of(context).textTheme.titleMedium),
          ),
          IconButton(
            key: const Key('saved-workflows-refresh'),
            tooltip: r.workflowsHubRefresh,
            constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
            icon: const Icon(Icons.refresh),
            onPressed: notifier.refresh,
          ),
        ]),
        // A refresh that failed over a list we already have: the rows stay, the reason shows.
        if (state.error != null)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
            child: Text(r.workflowsHubLoadError(state.error!),
                key: const Key('saved-workflows-error-line'),
                style: Theme.of(context).textTheme.bodySmall),
          ),
        if (global.isNotEmpty) ...[
          _GroupHeader(title: r.workflowsHubGlobalTitle, hint: r.workflowsHubGlobalHint),
          for (final w in global) _Row(workspace: workspace, workflow: w),
        ],
        if (project.isNotEmpty) ...[
          _GroupHeader(title: r.workflowsHubGroupCurrent),
          for (final w in project) _Row(workspace: workspace, workflow: w),
        ],
        if (broken.isNotEmpty) ...[
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s4),
            child: Text(r.workflowsHubInvalid(broken.length),
                key: const Key('saved-workflows-invalid-title'),
                style: Theme.of(context).textTheme.titleSmall),
          ),
          for (final w in broken)
            Padding(
              key: Key('saved-workflow-invalid-${w['path']}'),
              padding: const EdgeInsetsDirectional.symmetric(vertical: ReevSpacing.s1),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                // A path is a left-to-right token. Without this, an RTL paragraph reorders it and
                // `/w/.zcode/workflows/broken.dwf.ts` renders with its slash moved to the end.
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: Text('${w['path']}',
                      textDirection: TextDirection.ltr,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall),
                ),
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: _invalidReasonText(context, r, w),
                ),
              ]),
            ),
        ],
      ],
    );
  }
}

class _GroupHeader extends StatelessWidget {
  const _GroupHeader({required this.title, this.hint});
  final String title;
  final String? hint;

  @override
  Widget build(BuildContext context) {
    final ty = Theme.of(context).textTheme;
    return Padding(
      padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s3, bottom: ReevSpacing.s1),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(title, style: ty.titleSmall),
        if (hint != null) Text(hint!, style: ty.bodySmall),
      ]),
    );
  }
}

/// One saved workflow: name, description, the argument names it takes, and Run.
class _Row extends ConsumerStatefulWidget {
  const _Row({required this.workspace, required this.workflow});
  final WorkspaceKey workspace;
  final Json workflow;
  @override
  ConsumerState<_Row> createState() => _RowState();
}

class _RowState extends ConsumerState<_Row> {
  bool _launching = false;

  Future<void> _launch() async {
    final w = widget.workflow;
    final messenger = ScaffoldMessenger.maybeOf(context);
    final errorColor = Theme.of(context).colorScheme.error;
    // A workflow that declares arguments opens the launch form first, so the user can fill and
    // override them; one with no declaration starts straight away. Same rule as the reference
    // (SavedWorkflowProjectGroup.tsx:178: any declaration at all, not only required ones).
    final declared = w['args'];
    if (declared is Map && declared.isNotEmpty) {
      final message = await showSavedWorkflowLaunchDialog(context,
          workflow: w, workspace: widget.workspace);
      if (message != null) messenger?.showSnackBar(SnackBar(content: Text(message)));
      return;
    }
    final rpc = ref.read(hostRpcArgsProvider);
    setState(() => _launching = true);
    try {
      if (rpc == null) throw StateError('host/workflow/start: no transport');
      final launch = await startSavedWorkflow(rpc,
          cwd: widget.workspace.path,
          name: '${w['name']}',
          scope: '${w['scope']}');
      // The host's own words. When `start` starts returning a session id this becomes the switch
      // to the new run; until then a tap has to say something.
      messenger?.showSnackBar(SnackBar(
          content: Text(launch.message.isEmpty ? launch.runId : launch.message)));
    } catch (e) {
      messenger?.showSnackBar(SnackBar(
          content: Text(_reason(e)), backgroundColor: errorColor));
    } finally {
      if (mounted) setState(() => _launching = false);
    }
  }

  /// The host's refusal verbatim: the transport wraps it, so unwrap to the message it carries.
  static String _reason(Object e) {
    if (e is TransportError && e.message.isNotEmpty) return e.message;
    if (e is StateError) return e.message;
    return '$e';
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final w = widget.workflow;
    final ty = Theme.of(context).textTheme;
    final args = w['args'];
    final names = args is Map ? [for (final k in args.keys) '$k'] : const <String>[];
    final shown = names.take(3).toList();
    final more = names.length - shown.length;
    final description = '${w['description'] ?? ''}';
    return Padding(
      key: Key('saved-workflow-${w['id']}'),
      padding: const EdgeInsetsDirectional.symmetric(vertical: ReevSpacing.s2),
      child: Row(children: [
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text('${w['name']}',
                maxLines: 1, overflow: TextOverflow.ellipsis, style: ty.titleSmall),
            if (description.isNotEmpty)
              Text(description,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: ty.bodySmall),
            if (shown.isNotEmpty)
              Padding(
                padding: const EdgeInsetsDirectional.only(top: 2),
                child: Wrap(spacing: ReevSpacing.s1, children: [
                  for (final n in shown) _Arg(name: n),
                  if (more > 0) _Arg(name: r.workflowsHubCardArgsMore(more)),
                ]),
              ),
          ]),
        ),
        const SizedBox(width: ReevSpacing.s2),
        ReevButton(
          key: Key('saved-workflow-run-${w['id']}'),
          label: r.workflowsHubCardRun,
          size: ReevButtonSize.compact,
          variant: ReevButtonVariant.secondary,
          onPressed: _launching ? null : _launch,
        ),
      ]),
    );
  }
}

class _Arg extends StatelessWidget {
  const _Arg({required this.name});
  final String name;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final ty = Theme.of(context).textTheme;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.input,
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: c.border),
      ),
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(horizontal: 6, vertical: 2),
        child: Text(name, style: ty.labelSmall),
      ),
    );
  }
}

/// The line under a file the hub could not read.
///
/// The host sends a code for what went wrong (`parse_error`, `read_error`) and the English prose it
/// also sends. The sentence comes from the code, so the reason reads in the app's own language; the
/// prose is the fallback for a code this build has no sentence for, never the other way round.
/// The prose is English and keeps its left-to-right direction, because an RTL paragraph reorders a
/// path like `/w/.zcode/workflows/broken.dwf.ts` around its slashes.
Widget _invalidReasonText(BuildContext context, ReevL10n r, Json w) {
  final sentence = switch (w['code']) {
    'parse_error' => r.workflowsHubReasonParseError,
    'read_error' => r.workflowsHubReasonReadError,
    _ => null,
  };
  return Text(
    sentence ?? '${w['reason']}',
    textDirection: sentence == null ? TextDirection.ltr : null,
    style: Theme.of(context).textTheme.bodySmall?.copyWith(
        color: Theme.of(context).colorScheme.error),
  );
}
