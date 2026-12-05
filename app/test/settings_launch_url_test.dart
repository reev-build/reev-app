import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/settings_screen.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('the API-key link opens the template URL in the system browser',
      () async {
    final calls = <MethodCall>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(
      const MethodChannel('plugins.flutter.io/url_launcher'),
      (call) async {
        calls.add(call);
        return true;
      },
    );
    addTearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(
              const MethodChannel('plugins.flutter.io/url_launcher'), null);
    });

    await openExternalUrl('https://z.ai/manage-apikey/apikey-list');

    expect(calls, isNotEmpty);
    expect(calls.first.method, 'launch');
    expect(
      (calls.first.arguments as Map)['url'],
      'https://z.ai/manage-apikey/apikey-list',
    );
    // LaunchMode.externalApplication: neither an in-app Safari view nor a
    // web view, so the page opens in the system browser.
    final args = calls.first.arguments as Map;
    expect(args['useSafariVC'], isFalse);
    expect(args['useWebView'], isFalse);
  });
}
