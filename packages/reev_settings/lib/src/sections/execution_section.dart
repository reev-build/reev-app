import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/execution_profile.dart';
import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// "Execution environment" (reference: ExecutionEnvironmentSection.tsx).
///
/// Rendered inside the General section, above the remote-database section, at
/// the same place the reference renders it (SettingsPage.tsx:1995-1996) - not
/// as its own nav entry.
///
/// The four rows are the reference's four profiles. This build can execute two
/// of them: Local (the app's own shell) and Local Debian (proot). The two SSH
/// rows are shown with the reason they cannot be picked, because hiding them
/// would make the screen look like the reference while saying less.
class ExecutionSection extends StatefulWidget {
  const ExecutionSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<ExecutionSection> createState() => _ExecutionSectionState();
}

class _ExecutionSectionState extends State<ExecutionSection> {
  ExecutionMode? _mode;
  ExecutionProfileBundle? _seen;
  bool _busy = false;
  String? _msg;
  bool _ok = false;

  SettingsController get _c => widget.scope.c;

  @override
  void initState() {
    super.initState();
    _c.addListener(_sync);
    _seed(_c.execProfile);
  }

  @override
  void dispose() {
    _c.removeListener(_sync);
    super.dispose();
  }

  /// Seed the selection once. A later bundle (a save answering, onDidChange)
  /// refreshes the status line only; it never moves the row under the user.
  void _sync() {
    if (_seen == null && _c.execProfile != null) _seed(_c.execProfile);
    if (mounted) setState(() {});
  }

  void _seed(ExecutionProfileBundle? b) {
    _seen = b;
    // The saved choice, or the device default (Debian where the hub says it can start). A saved
    // mode that cannot run is not shown as chosen.
    _mode = b?.effectiveMode ?? ExecutionMode.local;
  }

  Future<void> _save() async {
    final h = _c.onExecutionProfileSave;
    final mode = _mode;
    if (h == null || mode == null) return;
    setState(() {
      _busy = true;
      _msg = null;
    });
    final r = await h(ExecutionProfileDraft(mode: mode));
    if (!mounted) return;
    setState(() {
      _busy = false;
      _ok = r.error == null;
      // The catalogue has no generic "Saved": this reuses the settings-family
      // string rather than adding a fifth key with the same word.
      _msg = r.error ?? widget.scope.l.settingsDbSaved;
      if (r.bundle != null) _c.execProfile = r.bundle;
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final b = _c.execProfile;
    if (b == null) return const SizedBox.shrink();
    final c = context.colors;
    final t = context.typography;
    final mode = _mode ?? ExecutionMode.local;
    final ssh = b.availability.sshSupported;
    // One condition, the hub's: the row is offered exactly when the hub would accept the save.
    final debianReady = b.debianReady;
    final status = b.status.detail.isEmpty
        ? b.status.phase
        : '${b.status.phase}: ${b.status.detail}';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(bottom: 8),
          child: SettingsSubheading(title: l.settingsExecutionTitle),
        ),
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsExecutionStatus,
              control: Text(
                status,
                key: const Key('execution-status'),
                textAlign: TextAlign.end,
                style: t.sm.copyWith(color: c.foregroundSubtle),
              ),
            ),
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(16, 4, 16, 8),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _card(
                    context,
                    id: 'execution-mode-local',
                    title: l.settingsExecutionModeLocal,
                    description: l.settingsExecutionModeLocalHint,
                    mode: ExecutionMode.local,
                    enabled: true,
                  ),
                  _card(
                    context,
                    id: 'execution-mode-local-debian',
                    title: l.settingsExecutionModeLocalDebian,
                    description: l.settingsExecutionModeLocalDebianHint,
                    mode: ExecutionMode.localDebian,
                    enabled: debianReady,
                    // A greyed row with no reason is what sent a user hunting a setting that was
                    // not there; the two rows below say why they are locked, so this one does too.
                    // The note is not only a lock: a row that can be picked over a guest that did
                    // not start says so in the same place, because the hub keeps the probe's
                    // failure out of the offer and out of the default on purpose.
                    note: b.availability.debianNote,
                  ),
                  _card(
                    context,
                    id: 'execution-mode-auto',
                    title: l.settingsExecutionModeAuto,
                    description: l.settingsExecutionModeAutoHint,
                    mode: ExecutionMode.autoLocal,
                    enabled: ssh,
                  ),
                  _card(
                    context,
                    id: 'execution-mode-custom',
                    title: l.settingsExecutionModeCustom,
                    description: l.settingsExecutionModeCustomHint,
                    mode: ExecutionMode.custom,
                    enabled: ssh,
                  ),
                  Padding(
                    padding: const EdgeInsetsDirectional.only(top: 8),
                    child: Row(
                      children: [
                        ReevButton(
                          label: l.settingsExecutionSave,
                          onPressed: _c.onExecutionProfileSave == null || _busy
                              ? null
                              : () => _save(),
                        ),
                      ],
                    ),
                  ),
                  if (_msg != null)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(top: 8),
                      child: Text(
                        _msg!,
                        key: const Key('execution-save-result'),
                        style: t.xs.copyWith(
                          color: _ok
                              ? c.foregroundSubtle
                              : c.destructiveSurfaceForeground,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ],
    );
  }

  Widget _card(
    BuildContext context, {
    required String id,
    required String title,
    required String description,
    required ExecutionMode mode,
    required bool enabled,
    String? note,
  }) {
    final c = context.colors;
    final t = context.typography;
    final selected = _mode == mode;
    return Padding(
      padding: const EdgeInsetsDirectional.only(bottom: 8),
      child: Material(
        color: selected ? c.primary.withValues(alpha: 0.10) : Colors.transparent,
        borderRadius: BorderRadius.circular(8),
        child: InkWell(
          key: Key(id),
          borderRadius: BorderRadius.circular(8),
          onTap: enabled && !_busy
              ? () => setState(() {
                  _mode = mode;
                  _msg = null;
                })
              : null,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            decoration: BoxDecoration(
              border: Border.all(color: selected ? c.primary : c.border),
              borderRadius: BorderRadius.circular(8),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        title,
                        style: t.sm.copyWith(
                          color: enabled ? c.foreground : c.foregroundSubtle,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                    ),
                    if (selected)
                      Icon(
                        Icons.check,
                        size: 14,
                        color: c.successSurfaceForeground,
                      ),
                  ],
                ),
                const SizedBox(height: 2),
                Text(
                  description,
                  style: t.xs.copyWith(color: c.foregroundSubtle),
                ),
                if (note != null && note.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 4),
                    child: Text(
                      note,
                      key: Key('$id-note'),
                      style: t.xs.copyWith(color: c.foregroundSubtle),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
