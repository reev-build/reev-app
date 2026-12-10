import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart' show ReevL10n;

import '../l10n/app_localization.dart';
import '../l10n/search_strings.dart';
import '../shell/host_services.dart' show HostRpc;
import 'search_backend.dart';
import 'search_results.dart';
import 'sidebar.dart';
import 'task_search_controller.dart';

/// Original TaskSearchDialog, mobile form: a full-height sheet with a search
/// field on top and results below.
///
/// The field drives two sources and keeps them apart on screen:
///  - the hub `search` channel (`host/search/sessions` and
///    `host/search/messages`), which is real full-text search over session
///    titles and message bodies, and
///  - the in-memory title/project filter over the sessions the sidebar already
///    holds, which keeps working when the index cannot answer.
/// Message hits are shown with the matched text and the index's own highlight
/// offsets. Every state is explicit: empty query (recent), searching, results,
/// nothing matched, and search unavailable (with the reason).
Future<void> showTaskSearchSheet({
  required BuildContext context,
  required List<SidebarProject> projects,
  required List<SidebarTask> looseTasks,
  required void Function(String taskId) onOpenTask,
  HostRpc? Function()? rpc,
}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: context.colors.background,
    shape: RoundedRectangleBorder(
        borderRadius:
            BorderRadius.vertical(top: context.shape.xlRadius.topLeft)),
    builder: (sheetCtx) => _TaskSearchSheet(
      projects: projects,
      looseTasks: looseTasks,
      rpc: rpc,
      onOpenTask: (id) {
        Navigator.of(sheetCtx).pop();
        onOpenTask(id);
      },
    ),
  );
}

class _TaskSearchSheet extends StatefulWidget {
  const _TaskSearchSheet({
    required this.projects,
    required this.looseTasks,
    required this.onOpenTask,
    this.rpc,
  });
  final List<SidebarProject> projects;
  final List<SidebarTask> looseTasks;
  final void Function(String taskId) onOpenTask;

  /// Raw hub call, read at query time so a transport that connects after the
  /// sheet opened still starts working. Null means no transport.
  final HostRpc? Function()? rpc;

  @override
  State<_TaskSearchSheet> createState() => _TaskSearchSheetState();
}

class _TaskSearchSheetState extends State<_TaskSearchSheet> {
  final _controller = TextEditingController();

  late final TaskSearchController _search = TaskSearchController(
    backend: () {
      final getRpc = widget.rpc;
      return getRpc == null ? null : HubSearchBackend(getRpc);
    },
  );

  @override
  void initState() {
    super.initState();
    _search.addListener(_onSearchChanged);
  }

  void _onSearchChanged() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    _search.removeListener(_onSearchChanged);
    _search.dispose();
    _controller.dispose();
    super.dispose();
  }

  /// In-memory matches over the sessions the sidebar already has: title or
  /// project name, case-insensitive. An empty needle matches everything, which
  /// is what the empty-query state lists.
  List<SearchLocalRow> _localRows(String query) {
    final needle = query.trim().toLowerCase();
    final out = <SearchLocalRow>[];
    void consider(SidebarTask task, String? project) {
      final title = task.title;
      final hit = needle.isEmpty ||
          title.toLowerCase().contains(needle) ||
          (project?.toLowerCase().contains(needle) ?? false);
      if (!hit) return;
      out.add(SearchLocalRow(
        sessionId: task.id,
        title: title,
        project: project,
        time: task.time,
      ));
    }

    for (final p in widget.projects) {
      for (final t in p.tasks) {
        consider(t, p.name);
      }
    }
    for (final t in widget.looseTasks) {
      consider(t, null);
    }
    return out;
  }

  SidebarTask? _taskById(String id) {
    for (final p in widget.projects) {
      for (final t in p.tasks) {
        if (t.id == id) return t;
      }
    }
    for (final t in widget.looseTasks) {
      if (t.id == id) return t;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final s = SearchStrings.of(context);
    final query = _search.query;
    final local = _localRows(query);
    final view = mergeSearchResults(
      indexSessions: _search.sessions,
      messages: _search.messages,
      local: local,
      degraded: _search.degraded,
      partial: _search.partial,
      behind: _search.indexBehind,
      behindFailed: _search.feedFailed,
    );
    final unavailable = _search.phase == SearchPhase.unavailable;
    final loading = _search.phase == SearchPhase.loading;
    final rows = _rows(
      context: context,
      query: query,
      view: view,
      local: local,
      unavailable: unavailable,
    );
    return SafeArea(
      child: SizedBox(
        height: MediaQuery.of(context).size.height * 0.85,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(12, 12, 12, 8),
              child: ReevTextField(
                key: const ValueKey('tasksearch.input'),
                controller: _controller,
                hint: r.commandCenterOpen,
                onChanged: _search.updateQuery,
              ),
            ),
            if (unavailable)
              _unavailableBanner(context, s, _search.unavailableReason),
            Expanded(
              child: rows.isEmpty
                  ? _emptyBody(context, s, r,
                      query: query,
                      loading: loading,
                      behind: view.behind,
                      behindFailed: view.behindFailed)
                  : ListView.builder(
                      padding: const EdgeInsetsDirectional.fromSTEB(8, 0, 8, 8),
                      itemCount: rows.length,
                      itemBuilder: (context, i) => _rowWidget(context, rows[i]),
                    ),
            ),
          ],
        ),
      ),
    );
  }

  List<_Row> _rows({
    required BuildContext context,
    required String query,
    required SearchResultsView view,
    required List<SearchLocalRow> local,
    required bool unavailable,
  }) {
    final s = SearchStrings.of(context);
    final rows = <_Row>[];
    if (query.isEmpty) {
      // Nothing asked yet: recent sessions, not "no results".
      rows.add(_HeaderRow(s.recentSection));
      for (final l in local) {
        rows.add(_SessionRow(SearchSessionRow(
          sessionId: l.sessionId,
          title: l.title,
          fromIndex: false,
          project: l.project,
          time: l.time,
        )));
      }
      return rows;
    }
    if (unavailable) {
      // The banner above already says why; the title matches stay usable.
      for (final row in view.sessions) {
        rows.add(_SessionRow(row));
      }
      return rows;
    }
    if (view.behind && !view.isEmpty) {
      rows.add(_NoteRow(view.behindFailed ? s.behindFailedNote : s.behindNote));
    }
    if (view.partial && !view.isEmpty) rows.add(_NoteRow(s.partialNote));
    if (view.degraded && !view.isEmpty) rows.add(_NoteRow(s.degradedNote));
    if (view.sessions.isNotEmpty) {
      rows.add(_HeaderRow(s.sessionsSection));
      for (final row in view.sessions) {
        rows.add(_SessionRow(row));
      }
    }
    if (view.messages.isNotEmpty) {
      rows.add(_HeaderRow(s.messagesSection));
      for (final hit in view.messages) {
        rows.add(_MessageRow(hit));
      }
      // Paging belongs to the message group: a full page is the only evidence
      // that more exists, and a failed page keeps the rows above it.
      if (_search.hasMore || _search.moreFailed) {
        rows.add(_MoreRow(
          loading: _search.loadingMore,
          failed: _search.moreFailed,
        ));
      }
    }
    return rows;
  }

  Widget _rowWidget(BuildContext context, _Row row) {
    if (row is _HeaderRow) return _sectionHeader(context, row.label);
    if (row is _NoteRow) return _note(context, row.text);
    if (row is _SessionRow) return _sessionWidget(context, row.row);
    if (row is _MessageRow) return _messageWidget(context, row.hit);
    if (row is _MoreRow) return _moreWidget(context, row);
    return const SizedBox.shrink();
  }

  Widget _sectionHeader(BuildContext context, String label) {
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(12, 10, 12, 4),
      child: Text(
        label,
        style: context.typography.sm.copyWith(
          color: context.colors.foregroundSubtle,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }

  Widget _note(BuildContext context, String text) {
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(12, 2, 12, 6),
      child: Text(
        text,
        style: context.typography.sm.copyWith(
          color: context.colors.foregroundSubtle,
        ),
      ),
    );
  }

  Widget _sessionWidget(BuildContext context, SearchSessionRow row) {
    final task = _taskById(row.sessionId);
    final r = context.r;
    return ReevSidebarTaskRow(
      key: ValueKey('tasksearch.${row.sessionId}'),
      title: row.title.isEmpty ? r.taskListUntitled : row.title,
      time: row.time,
      status: task?.statusColor,
      unread: task?.unread ?? false,
      // A hit in a session that is blocked on an Allow/Deny answer says so here
      // too: the row widget draws the same attention glyph the list does.
      waiting: task?.waiting ?? false,
      waitingLabel: r.taskListWaitingForApproval,
      interactionKind: task?.interactionKind ?? ReevInteractionKind.permission,
      // The mark reads the prompt's own facts here too, so a snoozed question
      // draws no ring and an ExitPlanMode prompt draws the permission mark. No
      // snooze callback: this sheet has no session transport to send it on, so
      // the badge stays a mark and the tap lives in the list it was searched from.
      interactionToolName: task?.interactionToolName,
      hasAutoResolution: task?.autoResolutionState != null,
      autoResolutionState: task?.autoResolutionState,
      countdownVisibleAtMs: task?.countdownVisibleAtMs,
      countdownDeadlineAtMs: task?.countdownDeadlineAtMs,
      projectName: row.project,
      onTap: () => widget.onOpenTask(row.sessionId),
    );
  }

  /// One message hit: the session it belongs to, then the snippet with the
  /// index's own highlight ranges. No timestamp: the channel's `ts` unit is not
  /// documented, and a wrong time on a search row is worse than none.
  Widget _messageWidget(BuildContext context, MessageHit hit) {
    final colors = context.colors;
    final s = SearchStrings.of(context);
    final base = context.typography.sm.copyWith(color: colors.foreground);
    final title = sanitizeSessionTitle(hit.sessionTitle);
    return GestureDetector(
      key: ValueKey('tasksearch.msg.${hit.messageId}'),
      behavior: HitTestBehavior.opaque,
      onTap: () => widget.onOpenTask(hit.sessionId),
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 12, 8),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (title.isNotEmpty) ...[
              Text(
                title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.typography.sm
                    .copyWith(color: colors.foregroundSubtle),
              ),
              const SizedBox(height: 2),
            ],
            Text.rich(
              TextSpan(
                children: snippetSpans(
                  snippet: hit.snippet,
                  highlights: hit.highlights,
                  base: base,
                  mark: base.copyWith(
                    color: colors.brand,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              maxLines: 3,
              overflow: TextOverflow.ellipsis,
            ),
            if (hit.explain.terms.isNotEmpty || hit.explain.inTitle) ...[
              const SizedBox(height: 4),
              _evidenceRow(context, hit, s),
            ],
          ],
        ),
      ),
    );
  }

  /// Why this row ranked: the query terms that occur in it and how often, then
  /// "title" when the session title matches too. The index counts these in the
  /// same pass that builds the snippet, so the row costs one more line and no
  /// extra request. A backend that sends no evidence renders exactly as before.
  Widget _evidenceRow(BuildContext context, MessageHit hit, SearchStrings s) {
    final style = context.typography.sm
        .copyWith(color: context.colors.foregroundSubtle);
    final parts = <String>[
      ...evidenceParts(hit.explain),
      if (hit.explain.inTitle) s.evidenceTitle,
    ];
    if (parts.isEmpty) return const SizedBox.shrink();
    return Wrap(
      spacing: 8,
      runSpacing: 2,
      children: <Widget>[for (final p in parts) Text(p, style: style)],
    );
  }

  /// The end of the message list: "load more" while a full page came back,
  /// the same word while a page is in flight, and a retry when one failed. It
  /// is a row rather than a footer so it scrolls with the list and costs
  /// nothing when the last page was short.
  Widget _moreWidget(BuildContext context, _MoreRow row) {
    final s = SearchStrings.of(context);
    final colors = context.colors;
    final label = row.failed
        ? s.loadMoreFailed
        : row.loading
            ? s.searching
            : s.loadMore;
    final style = context.typography.sm.copyWith(
      color: row.failed ? colors.foregroundSubtle : colors.brand,
      fontWeight: FontWeight.w600,
    );
    return GestureDetector(
      key: const ValueKey('tasksearch.more'),
      behavior: HitTestBehavior.opaque,
      onTap: row.loading
          ? null
          : () {
              unawaited(_search.loadMore());
            },
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(12, 10, 12, 14),
        child: Text(label, textAlign: TextAlign.center, style: style),
      ),
    );
  }

  Widget _unavailableBanner(
      BuildContext context, SearchStrings s, SearchUnavailableReason? reason) {
    final colors = context.colors;
    return Container(
      margin: const EdgeInsetsDirectional.fromSTEB(12, 0, 12, 8),
      padding: const EdgeInsetsDirectional.fromSTEB(10, 8, 10, 8),
      decoration: BoxDecoration(
        color: colors.foreground.withValues(alpha: 0.05),
        borderRadius: context.shape.mdRadius,
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(Icons.search_off, size: 16, color: colors.foregroundSubtle),
          const SizedBox(width: 8),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  s.unavailableTitle,
                  style: context.typography.sm.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  _reasonText(s, reason),
                  style: context.typography.sm
                      .copyWith(color: colors.foregroundSubtle),
                ),
                // A transport that connects later can make the same query
                // work, so those two reasons get a retry; an empty index or a
                // build without the channel will not change by asking again.
                if (reason == SearchUnavailableReason.failed ||
                    reason == SearchUnavailableReason.noTransport)
                  GestureDetector(
                    key: const ValueKey('tasksearch.retry'),
                    behavior: HitTestBehavior.opaque,
                    onTap: _search.retry,
                    child: Padding(
                      padding: const EdgeInsetsDirectional.only(top: 4),
                      child: Text(
                        s.retry,
                        style: context.typography.sm.copyWith(
                          color: colors.brand,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  String _reasonText(SearchStrings s, SearchUnavailableReason? reason) =>
      switch (reason) {
        SearchUnavailableReason.noChannel => s.unavailableNoChannel,
        SearchUnavailableReason.noTransport => s.unavailableNoTransport,
        SearchUnavailableReason.emptyIndex => s.unavailableNoIndex,
        SearchUnavailableReason.failed => s.unavailableFailed,
        null => s.unavailableFailed,
      };

  Widget _emptyBody(
    BuildContext context,
    SearchStrings s,
    ReevL10n r, {
    required String query,
    required bool loading,
    required bool behind,
    required bool behindFailed,
  }) {
    final colors = context.colors;
    if (loading) {
      return Center(
        child: Text(
          s.searching,
          style: context.typography.sm.copyWith(color: colors.foregroundSubtle),
        ),
      );
    }
    return Center(
      child: Padding(
        padding: const EdgeInsetsDirectional.all(24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            // "No results" while the index is behind is a false statement, not an empty list: the
            // match may simply not be indexed yet. Say what is true instead.
            Text(
              behind ? s.behindEmptyTitle : r.taskSearchNoResults,
              textAlign: TextAlign.center,
              style: context.typography.sm.copyWith(color: colors.foreground),
            ),
            if (query.isNotEmpty) ...[
              const SizedBox(height: 6),
              Text(
                behind
                    ? (behindFailed ? s.behindFailedHint : s.behindEmptyHint)
                    : s.noResultsHint,
                textAlign: TextAlign.center,
                style: context.typography.sm
                    .copyWith(color: colors.foregroundSubtle),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

sealed class _Row {
  const _Row();
}

class _HeaderRow extends _Row {
  const _HeaderRow(this.label);
  final String label;
}

class _NoteRow extends _Row {
  const _NoteRow(this.text);
  final String text;
}

class _SessionRow extends _Row {
  const _SessionRow(this.row);
  final SearchSessionRow row;
}

class _MessageRow extends _Row {
  const _MessageRow(this.hit);
  final MessageHit hit;
}

class _MoreRow extends _Row {
  const _MoreRow({required this.loading, required this.failed});
  final bool loading;
  final bool failed;
}
