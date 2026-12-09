import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/runtime_channel.dart';

/// The route back after a POST_NOTIFICATIONS deny: Android will not show the
/// prompt again, so the system settings page is the only way in. The method name
/// is the contract with ReevPlugin.kt - a rename on either side would leave the
/// app offering a route that opens nothing.
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  const channel = MethodChannel('reev/runtime');
  late List<MethodCall> calls;
  late Object? answer;

  setUp(() {
    calls = [];
    answer = true;
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (c) async {
      calls.add(c);
      return answer;
    });
  });

  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
  });

  test('opens the settings page under the name Kotlin handles', () async {
    expect(await ReevRuntimeChannel().openNotificationSettings(), isTrue);
    expect(calls.single.method, 'openNotificationSettings');
  });

  test('reports false when the device could not start the page', () async {
    answer = false;
    expect(await ReevRuntimeChannel().openNotificationSettings(), isFalse);
  });

  test('reports false when the plugin is absent or fails', () async {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (c) async {
      calls.add(c);
      throw PlatformException(code: 'NO_ACTIVITY');
    });
    expect(await ReevRuntimeChannel().openNotificationSettings(), isFalse);
  });
}
