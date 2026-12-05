import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/share_intake.dart';

Map<String, Object?> _file(
  String path, {
  String? name,
  String mime = 'image/png',
  Object? size = 10,
}) =>
    {
      'path': path,
      if (name != null) 'name': name,
      'mime': mime,
      'size': size,
    };

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  // The native half is faked at the channel name, the way the other shell
  // tests do it (see background_notifier_test.dart).
  const channel = MethodChannel(shareChannelName);
  late List<String> calls;
  late List<Map<String, Object?>?> takes;

  setUp(() {
    calls = [];
    takes = [];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (call) async {
      calls.add(call.method);
      if (call.method != 'take') return null;
      if (takes.isEmpty) return null;
      return takes.removeAt(0);
    });
  });

  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
  });

  group('SharePayload.fromWire', () {
    test('reads the text and the files of a share', () {
      final p = SharePayload.fromWire({
        'text': 'look at this',
        'files': [_file('/data/cache/share/1.png', name: 'shot.png')],
      })!;
      expect(p.text, 'look at this');
      expect(p.files, hasLength(1));
      expect(p.files.first.path, '/data/cache/share/1.png');
      expect(p.files.first.name, 'shot.png');
      expect(p.files.first.mime, 'image/png');
      expect(p.files.first.size, 10);
      expect(p.isEmpty, isFalse);
      expect(p.errors, isEmpty);
    });

    test('a file without a name takes the staged file name', () {
      final p = SharePayload.fromWire({
        'files': [_file('/data/cache/share/abc.pdf')],
      })!;
      expect(p.files.first.name, 'abc.pdf');
    });

    test('a file without a path is dropped, never applied blind', () {
      final p = SharePayload.fromWire({
        'text': 'x',
        'files': [
          {'name': 'a.txt', 'size': 3}
        ],
      })!;
      expect(p.files, isEmpty);
      expect(p.text, 'x');
    });

    test('blank text and no files is an empty share', () {
      final p = SharePayload.fromWire({'text': '   ', 'files': <Object?>[]})!;
      expect(p.isEmpty, isTrue);
      expect(p.text, isNull);
    });

    test('a null or non-map payload reads as no share at all', () {
      expect(SharePayload.fromWire(null), isNull);
      expect(SharePayload.fromWire('hello'), isNull);
      expect(SharePayload.fromWire(7), isNull);
    });

    test('an unusable size reads as unknown, not as a negative', () {
      final p = SharePayload.fromWire({
        'files': [
          {'path': '/c/a.bin', 'size': 'big'}
        ],
      })!;
      expect(p.files.first.size, 0);
      expect(p.files.first.mime, '');
    });

    test('native per-file failures are kept with the name and the code', () {
      final p = SharePayload.fromWire({
        'text': null,
        'files': <Object?>[],
        'errors': [
          {'name': 'big.mov', 'code': 'batchTooLarge'},
          {'name': 'gone.pdf', 'code': 'senderRevoked'},
        ],
      })!;
      expect(p.isEmpty, isTrue);
      expect(p.errors, hasLength(2));
      expect(p.errors.first.name, 'big.mov');
      expect(p.errors.first.code, 'batchTooLarge');
      expect(p.errors.last.name, 'gone.pdf');
      expect(p.errors.last.code, 'senderRevoked');
    });

    test('an error without a code is dropped; a missing name is filled in', () {
      final p = SharePayload.fromWire({
        'errors': [
          {'name': 'x.pdf'},
          {'code': 'senderRevoked'},
        ],
      })!;
      expect(p.errors, hasLength(1));
      expect(p.errors.first.name, 'attachment');
      expect(p.errors.first.code, 'senderRevoked');
    });
  });

  group('ShareChannel', () {
    test('take reads the pending share and does not consume it', () async {
      takes.add({'text': 'hi'});
      final p = await ShareChannel().take();
      expect(p!.text, 'hi');
      expect(calls, ['take']);
    });

    test('take with nothing pending is null', () async {
      expect(await ShareChannel().take(), isNull);
      expect(calls, ['take']);
    });

    test('clear is a separate call', () async {
      await ShareChannel().clear();
      expect(calls, ['clear']);
    });
  });

  group('ShareIntake', () {
    test('the launch share is taken but not cleared, then queued', () async {
      takes.add({'text': 'shared link'});
      final intake = ShareIntake();
      await intake.start(null);
      await intake.start(null);
      expect(calls, ['take']);
      expect(intake.hasPending, isTrue);
      expect(intake.takeNext()!.text, 'shared link');
      expect(intake.hasPending, isFalse);
    });

    test('nothing pending queues nothing and clears nothing', () async {
      final intake = ShareIntake();
      await intake.start(null);
      expect(calls, ['take']);
      expect(intake.hasPending, isFalse);
    });

    test('a share with nothing to apply is not queued, unless it has errors',
        () async {
      takes.add({'text': '  ', 'files': <Object?>[]});
      final empty = ShareIntake();
      await empty.start(null);
      expect(empty.hasPending, isFalse);
      // Nothing to ingest: the staged copy is dropped straight away.
      expect(calls, ['take', 'clear']);

      takes.add({
        'files': <Object?>[],
        'errors': [
          {'name': 'gone.pdf', 'code': 'senderRevoked'}
        ],
      });
      final withError = ShareIntake();
      await withError.start(null);
      expect(withError.hasPending, isTrue);
      expect(withError.takeNext()!.errors, hasLength(1));
    });

    test('a queued share notifies the shell once', () async {
      takes.add({'text': 'a'});
      final intake = ShareIntake();
      var notified = 0;
      await intake.start(() => notified++);
      expect(notified, 1);
    });

    test('releaseNative clears the batch and reads a deferred share', () async {
      takes.addAll([
        {'text': 'first'},
        {'text': 'second'},
      ]);
      final intake = ShareIntake();
      await intake.start(null);
      expect(intake.takeNext()!.text, 'first');

      // The first batch is still staged: a push must not take it again.
      await intake.onPush();
      expect(calls, ['take']);

      await intake.releaseNative();
      expect(calls, ['take', 'clear', 'take']);
      expect(intake.takeNext()!.text, 'second');
    });

    test('releaseNative is a no-op when nothing is held', () async {
      final intake = ShareIntake();
      await intake.start(null);
      await intake.releaseNative();
      expect(calls, ['take']);
    });

    test('a push with nothing outstanding takes the new share', () async {
      takes.addAll([null, {'text': 'warm'}]);
      final intake = ShareIntake();
      await intake.start(null);
      await intake.onPush();
      expect(calls, ['take', 'take']);
      expect(intake.takeNext()!.text, 'warm');
    });

    test('a failed share is restored ahead of later ones', () async {
      takes.add({'text': 'first'});
      final intake = ShareIntake();
      await intake.start(null);
      intake.enqueue(const SharePayload(text: 'second'));
      final first = intake.takeNext()!;
      intake.restore(first);
      expect(intake.takeNext()!.text, 'first');
      expect(intake.takeNext()!.text, 'second');
      expect(intake.hasPending, isFalse);
    });
  });
}
