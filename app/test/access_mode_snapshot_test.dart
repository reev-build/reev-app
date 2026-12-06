import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/access_mode.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_state/reev_state.dart' as rs;

/// The composer's access-mode control shows the engine's mode, not the last
/// local pick, and a refused switch does not leave the pick on screen. The
/// engine reports the mode in the session snapshot at `settings.mode.current`,
/// next to `settings.model.current`.
void main() {
  StateSessionController mounted({Future<void> Function(String, int?)? mode}) =>
      StateSessionController(
        sessionId: 's1',
        loadOlderFn: () async {},
        stopFn: () async {},
        modeCommandFn: mode,
      );

  rs.ConversationSnapshot snap(int rev, String mode) => rs.ConversationSnapshot(
        seq: rev,
        rest: {
          'revision': rev,
          'settings': {
            'mode': {'current': mode},
          },
        },
      );

  void push(StateSessionController c, rs.ConversationSnapshot s) => c.update(
      rs.ConversationState(status: rs.ConversationStatus.live, snapshot: s));

  test('a session opened in 2P shows 2P, not the local default', () {
    final c = mounted();
    expect(c.state.value.mode, pane.ApprovalMode.normal);
    push(c, snap(1, 'twop'));
    expect(c.state.value.mode, pane.ApprovalMode.twop);
  });

  test('a snapshot in another mode moves the control off the previous one', () {
    final c = mounted();
    push(c, snap(1, 'guarded'));
    expect(c.state.value.mode, pane.ApprovalMode.guarded);
    push(c, snap(2, 'yolo'));
    expect(c.state.value.mode, pane.ApprovalMode.yolo);
  });

  test('a refused switch reverts to the confirmed mode', () async {
    final c = mounted(mode: (id, rev) async => throw StateError('rejected'));
    push(c, snap(1, 'build'));
    await expectLater(
        c.setMode(pane.ApprovalMode.twop), throwsA(isA<StateError>()));
    expect(c.state.value.mode, pane.ApprovalMode.normal);
  });

  test('normal sends build, the reference value, and reads every wire id', () {
    expect(accessModeId(pane.ApprovalMode.normal), 'build');
    expect(accessModeId(pane.ApprovalMode.twop), 'twop');
    expect(accessModeId(pane.ApprovalMode.yolo), 'yolo');
    expect(approvalModeFromId('build'), pane.ApprovalMode.normal);
    expect(approvalModeFromId('default'), pane.ApprovalMode.normal);
    expect(approvalModeFromId('edit'), pane.ApprovalMode.normal);
    expect(approvalModeFromId('guarded'), pane.ApprovalMode.guarded);
    expect(approvalModeFromId('twop'), pane.ApprovalMode.twop);
    expect(approvalModeFromId('nonsense'), isNull);
  });
}
