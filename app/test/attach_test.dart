import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/attach.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  test('mime map covers the common types', () {
    expect(attachmentMimeFor('png'), 'image/png');
    expect(attachmentMimeFor('JPG'), 'image/jpeg');
    expect(attachmentMimeFor('jpeg'), 'image/jpeg');
    expect(attachmentMimeFor('gif'), 'image/gif');
    expect(attachmentMimeFor('webp'), 'image/webp');
    expect(attachmentMimeFor('heic'), 'image/heic');
    expect(attachmentMimeFor('pdf'), 'application/pdf');
    expect(attachmentMimeFor('txt'), 'text/plain');
    expect(attachmentMimeFor('csv'), 'text/csv');
    expect(attachmentMimeFor('md'), 'text/markdown');
    expect(attachmentMimeFor('json'), 'application/json');
    expect(attachmentMimeFor('.docx'), contains('wordprocessingml'));
    expect(attachmentMimeFor('xlsx'), contains('spreadsheetml'));
    expect(attachmentMimeFor('pptx'), contains('presentationml'));
  });

  test('unknown or missing extension is octet-stream, never application/<ext>', () {
    expect(attachmentMimeFor('xyz'), 'application/octet-stream');
    expect(attachmentMimeFor(''), 'application/octet-stream');
    expect(attachmentMimeFor(null), 'application/octet-stream');
  });

  test('size check is exact at the 20 MiB boundary and needs no bytes', () {
    const max = 20 * 1024 * 1024;
    expect(attachmentOversized(max), isFalse);
    expect(attachmentOversized(max + 1), isTrue);
    expect(attachmentOversized(0), isFalse);
  });

  test('oversized pick is never read and is added without registering bytes', () async {
    var reads = 0;
    final registered = <String>[];
    final added = <String>[];
    var rejected = 0;
    await ingestPickedAttachment(
      id: 'up-1',
      name: 'big.bin',
      extension: 'bin',
      sizeBytes: 20 * 1024 * 1024 + 1,
      readBytes: () async {
        reads++;
        return Uint8List(1);
      },
      register: (b, m) => registered.add(m),
      reject: () => rejected++,
      add: (id, n) async => added.add(n),
      mounted: () => true,
    );
    expect(reads, 0);
    expect(registered, isEmpty);
    expect(added, ['big.bin']);
    expect(rejected, 1);
  });

  test('in-limit pick is read once and registered with the real mime', () async {
    var reads = 0;
    final registered = <String>[];
    await ingestPickedAttachment(
      id: 'up-2',
      name: 'a.png',
      extension: 'png',
      sizeBytes: 1024,
      readBytes: () async {
        reads++;
        return Uint8List(4);
      },
      register: (b, m) => registered.add(m),
      reject: () => fail('must not reject'),
      add: (id, n) async {},
      mounted: () => true,
    );
    expect(reads, 1);
    expect(registered, ['image/png']);
  });

  test('registry resolves a too-large id with the typed fault, not a StateError', () async {
    final r = AttachmentRegistry()..markTooLarge('u1');
    await expectLater(
      r.resolve('u1'),
      throwsA(isA<TransportError>()
          .having((e) => e.message, 'message', contains('attachment.tooLarge'))),
    );
    r.forget('u1');
    await expectLater(r.resolve('u1'), throwsA(isA<StateError>()));
  });

  test('one pick of several files becomes one chip each, in order', () async {
    final registered = <String>[];
    final added = <String>[];
    var ids = 0;
    await ingestPickedAttachments(
      files: [
        PickedFileRef(
            name: 'a.png',
            extension: 'png',
            sizeBytes: 3,
            readBytes: () async => Uint8List.fromList([1, 2, 3])),
        PickedFileRef(
            name: 'b.pdf',
            extension: 'pdf',
            sizeBytes: 3,
            readBytes: () async => Uint8List.fromList([4, 5, 6])),
        PickedFileRef(
            name: 'huge.bin',
            extension: 'bin',
            sizeBytes: 20 * 1024 * 1024 + 1,
            readBytes: () async => fail('oversized picks are never read')),
      ],
      newId: () => 'up-${++ids}',
      register: (id, bytes, mime) => registered.add('$id:$mime'),
      reject: (id) => registered.add('$id:rejected'),
      add: (id, name) async => added.add('$id:$name'),
      mounted: () => true,
    );
    expect(added, ['up-1:a.png', 'up-2:b.pdf', 'up-3:huge.bin'],
        reason: 'the picker hands back a list and every file gets its own chip');
    expect(registered, [
      'up-1:image/png',
      'up-2:application/pdf',
      'up-3:rejected',
    ], reason: 'each file is read (or refused for size) on its own');
  });

  test('a pick that outlives its screen stops adding files', () async {
    final added = <String>[];
    var alive = true;
    var ids = 0;
    await ingestPickedAttachments(
      files: [
        PickedFileRef(
            name: 'a.txt',
            extension: 'txt',
            sizeBytes: 1,
            readBytes: () async => Uint8List.fromList([1])),
        PickedFileRef(
            name: 'b.txt',
            extension: 'txt',
            sizeBytes: 1,
            readBytes: () async => Uint8List.fromList([2])),
      ],
      newId: () => 'up-${++ids}',
      register: (id, bytes, mime) {},
      reject: (id) {},
      add: (id, name) async {
        added.add(name);
        alive = false; // the screen went away while the pick was in flight
      },
      mounted: () => alive,
    );
    expect(added, ['a.txt'],
        reason: 'nothing is added to a composer that is no longer on screen');
  });

  PickedFileRef ref(String n) => PickedFileRef(
      name: n,
      extension: 'txt',
      sizeBytes: 1,
      readBytes: () async => Uint8List.fromList([1]));

  test('a pick is cut to the composer\'s remaining room', () {
    final four = [ref('a'), ref('b'), ref('c'), ref('d')];
    expect(capPickedFiles(four, existing: 0), hasLength(4),
        reason: 'room to spare: nothing is dropped');
    expect(capPickedFiles(four, existing: 8).map((f) => f.name), ['a', 'b'],
        reason: 'two fit, so the first two in pick order are taken');
    expect(capPickedFiles(four, existing: attachmentMaxCount), isEmpty,
        reason: 'a full composer takes nothing more');
    expect(capPickedFiles(four, existing: attachmentMaxCount + 3), isEmpty,
        reason: 'an over-full composer never goes further over');
  });

  test('a pasted image gets a name built from its type', () {
    expect(pastedAttachmentName('image/png'), 'pasted-image.png');
    expect(pastedAttachmentName('image/jpeg'), 'pasted-image.jpg');
    expect(pastedAttachmentName('image/webp'), 'pasted-image.webp');
    expect(pastedAttachmentName('application/pdf'), 'pasted-file.bin',
        reason: 'an unknown type still gets an honest name, not a fake image');
  });
}
