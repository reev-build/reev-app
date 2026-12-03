import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/all_files_access.dart';
import 'package:reev_app/shell/runtime_channel.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('prompt only while access is missing and under the decline cap', () {
    expect(shouldPromptAllFiles(granted: false, declines: 0), isTrue);
    expect(shouldPromptAllFiles(granted: false, declines: 2), isTrue);
    expect(shouldPromptAllFiles(granted: false, declines: kMaxFilesPromptDeclines), isFalse);
    expect(shouldPromptAllFiles(granted: true, declines: 0), isFalse);
    expect(shouldPromptAllFiles(granted: null, declines: 0), isFalse);
  });

  test('read failures route to the grant flow when access is missing', () {
    expect(needsFilesGrant(granted: false, outsideRoot: false), isTrue);
    expect(needsFilesGrant(granted: true, outsideRoot: true), isTrue);
    expect(needsFilesGrant(granted: true, outsideRoot: false), isFalse);
    expect(needsFilesGrant(granted: null, outsideRoot: false), isFalse);
  });

  test('channel: request invokes requestAllFilesAccess; check invokes hasAllFilesAccess', () async {
    const ch = MethodChannel('reev/runtime');
    final calls = <String>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(ch, (c) async {
      calls.add(c.method);
      return false;
    });
    addTearDown(() => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(ch, null));
    expect(await ReevRuntimeChannel().hasAllFilesAccess(), isFalse);
    await ReevRuntimeChannel().requestAllFilesAccess();
    expect(calls, ['hasAllFilesAccess', 'requestAllFilesAccess']);
  });
}
