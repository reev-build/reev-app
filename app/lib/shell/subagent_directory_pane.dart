import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../l10n/app_localization.dart';
import '../sidebar/connected_sidebar.dart' show relativeTaskTime;
import 'subagents_hub.dart';

/// Port of the original SubagentDirectorySidePane
/// (app-shell/SubagentDirectorySidePane.tsx): the children one session
/// spawned, live ones first and finished ones under them. A row opens the
/// child's own pane; a live row can be stopped through `subagent/cancel`.
///
/// Deliberate difference from the original: its Ended section pages with a
/// "show 20 more" button. Our hub returns live and ended rows in one list and
/// has no cursor (subagent_runs.rs:173, rpc.rs:1365), so there is nothing to
/// page and no button is drawn rather than a button that cannot work.
class SubagentDirectoryPane extends ConsumerStatefulWidget {
  const SubagentDirectoryPane({
    super.key,
    required this.parentSessionId,
    required this.onOpenChild,
  });

  /// The session whose children are listed. Empty lists every run the hub
  /// knows, which is what the pane falls back to when it was opened without a
  /// session (the reference has no such case; it always has a parent).
  final String parentSessionId;

  /// Opens a child session's pane. Rows without a childSessionId are not
  /// tappable, so a row never opens an empty pane.
  final ValueChanged<String> onOpenChild;

  @override
  ConsumerState<SubagentDirectoryPane> createState() =>
      _SubagentDirectoryPaneState();
}

class _SubagentDirectoryPaneState
    extends ConsumerState<SubagentDirectoryPane> {
  /// Ended rows on screen. This reveals what already arrived; it is not a
  /// fetch. The hub returns every run in one list with no cursor
  /// (subagent_runs.rs:173, rpc.rs:1365), so there is nothing to page.
  ///
  /// If the hub ever caps that list, this reveals only what the cap let
  /// through, and nothing on this side can tell the difference: a child the
  /// session really ran would simply be absent with no error and no way to ask
  /// for more. Check that cap first if a run you know exists is missing.
  static const _endedPage = 20;
  int _endedShown = _endedPage;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final t = context.typography;
    final s = ref.watch(subagentRunsProvider);
    // Scope to this session's children when the report says who their parent
    // is; when it does not, the list is everything the hub returned rather
    // than a guess about which rows belong here.
    final scoped = s.runs.where((d) => d.parentSessionId.isNotEmpty).toList();
    final runs = widget.parentSessionId.isEmpty || scoped.isEmpty
        ? s.runs
        : scoped
            .where((d) => d.parentSessionId == widget.parentSessionId)
            .toList();
    final running = [for (final d in runs) if (!d.isEnded) d];
    final ended = [for (final d in runs) if (d.isEnded) d];

    // One flattened, typed row list. The pane used to be a plain ListView whose
    // children held a _DirectoryRow for every run in both sections, so every
    // run the session had ever started was constructed on every build; the hub
    // returns live and ended rows in one list with no cursor
    // (subagent_runs.rs:173, rpc.rs:1365), so that count only grows. The
    // builder below constructs the rows that are on screen.
    final rows = <_Row>[
      _Row.section(r.subagentDirectoryRunning, running.length),
      if (running.isEmpty)
        _Row.note(r.subagentDirectoryRunningEmpty)
      else
        for (final d in running) _Row.run(d, stoppable: true),
      const _Row.gap(),
      _Row.section(r.subagentDirectoryEnded, ended.length),
      for (final d in ended.take(_endedShown)) _Row.run(d, stoppable: false),
      if (ended.length > _endedShown) _Row.more(r.subagentDirectoryShowMore),
      if (s.view == ReevViewState.error)
        _Row.note(r.subagentDirectoryLoadFailed, destructive: true),
    ];

    return ColoredBox(
      color: colors.background,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            padding: const EdgeInsetsDirectional.fromSTEB(16, 12, 16, 12),
            decoration: BoxDecoration(
              border: Border(
                  bottom: BorderSide(color: colors.border, width: 1)),
            ),
            child: Text(
              r.subagentDirectoryTitle,
              style: t.base.copyWith(
                  color: colors.foreground, fontWeight: FontWeight.w600),
            ),
          ),
          Expanded(
            child: ListView.builder(
              padding: const EdgeInsetsDirectional.fromSTEB(8, 12, 8, 12),
              itemCount: rows.length,
              itemBuilder: (context, i) {
                final row = rows[i];
                switch (row.kind) {
                  case _RowKind.section:
                    return _SectionHeader(
                        label: row.label!, count: row.count);
                  case _RowKind.gap:
                    return const SizedBox(height: 20);
                  case _RowKind.note:
                    return Padding(
                      padding: row.destructive
                          ? const EdgeInsetsDirectional.fromSTEB(12, 16, 12, 0)
                          : const EdgeInsetsDirectional.fromSTEB(12, 12, 12, 12),
                      child: Text(
                        row.label!,
                        style: row.destructive
                            ? t.sm.copyWith(color: colors.destructive)
                            : t.base.copyWith(
                                color: colors.foregroundSubtlest),
                      ),
                    );
                  case _RowKind.more:
                    return Padding(
                      padding:
                          const EdgeInsetsDirectional.fromSTEB(8, 4, 8, 4),
                      child: TextButton(
                        onPressed: () =>
                            setState(() => _endedShown += _endedPage),
                        child: Text(row.label!),
                      ),
                    );
                  case _RowKind.run:
                    return _DirectoryRow(
                      run: row.run!,
                      onOpen: widget.onOpenChild,
                      onStop: row.stoppable
                          ? (id) => ref
                              .read(subagentRunsProvider.notifier)
                              .stopChild(id)
                          : null,
                    );
                }
              },
            ),
          ),
        ],
      ),
    );
  }
}

/// What a row in the directory list is. The list is flattened so the
/// ListView can build rows lazily; a section header and its note are rows like
/// any other.
enum _RowKind { section, note, gap, run, more }

class _Row {
  const _Row.section(this.label, this.count)
      : kind = _RowKind.section,
        run = null,
        stoppable = false,
        destructive = false;
  const _Row.note(this.label, {this.destructive = false})
      : kind = _RowKind.note,
        run = null,
        count = 0,
        stoppable = false;
  const _Row.gap()
      : kind = _RowKind.gap,
        label = null,
        count = 0,
        run = null,
        stoppable = false,
        destructive = false;
  const _Row.more(this.label)
      : kind = _RowKind.more,
        run = null,
        count = 0,
        stoppable = false,
        destructive = false;
  const _Row.run(this.run, {required this.stoppable})
      : kind = _RowKind.run,
        label = null,
        count = 0,
        destructive = false;

  final _RowKind kind;
  final String? label;
  final int count;
  final SubagentRunData? run;

  /// Live rows can be stopped; ended ones cannot.
  final bool stoppable;

  /// The load-failed note draws in the destructive colour.
  final bool destructive;
}

class _SectionHeader extends StatelessWidget {
  const _SectionHeader({required this.label, required this.count});
  final String label;
  final int count;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(12, 0, 12, 6),
      child: Text(
        // Reference renders the count after the label with a middot; the
        // count is a plain number, not a localized plural, so it stays a
        // number in both locales.
        '$label · $count',
        style: context.typography.sm.copyWith(
            color: colors.foregroundSubtlest, fontWeight: FontWeight.w500),
      ),
    );
  }
}

/// How a row draws its status. `pending` is the wire's waiting child, which
/// the design enum folds into running. `blocked` and `lost` are the two the
/// catalogue already names; the directory reads them off the run's `state`
/// field when the store sends them, and neither falls through to running:
/// a blocked run cannot proceed, so a Stop control on it would be the wrong
/// affordance, and a lost run is gone.
enum SubagentRowStatus {
  running,
  waiting,
  blocked,
  lost,
  stopping,
  cancelled,
  success,
  failed,
  handedOff,

  /// A state this build does not name. It is not live and not ended: the
  /// reader cannot tell, so it says so instead of picking one.
  unknown,
}

/// The wire's state word, read as a row state.
///
/// When you add a case here, first ask which value in the switch below has no
/// arm of its own: that is where the next bug is hiding, because the default
/// is what was serving it and nothing tested it.
SubagentRowStatus subagentRowStatusFor(String wireStatus) =>
    switch (wireStatus) {
      'running' => SubagentRowStatus.running,
      'pending' => SubagentRowStatus.waiting,
      'blocked' => SubagentRowStatus.blocked,
      'lost' => SubagentRowStatus.lost,
      'stopping' => SubagentRowStatus.stopping,
      'stopped' => SubagentRowStatus.cancelled,
      'done' => SubagentRowStatus.success,
      'failed' => SubagentRowStatus.failed,
      'handedOff' || 'handed_off' => SubagentRowStatus.handedOff,
      // A state the wire adds later is a state this build cannot judge. It
      // must not fold to running: that is how a dead child keeps a live Stop
      // control on it.
      _ => SubagentRowStatus.unknown,
    };

({String label, IconData icon}) _statusOf(SubagentRunData d, ReevL10n r) =>
    switch (subagentRowStatusFor(d.wireStatus)) {
      SubagentRowStatus.waiting => (
          label: r.subagentDirectoryStatusWaiting,
          icon: Icons.pause_circle_outline
        ),
      SubagentRowStatus.stopping => (
          label: r.subagentsPageStateStopping,
          icon: Icons.pause_circle_outline
        ),
      SubagentRowStatus.cancelled => (
          label: r.subagentDirectoryStatusCancelled,
          icon: Icons.block
        ),
      SubagentRowStatus.success => (
          label: r.subagentDirectoryStatusSuccess,
          icon: Icons.check_circle_outline
        ),
      SubagentRowStatus.failed => (
          label: r.subagentDirectoryStatusFailed,
          icon: Icons.error_outline
        ),
      SubagentRowStatus.handedOff => (
          label: r.subagentsPageStateHandedOff,
          icon: Icons.check_circle_outline
        ),
      SubagentRowStatus.blocked => (
          label: r.subagentDirectoryStatusBlocked,
          icon: Icons.lock_outline
        ),
      SubagentRowStatus.lost => (
          label: r.subagentDirectoryStatusLost,
          icon: Icons.link_off
        ),
      SubagentRowStatus.running => (
          label: r.subagentDirectoryStatusRunning,
          icon: Icons.autorenew
        ),
      // The wire word itself, the way the phase label falls back to it.
      SubagentRowStatus.unknown => (
          label: d.wireStatus.isEmpty ? '\u2014' : d.wireStatus,
          icon: Icons.help_outline
        ),
    };

/// The engine's phase for a live child, in the reader's language. The wire
/// sends `prewarming | running | completedSuccess | completedInterrupted |
/// error | draft | idle` (hub.rs:526-533); an unknown phase falls back to the
/// wire string, which is what the reference does with the server's summary.
String subagentPhaseLabel(String phase, ReevL10n r) => switch (phase) {
      'prewarming' => r.subagentDirectoryPhasePrewarming,
      'running' => r.subagentDirectoryPhaseRunning,
      'completedSuccess' => r.subagentDirectoryPhaseCompletedSuccess,
      'completedInterrupted' =>
        r.subagentDirectoryPhaseCompletedInterrupted,
      'error' => r.subagentDirectoryPhaseError,
      'draft' => r.subagentDirectoryPhaseDraft,
      'idle' => r.subagentDirectoryPhaseIdle,
      _ => phase,
    };

class _DirectoryRow extends StatelessWidget {
  const _DirectoryRow({required this.run, required this.onOpen, this.onStop});

  final SubagentRunData run;
  final ValueChanged<String> onOpen;

  /// Stop for a live row, keyed by childSessionId (`subagent/cancel`).
  final ValueChanged<String>? onStop;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final t = context.typography;
    final rowStatus = subagentRowStatusFor(run.wireStatus);
    final status = _statusOf(run, r);
    final canOpen = run.sessionId.isNotEmpty;
    // Blocked means the run cannot proceed until something outside it moves,
    // so offering Stop would be the wrong affordance on it.
    final canStop = onStop != null &&
        canOpen &&
        !run.isEnded &&
        rowStatus != SubagentRowStatus.blocked &&
        rowStatus != SubagentRowStatus.unknown;
    final time = relativeTaskTime(run.atMs, context);
    final live = !run.isEnded;
    // The reference's summary slot: what the child is doing now, then how
    // many messages are waiting behind it.
    final detail = [
      if (live && run.phase.isNotEmpty) subagentPhaseLabel(run.phase, r),
      if (live && (run.queueLength ?? 0) > 0)
        r.subagentDirectoryQueued(run.queueLength!),
    ].join(' · ');

    return Semantics(
      button: canOpen,
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: canOpen ? () => onOpen(run.sessionId) : null,
          borderRadius: BorderRadius.circular(8),
          child: Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(12, 10, 12, 10),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Padding(
                  padding: const EdgeInsetsDirectional.only(top: 2),
                  child: Icon(status.icon,
                      size: 16, color: colors.foregroundSubtle),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          Flexible(
                            child: Text(
                              run.name,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: t.base.copyWith(
                                  color: colors.foreground,
                                  fontWeight: FontWeight.w500),
                            ),
                          ),
                          const SizedBox(width: 8),
                          Text(status.label,
                              style: t.sm
                                  .copyWith(color: colors.foregroundSubtlest)),
                        ],
                      ),
                      if (detail.isNotEmpty)
                        Padding(
                          padding: const EdgeInsetsDirectional.only(top: 2),
                          child: Text(
                            detail,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style:
                                t.sm.copyWith(color: colors.foregroundSubtle),
                          ),
                        ),
                    ],
                  ),
                ),
                if (canStop)
                  IconButton(
                    onPressed: () => onStop!(run.sessionId),
                    tooltip: r.subagentsPageStop,
                    iconSize: 18,
                    visualDensity: VisualDensity.compact,
                    constraints:
                        const BoxConstraints(minWidth: 48, minHeight: 48),
                    color: colors.foregroundSubtle,
                    icon: const Icon(Icons.stop_circle_outlined),
                  )
                else if (time != null)
                  Padding(
                    padding: const EdgeInsetsDirectional.only(top: 2),
                    child: Text(time,
                        style:
                            t.sm.copyWith(color: colors.foregroundSubtlest)),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
