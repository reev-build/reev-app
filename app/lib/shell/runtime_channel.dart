import 'dart:async';

import 'package:flutter/services.dart';

/// Dart client for the Kotlin foreground-service plugin (`reev/runtime`).
/// The FGS owns the hub on Android; the endpoint {port, token} only travels
/// over this in-process channel. Never log or persist the token.
class ReevRuntimeEndpoint {
  const ReevRuntimeEndpoint(this.port, this.token);
  final int port;
  final String token;
  Uri get wsUri => Uri.parse('ws://127.0.0.1:$port');
}

enum ReevNotifyKind { approval, done }

class ReevRuntimeChannel {
  ReevRuntimeChannel([MethodChannel? ch])
      : _ch = ch ?? const MethodChannel('reev/runtime');
  final MethodChannel _ch;

  Future<void> start() => _ch.invokeMethod<void>('start');
  Future<void> stop() => _ch.invokeMethod<void>('stop');

  Future<ReevRuntimeEndpoint?> endpoint() async {
    final m = await _ch.invokeMapMethod<String, Object?>('endpoint');
    if (m == null) return null;
    final port = m['port'];
    final token = m['token'];
    if (port is! int || token is! String || token.isEmpty) return null;
    return ReevRuntimeEndpoint(port, token);
  }

  /// Starts the service and waits for RUNTIME_READY (endpoint non-null).
  /// Null on timeout or when the platform call fails (no plugin, native lib
  /// missing): callers fall back to the connect screen.
  Future<ReevRuntimeEndpoint?> startAndWait({
    Duration timeout = const Duration(seconds: 20),
    Duration poll = const Duration(milliseconds: 150),
  }) async {
    try {
      await start();
      final end = DateTime.now().add(timeout);
      while (DateTime.now().isBefore(end)) {
        final e = await endpoint();
        if (e != null) return e;
        await Future<void>.delayed(poll);
      }
    } on PlatformException {
      return null;
    } on MissingPluginException {
      return null;
    }
    return null;
  }

  Future<void> setSecure(bool on) =>
      _ch.invokeMethod<void>('setSecure', {'on': on});

  /// Generic, localized text only. No command text, URLs or secrets.
  Future<void> notify(ReevNotifyKind kind,
          {required int id, required String title, required String text}) =>
      _ch.invokeMethod<void>('notify', {
        'kind': kind.name,
        'id': id,
        'title': title,
        'text': text,
      });

  Future<bool> notificationsPermission() async =>
      await _ch.invokeMethod<bool>('notificationsPermission') ?? false;
  Future<bool> requestNotificationsPermission() async =>
      await _ch.invokeMethod<bool>('requestNotificationsPermission') ?? false;

  /// All-files access (MANAGE_EXTERNAL_STORAGE). Without the plugin (tests,
  /// desktop) there is nothing to ask for, so it reads as granted.
  Future<bool> hasAllFilesAccess() async {
    try {
      return await _ch.invokeMethod<bool>('hasAllFilesAccess') ?? false;
    } on MissingPluginException {
      return true;
    } on PlatformException {
      return false;
    }
  }

  /// Opens the system grant screen; returns the state at call time. Re-check
  /// [hasAllFilesAccess] when the app resumes.
  Future<bool> requestAllFilesAccess() async {
    try {
      return await _ch.invokeMethod<bool>('requestAllFilesAccess') ?? false;
    } on MissingPluginException {
      return true;
    } on PlatformException {
      return false;
    }
  }

  /// Hands one file to another app (chooser, content:// URI with a read
  /// grant). False when nothing can open it. Without the plugin: false.
  Future<bool> openExternal(String path) async {
    try {
      return await _ch.invokeMethod<bool>('openExternal', {'path': path}) ?? false;
    } on MissingPluginException {
      return false;
    } on PlatformException {
      return false;
    }
  }

  /// System folder picker. Null = cancelled. Throws [PlatformException]
  /// (UNSUPPORTED_FOLDER, BUSY, NO_ACTIVITY) or [MissingPluginException].
  Future<String?> pickFolder() async {
    final m = await _ch.invokeMapMethod<String, Object?>('pickFolder');
    final p = m?['path'];
    return p is String && p.isNotEmpty ? p : null;
  }
}
