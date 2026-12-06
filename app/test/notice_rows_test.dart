// Where a transcript notice sits and how long it lasts. The screen-level
// wiring is in command_response_notice_test.dart; this is the placement rule.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_state/reev_state.dart';

StateSessionController _c() => StateSessionController(
    sessionId: 's', loadOlderFn: () async {}, stopFn: () async {});

List<Row> _turn(int n) => [
      {'rowId': n * 3 + 1, 'kind': 'turnHeader', 'turnId': 't$n'},
      {'rowId': n * 3 + 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'q$n', 'turnId': 't$n'},
      {'rowId': n * 3 + 3, 'kind': 'assistantText', 'text': 'a$n', 'turnId': 't$n'},
    ];

void _feed(StateSessionController c, List<Row> rows, {List<Map<String, dynamic>> queue = const []}) =>
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length),
        rest: {
          'control': {'canStop': false},
          'queue': {'items': queue},
        },
      ),
    ));

List<String> _ids(StateSessionController c) =>
    [for (final r in c.state.value.rows) r.id];

bool _isTurn1(pane.ConversationRow r) =>
    (r is pane.UserInputRow && r.text == 'q1') ||
    (r is pane.AssistantTextRow && r.markdown == 'a1');

bool _isNotice(pane.ConversationRow r) =>
    r is pane.TimelineMarkerRow && r.type == pane.MarkerType.notice;

void main() {
  test('a notice sits right after the last row at arrival', () {
    final c = _c();
    _feed(c, _turn(0));
    final before = _ids(c);
    c.addNotice('hello from the host');
    final after = c.state.value.rows;
    expect(after.length, before.length + 1);
    expect(_isNotice(after.last), isTrue);
    expect((after.last as pane.TimelineMarkerRow).label, 'hello from the host');
    c.dispose();
  });

  test('later rows land after the notice and the notice stays put', () {
    final c = _c();
    _feed(c, _turn(0));
    c.addNotice('N');
    _feed(c, [..._turn(0), ..._turn(1)]);
    final rows = c.state.value.rows;
    final at = rows.indexWhere(_isNotice);
    expect(at, greaterThan(0));
    // Everything from the first turn is before it, the second turn after.
    expect(rows.sublist(0, at).any((r) => _isTurn1(r)), isFalse);
    expect(rows.sublist(at + 1).isNotEmpty, isTrue);
    expect(rows.where(_isNotice).length, 1, reason: 'republishing never duplicates');
    c.dispose();
  });

  test('empty or blank text records nothing', () {
    final c = _c();
    _feed(c, _turn(0));
    final n = c.state.value.rows.length;
    c.addNotice('');
    c.addNotice('   \n');
    expect(c.noticeCount, 0);
    expect(c.state.value.rows.length, n);
    c.dispose();
  });

  test('a notice before any rows sits at the start', () {
    final c = _c();
    c.addNotice('early');
    _feed(c, _turn(0));
    expect(_isNotice(c.state.value.rows.first), isTrue);
    c.dispose();
  });

  test('a notice whose anchor row left the list falls to the end, not away', () {
    final c = _c();
    _feed(c, _turn(0));
    c.addNotice('N');
    _feed(c, _turn(5)); // a completely different window
    final rows = c.state.value.rows;
    expect(_isNotice(rows.last), isTrue);
    expect(rows.where(_isNotice).length, 1);
    c.dispose();
  });

  test('notices are kept to the cap, oldest dropped', () {
    final c = _c();
    _feed(c, _turn(0));
    for (var i = 0; i < StateSessionController.noticeCap + 5; i++) {
      c.addNotice('n$i');
    }
    expect(c.noticeCount, StateSessionController.noticeCap);
    final labels = [
      for (final r in c.state.value.rows)
        if (r is pane.TimelineMarkerRow && r.type == pane.MarkerType.notice) r.label
    ];
    expect(labels.first, 'n5');
    expect(labels.last, 'n${StateSessionController.noticeCap + 4}');
    c.dispose();
  });

  test('a queue card at the tail does not become the anchor', () {
    final c = _c();
    _feed(c, _turn(0), queue: [
      {'queueItemId': 'q1', 'text': 'later'}
    ]);
    expect(c.state.value.rows.last, isA<pane.QueuedInputRow>(),
        reason: 'the queue card is really the last row here');
    c.addNotice('N');
    // The queue item is sent and leaves and a new turn arrives. Anchored to the
    // queue card the notice would fall to the end, after the new turn.
    _feed(c, [..._turn(0), ..._turn(1)]);
    final rows = c.state.value.rows;
    final at = rows.indexWhere(_isNotice);
    expect(at, greaterThan(0));
    expect(rows.sublist(0, at).any((r) => _isTurn1(r)), isFalse,
        reason: 'the notice stays before the second turn');
    expect(rows.sublist(at + 1).any((r) => _isTurn1(r)), isTrue);
    c.dispose();
  });
}
