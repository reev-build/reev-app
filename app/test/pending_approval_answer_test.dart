// A waiting approval is answerable from the notifications surface, and only with an id the request
// itself offered. The host's resolve_interaction looks the id up in that request's own option list and
// refuses anything else, so an invented allow/deny pair would fail on the phone. These tests drive the
// card that answers, and assert what happens to the row: it leaves when the answer lands, and it stays
// when the host refuses - a row that vanishes on a refusal tells the person their tap worked.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/approval_card.dart';
import 'package:reev_app/shell/notifications_feed.dart';
import 'package:reev_app/shell/pending_approvals.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' as rs;

const _session = 's1';
const _interaction = 'i1';

/// Records every answer it is given and returns the ack the test wants.
class _Answerer {
  _Answerer(this.ack);
  rs.CommandAckResult ack;
  final calls = <List<String>>[];
  Future<rs.CommandAckResult> call(String s, String i, String o) async {
    calls.add([s, i, o]);
    return ack;
  }
}

rs.CommandAckResult _ack(String status, {String? reasonCode}) =>
    rs.CommandAckResult('c1', status, 1, reasonCode: reasonCode);

PendingApproval _approval({List<ApprovalOption>? options}) => PendingApproval(
      sessionId: _session,
      interactionId: _interaction,
      toolName: 'Bash',
      options: options ??
          const [
            ApprovalOption(optionId: 'allow_once', kind: 'allowOnce'),
            ApprovalOption(optionId: 'deny', kind: 'deny'),
          ],
    );

Widget _host(ProviderContainer c) => UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: Consumer(builder: (context, ref, _) {
            final list = ref.watch(pendingApprovalsProvider);
            return Column(children: [
              for (final a in list) ApprovalAnswerCard(approval: a),
            ]);
          }),
        ),
      ),
    );

ProviderContainer _container(_Answerer? answerer) {
  final c = ProviderContainer(overrides: [
    if (answerer != null)
      approvalAnswerProvider.overrideWithValue(answerer.call)
    else
      approvalAnswerProvider.overrideWithValue(null),
  ]);
  addTearDown(c.dispose);
  return c;
}

void main() {
  test('options arrive as they were sent, and an entry without an id is dropped', () {
    final parsed = approvalOptionsFrom([
      {'optionId': 'allow_once', 'kind': 'allowOnce'},
      {'optionId': '', 'kind': 'deny'},
      {'kind': 'deny'},
      {'optionId': 'deny', 'kind': 'deny'},
      'not a map',
    ]);
    expect(parsed.map((o) => o.optionId), ['allow_once', 'deny']);
  });

  testWidgets('Allow answers with the id the request offered and the row leaves', (t) async {
    final answerer = _Answerer(_ack('accepted'));
    final c = _container(answerer);
    c.read(pendingApprovalsProvider.notifier).upsert(_approval());
    await t.pumpWidget(_host(c));

    await t.tap(find.byKey(const Key('approval-allow-i1')));
    await t.pumpAndSettle();

    expect(answerer.calls, [
      [_session, _interaction, 'allow_once']
    ], reason: 'the request own id, never a constructed one');
    expect(c.read(pendingApprovalsProvider), isEmpty, reason: 'the answer landed, so the row goes');
    expect(find.byKey(const Key('approval-card-i1')), findsNothing);
  });

  testWidgets('Deny answers with the request own deny id', (t) async {
    final answerer = _Answerer(_ack('accepted'));
    final c = _container(answerer);
    c.read(pendingApprovalsProvider.notifier).upsert(_approval());
    await t.pumpWidget(_host(c));

    await t.tap(find.byKey(const Key('approval-deny-i1')));
    await t.pumpAndSettle();

    expect(answerer.calls, [
      [_session, _interaction, 'deny']
    ]);
  });

  testWidgets('a refused answer leaves the request in place and says nothing worked',
      (t) async {
    // The host refuses an id it did not offer with invalid("optionId"), and the request stays pending.
    final answerer = _Answerer(_ack('rejected', reasonCode: 'invalid'));
    final c = _container(answerer);
    c.read(pendingApprovalsProvider.notifier).upsert(_approval());
    await t.pumpWidget(_host(c));

    await t.tap(find.byKey(const Key('approval-allow-i1')));
    await t.pumpAndSettle();

    expect(c.read(pendingApprovalsProvider).single.interactionId, _interaction,
        reason: 'a refused answer must not clear the row');
    expect(find.byKey(const Key('approval-card-i1')), findsOneWidget);
    // The failure is said out loud (a toast), so let its timer run out before the test ends.
    await t.pump(const Duration(seconds: 5));
  });

  testWidgets('no allow option on offer means no Allow button', (t) async {
    final c = _container(_Answerer(_ack('accepted')));
    c.read(pendingApprovalsProvider.notifier).upsert(_approval(options: const [
      ApprovalOption(optionId: 'deny', kind: 'deny'),
    ]));
    await t.pumpWidget(_host(c));

    expect(find.byKey(const Key('approval-deny-i1')), findsOneWidget);
    expect(find.byKey(const Key('approval-allow-i1')), findsNothing,
        reason: 'there is no id to send, so there is no button to send it with');
  });

  testWidgets('with no answer route the card is not drawn at all', (t) async {
    final c = _container(null);
    c.read(pendingApprovalsProvider.notifier).upsert(_approval());
    await t.pumpWidget(_host(c));

    expect(find.byKey(const Key('approval-card-i1')), findsNothing);
  });
}
