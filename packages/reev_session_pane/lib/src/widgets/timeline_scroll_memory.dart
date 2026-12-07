import 'package:flutter/foundation.dart' show visibleForTesting;

/// Per-session reading position for the transcript.
///
/// Reference: `packages/ui/src/lib/chatSessionScrollMemory.ts` @82a618d4 (used
/// by `ConversationTimeline.tsx:1379-1404`). The reference keeps a bounded map
/// of session -> scroll state, touches an entry on read and write so the
/// oldest falls out first, and clamps a restored offset into the live scroll
/// range.
///
/// Our timeline is a reversed list, so an offset is measured from the newest
/// row: 0 means pinned to the bottom. The reference only remembers sessions the
/// user had scrolled away from - returning to a session the user was following
/// shows the newest row, which is what we did before this existed.
class TimelineScrollMemory {
  TimelineScrollMemory({this.maxEntries = 200});

  /// Process-wide store, the one the panes share. A session opened in another
  /// pane comes back to the same place.
  static final TimelineScrollMemory shared = TimelineScrollMemory();

  /// Same bound as the reference (`CHAT_SESSION_SCROLL_MEMORY_MAX_ENTRIES`).
  final int maxEntries;

  final _offsets = <String, double>{};

  double? offsetFor(String key) => _offsets[key];

  void save(String key, double offset) {
    // Delete first so the most recently used entry sits at the end and the
    // oldest key is the one that gets evicted.
    _offsets.remove(key);
    _offsets[key] = offset;
    while (_offsets.length > maxEntries) {
      _offsets.remove(_offsets.keys.first);
    }
  }

  void forget(String key) => _offsets.remove(key);

  @visibleForTesting
  int get entryCount => _offsets.length;

  @visibleForTesting
  void clear() => _offsets.clear();
}
