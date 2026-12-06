import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// One importable MCP server, as the host lists it
/// (host/mcp-sync/listLocalUserMcpCandidates): {id, name, config, enabled, source}.
class McpImportCandidate {
  const McpImportCandidate({
    required this.name,
    required this.config,
    required this.enabled,
    required this.source,
  });

  final String name;

  /// The server's own config object, carried through untouched: the import
  /// writes exactly what the other agent had, not a normalised guess of it.
  final Map<String, Object?> config;
  final bool enabled;

  /// `agents` for the cross-agent config on this machine, `zcode` for the hub's
  /// own file, `plugin` for a server a plugin ships.
  final String source;

  /// A row without a name or without a config object is not a candidate: the
  /// import call would answer `failed` for it, and offering a row that cannot
  /// succeed is worse than not listing it.
  static McpImportCandidate? fromRow(Object? row) {
    if (row is! Map) return null;
    final name = '${row['name'] ?? ''}';
    if (name.isEmpty) return null;
    final cfg = row['config'];
    if (cfg is! Map) return null;
    return McpImportCandidate(
      name: name,
      config: cfg.cast<String, Object?>(),
      enabled: row['enabled'] != false,
      source: '${row['source'] ?? ''}',
    );
  }
}

/// One row of the host's answer (host/mcp-sync/importMcpServers): synced,
/// skipped (a server of that name already exists) or failed, with the host's
/// reason on the row it belongs to.
class McpImportResult {
  const McpImportResult({
    required this.name,
    required this.status,
    this.error = '',
  });

  final String name;

  /// synced | skipped | failed, as the host names them.
  final String status;
  final String error;

  bool get _synced => status == 'synced';
  bool get _skipped => status == 'skipped';

  static McpImportResult? fromRow(Object? row) {
    if (row is! Map) return null;
    final status = '${row['status'] ?? ''}';
    if (status.isEmpty) return null;
    return McpImportResult(
      name: '${row['name'] ?? ''}',
      status: status,
      error: '${row['error'] ?? ''}',
    );
  }
}

/// Import MCP servers that another agent left on this machine
/// (host/mcp-sync/listLocalUserMcpCandidates + importMcpServers), the MCP
/// sibling of the skills import dialog.
///
/// Three things the reference's dialog has and this one does not, each because
/// the host cannot serve it and a control that cannot work is worse than none:
/// - source grouping and per-source select/deselect: the host scans one
///   external-agent config (`~/.agents/mcp.json`), so every candidate comes
///   from the same source and the tree would have a single branch.
/// - the Global / Project import target: importMcpServers writes the global
///   user config only (mcp::import targets `config_path(Source::Zcode, home,
///   None)`), so the project choice would be shown and ignored.
/// - the scan-again action: the candidate call is cheap and the dialog re-runs
///   it every time it opens.
///
/// A candidate whose name is already on screen is drawn with the skip reason
/// and cannot be picked, because the host answers `skipped` for it anyway; the
/// reason shows before the click instead of after.
class McpImportDialog extends StatefulWidget {
  const McpImportDialog({
    super.key,
    required this.loadCandidates,
    required this.importServers,
    this.existingNames = const {},
  });

  final Future<List<McpImportCandidate>> Function() loadCandidates;
  final Future<List<McpImportResult>> Function(List<McpImportCandidate> chosen)
      importServers;

  /// Lower-cased names already in the list, so a duplicate says so up front.
  final Set<String> existingNames;

  @override
  State<McpImportDialog> createState() => _McpImportDialogState();
}

class _McpImportDialogState extends State<McpImportDialog> {
  bool _loading = true;
  bool _importing = false;
  String _error = '';
  List<McpImportCandidate> _candidates = const [];
  final Set<String> _selected = <String>{};
  List<McpImportResult>? _results;

  @override
  void initState() {
    super.initState();
    _load();
  }

  bool _exists(McpImportCandidate k) =>
      widget.existingNames.contains(k.name.trim().toLowerCase());

  Future<void> _load() async {
    try {
      final rows = await widget.loadCandidates();
      if (!mounted) return;
      setState(() {
        _candidates = rows;
        _loading = false;
        _error = '';
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _error = '$e';
      });
    }
  }

  Future<void> _run() async {
    if (_selected.isEmpty || _importing) return;
    setState(() => _importing = true);
    try {
      final chosen = [
        for (final k in _candidates)
          if (_selected.contains(k.name)) k,
      ];
      final rows = await widget.importServers(chosen);
      if (!mounted) return;
      setState(() {
        _results = rows;
        _importing = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _importing = false;
        _error = '$e';
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    final results = _results;
    return Dialog(
      backgroundColor: c.card,
      insetPadding: const EdgeInsets.all(16),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560, maxHeight: 640),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 12),
              child: Text(
                l.settingsMcpServersImportTitle,
                style: t.lg.copyWith(
                  color: c.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            Divider(height: 1, thickness: 1, color: c.border),
            Flexible(child: _body(context, l)),
            Divider(height: 1, thickness: 1, color: c.border),
            Padding(
              padding: const EdgeInsets.all(12),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  TextButton(
                    onPressed: () => Navigator.of(context).pop(),
                    child: Text(
                      results == null
                          ? l.commonCancel
                          : l.settingsMcpServersImportFinish,
                    ),
                  ),
                  if (results == null) ...[
                    const SizedBox(width: 8),
                    FilledButton(
                      onPressed: _selected.isEmpty || _importing ? null : _run,
                      child: Text(l.settingsMcpServersImportStart),
                    ),
                  ],
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _body(BuildContext context, ReevL10n l) {
    final c = context.colors;
    final t = context.typography;
    final results = _results;
    if (_error.isNotEmpty) {
      return Padding(
        padding: const EdgeInsets.all(16),
        child: Text(_error, style: t.sm.copyWith(color: c.destructive)),
      );
    }
    if (results != null) {
      if (results.isEmpty) {
        return Padding(
          padding: const EdgeInsets.all(16),
          child: Text(
            l.settingsMcpServersImportResultEmpty,
            style: t.sm.copyWith(color: c.foregroundSubtle),
          ),
        );
      }
      return ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.symmetric(vertical: 4),
        children: [for (final r in results) _resultRow(context, l, r)],
      );
    }
    if (_loading) {
      return Padding(
        padding: const EdgeInsets.all(16),
        child: Text(
          l.settingsMcpServersImportScanning,
          style: t.sm.copyWith(color: c.foregroundSubtle),
        ),
      );
    }
    if (_candidates.isEmpty) {
      return Padding(
        padding: const EdgeInsets.all(16),
        child: Text(
          l.settingsMcpServersImportEmpty,
          style: t.sm.copyWith(color: c.foregroundSubtle),
        ),
      );
    }
    final pickable = [for (final k in _candidates) if (!_exists(k)) k];
    return ListView(
      shrinkWrap: true,
      padding: const EdgeInsets.symmetric(vertical: 4),
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 6, 16, 6),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  l.settingsMcpServersImportSelectionCount(
                      '${_selected.length}', pickable.length),
                  style: t.xs.copyWith(color: c.foregroundSubtle),
                ),
              ),
              if (pickable.isNotEmpty) ...[
                TextButton(
                  onPressed: () => setState(() {
                    _selected.addAll([for (final k in pickable) k.name]);
                  }),
                  child: Text(l.settingsMcpServersImportSelectAll),
                ),
                TextButton(
                  onPressed: _selected.isEmpty
                      ? null
                      : () => setState(_selected.clear),
                  child: Text(l.settingsMcpServersImportClearAll),
                ),
              ],
            ],
          ),
        ),
        for (final k in _candidates) _candidateRow(context, l, k),
      ],
    );
  }

  Widget _candidateRow(
      BuildContext context, ReevL10n l, McpImportCandidate k) {
    final c = context.colors;
    final t = context.typography;
    final exists = _exists(k);
    final on = _selected.contains(k.name);
    return InkWell(
      onTap: exists
          ? null
          : () => setState(() {
                if (on) {
                  _selected.remove(k.name);
                } else {
                  _selected.add(k.name);
                }
              }),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        child: Row(
          children: [
            Icon(
              on ? Icons.check_circle : Icons.radio_button_unchecked,
              size: 20,
              color: exists
                  ? c.foregroundSubtlest
                  : on
                      ? c.accent
                      : c.foregroundSubtle,
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                k.name,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: t.base.copyWith(
                  color: exists ? c.foregroundSubtle : c.foreground,
                ),
              ),
            ),
            if (exists)
              Text(
                l.settingsMcpServersImportSkipReasonSameNameExists,
                style: t.xs.copyWith(color: c.foregroundSubtle),
              ),
          ],
        ),
      ),
    );
  }

  /// Status and reason stay on the row they describe: the status word alone
  /// tells a user to try again, the host's reason tells them what to fix.
  Widget _resultRow(BuildContext context, ReevL10n l, McpImportResult r) {
    final c = context.colors;
    final t = context.typography;
    final status = r._synced
        ? l.settingsMcpServersImportImported
        : r._skipped
            ? l.settingsMcpServersImportSkipped
            : l.settingsMcpServersImportFailed;
    final colour = r._synced
        ? c.success
        : r._skipped
            ? c.foregroundSubtle
            : c.destructive;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  r.name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.base.copyWith(color: c.foreground),
                ),
              ),
              const SizedBox(width: 8),
              Text(status, style: t.sm.copyWith(color: colour)),
            ],
          ),
          if (r.error.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Text(
                r.error,
                style: t.xs.copyWith(color: c.foregroundSubtle),
              ),
            ),
        ],
      ),
    );
  }
}

/// Opens the import dialog. The caller supplies both host calls so the page
/// stays free of rpc plumbing, and reloads the list afterwards.
Future<void> showMcpImportDialog(
  BuildContext context, {
  required Future<List<McpImportCandidate>> Function() loadCandidates,
  required Future<List<McpImportResult>> Function(List<McpImportCandidate> chosen)
      importServers,
  Set<String> existingNames = const {},
}) {
  return showDialog<void>(
    context: context,
    builder: (_) => McpImportDialog(
      loadCandidates: loadCandidates,
      importServers: importServers,
      existingNames: existingNames,
    ),
  );
}
