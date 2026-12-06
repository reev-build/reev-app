import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:reev_state/reev_state.dart';

/// The kv file's name. The Android host reads the power setting out of this
/// same file by hand (ReevPowerSettings.kt), so the name and the key below are
/// a contract between Dart and Kotlin, pinned by
/// app/test/kv_prefs_contract_test.dart.
const kvFileName = 'reev_prefs.json';

/// KvStore backed by one JSON file. Reads are synchronous (loaded once at
/// startup), writes are serialized and atomic (temp file + rename).
///
/// NOTE: values are stored unencrypted in the app's private storage. The hub
/// token lives here until a secure-storage plugin is added (not available in
/// this build environment).
class FileKvStore implements KvStore {
  FileKvStore._(this._file, this._m);
  final File _file;
  final Map<String, String> _m;
  Future<void> _tail = Future.value();
  bool _dirty = false;
  int _writes = 0;

  /// How many times the file has actually been rewritten. One settings
  /// interaction used to make one write per key; the coalesced flush makes it
  /// one per turn, so this is the number the tests assert on.
  int get writeCount => _writes;

  static Future<FileKvStore> open(File file) async {
    var m = <String, String>{};
    try {
      if (await file.exists()) {
        final j = jsonDecode(await file.readAsString());
        if (j is Map) {
          m = {for (final e in j.entries) '${e.key}': '${e.value}'};
        }
      }
    } catch (_) {
      // Corrupt file: start empty rather than crash at launch.
    }
    return FileKvStore._(file, m);
  }

  @override
  String? getItem(String key) => _m[key];
  @override
  void setItem(String key, String value) {
    _m[key] = value;
    _schedule();
  }

  @override
  void removeItem(String key) {
    _m.remove(key);
    _schedule();
  }

  @override
  Iterable<String> keys() => _m.keys.toList();

  /// Completes when every queued write has hit the disk.
  Future<void> get flushed => _tail;

  /// Coalesced flush: a burst of sets (one settings interaction writes a dozen
  /// keys) marks the map dirty and queues at most one rewrite, and the encode
  /// happens inside the queued continuation rather than in the caller's
  /// synchronous block. The read path is unaffected - [getItem] reads the map,
  /// which is already updated.
  void _schedule() {
    if (_dirty) return;
    _dirty = true;
    _tail = _tail.then((_) async {
      if (!_dirty) return;
      _dirty = false;
      final snapshot = jsonEncode(_m);
      try {
        await _file.parent.create(recursive: true);
        final tmp = File('${_file.path}.tmp');
        await tmp.writeAsString(snapshot, flush: true);
        await tmp.rename(_file.path);
        _writes++;
      } catch (_) {
        // A failed write leaves the map authoritative and the next set retries.
        _dirty = true;
      }
    });
  }
}
