import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/plugins/mcp_apps.dart';

void main() {
  group('mime allowlist', () {
    test('accepts known and rejects unknown', () {
      for (final ok in [
        ' Application/PDF ; version=1.7 ',
        'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
        'image/svg+xml; charset=utf-8', 'image/heic', 'audio/mpeg',
        'video/mp4', 'application/zip', 'font/woff2', 'text/csv; charset=utf-8',
        'application/octet-stream', 'model/gltf-binary',
      ]) {
        expect(isMcpAppsUiReadResourceMimeAllowed(ok), isTrue, reason: ok);
      }
      for (final bad in [
        'application/x-msdownload', 'application/x-executable',
        'image/x-example-unknown', 'application/pdf-malware',
        'application/pdf,application/x-msdownload', '', ' ; charset=utf-8',
      ]) {
        expect(isMcpAppsUiReadResourceMimeAllowed(bad), isFalse, reason: bad);
      }
    });
  });

  group('descriptor normalization', () {
    test('resourceUri priority and rejection', () {
      expect(normalizeMcpToolUiMeta({'ui': {'resourceUri': 'ui://a/b'}})!.resourceUri, 'ui://a/b');
      expect(normalizeMcpToolUiMeta({'ui/resourceUri': 'ui://a/c'})!.resourceUri, 'ui://a/c');
      expect(normalizeMcpToolUiMeta({'openai/outputTemplate': 'ui://a/d'})!.resourceUri, 'ui://a/d');
      // non-ui:// voids the whole descriptor
      expect(normalizeMcpToolUiMeta({'ui': {'resourceUri': 'https://a/b'}}), isNull);
      // default visibility when undeclared
      expect(normalizeMcpToolUiMeta({'ui': {'resourceUri': 'ui://a/b'}})!.visibility, ['model', 'app']);
      // visibility readable independent of resourceUri
      expect(readMcpToolVisibility({'ui': {'visibility': ['app']}}), ['app']);
      expect(readMcpToolVisibility(const {}), ['model', 'app']);
      // display mode whitelist
      expect(normalizeMcpToolUiMeta({'ui': {'resourceUri': 'ui://a/b'}, 'openai/ui': {'preferredModelDisplayMode': 'fullscreen'}})!.preferredDisplayMode, 'fullscreen');
      expect(normalizeMcpToolUiMeta({'ui': {'resourceUri': 'ui://a/b'}, 'openai/ui': {'preferredModelDisplayMode': 'banana'}})!.preferredDisplayMode, isNull);
    });

    test('csp origin validation', () {
      expect(normalizeCspOrigin('https://a.com'), 'https://a.com');
      expect(normalizeCspOrigin('wss://a.com:8443'), 'wss://a.com:8443');
      expect(normalizeCspOrigin('http://127.0.0.1:8080'), 'http://127.0.0.1:8080');
      expect(normalizeCspOrigin('http://localhost:8080'), isNull);
      expect(normalizeCspOrigin('http://[::1]:8080'), isNull);
      expect(normalizeCspOrigin('https://u:p@a.com'), isNull);
      expect(normalizeCspOrigin('https://a.com/path'), isNull);
      expect(normalizeCspOrigin('https://a.com?q=1'), isNull);
      expect(normalizeCspOrigin('ftp://a.com'), isNull);
      // legacy snake_case fallback + dedupe + drop invalid
      final d = normalizeMcpToolUiMeta({
        'ui': {'resourceUri': 'ui://a/b'},
        'openai/widgetCSP': {'connect_domains': ['https://a.com', 'not-a-url', 'https://a.com']},
      })!;
      expect(d.csp.connectDomains, ['https://a.com']);
    });

    test('surface id, permissions, iframe allow, scope ids', () {
      expect(readSurfaceId('panel-1_x.y'), 'panel-1_x.y');
      expect(readSurfaceId('.bad'), isNull);
      expect(readSurfaceId('a' * 129), isNull);
      final meta = normalizeMcpAppResourceMeta({
        'ui': {'permissions': {'camera': {}, 'unknown': {}, 'clipboardWrite': {}}},
      });
      expect(meta.permissions, ['camera', 'clipboardWrite']);
      expect(buildMcpAppsIframeAllow(meta.permissions), 'camera; clipboard-write');
      expect(buildMcpAppsIframeAllow(const []), '');
      expect(pluginSandboxScopeIdTool('t1'), 'tool:t1');
      expect(pluginSandboxScopeIdSurface('s1'), 'surface:s1');
    });

    test('csp relaxations: only known true keys', () {
      final r = normalizeMcpAppResourceMeta({'zcode/csp': {'unsafeEval': true}});
      expect(r.unsafeEval, isTrue);
      expect(r.wasmUnsafeEval, isFalse);
      final none = normalizeMcpAppResourceMeta({'zcode/csp': {'unsafeEval': false, 'other': true}});
      expect(none.unsafeEval, isFalse);
      expect(none.wasmUnsafeEval, isFalse);
    });
  });

  group('CSP builder', () {
    test('default-deny base, union of domains, relaxations', () {
      final csp = buildMcpAppsCsp(
        const McpWidgetCsp(connectDomains: ['https://a.com']),
        normalizeMcpAppResourceMeta({
          'ui': {'csp': {'connectDomains': ['https://b.com'], 'resourceDomains': ['https://cdn.x']}},
          'zcode/csp': {'wasmUnsafeEval': true},
        }),
      );
        expect(csp, contains("default-src 'none'"));
        expect(csp, contains("script-src 'unsafe-inline' 'wasm-unsafe-eval'"));
        expect(csp, contains('connect-src https://a.com https://b.com'));
        expect(csp, contains('img-src data: blob: https://cdn.x'));
        expect(csp, contains("base-uri 'none'"));
        expect(csp, contains("form-action 'none'"));
    });
  });
}
