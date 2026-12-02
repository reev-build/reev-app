import 'dart:convert';
import 'dart:io';

import 'package:test/test.dart';

/// Hub-client conformance against the services-lane RPC fixtures
/// (rpc-fixtures-d49, schema reev-rpc-fixture/1). Pins the wire contract:
/// every fixture is structurally valid, the index agrees with each file, and
/// the client's response decoding (success payload passthrough incl. JSON
/// null, error -> code+message) round-trips all 59 fixtures.

/// Decoded hub RPC response: either a success payload (possibly null) or an
/// error with a machine code and human message.
sealed class RpcResponse {}

final class RpcOk extends RpcResponse {
  RpcOk(this.payload);
  final Object? payload;
}

final class RpcErr extends RpcResponse {
  RpcErr(this.code, this.message);
  final String code;
  final String message;
}

/// Mirrors the client-side envelope handling: a response frame is either the
/// handler's return value delivered as the payload, or {code, message}.
RpcResponse decodeRpcResponse(Map<String, Object?> frame) {
  final err = frame['error'];
  if (err is Map) {
    final e = err.cast<String, Object?>();
    return RpcErr(e['code'] as String, e['message'] as String);
  }
  return RpcOk(frame['result']);
}

bool deepEq(Object? a, Object? b) {
  if (a is Map && b is Map) {
    if (a.length != b.length) return false;
    for (final k in a.keys) {
      if (!b.containsKey(k) || !deepEq(a[k], b[k])) return false;
    }
    return true;
  }
  if (a is List && b is List) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (!deepEq(a[i], b[i])) return false;
    }
    return true;
  }
  return a == b;
}

void main() {
  final root = Directory('test/fixtures/rpc-fixtures');
  final index = jsonDecode(
    File('${root.path}/index.json').readAsStringSync(),
  ) as Map<String, Object?>;
  final fixtures = (index['fixtures'] as List).cast<Map<String, Object?>>();

  test('index declares schema and every listed fixture file exists', () {
    expect(index['schema'], 'reev-rpc-fixture/1');
    expect(fixtures, hasLength(59));
    for (final f in fixtures) {
      expect(File('${root.path}/${f['path']}').existsSync(), isTrue,
          reason: f['path'] as String);
    }
  });

  for (final entry in fixtures) {
    final path = entry['path'] as String;
    test('fixture $path is valid and decodes', () {
      final fx = jsonDecode(
        File('${root.path}/$path').readAsStringSync(),
      ) as Map<String, Object?>;

      // Structure: channel/method match the index and the file location.
      expect(fx['schema'], 'reev-rpc-fixture/1');
      expect(fx['channel'], entry['channel']);
      expect(fx['method'], entry['method']);
      // File location: <channel>/<method>.json, sequence variants append -N.
      final base = '${fx['channel']}/${fx['method']}';
      expect(path == '$base.json' || path.startsWith('$base-'), isTrue,
          reason: '$path matches its channel/method');

      // Request: params is a positional JSON array.
      final req = (fx['request'] as Map).cast<String, Object?>();
      expect(req['params'], isA<List>(), reason: '$path params');

      // Response: exactly one of result / error; the index ok flag agrees.
      final hasResult = fx.containsKey('result');
      final hasError = fx.containsKey('error');
      expect(hasResult != hasError, isTrue,
          reason: '$path must carry exactly one of result/error');
      expect(entry['ok'], hasResult);

      if (hasError) {
        final e = (fx['error'] as Map).cast<String, Object?>();
        expect(e['code'], isA<String>());
        expect((e['code'] as String), isNotEmpty);
        expect(e['message'], isA<String>());
        final decoded = decodeRpcResponse(fx);
        expect(decoded, isA<RpcErr>());
        expect((decoded as RpcErr).code, e['code']);
        expect(decoded.message, e['message']);
      } else {
        final decoded = decodeRpcResponse(fx);
        expect(decoded, isA<RpcOk>());
        // Payload passthrough is exact, including JSON null for void methods.
        expect(deepEq((decoded as RpcOk).payload, fx['result']), isTrue,
            reason: '$path payload round-trip');
      }
    });
  }

  test('gen-ui param shapes pin the host payload contract', () {
    Map<String, Object?> load(String name) => jsonDecode(
          File('${root.path}/gen-ui/$name.json').readAsStringSync(),
        ) as Map<String, Object?>;
    List paramsOf(Map<String, Object?> fx) =>
        (fx['request'] as Map).cast<String, Object?>()['params'] as List;

    // listState(scope): the scope is the sole positional argument, flat.
    final listParams = paramsOf(load('listState'));
    expect(listParams, hasLength(1));
    final scope = (listParams.single as Map).cast<String, Object?>();
    expect(scope.keys, containsAll(['workspacePath', 'sessionId']));

    // getState(target): the flat target is the sole argument (scope + path),
    // NOT wrapped under a 'target' key.
    final getParams = paramsOf(load('getState'));
    expect(getParams, hasLength(1));
    final target = (getParams.single as Map).cast<String, Object?>();
    expect(target.keys, containsAll(['workspacePath', 'sessionId', 'path']));
    expect(target.containsKey('target'), isFalse);

    // setState({target, state}): one wrapped argument.
    final setParams = paramsOf(load('setState'));
    expect(setParams, hasLength(1));
    final arg = (setParams.single as Map).cast<String, Object?>();
    expect(arg.keys, containsAll(['target', 'state']));
    final inner = (arg['target'] as Map).cast<String, Object?>();
    expect(inner.keys, containsAll(['workspacePath', 'sessionId', 'path']));
  });

  test('error codes used by fixtures stay within the documented set', () {
    const documented = {
      'proto.invalidPayload',
      'reev.error.OAUTH_NO_ACTIVE_PROVIDER',
      'reev.error.OAUTH_STATE_MISMATCH',
      'fault.service.db',
      'fault.service.network',
      'fault.service.unknownCommand',
      'fault.service.conflict',
      'fault.service.notFound',
      'fault.credential.decrypt',
      'fault.credential.corrupt',
      'fault.service.io',
    };
    for (final entry in fixtures) {
      if (entry['ok'] as bool) continue;
      final fx = jsonDecode(
        File('${root.path}/${entry['path']}').readAsStringSync(),
      ) as Map<String, Object?>;
      final code = (fx['error'] as Map).cast<String, Object?>()['code'] as String;
      // ServiceError::Project-family errors surface their raw code verbatim
      // (index.json: remote-project.*, project.*, no_bigmodel_api_key).
      if (!documented.contains(code)) {
        expect(
            code.startsWith('project.') ||
                code.startsWith('remote-project.') ||
                code == 'no_bigmodel_api_key',
            isTrue,
            reason: '${entry['path']} uses undocumented code $code');
      }
    }
  });
}
