import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Where a surface outside the session screen finds a session's live pane state.
///
/// The screen owns its controller; the side pane is a different widget tree, so
/// it cannot read it by walking up the tree. The two wrong answers are handing
/// the pane a copy of the state, which goes stale the moment a delta lands, and
/// putting a live object on a [PaneTab], which has to stay a description of
/// WHAT to show because tabs are restored. So the screen registers the
/// listenable its controller already owns, and a pane looks it up by the
/// session id the tab names. One source of truth, no second copy.
///
/// Worth keeping in mind for the next pane: the rows were already live when
/// this door was missing. `output.text` is one of the transport's stream paths
/// and the controller pushes a new state on every frame, so the absence of a
/// protocol command was never the absence of the capability. Look at what is
/// there before concluding what is missing.
class SessionPaneRegistry extends ChangeNotifier {
  final Map<String, ValueListenable<SessionPaneState>> _byId = {};

  /// Register [state] for [sessionId]. The listenable is the controller's own,
  /// not a copy: two copies are two things to keep in step.
  ///
  /// Listeners are notified so a surface that looked the session up and found
  /// nothing can look again: absent now and absent forever are different, and
  /// only a notification tells them apart.
  void register(String sessionId, ValueListenable<SessionPaneState> state) {
    _byId[sessionId] = state;
    _notify();
  }

  /// Remove [sessionId] only if it still holds [state], so a screen that is
  /// disposed after its successor registered cannot evict the live one.
  void unregister(String sessionId, ValueListenable<SessionPaneState> state) {
    if (identical(_byId[sessionId], state)) {
      _byId.remove(sessionId);
      _notify();
    }
  }

  /// The live state for [sessionId], or null when that session is not open.
  /// A caller that gets null must say so rather than spin.
  ValueListenable<SessionPaneState>? of(String sessionId) => _byId[sessionId];

  /// How many sessions are registered. For tests and for a leak check.
  int get length => _byId.length;

  bool _disposed = false;

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }

  /// A screen registers from `didChangeDependencies`, which runs inside a
  /// build, and Riverpod refuses a provider notification there. Deferring to a
  /// microtask is enough: the whole frame is one synchronous callback, so the
  /// notification lands after build, layout and paint, and the pane still
  /// learns to look again rather than the notification being dropped.
  ///
  /// The cost, and it is the reason not to copy this everywhere: a listener
  /// notified this way rebuilds on the NEXT frame. That is right for a
  /// registry, which is asked what exists and can be one frame stale, and
  /// wrong for anything that has to be visible in the frame it was registered.
  void _notify() {
    if (_disposed) return;
    scheduleMicrotask(() {
      if (!_disposed) notifyListeners();
    });
  }
}

final sessionPaneRegistryProvider =
    ChangeNotifierProvider<SessionPaneRegistry>((ref) => SessionPaneRegistry());
