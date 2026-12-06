import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// One importable skill, as the host lists it
/// (host/skill-sync/listLocalUserSkillCandidates).
class SkillImportCandidate {
  const SkillImportCandidate({
    required this.name,
    required this.directoryName,
    required this.sizeBytes,
  });

  final String name;

  /// What the import call takes: the candidate's directory name, not its
  /// display name (a name can be edited in SKILL.md; the directory cannot).
  final String directoryName;
  final int sizeBytes;

  /// A row without a directory name is not a candidate: it is dropped rather
  /// than imported under a name we invented.
  static SkillImportCandidate? fromRow(Object? row) {
    if (row is! Map) return null;
    final dir = '${row['directoryName'] ?? ''}';
    if (dir.isEmpty) return null;
    final name = '${row['name'] ?? ''}';
    return SkillImportCandidate(
      name: name.isEmpty ? dir : name,
      directoryName: dir,
      sizeBytes: row['sizeBytes'] is int ? row['sizeBytes'] as int : 0,
    );
  }
}

/// One row of the host's answer (host/skill-sync/importLocalSkills). The
/// reason belongs to its own row: six rows with one reason underneath is a
/// user working out which one broke.
class SkillImportResult {
  const SkillImportResult({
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

  static SkillImportResult? fromRow(Object? row) {
    if (row is! Map) return null;
    final status = '${row['status'] ?? ''}';
    if (status.isEmpty) return null;
    return SkillImportResult(
      name: '${row['name'] ?? row['directoryName'] ?? ''}',
      status: status,
      error: '${row['error'] ?? ''}',
    );
  }
}

/// The reference's skills import dialog (ui/src/settings/
/// ExternalAgentImportDialog.tsx, category="skills") on the host's local
/// candidate list: pick from the skills other agents left on this machine,
/// then read the outcome of each one.
///
/// Two divergences from the reference, deliberate:
/// - it offers Copy and Symlink as import modes; our host only copies, so the
///   mode control is absent rather than shown and ignored.
/// - it imports into the global or the project root; importLocalSkills writes
///   the user root only, so the target control is absent for the same reason.
///
/// The candidate list is not pre-filtered by size. The host answers an
/// oversize selection with a failed row carrying the limit, and one place for
/// reasons beats two that can disagree.
class SkillImportDialog extends StatefulWidget {
  const SkillImportDialog({
    super.key,
    required this.loadCandidates,
    required this.importNames,
  });

  final Future<List<SkillImportCandidate>> Function() loadCandidates;
  final Future<List<SkillImportResult>> Function(List<String> directoryNames)
      importNames;

  @override
  State<SkillImportDialog> createState() => _SkillImportDialogState();
}

class _SkillImportDialogState extends State<SkillImportDialog> {
  bool _loading = true;
  bool _importing = false;
  String _error = '';
  List<SkillImportCandidate> _candidates = const [];
  final Set<String> _selected = <String>{};
  List<SkillImportResult>? _results;

  @override
  void initState() {
    super.initState();
    _load();
  }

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
      final rows = await widget.importNames(_selected.toList());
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
              padding: const EdgeInsets.fromLTRB(16, 16, 16, 8),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    l.settingsSkillsImportTitle,
                    style: t.lg.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 6),
                  Text(
                    l.settingsSkillsImportDescription,
                    style: t.sm.copyWith(color: c.foregroundSubtle),
                  ),
                ],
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
                      results == null ? l.commonCancel : l.settingsSkillsImportFinish,
                    ),
                  ),
                  if (results == null) ...[
                    const SizedBox(width: 8),
                    FilledButton(
                      onPressed:
                          _selected.isEmpty || _importing ? null : _run,
                      child: Text(l.settingsSkillsImportStart),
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
            l.settingsSkillsImportResultEmpty,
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
          l.settingsSkillsImportScanning,
          style: t.sm.copyWith(color: c.foregroundSubtle),
        ),
      );
    }
    if (_candidates.isEmpty) {
      return Padding(
        padding: const EdgeInsets.all(16),
        child: Text(
          l.settingsSkillsImportEmpty,
          style: t.sm.copyWith(color: c.foregroundSubtle),
        ),
      );
    }
    return ListView(
      shrinkWrap: true,
      padding: const EdgeInsets.symmetric(vertical: 4),
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 6, 16, 6),
          child: Text(
            l.settingsSkillsImportSelectionCount(
                '${_selected.length}', _candidates.length),
            style: t.xs.copyWith(color: c.foregroundSubtle),
          ),
        ),
        for (final k in _candidates) _candidateRow(context, k),
      ],
    );
  }

  Widget _candidateRow(BuildContext context, SkillImportCandidate k) {
    final c = context.colors;
    final t = context.typography;
    final on = _selected.contains(k.directoryName);
    return InkWell(
      onTap: () => setState(() {
        if (on) {
          _selected.remove(k.directoryName);
        } else {
          _selected.add(k.directoryName);
        }
      }),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        child: Row(
          children: [
            Icon(
              on ? Icons.check_circle : Icons.radio_button_unchecked,
              size: 20,
              color: on ? c.accent : c.foregroundSubtle,
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                k.name,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: t.base.copyWith(color: c.foreground),
              ),
            ),
          ],
        ),
      ),
    );
  }

  /// Status and reason stay on the row they describe: the status word alone
  /// tells a user to try again, the host's reason tells them what to fix.
  Widget _resultRow(BuildContext context, ReevL10n l, SkillImportResult r) {
    final c = context.colors;
    final t = context.typography;
    final status = r._synced
        ? l.settingsSkillsImportImported
        : r._skipped
            ? l.settingsSkillsImportSkipped
            : l.settingsSkillsImportFailed;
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
/// stays free of rpc plumbing, and reloads the skill list afterwards.
Future<void> showSkillImportDialog(
  BuildContext context, {
  required Future<List<SkillImportCandidate>> Function() loadCandidates,
  required Future<List<SkillImportResult>> Function(List<String> directoryNames)
      importNames,
}) {
  return showDialog<void>(
    context: context,
    builder: (_) => SkillImportDialog(
      loadCandidates: loadCandidates,
      importNames: importNames,
    ),
  );
}
