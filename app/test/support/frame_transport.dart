// A conversation transport a test can deliver a real frame through.
//
// Every session-screen test before this one pumped a transport that emitted
// nothing, so any surface that only draws once the session has content - the
// status panel, the plan chip, the queue dock - was never in the tree. This
// stub keeps the subscribe callback and exposes it as [push], so a test can
// hand the screen a frame the app could actually receive.
import 'dart:ui' show Size;

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

/// Make the test WINDOW a 360x640 phone, not just its MediaQuery.
///
/// An Overlay is sized to the window, so a MediaQuery-only override leaves
/// popup menus and dialogs laid out at the default 800px window: they draw off
/// the right edge and a tap on them warns that it hit-tested nothing while the
/// test still passes. Call this before pumping anything overlay-based.
void phoneWindow(WidgetTester t) {
  t.view.physicalSize = const Size(360, 640);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

class FrameTransport implements ConversationTransport {
  String? _subscriptionId;
  void Function(String, ConversationFrame)? _onFrame;

  /// Every frame this transport has delivered, in order.
  final List<ConversationFrame> pushed = <ConversationFrame>[];

  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    _subscriptionId = 'sub-$sessionId';
    _onFrame = onFrame;
    return SubscribeAck(_subscriptionId!);
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}

  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];

  /// Deliver [frame] to the screen, exactly as the transport would.
  ///
  /// The caller builds the frame: [planFrame] is one ready-made payload, and a
  /// test that needs a different one builds its own rather than being forced
  /// through that shape.
  void push(ConversationFrame frame) {
    pushed.add(frame);
    _onFrame?.call(_subscriptionId ?? 'sub', frame);
  }
}

/// A snapshot frame carrying one plan step.
///
/// The shape is the engine's, not a hand-rolled map: `_planTasks` in
/// app/lib/screens/state_session_controller.dart reads
/// `snapshot.rest['plan']['items']`, takes each item's `content` (falling back
/// to `title`) as the title, and maps `status` through `completed`,
/// `inProgress` / `in_progress`, anything else being pending.
///
/// One item is enough to make the status panel draw: `_statusPanel` returns
/// null unless the session has content, and a non-empty plan satisfies it
/// through `tasks`.
ConversationFrame planFrame({
  String title = 'Ship the status panel',
  String status = 'inProgress',
}) =>
    ConversationFrame.snapshot(
      ConversationSnapshot(seq: 1, rest: {
        'plan': {
          'items': [
            {'id': '1', 'content': title, 'status': status},
          ],
        },
      }),
      toSeq: 1,
    );
