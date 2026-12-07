import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' show ZcodePush, ZcodeSessionApi, ZcodeSessionEvent;

import '../l10n/app_localization.dart';
import 'host_services.dart' show HostRpc, hostRpcProvider;
import 'hub_error_text.dart';
import 'services.dart' show zcodeSessionApiProvider;

/// One memory write the engine is holding for a yes or a no
/// (`engine/memwrite.rs`, `Proposal`).
@immutable
class MemoryProposal {
  const MemoryProposal({
    required this.proposalId,
    required this.sessionId,
    this.workspaceKey = '',
    required this.topic,
    required this.text,
    required this.redactions,
    required this.state,
    this.versionId,
  });

  final String proposalId;
  final String sessionId;

  /// The place the write lands in: the proposal's own workspace key, as the engine sends it
  /// (`memwrite.rs:33` proposal_json) and as approval uses it (`memwrite.rs:74`,
  /// `store.write(&p.workspace_key, ...)`). The approvals sheet names it on every group,
  /// because approving writes here and not into whatever workspace is on screen.
  final String workspaceKey;
  final String topic;

  /// Already secret-redacted by the engine before it is emitted: `memwrite.rs:48`
  /// (`crate::text::redact_secrets`, `text.rs:229`). This widget shows the stored text
  /// verbatim; it is not the thing protecting it.
  final String text;
  final int redactions;

  /// pending | written | rejected | undone
  final String state;
  final String? versionId;

  static MemoryProposal? fromJson(Object? raw) {
    final m = (raw as Map?)?.cast<String, Object?>();
    if (m == null) return null;
    final id = m['proposalId'];
    if (id is! String || id.isEmpty) return null;
    return MemoryProposal(
      proposalId: id,
      sessionId: '${m['sessionId'] ?? ''}',
      workspaceKey: '${m['workspaceKey'] ?? ''}',
      topic: '${m['topic'] ?? ''}',
      text: '${m['text'] ?? ''}',
      redactions: (m['redactions'] as num?)?.toInt() ?? 0,
      state: '${m['state'] ?? ''}',
      versionId: m['versionId'] as String?,
    );
  }

  MemoryProposal copyWith({String? state, String? versionId}) => MemoryProposal(
        proposalId: proposalId,
        sessionId: sessionId,
        topic: topic,
        text: text,
        redactions: redactions,
        state: state ?? this.state,
        versionId: versionId ?? this.versionId,
      );
}

enum MemoryProposalKind { proposed, updated, rejected, undone }

/// A parsed `memory.*` wire envelope. The engine keeps its own wire type for each of
/// the five memory kinds (`backend/crates/reev-agent-core/src/wire.rs`); a proposal is a
/// question with an answer, so it does not ride `session.updated`.
@immutable
class MemoryProposalEvent {
  const MemoryProposalEvent(this.kind, this.proposal, {this.undoable = false});
  final MemoryProposalKind kind;
  final MemoryProposal proposal;
  final bool undoable;

  /// Null for anything that is not a memory envelope or carries no proposal.
  static MemoryProposalEvent? from(ZcodeSessionEvent e) {
    final p = MemoryProposal.fromJson(e.payload['proposal']);
    if (p == null) return null;
    switch (e.type) {
      case 'memory.proposed':
        return MemoryProposalEvent(MemoryProposalKind.proposed, p);
      case 'memory.updated':
        return MemoryProposalEvent(MemoryProposalKind.updated, p,
            undoable: e.payload['undoable'] == true);
      case 'memory.rejected':
        return MemoryProposalEvent(MemoryProposalKind.rejected, p);
      case 'memory.undone':
        return MemoryProposalEvent(MemoryProposalKind.undone, p);
    }
    return null;
  }
}

/// The four RPCs the dock answers with. The hub forwards them to the engine's
/// `memory/*` methods (`reev-protocol/src/services/mod.rs`, `cli_method_for`).
abstract class MemoryProposalApi {
  Future<MemoryProposal?> approve(String proposalId);
  Future<MemoryProposal?> reject(String proposalId);
  Future<MemoryProposal?> undo(String proposalId);
  Future<List<MemoryProposal>> pending(String sessionId);

  /// Every pending proposal, whatever the session (the settings entry has no session).
  Future<List<MemoryProposal>> pendingAll();
}

class HostMemoryProposalApi implements MemoryProposalApi {
  HostMemoryProposalApi(this._rpc);
  final HostRpc _rpc;

  Future<Object?> _call(String cmd, Map<String, Object?> params) =>
      _rpc('host/zcode-session/$cmd', params);

  @override
  Future<MemoryProposal?> approve(String proposalId) async =>
      MemoryProposal.fromJson(await _call('approveMemory', {'proposalId': proposalId}));

  @override
  Future<MemoryProposal?> reject(String proposalId) async =>
      MemoryProposal.fromJson(await _call('rejectMemory', {'proposalId': proposalId}));

  @override
  Future<MemoryProposal?> undo(String proposalId) async =>
      MemoryProposal.fromJson(await _call('undoMemory', {'proposalId': proposalId}));

  @override
  Future<List<MemoryProposal>> pending(String sessionId) async =>
      _parse(await _call('pendingMemory', {'sessionId': sessionId}));

  @override
  Future<List<MemoryProposal>> pendingAll() async =>
      _parse(await _call('pendingMemory', const {}));

  List<MemoryProposal> _parse(Object? r) => [
        for (final e in (r is List ? r : const [])) ?MemoryProposal.fromJson(e),
      ];
}

/// State behind the dock: what is waiting, what was just written, and how the last
/// answer went. The host owns the state machine (`memwrite.rs` `take_proposal`: approve
/// and reject only a pending proposal, undo only a written one), so this applies what the
/// host returned and never assumes a success it did not get.
class MemoryProposalsController extends ChangeNotifier {
  MemoryProposalsController({required this.sessionId, required this.api});

  final String sessionId;
  final MemoryProposalApi api;

  final List<MemoryProposal> _pending = [];
  MemoryProposal? _written;
  bool _busy = false;
  String? _error;
  String? _undoError;

  List<MemoryProposal> get pending => List.unmodifiable(_pending);
  MemoryProposal? get written => _written;
  bool get busy => _busy;

  /// The host's own words for a failed approve/reject, or null.
  String? get error => _error;

  /// The host's own words for a failed undo, or null. A failed undo keeps the control
  /// and this message: it never disappears silently.
  String? get undoError => _undoError;

  void ingest(MemoryProposalEvent e) {
    if (e.proposal.sessionId.isNotEmpty && e.proposal.sessionId != sessionId) return;
    switch (e.kind) {
      case MemoryProposalKind.proposed:
        if (e.proposal.state == 'pending' &&
            !_pending.any((p) => p.proposalId == e.proposal.proposalId)) {
          _pending.add(e.proposal);
        }
      case MemoryProposalKind.updated:
        _pending.removeWhere((p) => p.proposalId == e.proposal.proposalId);
        _written = e.undoable ? e.proposal : null;
      case MemoryProposalKind.rejected:
      case MemoryProposalKind.undone:
        _pending.removeWhere((p) => p.proposalId == e.proposal.proposalId);
        if (_written?.proposalId == e.proposal.proposalId) {
          _written = null;
          _undoError = null;
        }
    }
    notifyListeners();
  }

  /// Load what is already waiting for this session (a proposal can outlive the push
  /// that announced it, e.g. the dock opening after a reconnect).
  Future<void> load() async {
    try {
      final list = await api.pending(sessionId);
      _pending
        ..clear()
        ..addAll(list.where((p) => p.state == 'pending'));
      _error = null;
    } catch (e) {
      _error = e.toString();
    }
    notifyListeners();
  }

  Future<void> approve() => _answer((id) => api.approve(id));
  Future<void> reject() => _answer((id) => api.reject(id));

  Future<void> _answer(Future<MemoryProposal?> Function(String) call) async {
    if (_busy || _pending.isEmpty) return;
    final target = _pending.first;
    _busy = true;
    _error = null;
    notifyListeners();
    try {
      final r = await call(target.proposalId);
      _pending.removeWhere((p) => p.proposalId == target.proposalId);
      if (r != null && r.state == 'written') _written = r;
      _undoError = null;
    } catch (e) {
      // The host refused (already written, unknown proposal, no store): keep the
      // proposal on screen and show why.
      _error = e.toString();
    } finally {
      _busy = false;
      notifyListeners();
    }
  }

  Future<void> undo() async {
    final target = _written;
    if (_busy || target == null) return;
    _busy = true;
    _undoError = null;
    notifyListeners();
    try {
      await api.undo(target.proposalId);
      _written = null;
    } catch (e) {
      _undoError = e.toString();
    } finally {
      _busy = false;
      notifyListeners();
    }
  }
}

/// The dock itself: one pending proposal over the design system's approval card, and an
/// undo row after a write. Reference note: ZCode has no memory-approval surface at all
/// (pin 82a618d43999f50b22115cfba5d602ec2c6b9e8b), so the shape here is ours; only the
/// settings placement follows it.
class MemoryProposalDock extends StatelessWidget {
  const MemoryProposalDock({super.key, required this.controller});
  final MemoryProposalsController controller;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final r = context.r;
        final proposal = controller.pending.isEmpty ? null : controller.pending.first;
        final written = controller.written;
        final undoError = controller.undoError;
        if (proposal == null && written == null && controller.error == null) {
          return const SizedBox.shrink();
        }
        return Padding(
          key: const Key('memory-proposal-dock'),
          padding: const EdgeInsetsDirectional.fromSTEB(10, 4, 10, 6),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (proposal != null)
                MemoryProposalCard(
                  proposal: proposal,
                  onAllow: controller.busy ? null : controller.approve,
                  onDeny: controller.busy ? null : controller.reject,
                ),
              if (controller.error != null)
                _Line(
                  key: const Key('memory-proposal-error'),
                  text: hubErrorText(context, controller.error!),
                  destructive: true,
                ),
              if (written != null)
                _UndoRow(
                  key: const Key('memory-undo-row'),
                  label: r.memoryApprovalSaved,
                  undoLabel: r.memoryApprovalUndo,
                  busy: controller.busy,
                  onUndo: controller.busy ? null : controller.undo,
                ),
              if (undoError != null)
                _Line(
                  key: const Key('memory-undo-error'),
                  // The host's words, not ours: a refused undo says why.
                  text: r.memoryApprovalUndoFailed(hubErrorText(context, undoError)),
                  destructive: true,
                ),
            ],
          ),
        );
      },
    );
  }
}

class _UndoRow extends StatelessWidget {
  const _UndoRow({
    super.key,
    required this.label,
    required this.undoLabel,
    required this.busy,
    required this.onUndo,
  });
  final String label;
  final String undoLabel;
  final bool busy;
  final VoidCallback? onUndo;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Padding(
      padding: const EdgeInsets.only(top: 6),
      child: Row(
        children: [
          Expanded(child: Text(label, style: t.sm.copyWith(color: c.foregroundSubtle))),
          ReevButton(
            label: undoLabel,
            size: ReevButtonSize.compact,
            variant: ReevButtonVariant.ghost,
            onPressed: onUndo,
          ),
        ],
      ),
    );
  }
}

class _Line extends StatelessWidget {
  const _Line({super.key, required this.text, this.destructive = false});
  final String text;
  final bool destructive;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Padding(
      padding: const EdgeInsets.only(top: 6),
      child: Text(
        text,
        style: t.sm.copyWith(color: destructive ? c.destructive : c.foregroundSubtle),
      ),
    );
  }
}

/// One proposal as an approval card. Shared by the chat dock and the settings sheet so the
/// two surfaces word and answer it the same way.
class MemoryProposalCard extends StatelessWidget {
  const MemoryProposalCard({
    super.key,
    required this.proposal,
    required this.onAllow,
    required this.onDeny,
  });
  final MemoryProposal proposal;
  final VoidCallback? onAllow;
  final VoidCallback? onDeny;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    return ReevApprovalDock(
      title: r.memoryApprovalTitle,
      riskLabel: r.settingsMemory,
      risk: ReevApprovalRisk.low,
      description: proposal.text,
      meta: [
        if (proposal.topic.isNotEmpty)
          ReevApprovalMeta(proposal.topic, icon: Icons.bookmark_outline),
        if (proposal.redactions > 0)
          ReevApprovalMeta(r.memoryApprovalRedacted(proposal.redactions),
              icon: Icons.visibility_off_outlined),
      ],
      allowLabel: r.memoryApprovalSave,
      denyLabel: r.memoryApprovalDiscard,
      onAllow: onAllow,
      onDeny: onDeny,
    );
  }
}

/// Settings entry destination: every pending proposal, whatever the session it came from.
/// The reference has no approval surface (pin 82a618d43999f50b22115cfba5d602ec2c6b9e8b), so
/// this list is ours; only its placement under Settings -> Memory follows the reference.
Future<void> showMemoryApprovalsSheet(BuildContext context) => showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      builder: (_) => const MemoryApprovalsSheet(),
    );

class MemoryApprovalsSheet extends ConsumerStatefulWidget {
  const MemoryApprovalsSheet({super.key});

  @override
  ConsumerState<MemoryApprovalsSheet> createState() => _MemoryApprovalsSheetState();
}

class _MemoryApprovalsSheetState extends ConsumerState<MemoryApprovalsSheet> {
  MemoryProposalApi? _api;
  List<MemoryProposal> _items = const [];
  final Map<String, String> _errors = {};
  bool _busy = false;
  bool _loaded = false;

  @override
  void initState() {
    super.initState();
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) return;
    _api = HostMemoryProposalApi(rpc);
    _load();
  }

  Future<void> _load() async {
    try {
      final list = await _api!.pendingAll();
      if (mounted) setState(() => _items = list.where((p) => p.state == 'pending').toList());
    } catch (e) {
      if (mounted) setState(() => _errors['*'] = e.toString());
    } finally {
      if (mounted) setState(() => _loaded = true);
    }
  }

  Future<void> _answer(MemoryProposal p, {required bool allow}) async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      if (allow) {
        await _api!.approve(p.proposalId);
      } else {
        await _api!.reject(p.proposalId);
      }
      if (mounted) setState(() => _items = [..._items]..removeWhere((x) => x.proposalId == p.proposalId));
    } catch (e) {
      // The host refused: keep the row and say why.
      if (mounted) setState(() => _errors[p.proposalId] = e.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Rows grouped by the workspace key they will be written into, in key order. Labels are the
  /// last path segment, and grow to two segments when two workspaces share a folder name: two
  /// different places must not read as one.
  List<_PlaceGroup> _groups() {
    final byKey = <String, List<MemoryProposal>>{};
    for (final p in _items) {
      byKey.putIfAbsent(p.workspaceKey, () => []).add(p);
    }
    final keys = byKey.keys.toList()..sort();
    final labels = {for (final k in keys) k: _placeLabel(k)};
    final seen = <String, int>{};
    for (final k in keys) {
      seen[labels[k]!] = (seen[labels[k]!] ?? 0) + 1;
    }
    return [
      for (final k in keys)
        _PlaceGroup(
          key: k,
          label: (seen[labels[k]!] ?? 0) > 1 ? _placeLabel(k, segments: 2) : labels[k]!,
          items: byKey[k]!,
        ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final c = context.colors;
    final t = context.typography;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(16, 12, 16, 16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(r.memoryApprovalsEntry, style: t.lg.copyWith(color: c.foreground)),
            const SizedBox(height: 8),
            if (!_loaded)
              Text(r.memoryApprovalsWaiting(0), style: t.sm.copyWith(color: c.foregroundSubtle))
            else if (_items.isEmpty)
              Text(r.memoryApprovalsWaiting(0), style: t.sm.copyWith(color: c.foregroundSubtle))
            else
              Flexible(
                child: SingleChildScrollView(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(r.memoryApprovalsWaiting(_items.length),
                          style: t.sm.copyWith(color: c.foregroundSubtle)),
                      const SizedBox(height: 8),
                      // Grouped by the workspace the write lands in, because that is the one
                      // thing a row cannot say about itself from inside the row: a tap here
                      // writes into the proposal's own workspace, not the one on screen.
                      for (final group in _groups()) ...[
                        if (group.label.isNotEmpty)
                          Padding(
                            padding: const EdgeInsetsDirectional.only(bottom: 6),
                            child: Text(
                              r.memoryApprovalsPlace(group.label),
                              key: ValueKey('memory-approval-place-${group.key}'),
                              style: t.sm.copyWith(color: c.foregroundSubtle),
                            ),
                          ),
                        for (final p in group.items) ...[
                          MemoryProposalCard(
                            key: ValueKey('memory-approval-${p.proposalId}'),
                            proposal: p,
                            onAllow: _busy ? null : () => _answer(p, allow: true),
                            onDeny: _busy ? null : () => _answer(p, allow: false),
                          ),
                          if (_errors[p.proposalId] != null)
                            _Line(
                              key: ValueKey('memory-approval-error-${p.proposalId}'),
                              text: r.memoryApprovalFailed(hubErrorText(context, _errors[p.proposalId]!)),
                              destructive: true,
                            ),
                          const SizedBox(height: 8),
                        ],
                      ],
                    ],
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// Wiring: listens to the session's own pushes and answers through the hub. Mounted above
/// the composer; nothing else in the app has to know the wire types.
class MemoryProposalDockMount extends ConsumerStatefulWidget {
  const MemoryProposalDockMount({super.key, required this.sessionId});
  final String sessionId;

  @override
  ConsumerState<MemoryProposalDockMount> createState() => _MemoryProposalDockMountState();
}

class _MemoryProposalDockMountState extends ConsumerState<MemoryProposalDockMount> {
  MemoryProposalsController? _controller;
  StreamSubscription<ZcodePush>? _sub;

  @override
  void initState() {
    super.initState();
    _attach(ref.read(zcodeSessionApiProvider), ref.read(hostRpcProvider));
  }

  @override
  void didUpdateWidget(MemoryProposalDockMount old) {
    super.didUpdateWidget(old);
    if (old.sessionId != widget.sessionId) {
      _sub?.cancel();
      _attach(ref.read(zcodeSessionApiProvider), ref.read(hostRpcProvider));
    }
  }

  void _attach(ZcodeSessionApi? api, HostRpc? rpc) {
    // No transport (fixtures, offline): no controller, so no dock. A dock that cannot
    // answer is worse than none.
    if (api == null || rpc == null) return;
    final c = MemoryProposalsController(
      sessionId: widget.sessionId,
      api: HostMemoryProposalApi(rpc),
    );
    _controller = c;
    c.load();
    _sub = api.pushes.listen((p) {
      if (p is! ZcodeSessionEvent || p.sessionId != widget.sessionId) return;
      final e = MemoryProposalEvent.from(p);
      if (e != null) c.ingest(e);
    });
  }

  @override
  void dispose() {
    _sub?.cancel();
    _controller?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = _controller;
    if (c == null) return const SizedBox.shrink();
    return MemoryProposalDock(controller: c);
  }
}

class _PlaceGroup {
  const _PlaceGroup({required this.key, required this.label, required this.items});
  final String key;
  final String label;
  final List<MemoryProposal> items;
}

/// The last `segments` path segments of a workspace key, or the key itself when it is already a
/// name. An empty key stays empty: the sheet then shows no place for that group rather than a
/// guess, which is the honest reading of a payload the engine did not fill in.
String _placeLabel(String key, {int segments = 1}) {
  final parts = key.split('/').where((s) => s.isNotEmpty).toList();
  if (parts.isEmpty) return '';
  final take = parts.length < segments ? parts.length : segments;
  return parts.sublist(parts.length - take).join('/');
}
