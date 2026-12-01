import 'dart:convert';
import 'dart:math';

import 'package:riverpod/riverpod.dart';

import 'kv_store.dart';
import 'prefs_keys.dart';

/// The single persisted-state gateway (rule 3). Typed accessors, tolerant
/// reads (corrupt value -> default, never throws), swallowed write failures
/// reported through [onWriteError] (matches web `onPersistError`).
class PrefsRepository {
  PrefsRepository(this.store, {this.onWriteError});
  final KvStore store;
  final void Function(String key, Object error)? onWriteError;

  String? getString(String key) {
    try {
      return store.getItem(key);
    } catch (_) {
      return null;
    }
  }

  bool setString(String key, String value) {
    try {
      store.setItem(key, value);
      return true;
    } catch (e) {
      onWriteError?.call(key, e);
      return false;
    }
  }

  void remove(String key) {
    try {
      store.removeItem(key);
    } catch (e) {
      onWriteError?.call(key, e);
    }
  }

  bool getBool(String key, {required bool or}) {
    final v = getString(key);
    if (v == 'true') return true;
    if (v == 'false') return false;
    return or;
  }

  bool setBool(String key, bool v) => setString(key, v ? 'true' : 'false');

  int? getInt(String key) => int.tryParse(getString(key) ?? '');
  bool setInt(String key, int v) => setString(key, '$v');

  /// JSON object read; anything that is not a JSON object yields null.
  Map<String, dynamic>? getJsonMap(String key) {
    final raw = getString(key);
    if (raw == null || raw.isEmpty) return null;
    try {
      final v = jsonDecode(raw);
      return v is Map<String, dynamic> ? v : null;
    } catch (_) {
      return null;
    }
  }

  List<dynamic>? getJsonList(String key) {
    final raw = getString(key);
    if (raw == null) return null;
    try {
      final v = jsonDecode(raw);
      return v is List ? v : null;
    } catch (_) {
      return null;
    }
  }

  bool setJson(String key, Object? value) => setString(key, jsonEncode(value));

  Set<String> getStringSet(String key) {
    final l = getJsonList(key);
    return l == null ? <String>{} : l.whereType<String>().toSet();
  }

  bool setStringSet(String key, Set<String> v) => setJson(key, v.toList()..sort());

  /// `zcode-v4-client-id:v1`: stable per install; generated once.
  String clientId({Random? random}) {
    final existing = getString(PrefsKeys.v4ClientId);
    if (existing != null && existing.isNotEmpty) return existing;
    final r = random ?? Random.secure();
    final id = 'c-${List.generate(16, (_) => r.nextInt(16).toRadixString(16)).join()}';
    setString(PrefsKeys.v4ClientId, id);
    return id;
  }
}

final kvStoreProvider = Provider<KvStore>((ref) => MemoryKvStore());

final prefsRepositoryProvider =
    Provider<PrefsRepository>((ref) => PrefsRepository(ref.watch(kvStoreProvider)));
