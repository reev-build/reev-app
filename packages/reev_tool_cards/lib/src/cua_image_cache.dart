import 'dart:convert';

import 'package:flutter/widgets.dart';

/// Bounded cache for CUA screenshot payloads rendered inside tool cards.
///
/// A tool card is rebuilt on every streamed token, and the screenshot payload
/// it renders is the same base64 string every time. Decoding that string in
/// `build` allocated a fresh `Uint8List` per rebuild, which is also a fresh
/// [MemoryImage] cache key, so the engine re-decoded the full-resolution
/// bitmap on every frame - 10+ MP and several MB per decode for a phone
/// screenshot.
///
/// This keeps one decode and one [ImageProvider] per distinct payload, capped
/// at [maxEntries] entries and [maxCacheWidth] px wide, and hands the same
/// provider instance back on later rebuilds so the engine's image cache is hit
/// instead of refilled.
class CuaImageCache {
  CuaImageCache._();

  /// Payloads kept before the least recently used one is dropped.
  static const int maxEntries = 4;

  /// Hard ceiling for the decode width, in physical pixels.
  static const int maxCacheWidth = 4096;

  static final List<_CuaImageEntry> _entries = <_CuaImageEntry>[];

  /// Base64 decodes performed since process start.
  static int decodes = 0;

  /// Lookups served from the cache since process start.
  static int hits = 0;

  /// Payloads currently held.
  static int get entries => _entries.length;

  /// Clears the cache and the counters (tests only).
  @visibleForTesting
  static void reset() {
    _entries.clear();
    decodes = 0;
    hits = 0;
  }

  /// Returns the provider for [payload], decoding it at most once per
  /// [cacheWidth].
  static ImageProvider provider(String payload, int cacheWidth) {
    final width = cacheWidth.clamp(1, maxCacheWidth);
    for (var i = 0; i < _entries.length; i++) {
      final e = _entries[i];
      if (e.width == width &&
          e.payload.length == payload.length &&
          (identical(e.payload, payload) || e.payload == payload)) {
        hits++;
        if (i != 0) {
          _entries
            ..removeAt(i)
            ..insert(0, e);
        }
        return e.provider;
      }
    }
    decodes++;
    final provider = ResizeImage(MemoryImage(base64Decode(payload)),
        width: width, allowUpscaling: false);
    _entries.insert(0, _CuaImageEntry(payload, width, provider));
    while (_entries.length > maxEntries) {
      _entries.removeLast();
    }
    return provider;
  }
}

class _CuaImageEntry {
  _CuaImageEntry(this.payload, this.width, this.provider);
  final String payload;
  final int width;
  final ImageProvider provider;
}

/// Exposed for tests: decode and hit counters.
class CuaImageCacheProbe {
  static int get decodes => CuaImageCache.decodes;
  static int get hits => CuaImageCache.hits;
  static int get entries => CuaImageCache.entries;
  static void reset() => CuaImageCache.reset();
}
