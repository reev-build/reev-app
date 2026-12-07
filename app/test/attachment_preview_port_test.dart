import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';

class _Inner implements ComposerPort {
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async =>
      const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String sessionId) async {}
  @override
  Future<List<FileHit>> searchFiles(String workspacePath, String query) async =>
      const [];
  @override
  Future<String> uploadAttachment(
          String id, String name, void Function(double) onProgress) async =>
      'ref-$id';
}

void main() {
  test('the port turns the registered pick into a chip preview', () {
    final registry = AttachmentRegistry();
    final port = PreviewingComposerPort(_Inner(), registry);
    expect(port.attachmentPreview('a1'), isNull,
        reason: 'no bytes registered yet: the chip keeps its type icon');

    final bytes = Uint8List.fromList(<int>[137, 80, 78, 71]);
    registry.register('a1', bytes, sessionId: () => 's1', mime: 'image/png');
    final preview = port.attachmentPreview('a1');
    expect(preview, isA<MemoryImage>(),
        reason: 'the chip paints the picked bytes, not a generic icon');
    expect((preview! as MemoryImage).bytes, same(bytes),
        reason: 'no copy: the registry bytes are painted as they were picked');

    registry.forget('a1');
    expect(port.attachmentPreview('a1'), isNull,
        reason: 'a removed chip keeps no thumbnail');
  });

  test('a pick rejected for size has no preview', () {
    final registry = AttachmentRegistry();
    final port = PreviewingComposerPort(_Inner(), registry);
    registry.markTooLarge('big');
    expect(port.attachmentPreview('big'), isNull,
        reason: 'oversized picks are never read, so there is nothing to show');
  });
}
