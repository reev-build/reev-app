/// First run: the reference's own order, mounted above the router.
///
/// WelcomeScreen at `packages/ui/src/Root.tsx:50` (its `welcomeScreenOpenReason`
/// state), then OccupationOnboarding at `Root.tsx:72`, then the app - which for
/// us is the direct-connect form. The migration dialog that used to be the whole
/// of this gate is now the last step, and only for someone whose occupation
/// answers asked for it. That is the reference's own wiring, not a change of
/// mind: `OccupationOnboarding.tsx:67` defaults the migration choice to false,
/// `:240` requests the dialog only when the preferences step was not skipped and
/// migration was chosen (`if (!skip && migration) requestOnboardingDialog(...)`),
/// `OnboardingDialog.tsx:65` reads that request, and `:169-178` opens the wizard
/// on `"migration"` and the welcome view otherwise.
///
/// Each step is recorded in the kv store as it is finished, so a person who
/// quits halfway resumes at the step they were on rather than at the start.
///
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
import 'package:reev_state/reev_state.dart'
    show KvStore, kvStoreProvider;

import '../shell/connection_store.dart' show ConnectionRepository;
import '../shell/session_migration.dart' show sessionMigrationWireProvider;

/// Set once the person has been through the first-run dialog, however they left it.
const onboardingDoneKey = 'reev.onboarding.done';

/// Set once the welcome step is behind them, whichever way they left it: the
/// reference closes it on oauth, apiKey and skip alike
/// (`LoginCompleteReason`), so all three count as an answer here.
const onboardingWelcomeKey = 'reev.onboarding.welcome';

/// Why the welcome step closed, for the record: oauth, apiKey or skip.
const onboardingWelcomeReasonKey = 'reev.onboarding.welcome.reason';

/// Set once the occupation step is saved or closed.
const onboardingOccupationKey = 'reev.onboarding.occupation';

/// The occupation the person chose, or `skipped` when they closed the step.
const onboardingOccupationValueKey = 'reev.onboarding.occupation.value';

/// Set to '1' when the occupation answers asked for a session migration, so the
/// dialog below runs for them and for nobody else.
const onboardingWantsMigrationKey = 'reev.onboarding.migration';

class OnboardingGate extends ConsumerStatefulWidget {
  const OnboardingGate({
    super.key,
    required this.child,
    this.migrationAllowed = true,
  });

  /// The app, already mounted: the dialog is a modal over a working app, the way the
  /// reference's first-run dialog sits over the home screen.
  final Widget child;

  /// False while the gate wraps the connect form, where no host exists yet.
  ///
  /// The migration step scans through the host transport, so offering it before
  /// a host is connected throws the moment somebody presses Scan - and its own
  /// modal blocks the form that would create one. Welcome and occupation have
  /// no such dependency, so they run there; the wizard waits for the gate above
  /// the router, which is the first place the transport exists. The opt-in flag
  /// is untouched: an install that asked still gets the wizard, one step later.
  final bool migrationAllowed;

  @override
  ConsumerState<OnboardingGate> createState() => _OnboardingGateState();
}

class _OnboardingGateState extends ConsumerState<OnboardingGate> {
  /// All true means "nothing left to show", which is also what a store that
  /// cannot be read means: a device whose first run we cannot record is not a
  /// device we show a flow we can never mark done on.
  bool _welcomeDone = true;
  bool _occupationDone = true;
  bool _migrationDone = true;
  bool _wantsMigration = false;

  @override
  void initState() {
    super.initState();
    final kv = _store();
    _welcomeDone = kv?.getItem(onboardingWelcomeKey) == '1';
    _occupationDone = kv?.getItem(onboardingOccupationKey) == '1';
    _migrationDone = kv?.getItem(onboardingDoneKey) == '1';
    _wantsMigration = kv?.getItem(onboardingWantsMigrationKey) == '1';
    if (_alreadyConfigured(kv)) {
      // An install that predates this flow is not a fresh install: he installs
      // over a configured app, and a welcome screen asking him to skip an
      // onboarding he is years past would be the first thing he saw. Record the
      // steps as done, so the store says what the screen now does.
      _record(onboardingWelcomeKey, '1');
      _record(onboardingOccupationKey, '1');
      _welcomeDone = true;
      _occupationDone = true;
      // The migration step keeps its own answer: an install that asked for it
      // and never finished still gets it, and the legacy latch already covers
      // the install that did.
      if (!_wantsMigration) _migrationDone = true;
    }
  }

  /// True when this device has been set up already.
  ///
  /// The legacy latch is the minimum, and the migration dialog has written it on
  /// every exit since it shipped, so an install that ever saw that dialog carries
  /// it. A saved connection is the better signal where it exists: a host this app
  /// has already talked to means somebody configured it, whether or not they ever
  /// met the dialog. A store we cannot read is not a fresh install either -
  /// showing a flow we can never mark done is worse than showing none.
  bool _alreadyConfigured(KvStore? kv) {
    if (kv == null) return true;
    if (kv.getItem(onboardingDoneKey) == '1') return true;
    // A connection saved by this flow's own connect step is not evidence that
    // the install was configured before the flow ran, so the connection rule
    // only covers an install with no record of the flow at all.
    final flowStarted = kv.getItem(onboardingWelcomeKey) != null ||
        kv.getItem(onboardingOccupationKey) != null;
    if (flowStarted) return false;
    try {
      return ConnectionRepository(kv).load() != null;
    } catch (_) {
      return false;
    }
  }

  /// The gate is only mounted from the bootstrap, which always provides a store;
  /// a fixture that does not is not a device whose first run we can record.
  KvStore? _store() {
    try {
      return ref.read(kvStoreProvider);
    } catch (_) {
      return null;
    }
  }

  void _record(String key, String value) {
    try {
      _store()?.setItem(key, value);
    } catch (_) {
      // The step still closes for this launch; the next launch asks again.
    }
  }

  /// The occupation answers. Written before the step closes so a crash between
  /// the two costs the person a repeat, never a silent skip.
  Future<bool> _saveAnswers(ReevOnboardingAnswers answers, bool skipped) async {
    _record(onboardingOccupationValueKey,
        answers.occupation?.name ?? (skipped ? 'skipped' : 'unanswered'));
    // A skipped preferences step is not a "no" to migration: it is no answer,
    // and the conservative reading of no answer is the dialog not appearing.
    final wantsMigration = !skipped && answers.migration;
    _record(onboardingWantsMigrationKey, wantsMigration ? '1' : '0');
    _record(onboardingOccupationKey, '1');
    if (mounted) {
      setState(() {
        _occupationDone = true;
        _wantsMigration = wantsMigration;
      });
    }
    return true;
  }

  void _finishWelcome(ReevLoginCompleteReason reason) {
    _record(onboardingWelcomeReasonKey, reason.name);
    _record(onboardingWelcomeKey, '1');
    if (mounted) setState(() => _welcomeDone = true);
  }

  void _closeOccupation() {
    _record(onboardingOccupationValueKey, 'skipped');
    _record(onboardingWantsMigrationKey, '0');
    _record(onboardingOccupationKey, '1');
    if (mounted) {
      setState(() {
        _occupationDone = true;
        _wantsMigration = false;
      });
    }
  }

  void _finish() {
    _record(onboardingDoneKey, '1');
    if (mounted) setState(() => _migrationDone = true);
  }

  @override
  Widget build(BuildContext context) {
    // Step 1, the reference's WelcomeScreen. Our app has no account system
    // behind it, so the step draws its header and the reference's own skip
    // action, which completes with LoginCompleteReason.skip - a real answer the
    // reference accepts, not a dead button, and not a login we cannot perform.
    if (!_welcomeDone) {
      return ReevWelcomeScreen(
        providers: const [],
        status: ReevLoginStatus.idle,
        onStartLogin: (_) {},
        onCancelLogin: () {},
        onComplete: _finishWelcome,
        // This build has no account system and no consumer for an API key, so
        // the step offers the reference's own skip and nothing that would
        // pretend otherwise.
        signInAvailable: false,
      );
    }
    // Step 2, OccupationOnboarding: three steps of its own, ending in Save or
    // a close. Both are answers.
    if (!_occupationDone) {
      return ReevOccupationOnboarding(
        onSave: _saveAnswers,
        onClose: _closeOccupation,
      );
    }
    // Step 3, the dialog this gate has always hosted, for the person who asked
    // for it in step 2.
    if (widget.migrationAllowed && _wantsMigration && !_migrationDone) {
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
    return widget.child;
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
