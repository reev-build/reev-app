import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'host_services.dart';

/// Reads an image file's bytes for the files-pane preview.
typedef FileImageLoader = Future<Uint8List> Function(String path);

/// Chunk size per host/file/readFileRange call (hub max is 1 MiB).
const kImageChunkBytes = 1024 * 1024;

/// Largest image the preview will load (decoded in memory).
const kImageMaxBytes = 24 * 1024 * 1024;

/// Default loader: chunked host RPC `host/file/readFileRange
/// {path, offset, length}` -> `{path, dataBase64, bytesRead}` until the hub
/// returns an empty chunk.
final fileImageLoaderProvider = Provider<FileImageLoader?>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  return (path) => readImageInChunks(
      (offset, length) => rpc('host/file/readFileRange',
          {'path': path, 'offset': offset, 'length': length}));
});

typedef RangeReader = Future<Object?> Function(int offset, int length);

Future<Uint8List> readImageInChunks(RangeReader read,
    {int maxBytes = kImageMaxBytes}) async {
  final out = BytesBuilder(copy: false);
  var offset = 0;
  while (true) {
    final res = await read(offset, kImageChunkBytes);
    final b64 = res is Map ? res['dataBase64'] : null;
    if (b64 is! String) throw const FormatException('readFileRange: no data');
    if (b64.isEmpty) break;
    final chunk = base64Decode(b64);
    if (chunk.isEmpty) break;
    out.add(chunk);
    offset += chunk.length;
    if (offset > maxBytes) {
      throw const FormatException('file too large to preview');
    }
  }
  return out.takeBytes();
}

/// Image bytes. Throws when the read fails (no loader, host refusal, empty
/// file) so the caller can tell a READ failure (shows "can't read file", and
/// the grant-access flow for outside-root refusals) from a DECODE failure
/// (FileImagePreview shows "image preview unavailable").
Future<Uint8List> loadImageBytes(FileImageLoader? loader, String path) async {
  if (loader == null) throw StateError('no host connection');
  final b = await loader(path);
  if (b.isEmpty) throw const FormatException('empty image file');
  return b;
}

/// Image body for the files-pane viewer. A decode failure shows
/// [unavailableText] with the same icon as the viewer's unavailable state.
class FileImagePreview extends StatelessWidget {
  const FileImagePreview({
    super.key,
    required this.bytes,
    required this.unavailableText,
  });
  final Uint8List bytes;
  final String unavailableText;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    Widget unavailable() => Center(
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Column(mainAxisSize: MainAxisSize.min, children: [
              Icon(Icons.image_not_supported_outlined, color: c.foregroundSubtle),
              const SizedBox(height: 8),
              Text(unavailableText,
                  textAlign: TextAlign.center,
                  style: t.sm.copyWith(color: c.foregroundSubtle)),
            ]),
          ),
        );
    return InteractiveViewer(
      maxScale: 5,
      child: Center(
        child: Image.memory(
          bytes,
          key: const ValueKey('file-image-preview'),
          fit: BoxFit.contain,
          errorBuilder: (_, _, _) => unavailable(),
        ),
      ),
    );
  }
}
