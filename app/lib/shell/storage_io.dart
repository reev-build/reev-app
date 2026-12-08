/// Measuring the app's own data directory, which the host rpc cannot see.
///
/// `host/file/readdir` is rooted at the workspace and the two directories the
/// host was handed (files/ and cache/), so anything living BESIDE them has no
/// row on the storage page - and the WebView's data directory is exactly that,
/// which is the one place a browser's cache can grow to gigabytes with nothing
/// on the page to show it. dart:io can read the app's own directory from inside
/// the app process, so this is measured here and injected into storage_usage.
///
/// Read-only. Symlinks are counted as themselves, never followed, so a link
/// pointing outside the app cannot inflate the number.
library;

import 'dart:io';

import 'storage_usage.dart';

/// Walk [dir] without following symlinks.
({int bytes, int files}) _walk(Directory dir, {int depth = 0}) {
  var bytes = 0;
  var files = 0;
  if (depth > 8) return (bytes: bytes, files: files);
  List<FileSystemEntity> entries;
  try {
    entries = dir.listSync(followLinks: false);
  } catch (_) {
    return (bytes: bytes, files: files);
  }
  for (final e in entries) {
    try {
      if (e is Directory) {
        final m = _walk(e, depth: depth + 1);
        bytes += m.bytes;
        files += m.files;
      } else {
        bytes += e.statSync().size;
        files += 1;
      }
    } catch (_) {
      // A file that vanished mid-walk contributes nothing.
    }
  }
  return (bytes: bytes, files: files);
}

/// Measure [appRoot], and its top-level children other than files/ and cache/,
/// which already have their own rows on the page.
Future<AppRootReadout> measureAppRootIo(String appRoot) async {
  final root = Directory(appRoot);
  final total = _walk(root);
  final children = <AppRootChild>[];
  List<FileSystemEntity> entries;
  try {
    entries = root.listSync(followLinks: false);
  } catch (_) {
    entries = const <FileSystemEntity>[];
  }
  for (final e in entries) {
    final name = e.path
        .split(Platform.pathSeparator)
        .lastWhere((s) => s.isNotEmpty, orElse: () => e.path);
    // Already measured as their own rows above; counting them again would make
    // the page add up to more than the device uses.
    if (name == 'files' || name == 'cache') continue;
    if (e is Directory) {
      final m = _walk(e);
      children.add((name: name, path: e.path, bytes: m.bytes, files: m.files));
    } else {
      var bytes = 0;
      try {
        bytes = e.statSync().size;
      } catch (_) {}
      children.add((name: name, path: e.path, bytes: bytes, files: 1));
    }
  }
  children.sort((a, b) => b.bytes.compareTo(a.bytes));
  return (bytes: total.bytes, files: total.files, children: children);
}
