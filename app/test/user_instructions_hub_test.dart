import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/hub_http.dart';
import 'package:reev_app/shell/user_instructions_hub.dart';
import 'package:reev_settings/reev_settings.dart';

/// A real loopback listener, so the status-code and round-trip paths are exercised end to end rather
/// than mocked: the distinction this wire depends on (400 with a code vs 503 with no route) only exists
/// at the status line, and "the save landed" is a comparison of two bodies.
class _FakeHub {
  late HttpServer server;
  int status = 200;
  Object? body;
  Map<String, dynamic>? lastPost;

  Uri get base => Uri.parse('http://127.0.0.1:${server.port}');

  Future<void> start() async {
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    server.listen((req) async {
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

  test('a read returns the document and counts its bytes the way the cap does', () async {
    hub.body = {
      'content': 'اكتب بالعربي',
      'exists': true,
      'filePath': '/files/.zcode/AGENTS.md',
      'bytes': 21,
      'maxBytes': 102400,
    };
    final doc = await userInstructions(http, null);
    expect(doc.content, 'اكتب بالعربي');
    expect(doc.exists, isTrue);
    expect(doc.maxBytes, 102400);
    // 11 Arabic letters and one space are 23 UTF-8 bytes; the count is bytes, not characters.
    expect(doc.bytes, 23);
    expect(doc.filePath, '/files/.zcode/AGENTS.md');
  });

  test('a missing file is an empty document that was never written, not an error', () async {
    hub.body = {
      'content': '',
      'exists': false,
      'filePath': '/files/.zcode/AGENTS.md',
      'bytes': 0,
      'maxBytes': 102400,
    };
    final doc = await userInstructions(http, null);
    expect(doc.content, '');
    expect(doc.exists, isFalse);
  });

  test('a save that landed returns what the file holds', () async {
    hub.body = {
      'content': 'be brief',
      'exists': true,
      'bytes': 8,
      'maxBytes': 102400,
    };
    final doc = await userInstructions(http, 'be brief');
    expect(doc.content, 'be brief');
    expect(hub.lastPost, {'content': 'be brief'});
  });

  test('a 200 whose document is not what was sent is a failed save, not a success', () async {
    // The route reads the file back after writing it. If that answer is not the text that was sent,
    // the write did not land - and a save that silently wrote nothing is the failure people find out
    // about later, so it must not look like a success here.
    hub.body = {
      'content': 'something else',
      'exists': true,
      'bytes': 14,
      'maxBytes': 102400,
    };
    await expectLater(
      userInstructions(http, 'be brief'),
      throwsA(
        isA<UserInstructionsNotLanded>()
            .having((e) => e.expectedBytes, 'expectedBytes', 8)
            .having((e) => e.storedBytes, 'storedBytes', 14),
      ),
    );
  });

  test('an oversized save is a refusal with the code the route sent', () async {
    hub.status = 400;
    hub.body = {
      'fault': 'settings.userInstructions.tooLarge',
      'code': 'user_instructions_too_large',
      'bytes': 102402,
      'maxBytes': 102400,
    };
    await expectLater(
      userInstructions(http, 'x'),
      throwsA(
        isA<UserInstructionsRejected>()
            .having((e) => e.code, 'code', 'user_instructions_too_large')
            .having((e) => e.maxBytes, 'maxBytes', 102400),
      ),
    );
  });

  test('a 503 is "cannot save right now", not a refusal', () async {
    hub.status = 503;
    hub.body = {'ok': false, 'fault': 'settings.notWired'};
    await expectLater(
      userInstructions(http, 'x'),
      throwsA(isA<UserInstructionsUnavailable>()),
    );
  });

  test('with no hub there is no call at all', () async {
    await expectLater(
      userInstructions(null, null),
      throwsA(isA<UserInstructionsUnavailable>()),
    );
    expect(hub.lastPost, isNull);
  });
}
