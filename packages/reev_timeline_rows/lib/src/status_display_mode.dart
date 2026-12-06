import 'package:flutter/widgets.dart';

import 'surfaces.dart';

/// Holds the session's status-panel display mode.
///
/// The panel's own menu writes here, and the shell owns the instance, so a
/// rebuild of the panel (a new session, a pane remount) keeps the mode the
/// reader chose. Null-safe by omission: a panel mounted with no scope falls
/// back to [ReevStatusDisplayMode.auto].
class ReevStatusDisplayModeController extends ChangeNotifier {
  ReevStatusDisplayModeController([this._mode = ReevStatusDisplayMode.auto]);

  ReevStatusDisplayMode _mode;

  ReevStatusDisplayMode get mode => _mode;

  set mode(ReevStatusDisplayMode value) {
    if (value == _mode) return;
    _mode = value;
    notifyListeners();
  }
}

/// Exposes a [ReevStatusDisplayModeController] to the status panel below it.
class ReevStatusDisplayModeScope
    extends InheritedNotifier<ReevStatusDisplayModeController> {
  const ReevStatusDisplayModeScope({
    super.key,
    required ReevStatusDisplayModeController controller,
    required super.child,
  }) : super(notifier: controller);

  /// The controller above [context], or null when the panel is mounted
  /// without one. Callers treat null as `auto` rather than as an error: the
  /// panel is usable on its own, and a missing scope must not crash a pane.
  static ReevStatusDisplayModeController? maybeOf(BuildContext context) =>
      context
          .dependOnInheritedWidgetOfExactType<ReevStatusDisplayModeScope>()
          ?.notifier;
}
