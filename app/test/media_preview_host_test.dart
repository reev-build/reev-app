import 'dart:typed_data';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/media_preview_host.dart';
import 'package:reev_media_preview/reev_media_preview.dart';
import 'package:video_player/video_player.dart';

void main() {
  test('prepare sends path + expectedKind and parses inline bytes', () async {
    Map<String, dynamic>? got;
    String? method;
    final m = await prepareMedia((meth, p) async {
      method = meth;
      got = p;
      return {
        'kind': 'inline',
        'dataBase64': base64Encode([1, 2, 3]),
        'mediaType': 'video/mp4',
        'path': '/w/a.mp4',
      };
    }, '/w/a.mp4', MediaKind.video);
    expect(method, mediaPrepareMethod);
    expect(got, {'path': '/w/a.mp4', 'expectedKind': 'video'});
    expect(m.bytes, [1, 2, 3]);
  });

  test('hub errors propagate (dialog shows loadFailed)', () async {
    expect(
        () => prepareMedia((m, p) async => throw Exception('too large'), '/a.mp3',
            MediaKind.audio),
        throwsException);
  });

  test('createMediaPlayer writes the temp file; dispose deletes it', () async {
    final dir = Directory.systemTemp.createTempSync('reevm');
    addTearDown(() => dir.deleteSync(recursive: true));
    late File written;
    final p = await createMediaPlayer(
      PreparedMedia(bytes: Uint8List.fromList([9, 8]), mediaType: 'audio/mpeg', path: '/x/y.MP3'),
      MediaKind.audio,
      dir: dir,
      controllerFor: (f) {
        written = f;
        return VideoPlayerController.file(f);
      },
    );
    expect(written.path.endsWith('.mp3'), isTrue);
    expect(written.readAsBytesSync(), [9, 8]);
    await p.dispose();
    expect(written.existsSync(), isFalse);
  });
}
