import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/model_switch.dart';

void main() {
  test('modelState maps active/pending/switchSeq/running', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/session/modelState') {
        return {
          'active': 'gpt-5',
          'pending': 'claude-opus',
          'switchSeq': 3,
          'running': true,
        };
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    final prov = modelSwitchProvider('s1');
    c.read(prov);
    for (var i = 0; i < 5; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    final s = c.read(prov);
    expect(s.active, 'gpt-5');
    expect(s.pending, 'claude-opus');
    expect(s.switchSeq, 3);
    expect(s.running, isTrue);
  });

  test('setModel sends propagate choice and shows pending', () async {
    Map<String, dynamic>? sent;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/session/modelState') {
        return {'active': 'gpt-5', 'switchSeq': 0};
      }
      if (m == 'host/session/setModel') {
        sent = p;
        return {
          'session': {'model': 'gpt-5'},
          'modelSwitch': {'pending': 'claude-opus', 'switchSeq': 1},
        };
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    final prov = modelSwitchProvider('s1');
    c.read(prov);
    await Future<void>.delayed(Duration.zero);
    final ok = await c
        .read(prov.notifier)
        .switchModel('openai', 'claude-opus', propagate: true);
    expect(ok, isTrue);
    expect(sent!['propagateToSubagents'], isTrue);
    expect(sent!['providerId'], 'openai');
    expect(sent!['modelId'], 'claude-opus');
    expect(c.read(prov).pending, 'claude-opus');
    expect(c.read(prov).active, 'gpt-5'); // pending vs active
    expect(c.read(prov).busy, isFalse);
  });

  test('cancelPending calls cancelModelSwitch and refreshes', () async {
    var cancelled = false;
    var pending = 'claude-opus';
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/session/modelState') {
        return {'active': 'gpt-5', 'pending': pending, 'switchSeq': 1};
      }
      if (m == 'host/session/cancelModelSwitch') {
        cancelled = true;
        pending = '';
      }
      return null;
    }

    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => rpc)]);
    addTearDown(c.dispose);
    final prov = modelSwitchProvider('s1');
    c.read(prov);
    for (var i = 0; i < 5; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    expect(c.read(prov).pending, 'claude-opus');
    await c.read(prov.notifier).cancelPending();
    expect(cancelled, isTrue);
    expect(c.read(prov).pending, anyOf(isNull, isEmpty));
  });
}
