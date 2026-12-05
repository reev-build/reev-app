import 'package:flutter/widgets.dart';

/// Open/closed memory of the turn groups, kept ABOVE the list.
///
/// The timeline is a lazy list: a row that scrolls out of the cache extent is
/// disposed, and with it any state it held. A group's open state lived in the
/// row's own State, so a group the user had expanded (or closed) came back in
/// its default state after a scroll away and back. This memo outlives the rows;
/// it is keyed by the row id and bounded.
class GroupOpenMemo extends InheritedWidget {
  const GroupOpenMemo({super.key, required this.memo, required super.child});
  final GroupOpenStore memo;

  /// Does not subscribe: the store is a stable object and groups write to it
  /// themselves, nothing needs to rebuild when it changes.
  static GroupOpenStore? maybeOf(BuildContext c) =>
      c.getInheritedWidgetOfExactType<GroupOpenMemo>()?.memo;

  @override
  bool updateShouldNotify(GroupOpenMemo o) => memo != o.memo;
}

class GroupOpenEntry {
  const GroupOpenEntry({required this.open, required this.userTouched});
  final bool open;

  /// The user opened or closed it; the automatic collapse at the end of a turn
  /// must not override that.
  final bool userTouched;
}

/// Bounded LRU (insertion order): old sessions' groups cannot pile up.
class GroupOpenStore {
  GroupOpenStore({this.capacity = 400});
  final int capacity;
  final _m = <String, GroupOpenEntry>{};

  GroupOpenEntry? get(String id) => _m[id];

  void set(String id, {required bool open, required bool userTouched}) {
    _m.remove(id);
    _m[id] = GroupOpenEntry(open: open, userTouched: userTouched);
    while (_m.length > capacity) {
      _m.remove(_m.keys.first);
    }
  }

  int get length => _m.length;
}
