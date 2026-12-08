import 'package:flutter/widgets.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

/// One turn's tool rows, kept across rebuilds: the order the calls arrived in
/// and which of their cards the reader has opened.
///
/// Both used to be re-derived on every build. `toolRowsFor` builds the row list
/// fresh on each call, so the run's order was whatever list the frame happened
/// to hand it, and a card's expanded state lived only in the card's own State,
/// which a rebuild that changes the run's shape (a second call folding the pair
/// into a group card, a row moving into the attention block) throws away. The
/// symptom is a run that reorders mid-stream and cards that close themselves.
///
/// One store per turn, created by the State that owns the turn's rows and passed
/// down to every path that renders them. It is deliberately not created in
/// `toolRowsFor`: that runs on every build, so a store built there is a fresh
/// empty map each frame, which is the defect rather than the fix.
class TurnRowStore {
  TurnRowStore({tc.OpenStateStore? open}) : open = open ?? tc.OpenStateStore();

  /// Expanded state per call id, handed to every card in the turn.
  final tc.OpenStateStore open;

  final _order = <String>[];

  /// Call ids in the order they first arrived.
  List<String> get order => List.unmodifiable(_order);

  /// Notes the calls a build can see. A known call keeps the position it
  /// already has; a new one is appended. Nothing is ever re-sorted, so a later
  /// frame cannot move a row that is already on screen.
  void note(Iterable<String> ids) {
    for (final id in ids) {
      if (!_order.contains(id)) _order.add(id);
    }
  }

  /// [rows] in arrival order. A row the store has not seen yet is noted first,
  /// so a snapshot that lands in one frame is ordered the way it was given.
  List<T> ordered<T>(List<T> rows, String Function(T) id) {
    note(rows.map(id));
    final pos = {for (var i = 0; i < _order.length; i++) _order[i]: i};
    final out = [...rows];
    out.sort((a, b) => (pos[id(a)] ?? 0).compareTo(pos[id(b)] ?? 0));
    return out;
  }
}

/// Hands the turn's [TurnRowStore] to cards the host builds itself.
///
/// The pane's own path passes the store down explicitly; a host builder renders
/// its own card widget, so the scope is how the store reaches it without
/// widening [RowRenderContext] for every host that does not care.
class TurnRowScope extends InheritedWidget {
  const TurnRowScope({super.key, required this.store, required super.child});

  final TurnRowStore store;

  static TurnRowStore? maybeOf(BuildContext context) => context
      .dependOnInheritedWidgetOfExactType<TurnRowScope>()
      ?.store;

  @override
  bool updateShouldNotify(TurnRowScope old) => old.store != store;
}
