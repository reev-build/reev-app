import 'package:riverpod/riverpod.dart';

import '../core/workspace_key.dart';
import '../prefs/prefs_keys.dart';
import '../prefs/prefs_repository.dart';

// ---------- workflow run ack + match ----------

/// `zcode-workflow-run-acknowledged`: ids the user has seen completing.
final workflowRunAckProvider =
    NotifierProvider<WorkflowRunAckNotifier, Set<String>>(WorkflowRunAckNotifier.new);

class WorkflowRunAckNotifier extends Notifier<Set<String>> {
  static const maxIds = 500;
  late PrefsRepository _p;
  @override
  Set<String> build() {
    _p = ref.watch(prefsRepositoryProvider);
    return _p.getStringSet(PrefsKeys.workflowRunAcknowledged);
  }

  void acknowledge(String runId) {
    if (state.contains(runId)) return;
    var s = {...state, runId};
    if (s.length > maxIds) s = s.skip(s.length - maxIds).toSet();
    state = s;
    _p.setStringSet(PrefsKeys.workflowRunAcknowledged, s);
  }
}

class WorkflowRunMatch {
  const WorkflowRunMatch({this.savedWorkflowId, this.matched = false});
  final String? savedWorkflowId;
  final bool matched;
}

final workflowRunMatchProvider = NotifierProvider.autoDispose
    .family<WorkflowRunMatchNotifier, WorkflowRunMatch, String>(WorkflowRunMatchNotifier.new);

class WorkflowRunMatchNotifier extends AutoDisposeFamilyNotifier<WorkflowRunMatch, String> {
  @override
  WorkflowRunMatch build(String runId) => const WorkflowRunMatch();
  void setMatch(String? savedId) =>
      state = WorkflowRunMatch(savedWorkflowId: savedId, matched: savedId != null);
}

// ---------- code comments ----------

final codeCommentsProvider =
    NotifierProvider.family<CodeCommentsNotifier, List<Map<String, dynamic>>, String>(
        CodeCommentsNotifier.new);

class CodeCommentsNotifier extends FamilyNotifier<List<Map<String, dynamic>>, String> {
  @override
  List<Map<String, dynamic>> build(String bucketKey) => const [];
  void add(Map<String, dynamic> c) => state = [...state, c];
  void remove(String id) => state = state.where((c) => c['id'] != id).toList();
  void clear() => state = const [];
}

// ---------- share selection (screen-scoped) ----------

class ShareSelection {
  const ShareSelection({this.selectedRowIds = const {}, this.failures = const [], this.disclosureAccepted = false});
  final Set<int> selectedRowIds;
  final List<String> failures;
  final bool disclosureAccepted;
}

final shareSelectionProvider = NotifierProvider.autoDispose
    .family<ShareSelectionNotifier, ShareSelection, String>(ShareSelectionNotifier.new);

class ShareSelectionNotifier extends AutoDisposeFamilyNotifier<ShareSelection, String> {
  @override
  ShareSelection build(String sessionId) => const ShareSelection();
  void toggle(int rowId) {
    final s = {...state.selectedRowIds};
    if (!s.remove(rowId)) s.add(rowId);
    state = ShareSelection(selectedRowIds: s, failures: state.failures, disclosureAccepted: state.disclosureAccepted);
  }

  void acceptDisclosure() => state = ShareSelection(
      selectedRowIds: state.selectedRowIds, failures: state.failures, disclosureAccepted: true);
  void setFailures(List<String> f) => state = ShareSelection(
      selectedRowIds: state.selectedRowIds, failures: f, disclosureAccepted: state.disclosureAccepted);
}

// ---------- feedback UI (screen-scoped) ----------

class FeedbackUi {
  const FeedbackUi({this.open = false, this.tab = 'bug', this.draft = '', this.jobId});
  final bool open;
  final String tab, draft;
  final String? jobId;
}

final feedbackUiProvider =
    NotifierProvider.autoDispose<FeedbackUiNotifier, FeedbackUi>(FeedbackUiNotifier.new);

class FeedbackUiNotifier extends AutoDisposeNotifier<FeedbackUi> {
  @override
  FeedbackUi build() => const FeedbackUi();
  void open({String tab = 'bug'}) => state = FeedbackUi(open: true, tab: tab, draft: state.draft, jobId: state.jobId);
  void close() => state = FeedbackUi(tab: state.tab, draft: state.draft, jobId: state.jobId);
  void setDraft(String d) => state = FeedbackUi(open: state.open, tab: state.tab, draft: d, jobId: state.jobId);
  void setJob(String? id) => state = FeedbackUi(open: state.open, tab: state.tab, draft: state.draft, jobId: id);
}

// ---------- highspeed turn metrics (derived from conversation rows) ----------

class TurnSpeed {
  const TurnSpeed(this.outputTokens, this.durationMs);
  final int outputTokens, durationMs;
  double get tps => durationMs <= 0 ? 0 : outputTokens / (durationMs / 1000);
}

/// Derived selector, not a store: computed from turn rows in the reducer
/// output. `rows` = conversation window rows with kind `turnFooter`.
Map<String, TurnSpeed> highspeedFromRows(List<Map<String, dynamic>> rows) {
  final out = <String, TurnSpeed>{};
  for (final r in rows) {
    if (r['kind'] != 'turnFooter') continue;
    final tok = r['outputTokens'], dur = r['durationMs'];
    if (tok is int && dur is int && r['commandId'] is String) {
      out[r['commandId'] as String] = TurnSpeed(tok, dur);
    }
  }
  return out;
}

// ---------- split-pane layout (tablet only; phone = single pane) ----------

sealed class PaneNode {
  const PaneNode();
}

class PaneLeaf extends PaneNode {
  const PaneLeaf(this.paneId, this.sessionId);
  final String paneId;
  final String? sessionId;
}

class PaneSplit extends PaneNode {
  const PaneSplit(this.axis, this.ratio, this.a, this.b);
  final String axis; // horizontal | vertical
  final double ratio;
  final PaneNode a, b;
}

class PaneLayoutState {
  const PaneLayoutState(this.root, this.focusedPaneId, {this.restoredUnvalidated = false});
  final PaneNode root;
  final String focusedPaneId;
  final bool restoredUnvalidated;
}

PaneNode? _decodePane(Object? j, int depth) {
  if (depth > 8 || j is! Map) return null; // never trust persisted layout
  if (j['t'] == 'leaf' && j['id'] is String) {
    return PaneLeaf(j['id'] as String, j['s'] as String?);
  }
  if (j['t'] == 'split' && (j['axis'] == 'horizontal' || j['axis'] == 'vertical')) {
    final a = _decodePane(j['a'], depth + 1), b = _decodePane(j['b'], depth + 1);
    final r = j['ratio'];
    if (a == null || b == null || r is! num) return null;
    return PaneSplit(j['axis'] as String, r.toDouble().clamp(0.15, 0.85), a, b);
  }
  return null;
}

Map<String, dynamic> _encodePane(PaneNode n) => switch (n) {
      PaneLeaf l => {'t': 'leaf', 'id': l.paneId, 's': l.sessionId},
      PaneSplit s => {'t': 'split', 'axis': s.axis, 'ratio': s.ratio, 'a': _encodePane(s.a), 'b': _encodePane(s.b)},
    };

Iterable<PaneLeaf> paneLeaves(PaneNode n) sync* {
  switch (n) {
    case PaneLeaf l:
      yield l;
    case PaneSplit s:
      yield* paneLeaves(s.a);
      yield* paneLeaves(s.b);
  }
}

final paneLayoutProvider =
    NotifierProvider<PaneLayoutNotifier, PaneLayoutState>(PaneLayoutNotifier.new);

class PaneLayoutNotifier extends Notifier<PaneLayoutState> {
  late PrefsRepository _p;
  @override
  PaneLayoutState build() {
    _p = ref.watch(prefsRepositoryProvider);
    final m = _p.getJsonMap(PrefsKeys.paneLayoutV2);
    if (m != null && m['version'] == 2) {
      final root = _decodePane(m['root'], 0);
      if (root != null) {
        final ids = paneLeaves(root).map((l) => l.paneId).toSet();
        if (ids.length == paneLeaves(root).length) {
          final f = m['focused'];
          return PaneLayoutState(root, f is String && ids.contains(f) ? f : ids.first,
              restoredUnvalidated: true);
        }
      }
    }
    return const PaneLayoutState(PaneLeaf('p1', null), 'p1');
  }

  void bindSession(String paneId, String? sessionId) {
    PaneNode go(PaneNode n) => switch (n) {
          PaneLeaf l => l.paneId == paneId ? PaneLeaf(l.paneId, sessionId) : l,
          PaneSplit s => PaneSplit(s.axis, s.ratio, go(s.a), go(s.b)),
        };
    _set(PaneLayoutState(go(state.root), state.focusedPaneId));
  }

  void split(String paneId, String axis, String newPaneId) {
    PaneNode go(PaneNode n) => switch (n) {
          PaneLeaf l => l.paneId == paneId ? PaneSplit(axis, 0.5, l, PaneLeaf(newPaneId, null)) : l,
          PaneSplit s => PaneSplit(s.axis, s.ratio, go(s.a), go(s.b)),
        };
    _set(PaneLayoutState(go(state.root), newPaneId));
  }

  void focus(String paneId) {
    if (paneLeaves(state.root).any((l) => l.paneId == paneId)) {
      _set(PaneLayoutState(state.root, paneId));
    }
  }

  void _set(PaneLayoutState s) {
    state = s;
    _p.setJson(PrefsKeys.paneLayoutV2, {'version': 2, 'root': _encodePane(s.root), 'focused': s.focusedPaneId});
  }
}

// ---------- prompt history ----------

class PromptHistory {
  PromptHistory(this.prefs);
  final PrefsRepository prefs;
  static const maxEntries = 100;
  List<String> read(String scope) =>
      (prefs.getJsonList('${PrefsKeys.chatPromptHistoryPrefix}$scope') ?? []).whereType<String>().toList();
  void push(String scope, String text) {
    final t = text.trim();
    if (t.isEmpty) return;
    final l = read(scope)..remove(t);
    l.add(t);
    prefs.setJson('${PrefsKeys.chatPromptHistoryPrefix}$scope', l.length > maxEntries ? l.sublist(l.length - maxEntries) : l);
  }
}

final promptHistoryProvider =
    Provider<PromptHistory>((ref) => PromptHistory(ref.watch(prefsRepositoryProvider)));

// ---------- task ordering + grouped collapse ----------

class TaskOrderPrefs {
  TaskOrderPrefs(this.prefs);
  final PrefsRepository prefs;
  List<String> order(String workspacePath) =>
      (prefs.getJsonList('${PrefsKeys.taskOrderPrefix}$workspacePath') ?? []).whereType<String>().toList();
  void setOrder(String workspacePath, List<String> ids) =>
      prefs.setJson('${PrefsKeys.taskOrderPrefix}$workspacePath', ids);
  Set<String> collapsedGroups() => prefs.getStringSet(PrefsKeys.groupedTaskCollapsedGroups);
  void toggleGroup(String id) {
    final s = collapsedGroups();
    if (!s.remove(id)) s.add(id);
    prefs.setStringSet(PrefsKeys.groupedTaskCollapsedGroups, s);
  }
}

final taskOrderPrefsProvider =
    Provider<TaskOrderPrefs>((ref) => TaskOrderPrefs(ref.watch(prefsRepositoryProvider)));

// workspace key helper re-export
typedef WsKey = WorkspaceKey;
