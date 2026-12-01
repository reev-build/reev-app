/// Minimal synchronous key-value store, same contract as web `Storage`.
/// Production: SharedPreferences/file-backed adapter. Tests: [MemoryKvStore].
abstract class KvStore {
  String? getItem(String key);
  void setItem(String key, String value);
  void removeItem(String key);
  Iterable<String> keys();
}

class MemoryKvStore implements KvStore {
  final Map<String, String> _m = {};
  @override
  String? getItem(String key) => _m[key];
  @override
  void setItem(String key, String value) => _m[key] = value;
  @override
  void removeItem(String key) => _m.remove(key);
  @override
  Iterable<String> keys() => _m.keys.toList();
}

/// A store whose writes throw (quota exceeded / disabled), for failure tests.
class ThrowingKvStore extends MemoryKvStore {
  @override
  void setItem(String key, String value) => throw StateError('quota');
}
