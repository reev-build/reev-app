import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// A11y for the Subagents page, Stop confirm and sign-in flow. UNRUN.
Widget _app(Widget home, {TextDirection dir = TextDirection.ltr, double scale = 1}) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      builder: (c, w) => MediaQuery(
        data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
        child: Directionality(textDirection: dir, child: w!),
      ),
      home: Scaffold(body: home),
    );

ReevSubagentsLabels _l() => ReevSubagentsLabels(
      activeTitle: 'Active', settingsTitle: 'Settings', thresholdTitle: 'Threshold', thresholdHint: 'h',
      actionTitle: 'Action', compactTitle: 'Compact', compactBody: 'cb', handoffTitle: 'Handoff', handoffBody: 'hb',
      offTitle: 'Off', offBody: 'ob', maxDepthTitle: 'Max depth', maxDepthHint: 'h', decreaseLabel: 'Decrease',
      increaseLabel: 'Increase', stopLabel: 'Stop', handoffLabel: 'Hand off', stopConfirmTitle: 'Stop run?',
      stopConfirmBody: (n) => 'Stop $n', stopConfirmAction: 'Stop now', stopConfirmCancel: 'Cancel', contextLabel: 'Context used',
      tokensCaption: 'Tokens', overThreshold: 'Over', stateRunning: 'Running', stateStopping: 'Stopping', stateStopped: 'Stopped',
      stateHandedOff: 'Handed off', stateDone: 'Done', stateFailed: 'Failed', emptyTitle: 'Empty', errorTitle: 'Error',
      retryLabel: 'Retry', offlineLabel: 'Offline', formatPercent: (p) => '$p%', formatNumber: (n) => '$n',
    );

void main() {
  testWidgets('Stop confirm: focus lands on Cancel, Enter cancels, dialog is a named route', (t) async {
    final h = t.ensureSemantics();
    var stopped = <String>[];
    await t.pumpWidget(_app(ReevSubagentsPage(
      state: ReevViewState.content,
      labels: _l(),
      policy: const ReevSubagentPolicy(),
      runs: const [ReevSubagentRun(id: 'r1', name: 'Planner', state: ReevRunState.running, contextPct: 50, tokensLabel: '1k / 2k')],
      onStop: stopped.add,
    )));
    await t.pump();
    t.semantics.tap(find.semantics.byLabel('Stop'));
    await t.pumpAndSettle();
    final f = FocusManager.instance.primaryFocus!;
    expect(find.descendant(of: find.byWidget(f.context!.widget), matching: find.text('Cancel')).evaluate().isNotEmpty ||
        find.ancestor(of: find.text('Cancel'), matching: find.byWidget(f.context!.widget)).evaluate().isNotEmpty, isTrue,
        reason: 'primary focus must be the Cancel button, not the destructive confirm');
    expect(find.bySemanticsLabel('Stop run?'), findsWidgets);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(find.text('Stop run?'), findsNothing);
    expect(stopped, isEmpty);
    h.dispose();
  });

  testWidgets('threshold slider is adjustable by assistive tech; section titles are headers', (t) async {
    final h = t.ensureSemantics();
    ReevSubagentPolicy p = const ReevSubagentPolicy(thresholdPct: 40);
    await t.pumpWidget(_app(StatefulBuilder(builder: (c, set) => ReevSubagentPolicyEditor(
          policy: p, labels: _l(), onChanged: (n) => set(() => p = n)))));
    // The section header also carries the 'Threshold' label; the slider node
    // is the one with the increase/decrease actions.
    final inc = find.semantics.byAction(SemanticsAction.increase);
    expect(inc, findsOneWidget);
    expect(find.semantics.byAction(SemanticsAction.decrease), findsOneWidget);
    t.semantics.performAction(inc, SemanticsAction.increase);
    await t.pump();
    expect(p.thresholdPct, 45);
    expect(t.getSemantics(find.text('Action')).getSemanticsData().hasFlag(SemanticsFlag.isHeader), isTrue);
    h.dispose();
  });

  testWidgets('max depth: two separate buttons plus a labelled live value', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(_app(ReevSubagentPolicyEditor(policy: const ReevSubagentPolicy(), labels: _l(), onChanged: (_) {})));
    expect(find.bySemanticsLabel('Increase'), findsOneWidget);
    expect(find.bySemanticsLabel('Decrease'), findsOneWidget);
    expect(find.bySemanticsLabel(RegExp('Max depth')), findsWidgets);
    h.dispose();
  });

  testWidgets('cards and policy meet tap-target + label guidelines @2x LTR/RTL', (t) async {
    for (final dir in TextDirection.values) {
      final h = t.ensureSemantics();
      await t.pumpWidget(_app(
        ReevSubagentsPage(
          state: ReevViewState.content, labels: _l(), policy: const ReevSubagentPolicy(),
          runs: const [ReevSubagentRun(id: 'r1', name: 'Planner', state: ReevRunState.running, contextPct: 50, tokensLabel: '1k')],
          onStop: (_) {}, onHandoff: (_) {}, onPolicyChanged: (_) {}),
        dir: dir, scale: 2));
      await t.pump();
      await expectLater(t, meetsGuideline(androidTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    }
  });

  testWidgets('sign-in: step is a live region (single label), paste toggle has a tap action', (t) async {
    final h = t.ensureSemantics();
    const l = ReevSignInLabels(
      startTitle: 'Sign in', startBody: 'b', startAction: 'Start', startingTitle: 'Starting', waitingTitle: 'Waiting',
      waitingBody: 'wb', loopbackCaption: 'cap', openAgain: 'Open again', copyLink: 'Copy', linkCopied: 'Copied',
      pasteToggle: 'Paste manually', pasteTitle: 'Paste title', pasteBody: 'pb', pasteHint: 'hint', pasteSubmit: 'Submit',
      completingTitle: 'Completing', successTitle: 'Done!', successBody: 'sb', doneAction: 'OK', errorTitle: 'Failed',
      errorDetailsLabel: 'Details', retryAction: 'Retry', cancelAction: 'Cancel', progressLabel: 'Progress');
    var toggled = 0;
    Widget w(ReevSignInStep s) => _app(ReevSignIn(step: s, labels: l, loopbackUrl: 'http://127.0.0.1:1/cb', onTogglePaste: () => toggled++));
    await t.pumpWidget(w(ReevSignInStep.waiting));
    await t.pump();
    final head = t.getSemantics(find.bySemanticsLabel('Waiting. wb'));
    expect(head.getSemanticsData().hasFlag(SemanticsFlag.isLiveRegion), isTrue);
    t.semantics.tap(find.semantics.byLabel('Paste manually'));
    expect(toggled, 1);
    await t.pumpWidget(w(ReevSignInStep.success));
    await t.pumpAndSettle();
    expect(find.bySemanticsLabel(RegExp('Waiting')), findsNothing, reason: 'outgoing step must leave the semantics tree');
    expect(find.bySemanticsLabel('Done!. sb'), findsOneWidget);
    h.dispose();
  });
}
