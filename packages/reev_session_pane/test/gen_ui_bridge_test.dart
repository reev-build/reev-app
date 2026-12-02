// Bridge host tests: handshake, size clamp, state save, follow-up and
// open-link gesture/confirm rules, presentation, method allowlist.
import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/gen_ui_bridge.dart';
import 'package:reev_session_pane/src/logic/gen_ui_contract.dart';

class _Delegate implements GenUiBridgeDelegate {
  bool gesture = false;
  bool canSend = true;
  String? confirmedPrompt;
  bool confirmLink = true;
  final sent = <String>[];
  final states = <GenUiWidgetState>[];
  final opened = <String>[];
  final followUps = <(String, String?)>[];

  @override
  String get theme => 'dark';
  @override
  Map<String, String> get styleVariables => {'--gen-ui-primary': '#fff'};
  @override
  Object? get storedState => null;
  @override
  Future<void> saveState(GenUiWidgetState state) async => states.add(state);
  @override
  bool get canSendFollowUp => canSend;
  @override
  Future<void> sendFollowUp(String prompt, String? title) async =>
      followUps.add((prompt, title));
  @override
  Future<void> openExternal(String url) async => opened.add(url);
  @override
  Future<String?> confirmFollowUp(String prompt) async => confirmedPrompt;
  @override
  Future<bool> confirmOpenLink(String url) async => confirmLink;
  @override
  bool consumeUserGesture() {
    final g = gesture;
    gesture = false;
    return g;
  }
}

class _Rig {
  _Rig() {
    host = GenUiBridgeHost(
      delegate: delegate,
      send: sent.add,
      handshakeTimeout: const Duration(milliseconds: 50),
    );
  }
  final delegate = _Delegate();
  final sent = <String>[];
  late final GenUiBridgeHost host;

  List<Map<String, Object?>> get out =>
      sent.map((m) => jsonDecode(m) as Map<String, Object?>).toList();

  Future<void> ready() async {
    await host.handleGuestMessage(
        jsonEncode({'jsonrpc': '2.0', 'id': 1, 'method': 'ui/initialize'}));
    await host.handleGuestMessage(jsonEncode(
        {'jsonrpc': '2.0', 'method': 'ui/notifications/initialized'}));
  }

  Map<String, Object?>? resultFor(int id) => out
      .where((m) => m['id'] == id && m.containsKey('result'))
      .map((m) => m['result'] as Map<String, Object?>)
      .lastOrNull;
  Map<String, Object?>? errorFor(int id) =>
      out.where((m) => m['id'] == id && m.containsKey('error')).lastOrNull;
}

void main() {
  test('handshake: initialize returns context, initialized marks ready', () async {
    final rig = _Rig();
    await rig.ready();
    expect(rig.host.snapshot.phase, GenUiPhase.ready);
    final init = rig.resultFor(1)!;
    final context = init['hostContext'] as Map;
    expect(context['theme'], 'dark');
    expect(context[genUiStyleContextKey], {'--gen-ui-primary': '#fff'});
    // ready pushes host context again
    expect(
        rig.out.any((m) => m['method'] == 'ui/notifications/host-context-changed'),
        isTrue);
    rig.host.dispose();
  });

  test('handshake timeout fails the page', () async {
    final rig = _Rig();
    await Future<void>.delayed(const Duration(milliseconds: 80));
    expect(rig.host.snapshot.phase, GenUiPhase.error);
    expect(rig.host.snapshot.error, contains('handshake'));
    rig.host.dispose();
  });

  test('size changes clamp to 0..10000', () async {
    final rig = _Rig();
    await rig.ready();
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'method': 'ui/notifications/size-changed',
      'params': {'height': 420.4}
    }));
    expect(rig.host.snapshot.height, 421);
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'method': 'ui/notifications/size-changed',
      'params': {'height': 99999}
    }));
    expect(rig.host.snapshot.height, 10000);
    rig.host.dispose();
  });

  test('state: validated and stored, unknown keys and oversize rejected', () async {
    final rig = _Rig();
    await rig.ready();
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 2,
      'method': genUiStateMethod,
      'params': {
        'state': {
          'modelContent': {'tab': 1}
        }
      }
    }));
    expect(rig.delegate.states.single.modelContent, {'tab': 1});
    expect(rig.resultFor(2), isNotNull);
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 3,
      'method': genUiStateMethod,
      'params': {
        'state': {'imageIds': ['x']}
      }
    }));
    expect(rig.errorFor(3), isNotNull);
    expect(rig.delegate.states.length, 1);
    rig.host.dispose();
  });

  test('follow-up with a fresh gesture sends without the confirm sheet', () async {
    final rig = _Rig();
    await rig.ready();
    rig.delegate.gesture = true;
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 4,
      'method': genUiFollowUpMethod,
      'params': {'prompt': 'make it blue', 'title': 'Chart'}
    }));
    expect(rig.delegate.followUps.single, ('make it blue', 'Chart'));
    expect(rig.resultFor(4), isNotNull);
    rig.host.dispose();
  });

  test('follow-up without a gesture goes through the confirm sheet', () async {
    final rig = _Rig();
    await rig.ready();
    rig.delegate.confirmedPrompt = '  edited prompt  ';
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 5,
      'method': genUiFollowUpMethod,
      'params': {'prompt': 'original'}
    }));
    expect(rig.delegate.followUps.single, ('edited prompt', null));
    rig.host.dispose();
  });

  test('follow-up cancelled in the sheet errors and sends nothing', () async {
    final rig = _Rig();
    await rig.ready();
    rig.delegate.confirmedPrompt = null;
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 6,
      'method': genUiFollowUpMethod,
      'params': {'prompt': 'original'}
    }));
    expect(rig.delegate.followUps, isEmpty);
    expect(rig.errorFor(6), isNotNull);
    rig.host.dispose();
  });

  test('follow-up refused on a read-only binding', () async {
    final rig = _Rig();
    await rig.ready();
    rig.delegate.canSend = false;
    rig.delegate.gesture = true;
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 7,
      'method': genUiFollowUpMethod,
      'params': {'prompt': 'x'}
    }));
    expect(rig.errorFor(7), isNotNull);
    expect(rig.delegate.followUps, isEmpty);
    rig.host.dispose();
  });

  test('open-link: http(s) only, gesture plus confirm sheet', () async {
    final rig = _Rig();
    await rig.ready();
    rig.delegate.gesture = true;
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 8,
      'method': 'ui/open-link',
      'params': {'url': 'https://example.com/chart'}
    }));
    expect(rig.delegate.opened.single, 'https://example.com/chart');
    // javascript: refused
    rig.delegate.gesture = true;
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 9,
      'method': 'ui/open-link',
      'params': {'url': 'javascript:alert(1)'}
    }));
    expect(rig.errorFor(9), isNotNull);
    // no gesture: refused (id 9 threw at URL validation before consuming)
    rig.delegate.gesture = false;
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 10,
      'method': 'ui/open-link',
      'params': {'url': 'https://example.com'}
    }));
    expect(rig.errorFor(10), isNotNull);
    // gesture but declined in the sheet: refused
    rig.delegate.gesture = true;
    rig.delegate.confirmLink = false;
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 11,
      'method': 'ui/open-link',
      'params': {'url': 'https://example.com'}
    }));
    expect(rig.errorFor(11), isNotNull);
    expect(rig.delegate.opened.length, 1);
    rig.host.dispose();
  });

  test('presentation updates hovered and bumps the escape sequence', () async {
    final rig = _Rig();
    await rig.ready();
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 12,
      'method': genUiPresentationMethod,
      'params': {'hovered': true, 'escape': true}
    }));
    expect(rig.host.snapshot.hovered, isTrue);
    expect(rig.host.snapshot.escapeSequence, 1);
    expect(rig.resultFor(12), isNotNull);
    rig.host.dispose();
  });

  test('methods outside the allowlist are refused', () async {
    final rig = _Rig();
    await rig.ready();
    await rig.host.handleGuestMessage(jsonEncode({
      'jsonrpc': '2.0',
      'id': 13,
      'method': 'zcode/gen-ui/tweak',
      'params': {}
    }));
    expect(rig.errorFor(13), isNotNull);
    await rig.host.handleGuestMessage(jsonEncode(
        {'jsonrpc': '2.0', 'id': 14, 'method': 'tools/call', 'params': {}}));
    expect(rig.errorFor(14), isNotNull);
    rig.host.dispose();
  });

  test('guests cannot drive the page after dispose', () async {
    final rig = _Rig();
    await rig.ready();
    rig.host.dispose();
    final before = rig.sent.length;
    await rig.host.handleGuestMessage(jsonEncode(
        {'jsonrpc': '2.0', 'id': 15, 'method': 'ui/initialize'}));
    expect(rig.sent.length, before);
  });
}
