/// Row 9: the first-run migration dialog, mounted above the router.
///
/// Why here: `ReevMigrationOnboardingDialog` has been in `packages/reev_onboarding` since the
/// port, with all six steps and the candidate model, and nothing ever built it. Twelve widget
/// tests pump a screen through the router and never see it, because a dialog mounted above the
/// router is not on any route - which is exactly how the gap survived: the package's own tests
/// build the dialog directly, and the app's tests build screens below it. So the mount is a host
/// in `ReevApp`'s builder chain (above `routerConfig`, below `MaterialApp`, where the theme the
/// dialog draws with is in scope) and this widget is what that host shows.
///
/// It brings its own Navigator, and that is not decoration: the wizard's range and limit selects
/// open menus, a menu is a tooltip, and a tooltip needs an Overlay. Above the router there is no
/// Overlay in scope - the router's own is below this widget - so the first press of a select threw
/// "No Overlay widget found". The route is not opaque, so the app stays mounted and visible
/// underneath it, and it cannot be popped: the only ways out are the dialog's own three.
///
/// What it does not do: import. The scan is real ([sessionMigrationWireProvider], the same scan
/// Settings > Migration reads), and importing a session needs a task-write route the app does not
/// have yet, so the wizard's Begin-migration control is disabled rather than left to press into a
/// progress bar that never moves.
///
/// The decision to stop asking is written to the kv store on every exit from the dialog - Start
/// Reev, Finish, and Close. A dismissal is a decision, and the settings section is the permanent
/// way back in; a dialog that returns on every launch because it was closed once is a nag, not a
/// prompt.
library;

import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_onboarding/reev_onboarding.dart';
import 'package:reev_settings/reev_settings.dart'
    show
        MigrationImportOutcome,
        MigrationImportResult,
        MigrationImportTally,
        MigrationRange,
        MigrationScan,
        MigrationSession;
import 'package:reev_state/reev_state.dart' show kvStoreProvider;

import '../shell/session_migration.dart' show sessionMigrationWireProvider;

/// Set once the person has been through the first-run dialog, however they left it.
const onboardingDoneKey = 'reev.onboarding.done';

class OnboardingGate extends ConsumerStatefulWidget {
  const OnboardingGate({super.key, required this.child});

  /// The app, already mounted: the dialog is a modal over a working app, the way the
  /// reference's first-run dialog sits over the home screen.
  final Widget child;

  @override
  ConsumerState<OnboardingGate> createState() => _OnboardingGateState();
}

class _OnboardingGateState extends ConsumerState<OnboardingGate> {
  bool _done = true;

  @override
  void initState() {
    super.initState();
    _done = _readDone();
  }

  /// A kv store that cannot be read is not a fresh install. The gate is only mounted from the
  /// bootstrap, which always provides one; a fixture that does not is not a device whose first
  /// run we can record, and showing a dialog that cannot be dismissed for good is worse than
  /// showing none.
  bool _readDone() {
    try {
      return ref.read(kvStoreProvider).getItem(onboardingDoneKey) == '1';
    } catch (_) {
      return true;
    }
  }

  void _finish() {
    try {
      ref.read(kvStoreProvider).setItem(onboardingDoneKey, '1');
    } catch (_) {
      // The dialog still closes for this launch; the next launch asks again.
    }
    setState(() => _done = true);
  }

  @override
  Widget build(BuildContext context) {
    if (_done) return widget.child;
    return Navigator(
      onGenerateRoute: (_) => PageRouteBuilder<void>(
        opaque: false,
        barrierDismissible: false,
        pageBuilder: (_, _, _) => PopScope(
          canPop: false,
          child: Stack(
            children: [
              widget.child,
              const ModalBarrier(dismissible: false, color: Color(0x99000000)),
              Center(child: _FirstRunDialog(onDone: _finish)),
            ],
          ),
        ),
      ),
    );
  }
}

/// The dialog and the scan state it owns. Its own widget so that a scan in flight rebuilds the
/// dialog and not the app underneath it.
class _FirstRunDialog extends ConsumerStatefulWidget {
  const _FirstRunDialog({required this.onDone});

  final VoidCallback onDone;

  @override
  ConsumerState<_FirstRunDialog> createState() => _FirstRunDialogState();
}

class _FirstRunDialogState extends ConsumerState<_FirstRunDialog> {
  List<ReevWorkspaceCandidate> _candidates = const [];

  /// The scan itself, not only the counts: the import selects the sessions the card listed,
  /// so the candidate rows have to keep their session identity.
  MigrationScan? _scanResult;
  ReevMigrationExecution _execution = const ReevMigrationExecution();
  bool _importing = false;
  bool _scanning = false;
  String? _scanError;
  String _range = MigrationRange.last7Days.wireName;
  String _limit = '30';

  Future<void> _scan() async {
    if (_scanning) return;
    final wire = ref.read(sessionMigrationWireProvider);
    if (wire == null) {
      // Nothing was looked at. Saying so is the only honest answer a host-less app has.
      setState(() => _scanError = 'this device has no reachable host');
      return;
    }
    setState(() {
      _scanning = true;
      _scanError = null;
    });
    try {
      final result = await wire.scan(
        range: MigrationRange.values.firstWhere(
          (r) => r.wireName == _range,
          orElse: () => MigrationRange.last7Days,
        ),
      );
      if (!mounted) return;
      setState(() {
        _scanning = false;
        _scanResult = result;
        _candidates = [
          for (final c in result.candidates)
            ReevWorkspaceCandidate(
              workspacePath: c.workspacePath,
              label: c.label,
              sessionCount: c.sessionCount,
            ),
        ];
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _scanning = false;
        _scanError = '$e';
      });
    }
  }

  /// "Begin migration": the same importer the settings section uses, over the workspaces the
  /// wizard selected. One executor, so the two surfaces cannot import differently.
  void _beginMigration(Set<String> workspacePaths, bool agentsFileSelected) {
    unawaited(_runImport(workspacePaths));
  }

  Future<void> _runImport(Set<String> workspacePaths) async {
    final wire = ref.read(sessionMigrationWireProvider);
    final scan = _scanResult;
    if (wire == null || scan == null || _importing) return;
    final picked = <({String workspacePath, MigrationSession session})>[
      for (final c in scan.candidates)
        if (workspacePaths.contains(c.workspacePath))
          for (final s in c.sessions) (workspacePath: c.workspacePath, session: s),
    ];
    if (picked.isEmpty) return;
    final tally = MigrationImportTally(picked.length);
    setState(() {
      _importing = true;
      _execution = ReevMigrationExecution(running: true, progress: 0);
    });
    for (final item in picked) {
      MigrationImportResult r;
      try {
        r = await wire.importSession(
          item.session,
          workspacePath: item.workspacePath,
        );
      } catch (e) {
        r = MigrationImportResult(
          MigrationImportOutcome.failed,
          detail: '${item.session.path}: $e',
        );
      }
      if (!mounted) return;
      setState(() {
        tally.record(r.outcome, detail: r.detail ?? item.session.path);
        _execution = ReevMigrationExecution(
          running: true,
          // Completed calls only: a failed import is not progress.
          progress: tally.percent,
          currentTaskLabel: item.session.sourceId,
          sessionImported: tally.imported,
          sessionSkipped: tally.skipped,
          sessionFailed: tally.failures.length,
        );
      });
    }
    if (!mounted) return;
    setState(() {
      _importing = false;
      _execution = ReevMigrationExecution(
        finished: true,
        progress: tally.percent,
        sessionImported: tally.imported,
        sessionSkipped: tally.skipped,
        sessionFailed: tally.failures.length,
      );
    });
  }

  @override
  Widget build(BuildContext context) => ReevMigrationOnboardingDialog(
    key: const Key('onboarding-dialog'),
    onStart: widget.onDone,
    onFinish: widget.onDone,
    onClose: widget.onDone,
    candidates: _candidates,
    scanning: _scanning,
    scanError: _scanError,
    onScan: _scan,
    range: _range,
    onRangeChanged: (v) => setState(() => _range = v),
    limit: _limit,
    onLimitChanged: (v) => setState(() => _limit = v),
    // No host route for ~/.claude/CLAUDE.md yet: claiming support would offer a copy that
    // cannot happen.
    agentsFileSupported: false,
    onBeginMigration: _beginMigration,
    execution: _execution,
  );
}
