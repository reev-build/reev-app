import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

/// Round-trip preservation tests (standing rule: a form must never drop a
/// field it does not edit). Each test loads a config carrying fields the UI
/// does not show, runs it through the form value mapping, and asserts the
/// hidden fields survive the save.
void main() {
  group('MCP form round-trip (reference mcpSettingsShared.ts)', () {
    test('unknown keys, headers, oauth and timeoutMs survive a save', () {
      final config = <String, Object?>{
        'type': 'http',
        'url': 'https://mcp.example.com/mcp',
        'headers': {'Authorization': 'Bearer x'},
        'oauth': {'clientId': 'abc'},
        'timeoutMs': 45000,
        'protocolVersion': '2026-07-28',
        'x-custom': {'keep': true},
        'note': 'do not drop',
      };
      final v = mcpFormFromConfig('docs', config);
      // The form preloads from the raw config (serverToForm semantics).
      expect(v.timeoutMs, '45000');
      expect(v.protocol, '2026-07-28');
      expect(v.headers, contains('Authorization'));
      final out = mcpFormConfig(v);
      expect(out['x-custom'], {'keep': true});
      expect(out['note'], 'do not drop');
      expect(out['headers'], {'Authorization': 'Bearer x'});
      expect(out['oauth'], {'clientId': 'abc'});
      expect(out['timeoutMs'], 45000);
      expect(out['protocolVersion'], '2026-07-28');
      expect(out['url'], 'https://mcp.example.com/mcp');
      expect(out['type'], 'http');
    });

    test('stdio round-trip keeps env and unknown keys', () {
      final config = <String, Object?>{
        'command': 'npx',
        'args': ['-y', 'server'],
        'env': {'API_KEY': 'k'},
        'x-hidden': 42,
      };
      final v = mcpFormFromConfig('github', config);
      expect(v.type, 'stdio');
      expect(v.env, contains('API_KEY'));
      final out = mcpFormConfig(v);
      expect(out['env'], {'API_KEY': 'k'});
      expect(out['x-hidden'], 42);
      expect(out['command'], 'npx');
    });

    test('legacy timeout alias is read and never written back', () {
      final v = mcpFormFromConfig('s', {
        'command': 'npx',
        'timeout': '30000',
      });
      expect(v.timeoutMs, '30000');
      final out = mcpFormConfig(v);
      expect(out.containsKey('timeout'), isFalse);
      expect(out['timeoutMs'], 30000);
    });

    test('editing one field keeps every hidden field', () {
      final v = mcpFormFromConfig('s', {
        'command': 'old-cmd',
        'note': 'keep',
        'x-extra': [1, 2],
      });
      v.command = 'new-cmd';
      final out = mcpFormConfig(v);
      expect(out['command'], 'new-cmd');
      expect(out['note'], 'keep');
      expect(out['x-extra'], [1, 2]);
    });

    test('invalid JSON in env/headers is rejected before save', () {
      expect(mcpJsonFieldValid('{not json'), isFalse);
      expect(mcpJsonFieldValid('[1,2]'), isFalse); // must be an object
      expect(mcpJsonFieldValid('{"a":1}'), isTrue);
      expect(mcpJsonFieldValid(''), isTrue);
    });
  });

  group('hook round-trip (hub hooks channel)', () {
    test('hookItemToHub preserves unknown raw keys and boolean shell', () {
      final row = <String, Object?>{
        'event': 'PostToolUse',
        'matcher': 'Bash',
        'type': 'command',
        'command': 'echo hi',
        // Legacy boolean shell form: the form edits only the string form,
        // so the bool must round-trip untouched.
        'shell': true,
        'async': true,
        'timeout': 30,
        'x-experimental': {'a': 1},
      };
      final h = hookItemFromHub(row);
      final out = hookItemToHub(h);
      expect(out['x-experimental'], {'a': 1});
      expect(out['shell'], true);
      expect(out['async'], true);
      expect(out['timeout'], 30);
      expect(out['matcher'], 'Bash');
    });

    test('edited fields overlay the raw row', () {
      final h = hookItemFromHub({
        'event': 'Stop',
        'command': 'a',
        'keep': 1,
      });
      final edited = h.copyWith(command: 'b');
      final out = hookItemToHub(edited);
      expect(out['command'], 'b');
      expect(out['keep'], 1);
    });

    test('a process hook drops command-only keys, keeps the rest', () {
      final h = hookItemFromHub({
        'event': 'PreToolUse',
        'type': 'command',
        'command': 'run.sh',
        'shell': '/bin/zsh',
        'async': true,
        'keep': 'yes',
      });
      final out = hookItemToHub(h.copyWith(type: 'process', args: ['run.sh']));
      expect(out['type'], 'process');
      expect(out['args'], ['run.sh']);
      expect(out.containsKey('shell'), isFalse);
      expect(out.containsKey('async'), isFalse);
      expect(out['keep'], 'yes');
    });

    test('hook event list is exactly the reference list', () {
      // SessionEnd and Notification do not exist in the reference;
      // PermissionRequest and PostToolUseFailure do (HookForm.tsx).
      expect(settingsHookEvents, [
        'SessionStart',
        'UserPromptSubmit',
        'PreToolUse',
        'PermissionRequest',
        'PostToolUse',
        'PostToolUseFailure',
        'Stop',
      ]);
    });
  });

  group('command mapper round-trip', () {
    test('prompt, argumentHint, filePath and enabled survive listAll', () {
      final item = commandItemFromHub({
        'name': 'review',
        'description': 'Review code',
        'argumentHint': '[file]',
        'prompt': 'Review this file',
        'filePath': '/home/u/.zcode/commands/review.md',
        'scope': 'user',
        'enabled': false,
      });
      expect(item.prompt, 'Review this file');
      expect(item.argumentHint, '[file]');
      expect(item.filePath, '/home/u/.zcode/commands/review.md');
      expect(item.enabled, isFalse);
      expect(item.editable, isTrue);
    });

    test('agents-source and plugin commands are not editable', () {
      final agents = commandItemFromHub({
        'name': 'a',
        'scope': 'user',
        'source': 'agents',
      });
      expect(agents.editable, isFalse);
      final plugin = commandItemFromHub({
        'name': 'p',
        'scope': 'plugin',
        'plugin': 'zcode-tools',
      });
      expect(plugin.editable, isFalse);
      expect(plugin.pluginName, 'zcode-tools');
    });
  });
}
