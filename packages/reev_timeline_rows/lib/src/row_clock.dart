import 'package:flutter/widgets.dart';

/// The clock a row reads when a label depends on "now": a reply's time is the
/// time alone for today, "Yesterday 14:05" for yesterday, a dated label before
/// that, and a running subagent's elapsed time counts up from it.
///
/// The default is the wall clock, so production is unchanged. A golden test
/// wraps the tree in one of these with a fixed clock, because a master cut from
/// the wall clock records the minute it was cut and reds at every other minute.
class ReevRowClock extends InheritedWidget {
  const ReevRowClock({super.key, required this.now, required super.child});

  final DateTime Function() now;

  /// The clock in scope, or the wall clock when nothing wrapped the tree.
  static DateTime Function() of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ReevRowClock>()?.now ??
      DateTime.now;

  @override
  bool updateShouldNotify(ReevRowClock oldWidget) => now != oldWidget.now;
}
