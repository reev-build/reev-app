import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/hub_http.dart';
import 'package:reev_app/shell/permission_timeout_hub.dart';
import 'package:reev_settings/reev_settings.dart';

/// A real loopback listener, so the status-code path is exercised end to end
/// rather than mocked: the distinction this row depends on (400 with a reason
/// vs 503 with no route) only exists at the status line.
class _FakeHub {
  late HttpServer server;
  int status = 200;
  Object? body;
  String? auth;
  Map<String, dynamic>? lastPost;
  String? lastPath;
  String? lastMethod;

  Uri get base => Uri.parse('http://127.0.0.1:${server.port}');

  Future<void> start() async {
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    server.listen((req) async {
      auth = req.headers.value(HttpHeaders.authorizationHeader);
      lastPath = req.uri.path;
      lastMethod = req.method;
      final text = await utf8.decodeStream(req);
      if (req.method == 'POST' && text.isNotEmpty) {
        lastPost = (jsonDecode(text) as Map).cast<String, dynamic>();
      }
      req.response.statusCode = status;
      if (body != null) {
        req.response.headers.contentType = ContentType.json;
        req.response.write(jsonEncode(body));
      }
      await req.response.close();
    });
  }

  Future<void> stop() => server.close(force: true);
}

void main() {
  late _FakeHub hub;
  late HubHttp http;

  setUp(() async {
    hub = _FakeHub();
    await hub.start();
    http = HubHttp(hub.base, 'tok-123');
  });

  tearDown(() => hub.stop());

  test('a 200 says what the file holds and whether it is the default',
      () async {
    hub.body = {'seconds': 120, 'isDefault': true};
    final v = await permissionTimeout(http, null);
    expect(v.seconds, 120);
    expect(v.isDefault, isTrue);
    expect(hub.auth, 'Bearer tok-123');
    expect(hub.lastPath, permissionTimeoutPath);
    expect(hub.lastMethod, 'GET');
  });

  test('a write posts the number and returns the file\'s value', () async {
    hub.body = {'seconds': 300, 'isDefault': false};
    final v = await permissionTimeout(http, 300);
    expect(v.seconds, 300);
    expect(v.isDefault, isFalse);
    expect(hub.lastPost, {'seconds': 300});
    // The path is the seam, not a detail: the host serves exactly this route, and a client path that
    // drifts from it fails here instead of answering 404 on a phone.
    expect(hub.lastPath, permissionTimeoutPath);
    expect(hub.lastMethod, 'POST');
  });

  test('a 400 is a refusal carrying the range, not a transport failure',
      () async {
    hub.status = 400;
    hub.body = {
      'error': 'Value must be between 30 and 3600 seconds.',
      'min': 30,
      'max': 3600,
      'value': 5,
    };
    await expectLater(
      permissionTimeout(http, 5),
      throwsA(isA<PermissionTimeoutRejected>()
          .having((e) => e.message, 'message',
              'Value must be between 30 and 3600 seconds.')
          .having((e) => e.min, 'min', 30)
          .having((e) => e.max, 'max', 3600)
          .having((e) => e.value, 'value', 5)),
    );
  });

  test('a 503 is "cannot save right now", distinct from a refusal', () async {
    hub.status = 503;
    await expectLater(
        permissionTimeout(http, 300), throwsA(isA<PermissionTimeoutUnavailable>()));
  });

  test('no hub at all is the same unavailable state', () async {
    await expectLater(
        permissionTimeout(null, 300), throwsA(isA<PermissionTimeoutUnavailable>()));
  });

  test('a dead listener is unavailable, never a value', () async {
    final dead = HubHttp(Uri.parse('http://127.0.0.1:1'), 'tok');
    await expectLater(
        permissionTimeout(dead, null), throwsA(isA<PermissionTimeoutUnavailable>()));
  });
}
