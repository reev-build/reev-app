// Report row 33, the wiring half: the session route has to put the pane-level
// Escape scope around the whole body, keyed to the same composer the screen
// renders. A scope on a different key would stop nothing at all, and a scope
// that only wrapped the composer would be the bug it is meant to fix.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/session_harness.dart';

Future<SessionHarness> _mount(WidgetTester t) async {
  final h = await mountSession(t);
  h.container.read(activeComposerBaseProvider.notifier).state = (
    workspace: const WorkspaceKey('/w'),
    scope: const ComposerScope('mobile', 'host', null),
  );
  await t.pump();
  await t.pump();
  return h;
}

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('the session body sits under one escape-stop scope',
      (t) async {
    await _mount(t);
    expect(find.byType(ReevEscapeStopScope), findsOneWidget);
  });

  testWidgets('the scope drives the composer the screen actually renders',
      (t) async {
    await _mount(t);
    final scope = t.widget<ReevEscapeStopScope>(find.byType(ReevEscapeStopScope));
    final composer =
        t.widget<ReevComposerView>(find.byType(ReevComposerView));
    expect(scope.composerKey, composer.composerKey,
        reason: 'a scope on another key stops a turn nobody is watching');
  });

  testWidgets('an unanswered permission prompt switches the pane stop off',
      (t) async {
    final h = await _mount(t);
    expect(
        t.widget<ReevEscapeStopScope>(find.byType(ReevEscapeStopScope)).enabled,
        isTrue);

    h.transport.push(ConversationFrame.snapshot(
      ConversationSnapshot(seq: 1, rest: {
        'revision': 1,
        'pendingInteractions': [
          {
            'interactionId': 'i1',
            'kind': 'permission',
            'createdAt': 1,
            'payload': {
              'kind': 'permission',
              'toolName': 'Bash',
              'reason': 'Run command: echo hi',
              'options': [
                {'optionId': 'a1', 'label': 'Allow once', 'kind': 'allowOnce'},
                {'optionId': 'd', 'label': 'Deny', 'kind': 'deny'},
              ],
            },
          }
        ],
      }),
      toSeq: 1,
    ));
    await t.pump();
    await t.pump();

    expect(
        t.widget<ReevEscapeStopScope>(find.byType(ReevEscapeStopScope)).enabled,
        isFalse,
        reason: 'the prompt owns Escape while it is unanswered');
  });

  testWidgets('the scope is an ancestor of the composer, not a sibling',
      (t) async {
    await _mount(t);
    final composerRect = t.getRect(find.byType(ReevComposerView));
    final scopeRect = t.getRect(find.byType(ReevEscapeStopScope));
    expect(scopeRect.contains(composerRect.topLeft), isTrue);
    expect(scopeRect.contains(composerRect.bottomRight - const Offset(1, 1)),
        isTrue);
  });
}
