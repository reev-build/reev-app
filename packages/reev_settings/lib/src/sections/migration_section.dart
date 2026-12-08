/// Settings > Migration: the Claude Code history the app can import, the filters the
/// reference offers for it, and the state of the source on this device.
///
/// The reference's `settings/MigrationSection.tsx` is gated on `isDesktop` and reads its
/// answers from `useClaudeSessionMigration`. Ours is not gated on the platform, and the
/// reason is in the commit that added this file: the host is on the phone, Claude Code runs
/// inside its Debian environment, and whether there is history to import is a fact about
/// this device's home directory rather than about the shape of its screen. So the gate here
/// is [SessionMigrationWire.probe]'s answer, and a phone with history shows the same
/// section a desktop does.
///
/// Three rules this file keeps:
///   - one scan, not two. The candidate list comes from [SessionMigrationWire.scan], the
///     same call the onboarding wizard reads, so the two surfaces cannot disagree about
///     which workspaces hold sessions.
///   - a state the host did not answer is drawn as unanswered, never as empty. "No
///     sessions found" and "nothing was looked at" are different sentences, and the second
///     one is what a person needs when the app has no host.
///   - nothing here writes. Importing a session needs a task-write route the app does not
///     have yet; until it does, this section reads, filters and reports, and no control on
///     it claims to import.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/session_migration_wire.dart';
import '../widgets/parts.dart';
import 'common.dart';

class MigrationSection extends StatefulWidget {
  const MigrationSection({super.key, required this.scope});

  final SectionScope scope;

  @override
  State<MigrationSection> createState() => _MigrationSectionState();
}

class _MigrationSectionState extends State<MigrationSection> {
  MigrationSupport? _support;
  MigrationRange _range = MigrationRange.last7Days;
  bool _currentOnly = false;
  bool _scanning = false;
  String? _scanError;
  MigrationScan? _scan;

  SessionMigrationWire? get _wire => widget.scope.env.sessionMigration;

  @override
  void initState() {
    super.initState();
    _probe();
  }

  Future<void> _probe() async {
    final wire = _wire;
    if (wire == null) {
      setState(() => _support = const MigrationSupport(
          state: MigrationSupportState.noRoute));
      return;
    }
    try {
      final s = await wire.probe();
      if (!mounted) return;
      setState(() => _support = s);
    } catch (e) {
      // A probe that throws is a host that did not answer: noRoute, not noSource. The
      // difference decides which sentence the person reads.
      if (!mounted) return;
      setState(() => _support =
          MigrationSupport(state: MigrationSupportState.noRoute, detail: '$e'));
    }
  }

  Future<void> _scanNow() async {
    final wire = _wire;
    if (wire == null || _scanning) return;
    final l = widget.scope.l;
    final workspacePath = widget.scope.env.workspacePath;
    if (_currentOnly && (workspacePath == null || workspacePath.isEmpty)) {
      // The reference's own empty state for this page: the filter is an optional narrowing,
      // and a person can still scan everything.
      setState(() => _scanError = null);
      return;
    }
    setState(() {
      _scanning = true;
      _scanError = null;
    });
    try {
      final result = await wire.scan(
        range: _range,
        workspacePath: _currentOnly ? workspacePath : null,
      );
      if (!mounted) return;
      setState(() {
        _scanning = false;
        _scan = result;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _scanning = false;
        _scanError = l.settingsMigrationScanFailedDescription('$e');
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final support = _support;
    if (support == null) {
      return const Padding(
        padding: EdgeInsets.symmetric(vertical: 32),
        child: Center(child: CircularProgressIndicator()),
      );
    }
    switch (support.state) {
      case MigrationSupportState.noRoute:
        return SettingsEmpty(
          key: const Key('migration-unavailable'),
          icon: Icons.cloud_off,
          title: l.settingsMigrationUnsupportedTitle,
          body: l.settingsMigrationHostUnreachable,
        );
      case MigrationSupportState.noSource:
        return SettingsEmpty(
          key: const Key('migration-no-source'),
          icon: Icons.history_toggle_off,
          title: l.settingsMigrationUnsupportedTitle,
          body: l.settingsMigrationSourceMissing,
        );
      case MigrationSupportState.supported:
        return _supported(context, support);
    }
  }

  Widget _supported(BuildContext context, MigrationSupport support) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final workspacePath = widget.scope.env.workspacePath;
    final noWorkspace = workspacePath == null || workspacePath.isEmpty;
    return SectionStack(
      children: [
        Text(
          l.settingsMigrationSectionDescription,
          style: t.base.copyWith(color: c.foregroundSubtle, height: 1.5),
        ),
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsMigrationWorkspaceFilterLabel,
              description: _currentOnly
                  ? l.settingsMigrationCurrentWorkspaceDescription
                  : l.settingsMigrationFiltersDescription,
              control: SettingsSelect<bool>(
                value: _currentOnly,
                options: [
                  (
                    value: false,
                    label: l.settingsMigrationWorkspaceFilterAll
                  ),
                  (
                    value: true,
                    label: l.settingsMigrationWorkspaceFilterCurrent
                  ),
                ],
                onChanged: noWorkspace
                    ? null
                    : (v) => setState(() {
                        _currentOnly = v;
                        // A filter change invalidates the list: what is on screen was
                        // scanned under the old filter, and a stale list under a new
                        // filter is a claim about the wrong set of sessions.
                        _scan = null;
                        _scanError = null;
                      }),
              ),
              detail: noWorkspace
                  ? Text(
                      l.settingsMigrationWorkspaceEmpty,
                      style: t.sm.copyWith(color: c.foregroundSubtle),
                    )
                  : null,
            ),
            SettingsRow(
              label: l.settingsMigrationRangeLabel,
              control: SettingsSelect<MigrationRange>(
                value: _range,
                options: [
                  (value: MigrationRange.last7Days, label: l.settingsMigrationRange7d),
                  (
                    value: MigrationRange.last30Days,
                    label: l.settingsMigrationRange30d
                  ),
                  (
                    value: MigrationRange.last90Days,
                    label: l.settingsMigrationRange90d
                  ),
                  (value: MigrationRange.all, label: l.settingsMigrationRangeAll),
                ],
                onChanged: (v) => setState(() {
                  _range = v;
                  _scan = null;
                  _scanError = null;
                }),
              ),
            ),
            if (support.sourceDirectory != null)
              SettingsRow(
                label: l.settingsMigrationSourceDirectory,
                description: support.sourceDirectory,
              ),
          ],
        ),
        Row(
          children: [
            SettingsPillButton(
              key: const Key('migration-scan'),
              label: l.settingsMigrationScan,
              onPressed: _scanning ? null : _scanNow,
            ),
            if (_scanning) ...[
              const SizedBox(width: 12),
              const SizedBox(
                width: 16,
                height: 16,
                child: CircularProgressIndicator(strokeWidth: 2),
              ),
            ],
          ],
        ),
        if (_scanError != null)
          SettingsGroupCard(
            children: [
              SettingsRow(
                label: l.settingsMigrationScanFailedTitle,
                description: _scanError,
              ),
            ],
          ),
        _candidates(context),
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsMigrationNoticeTitle,
              description: l.settingsMigrationNoticeDescription,
            ),
          ],
        ),
      ],
    );
  }

  Widget _candidates(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final scan = _scan;
    if (_scanError != null && scan == null) {
      // A scan that failed already has its own card above. The empty state underneath would
      // say the host looked and found nothing, which is the opposite of what happened.
      return const SizedBox.shrink();
    }
    if (scan == null) {
      return SettingsEmpty(
        icon: Icons.folder_open,
        title: l.settingsMigrationEmptyTitle,
        body: l.settingsMigrationEmptyDescription,
      );
    }
    if (scan.candidates.isEmpty) {
      return SettingsEmpty(
        key: const Key('migration-no-candidates'),
        icon: Icons.folder_open,
        title: l.settingsMigrationEmptyTitle,
        body: l.settingsMigrationEmptyDescription,
      );
    }
    return SettingsGroupCard(
      children: [
        SettingsRow(
          label: l.settingsMigrationCandidatesTitle,
          description: l.settingsMigrationCandidatesDescription,
          detail: Text(
            l.settingsMigrationCandidatesCount(scan.sessionTotal),
            style: t.sm.copyWith(color: c.foregroundSubtle),
          ),
        ),
        for (final candidate in scan.candidates)
          Padding(
            key: ValueKey('migration-candidate-${candidate.workspacePath}'),
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: 18,
              vertical: 10,
            ),
            child: Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        candidate.label,
                        style: t.base.copyWith(
                          color: c.foreground,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        candidate.workspacePath,
                        style: t.sm.copyWith(color: c.foregroundSubtle),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ],
                  ),
                ),
                const SizedBox(width: 12),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    SettingsBadge(
                      l.settingsMigrationCandidatesCount(candidate.sessionCount),
                    ),
                    if (candidate.lastActiveMs != null)
                      Padding(
                        padding: const EdgeInsetsDirectional.only(top: 4),
                        child: Text(
                          l.settingsMigrationUpdatedAt(
                              _dayLabel(candidate.lastActiveMs!)),
                          style: t.sm.copyWith(color: c.foregroundSubtle),
                        ),
                      ),
                  ],
                ),
              ],
            ),
          ),
      ],
    );
  }

  /// `yyyy-mm-dd` in local time. Western digits, no locale-specific month names: the row is
  /// a fact about a file, and the ARB has no date format for either language yet.
  static String _dayLabel(int ms) {
    final d = DateTime.fromMillisecondsSinceEpoch(ms);
    String two(int n) => n < 10 ? '0$n' : '$n';
    return '${d.year}-${two(d.month)}-${two(d.day)}';
  }
}
