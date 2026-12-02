/// In-process Rust hub (libreev_android.so) via dart:ffi. Android only.
///
/// C ABI, all strings UTF-8 JSON, returned strings freed with
/// `reev_free_string`:
///   reev_start(configJson) -> {"ok":true,"port":N,"token":"..."} | {"ok":false,"error":"..."}
///   reev_state() -> runtime state JSON (diagnostics)
///   reev_stop()
library;

import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';

typedef _JsonInJsonOutNative = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _JsonInJsonOut = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _JsonOutNative = Pointer<Utf8> Function();
typedef _JsonOut = Pointer<Utf8> Function();
typedef _VoidNative = Void Function();
typedef _VoidDart = void Function();
typedef _FreeNative = Void Function(Pointer<Utf8>);
typedef _Free = void Function(Pointer<Utf8>);

/// Result of a successful hub start.
class HubStartInfo {
  const HubStartInfo({required this.port, required this.token});
  final int port;
  final String token;

  Uri get wsUri => Uri.parse('ws://127.0.0.1:$port');
}

/// Builds the StartConfig JSON the native hub expects (camelCase keys,
/// matching reev-android's StartConfig). `startNode` stays false on device
/// (NODE=0: the Rust in-proc agent replaces the Node CLI); `agentMode`
/// 'inproc' runs the Rust engine without a child process.
Map<String, Object?> hubStartConfig({
  required String filesDir,
  required String cacheDir,
  required String workspaceDir,
  bool startNode = false,
  String agentMode = 'inproc',
  String powerMode = '',
}) =>
    {
      'filesDir': filesDir,
      'cacheDir': cacheDir,
      // Only used by the Node supervisor, which stays off on device.
      'nativeDir': filesDir,
      'workspace': workspaceDir,
      'powerMode': powerMode,
      'startNode': startNode,
      'nodePort': 3030,
      'agentMode': agentMode,
    };

/// Bindings to libreev_android.so. All native calls are synchronous; start()
/// can take a moment (engine init), so call it inside Isolate.run.
class HubNative {
  HubNative._(DynamicLibrary lib)
      : _start = lib.lookupFunction<_JsonInJsonOutNative, _JsonInJsonOut>('reev_start'),
        _state = lib.lookupFunction<_JsonOutNative, _JsonOut>('reev_state'),
        _stop = lib.lookupFunction<_VoidNative, _VoidDart>('reev_stop'),
        _free = lib.lookupFunction<_FreeNative, _Free>('reev_free_string');

  final _JsonInJsonOut _start;
  final _JsonOut _state;
  final _VoidDart _stop;
  final _Free _free;

  static HubNative? _instance;

  static HubNative instance() =>
      _instance ??= HubNative._(DynamicLibrary.open('libreev_android.so'));

  String _call(_JsonOut fn) {
    final p = fn();
    if (p == nullptr) throw StateError('native call returned null');
    try {
      return p.toDartString();
    } finally {
      _free(p);
    }
  }

  /// Starts the hub (idempotent native-side: a second start returns the
  /// running instance's port/token). Throws on failure.
  HubStartInfo start(Map<String, Object?> config) {
    final cfg = jsonEncode(config).toNativeUtf8();
    try {
      final raw = _call(() => _start(cfg));
      final v = jsonDecode(raw);
      if (v is! Map || v['ok'] != true) {
        throw StateError('hub start failed: ${v is Map ? v['error'] : raw}');
      }
      return HubStartInfo(port: v['port'] as int, token: v['token'] as String);
    } finally {
      malloc.free(cfg);
    }
  }

  /// Runtime state JSON for diagnostics (state/phase/detail + node tail).
  String state() => _call(_state);

  void stop() => _stop();

  /// Directories the hub needs, gathered on the main isolate (path_provider
  /// uses platform channels, so this must not run inside Isolate.run).
  static Future<({String filesDir, String cacheDir, String workspaceDir})>
      dirs(Future<Directory> Function() supportDir,
          Future<Directory> Function() tempDir) async {
    final files = await supportDir();
    final cache = await tempDir();
    final ws = Directory('${files.path}/workspace');
    if (!ws.existsSync()) ws.createSync(recursive: true);
    return (filesDir: files.path, cacheDir: cache.path, workspaceDir: ws.path);
  }
}
