import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// Engine banner wiring: session.updated payload.kind context_cleared |
/// history_context carries payload.detail.banner
/// {id, level, code, text:{ar,en}, params, dismissible}.
void main() {
  late StreamController<({String name, Object? payload})> events;
  late StateSessionController c;
  late int pickerOpened;

  setUp(() {
    events = StreamController<({String name, Object? payload})>();
    pickerOpened = 0;
    c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      events: events.stream,
      modelPickerFn: () => pickerOpened++,
    );
  });
  tearDown(() async {
    c.dispose();
    await events.close();
  });

  /// A fresh controller on a fresh event stream (the setUp one already
  /// subscribed to the single-subscription stream).
  Future<void> restart({
    String? Function(String code)? levelText,
    String? Function()? modelLabel,
  }) async {
    c.dispose();
    await events.close();
    events = StreamController<({String name, Object? payload})>();
    c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      events: events.stream,
      modelPickerFn: () => pickerOpened++,
      modelActionLabelFn: modelLabel,
      reasoningLevelTextFn: levelText,
    );
  }

  Map<String, Object?> payload(String kind, Map<String, Object?> banner) =>
      {
        'kind': kind,
        'detail': {'banner': banner},
      };

  test('context_cleared banner renders Arabic text, info kind, icon dismiss', () async {
    events.add((name: 'session.updated', payload: payload('context_cleared', {
      'id': 'b1',
      'level': 'info',
      'code': 'context_cleared',
      'text': {'ar': 'تم مسح السياق', 'en': 'Context cleared'},
      'dismissible': true,
    })));
    await Future<void>.delayed(Duration.zero);
    final banners = c.state.value.banners;
    expect(banners, hasLength(1));
    final b = banners.single;
    expect(b.id, 'b1');
    expect(b.message, 'تم مسح السياق');
    expect(b.isError, isFalse);
    expect(b.dismissible, isTrue);
    expect(b.iconDismiss, isTrue);
  });

  test('params interpolate into the Arabic text', () async {
    events.add((name: 'session.updated', payload: payload('history_context', {
      'id': 'b2',
      'level': 'warning',
      'text': {'ar': 'تم استخدام {percent}%', 'en': '{percent}% used'},
      'params': {'percent': 80},
      'dismissible': false,
    })));
    await Future<void>.delayed(Duration.zero);
    final b = c.state.value.banners.single;
    expect(b.message, 'تم استخدام 80%');
    expect(b.dismissible, isFalse);
    expect(b.isError, isFalse); // only level error maps to destructive
  });

  test('level error maps to the destructive banner kind', () async {
    events.add((name: 'session.updated', payload: payload('context_cleared', {
      'id': 'b3',
      'level': 'error',
      'text': {'ar': 'خطأ', 'en': 'Error'},
      'dismissible': true,
    })));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners.single.isError, isTrue);
  });

  test('malformed payloads are ignored; any kind carrying a banner lands',
      () async {
    // The banner is the signal, not the kind: the engine also reports its
    // model-config error on session.updated, and a kind whitelist dropped it
    // before detail.banner was read.
    events.add((name: 'session.updated', payload: payload('model_config', {
      'id': 'x',
      'level': 'error',
      'code': 'model_config_missing',
      'text': {'ar': 'اختر نموذجا', 'en': 'Choose a model'},
    })));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));
    expect(c.state.value.banners.single.modelConfig, isTrue);

    final before = c.state.value.banners.length;
    events.add((name: 'session.updated', payload: {'kind': 'context_cleared'}));
    events.add((name: 'session.updated', payload: payload('context_cleared', {})));
    events.add((name: 'gen-ui.onStateChanged', payload: const {}));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(before));
  });

  test('a model-config banner offers the picker; other banners do not',
      () async {
    events.add((name: 'session.updated', payload: payload('model_config', {
      'id': 'm1',
      'level': 'error',
      'code': 'model_config_missing',
      'text': {'ar': 'اختر نموذجا', 'en': 'Choose a model'},
      'dismissible': true,
    })));
    await Future<void>.delayed(Duration.zero);
    final b = c.state.value.banners.single;
    expect(b.modelConfig, isTrue);
    expect(b.isError, isTrue);
    // The engine's own text is kept: it is the instruction the user needs.
    expect(b.message, isNotEmpty);
    c.openModelPicker();
    expect(pickerOpened, 1);

    events.add((name: 'session.updated', payload: payload('context_cleared', {
      'id': 'c1',
      'level': 'info',
      'code': 'context_cleared',
      'text': {'ar': 'تم مسح السياق'},
    })));
    await Future<void>.delayed(Duration.zero);
    final other = c.state.value.banners.firstWhere((x) => x.id == 'c1');
    expect(other.modelConfig, isFalse);
  });

  test('model_error + turn.failed collapse into one Choose model banner',
      () async {
    // The engine sends both events for the same failure on the first model
    // step (engine.rs:1257, wire.rs:612-625). One banner, not two.
    const msg = 'Choose a model: the saved model "gpt-5-codex" is not '
        'available for ChatGPT because it is not in the account\'s current '
        'model list. Nothing was sent. Pick a model from the provider\'s '
        'list in the model picker.';
    events.add((name: 'session.updated', payload: {
      'kind': 'model_error',
      'detail': {
        'turnId': 't1',
        'kind': 'config',
        'message': msg,
        'retryable': false,
        'permanent': true,
      },
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));
    expect(c.state.value.banners.single.message, msg);
    expect(c.state.value.banners.single.modelConfig, isTrue);
    expect(c.state.value.banners.single.isError, isTrue);

    events.add((name: 'turn.failed', payload: {
      'error': {
        'type': 'execution_error',
        'message': 'model error (config): $msg',
        'retryable': false,
      },
      'turnPhase': 'awaiting_model_response',
    }));
    await Future<void>.delayed(Duration.zero);
    // Still one banner, and the text is the instruction, not the wrapper.
    expect(c.state.value.banners, hasLength(1));
    expect(c.state.value.banners.single.message, msg);
    expect(c.state.value.banners.single.modelConfig, isTrue);
  });

  test('turn.failed on its own carries the banner; other failures do not',
      () async {
    events.add((name: 'turn.failed', payload: {
      'error': {'type': 'execution_error', 'message': 'upstream 500'},
      'turnPhase': 'awaiting_model_response',
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, isEmpty);

    events.add((name: 'turn.failed', payload: {
      'error': {
        'type': 'execution_error',
        'message': 'model error (config): Choose a model: pick one first.',
      },
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners.single.message, 'Choose a model: pick one first.');
    expect(c.state.value.banners.single.modelConfig, isTrue);
  });

  test('a config error without the Choose a model instruction is left alone',
      () async {
    events.add((name: 'session.updated', payload: {
      'kind': 'model_error',
      'detail': {
        'kind': 'config',
        'message': 'The workspace config file is invalid.',
      },
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, isEmpty);
  });

  test('the model_config banner clears once another model is saved', () async {
    rs.ConversationState withModel(String pid, String mid) => rs.ConversationState(
          status: rs.ConversationStatus.live,
          snapshot: rs.ConversationSnapshot(seq: 1, rest: {
            'settings': {
              'model': {
                'current': {
                  'ref': {'providerId': pid, 'modelId': mid},
                },
              },
            },
          }),
        );

    // The banner arrives while the dead model is the saved one.
    c.update(withModel('openai', 'gpt-5-codex'));
    events.add((name: 'session.updated', payload: {
      'kind': 'model_error',
      'detail': {'kind': 'config', 'message': 'Choose a model: pick one.'},
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));

    // The same model re-saved (a rebuild, not a pick) keeps it.
    c.update(withModel('openai', 'gpt-5-codex'));
    expect(c.state.value.banners, hasLength(1));

    // A pick: gone.
    c.update(withModel('openai', 'gpt-5'));
    expect(c.state.value.banners, isEmpty);
  });

  test('a banner that arrives before settings load survives the first snapshot',
      () async {
    // Session start: the error can land before the settings snapshot. The
    // first snapshot only records the baseline; it must not clear the banner
    // it could not compare against.
    events.add((name: 'session.updated', payload: {
      'kind': 'model_error',
      'detail': {'kind': 'config', 'message': 'Choose a model: pick one.'},
    }));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));

    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(seq: 1, rest: {
        'settings': {
          'model': {
            'current': {
              'ref': {'providerId': 'openai', 'modelId': 'gpt-5-codex'},
            },
          },
        },
      }),
    ));
    expect(c.state.value.banners, hasLength(1));

    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(seq: 2, rest: {
        'settings': {
          'model': {
            'current': {
              'ref': {'providerId': 'openai', 'modelId': 'gpt-5'},
            },
          },
        },
      }),
    ));
    expect(c.state.value.banners, isEmpty);
  });

  test('dismissBanner removes the engine banner; banners survive rebuilds', () async {
    events.add((name: 'session.updated', payload: payload('context_cleared', {
      'id': 'b4',
      'level': 'info',
      'text': {'ar': 'تم مسح السياق'},
      'dismissible': true,
    })));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));
    // A conversation-state rebuild keeps the engine banner.
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(seq: 1, rest: const {}),
    ));
    expect(c.state.value.banners, hasLength(1));
    c.dismissBanner('b4');
    expect(c.state.value.banners, isEmpty);
    // Dismissal persists across further rebuilds.
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: rs.ConversationSnapshot(seq: 2, rest: const {}),
    ));
    expect(c.state.value.banners, isEmpty);
    // Dismissing an unknown id is a no-op.
    c.dismissBanner('nope');
  });

  test('reconnect delegates to the transport retry hook', () async {
    var calls = 0;
    final cc = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      reconnectFn: () async {
        calls++;
      },
    );
    await cc.reconnect();
    expect(calls, 1);
    cc.dispose();
    // Without a hook (fixtures/tests) reconnect is a safe no-op.
    final bare = StateSessionController(
        sessionId: 's1', loadOlderFn: () async {}, stopFn: () async {});
    await bare.reconnect();
    bare.dispose();
  });

  test('a reasoning-level rejection becomes a localized banner, not raw engine text',
      () async {
    await restart(
      levelText: (code) => code == 'reasoning-level-not-supported'
          ? 'NOT-SUPPORTED'
          : 'MISSING',
      modelLabel: () => 'Choose model',
    );
    events.add((
      name: 'session.updated',
      payload: {
        'kind': 'model_error',
        // The real shape: the code rides in detail.kind, the message is plain
        // English and carries no code (engine.rs:1486 -> wire.rs:623-625).
        'detail': {
          'kind': 'reasoning-level-missing',
          'message':
              "stub-levels-multi requires a reasoning level (allowed: low, medium, high); pick one in the model settings",
          'retryable': false,
          'permanent': true,
        },
      }
    ));
    await Future<void>.delayed(Duration.zero);
    final b = c.state.value.banners.single;
    expect(b.id, 'model_reasoning_level');
    expect(b.message, 'MISSING');
    expect(b.isError, isTrue);
    // The action opens the model editor, same affordance as a config failure.
    expect(b.modelConfig, isTrue);
    expect(b.modelActionLabel, 'Choose model');
    c.dismissBanner('model_reasoning_level');
  });

  test('the same failure arriving on turn.failed collapses into one banner', () async {
    await restart(levelText: (code) => 'MISSING');
    events.add((
      name: 'session.updated',
      payload: {
        'kind': 'model_error',
        'detail': {
          'kind': 'reasoning-level-missing',
          'message':
              "stub-levels-multi requires a reasoning level (allowed: low, medium, high); pick one in the model settings",
        },
      }
    ));
    await Future<void>.delayed(Duration.zero);
    events.add((
      name: 'turn.failed',
      // wire.rs:613 rebuilds turn.failed without a code: the message is the
      // only place the code can appear on that path.
      payload: {
        'error': {
          'message': 'model error (reasoning-level-missing): '
              'stub-levels-multi requires a reasoning level',
        },
      }
    ));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners, hasLength(1));
    expect(c.state.value.banners.single.id, 'model_reasoning_level');
    c.dismissBanner('model_reasoning_level');
  });

  test('reasoning-level-not-supported picks its own copy', () async {
    await restart(
      levelText: (code) => code == 'reasoning-level-not-supported'
          ? 'NOT-SUPPORTED'
          : 'MISSING',
    );
    events.add((
      name: 'turn.failed',
      payload: {
        'error': {
          'message': 'model error (reasoning-level-not-supported): '
              'stub-levels-multi takes no reasoning level',
        },
      }
    ));
    await Future<void>.delayed(Duration.zero);
    expect(c.state.value.banners.single.message, 'NOT-SUPPORTED');
    c.dismissBanner('model_reasoning_level');
  });
}
