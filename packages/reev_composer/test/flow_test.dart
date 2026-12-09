import 'dart:async';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import 'fakes.dart';

const ws = WorkspaceKey('/w');
const scope = ComposerScope('ns', 'host', 'p');

class Env {
  Env({String? session = 's1', ConversationSnapshot? snap, List<Override> extra = const []})
      : key = ComposerKey(ws, scope, session) {
    c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(t),
      composerPortProvider.overrideWithValue(port),
      clockProvider.overrideWithValue(clock),
      ...extra,
    ]);
    c.listen(composerFlowProvider(key), (_, _) {});
    if (session != null) {
      c.listen(conversationProvider(session), (_, _) {});
    }
    this.snap = snap ?? snapshotWith();
  }
  final clock = FakeClock();
  final t = FakeTransport();
  final port = FakePort();
  late final ProviderContainer c;
  final ComposerKey key;
  late final ConversationSnapshot snap;
  ComposerFlow get flow => c.read(composerFlowProvider(key).notifier);
  ComposerDraft get draft => c.read(composerDraftProvider(scope));
  ComposerDraftNotifier get draftN => c.read(composerDraftProvider(scope).notifier);
  Future<void> live() async {
    await pump();
    await pump();
    t.onFrame!('sub1', ConversationFrame.snapshot(snap, toSeq: 1));
    await pump();
    clock.flushFrames();
    await pump();
  }

  List<OptimisticCommand> get overlay {
    clock.flushFrames();
    return c.read(conversationProvider(key.sessionId!)).optimisticCommands;
  }
}

/// A session whose saved model is levelled: `available` carries the levels,
/// `thoughtLevel.current` the level the user saved, when there is one.
ConversationSnapshot levelled({String? thought}) => ConversationSnapshot(
      seq: 1,
      rest: {
        'control': {'canStop': false},
        'inputRouting': {'mode': 'startNow'},
        'settings': {
          'model': {
            'current': {
              'ref': {'providerId': 'zai', 'modelId': 'glm'},
            },
            'available': [
              {
                'ref': {'providerId': 'zai', 'modelId': 'glm'},
                'label': 'GLM-4.6',
                'reasoning': {
                  'levels': [
                    {'value': 'low', 'label': 'Low'},
                    {'value': 'high', 'label': 'High'},
                  ],
                },
              },
            ],
          },
          if (thought != null) 'thoughtLevel': {'current': thought},
        },
      },
    );

void main() {
  test('settled run: the composer reads idle, not a running turn', () async {
    // A turn that died with the previous process leaves control.canStop true.
    // The pane settles it; the composer must settle with it, or it keeps the
    // Stop button and the follow-up queue hint (device render, d230b).
    final live = Env(snap: snapshotWith(canStop: true, mode: 'enqueue'));
    await live.live();
    expect(live.flow.showStop, isTrue, reason: 'control for the settled case');

    final settled = Env(
      snap: snapshotWith(canStop: true, mode: 'enqueue'),
      extra: [runSettledProvider.overrideWith((ref) => (_) => true)],
    );
    await settled.live();
    expect(settled.flow.session.canStop, isFalse);
    expect(settled.flow.showStop, isFalse);
    expect(settled.flow.session.routingMode, 'startNow');
    settled.draftN.setText('next question');
    expect(settled.flow.canSend, isTrue);
  });

  test('submit carries the requested delivery to the port: guide mid-turn, startNow idle', () async {
    // The far end of the steering chain: the SendTextRequest the port
    // receives must carry the delivery the composer picked for the turn
    // state (view.dart: guide whenever a live turn is running, startNow
    // otherwise). Asserting on the request, not on submit's arguments: the
    // chain was already wired end to end and one link was missing, so an
    // argument-level test passes while the bug is live.
    final running = Env(snap: snapshotWith(canStop: true, mode: 'enqueue'));
    await running.live();
    expect(running.flow.session.canStop, isTrue, reason: 'live turn');
    running.draftN.setText('steer this turn');
    final steer = await running.flow.submit(
        delivery: running.flow.session.canStop ? Delivery.guide : Delivery.startNow);
    expect(steer, SubmitResult.sent);
    expect(running.port.sent, hasLength(1));
    expect(running.port.sent.single.delivery, Delivery.guide);

    final idle = Env();
    await idle.live();
    expect(idle.flow.session.canStop, isFalse, reason: 'no turn');
    idle.draftN.setText('fresh turn');
    final fresh = await idle.flow.submit(
        delivery: idle.flow.session.canStop ? Delivery.guide : Delivery.startNow);
    expect(fresh, SubmitResult.sent);
    expect(idle.port.sent, hasLength(1));
    expect(idle.port.sent.single.delivery, Delivery.startNow);
  });

  test('send keeps the draft visible until the ACK, then clears; marks pending', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('hello');
    final gate = e.port.gate = Completer<SendResult>();
    final f = e.flow.submit();
    await pump();
    expect(e.draft.text, 'hello'); // old app: text stays while sending
    expect(e.overlay.single.type, 'sendText');
    expect(e.c.read(composerFlowProvider(e.key)).submitting, isTrue);
    expect(e.flow.canSend, isFalse); // no double submit
    gate.complete(const SendResult(SendOutcome.accepted));
    expect(await f, SubmitResult.sent);
    expect(e.draft.text, '');
    expect(e.port.sent.single.text, 'hello');
    expect(e.port.sent.single.commandId, 'cmd-1');
    expect(e.c.read(composerFlowProvider(e.key)).submitting, isFalse);
  });

  test('a quoted passage rides the same request as the text', () async {
    final e = Env();
    await e.live();
    e.draftN.update((d) => d.copyWith(text: 'why did it fail?'));
    e.flow.addQuote(const ComposerQuote(
        id: 'q1', text: 'the refresh token was stale'));
    await e.flow.submit();

    // One request, so the text and the block cannot drift apart.
    expect(e.port.sent, hasLength(1));
    expect(
      e.port.sent.single.text,
      'why did it fail?\n\n# userselect:\n```userselect\n'
      '[{"text":"the refresh token was stale"}]\n```',
    );
  });

  test('a quote removed before the send leaves no block on the wire', () async {
    final e = Env();
    await e.live();
    e.draftN.update((d) => d.copyWith(text: 'why did it fail?'));
    e.flow.addQuote(const ComposerQuote(
        id: 'q1', text: 'the refresh token was stale'));
    e.flow.removeQuote('q1');
    await e.flow.submit();

    expect(e.port.sent.single.text, 'why did it fail?');
    expect(e.port.sent.single.text, isNot(contains('userselect')));
  });

  test('an accepted send clears the quotes with the draft', () async {
    final e = Env();
    await e.live();
    e.draftN.update((d) => d.copyWith(text: 'why did it fail?'));
    e.flow.addQuote(const ComposerQuote(
        id: 'q1', text: 'the refresh token was stale'));
    await e.flow.submit();

    expect(e.flow.quotes, isEmpty,
        reason: 'a quote left behind would ride the next message');
  });

  test('a plan picked on a draft reaches the wire as build plus planEnabled', () async {
    final e = Env();
    await e.live();
    e.draftN.update((d) => d.copyWith(text: 'refactor the parser', mode: 'plan'));
    await e.flow.submit();
    await pump();
    final r = e.port.sent.single;
    // The reference freezes the composer's mode at submit and maps plan to
    // build on the way out, carrying Plan as its own flag
    // (composerSubmissionConfig.ts:36-39 @82a618d4).
    expect(r.mode, 'build', reason: 'plan travels as the build mode');
    expect(r.planEnabled, isTrue, reason: 'Plan is a flag beside the mode, not a mode of its own');
  });

  test('a mode picked on a draft with no revision still reaches the wire', () async {
    // The session has no revision yet, so a mode switch cannot be committed
    // against it; the request is the only carrier the pick has.
    final e = Env(snap: snapshotWith());
    await e.live();
    expect(e.c.read(conversationProvider('s1')).snapshot?.revision, isNull);
    e.draftN.update((d) => d.copyWith(text: 'fix the header', mode: 'edit'));
    await e.flow.submit();
    await pump();
    expect(e.port.sent.single.mode, 'edit');
    expect(e.port.sent.single.planEnabled, isNull,
        reason: 'a flag the user never set is not sent as false');
  });

  test('clientAction from the ACK is surfaced and cleared (delta-39)', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('/review');
    e.port.result = const SendResult(SendOutcome.accepted,
        clientAction: {'type': 'openReview', 'sessionId': 's1'});
    expect(await e.flow.submit(), SubmitResult.sent);
    final st = e.c.read(composerFlowProvider(e.key));
    expect(st.clientAction, {'type': 'openReview', 'sessionId': 's1'});
    expect(st.submitting, isFalse);
    e.flow.clearClientAction();
    expect(e.c.read(composerFlowProvider(e.key)).clientAction, isNull);
  });

  test('blocked restores the draft and settles the overlay', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('keep me');
    e.port.result = const SendResult(SendOutcome.blocked);
    expect(await e.flow.submit(), SubmitResult.failed);
    expect(e.draft.text, 'keep me');
    expect(e.overlay, isEmpty);
    expect(e.c.read(composerFlowProvider(e.key)).error, 'blocked');
  });

  test('restore never overwrites text typed while the send was in flight', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('first');
    final gate = e.port.gate = Completer<SendResult>();
    final f = e.flow.submit();
    await pump();
    e.draftN.setText('second');
    gate.complete(const SendResult(SendOutcome.blocked));
    await f;
    expect(e.draft.text, 'second');
  });

  test('transport failure restores text, settles overlay, never replays', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('lost ack');
    e.port.sendError = StateError('socket');
    expect(await e.flow.submit(), SubmitResult.failed);
    expect(e.port.sent.length, 1);
    expect(e.draft.text, 'lost ack');
    expect(e.overlay, isEmpty);
    expect(e.c.read(composerFlowProvider(e.key)).error, 'transport');
  });

  test('a send the hub never ACKs gives the composer back', () async {
    // Released build 0870a882, Ahmed: the composer stops sending after the
    // first message and stays dead while the turn retries the provider
    // ("Retrying 6 of 10 - HTTP 503"). submitting gates canSend, and the only
    // exits from it were one of the ACK outcomes or a throw, so an unanswered
    // command left the send button spinning for the life of the screen.
    final previous = ComposerFlow.ackTimeout;
    ComposerFlow.ackTimeout = const Duration(milliseconds: 50);
    addTearDown(() => ComposerFlow.ackTimeout = previous);
    final e = Env();
    await e.live();
    e.draftN.setText('never acked');
    e.port.gate = Completer<SendResult>(); // the hub never answers this one
    unawaited(e.flow.submit());
    await Future<void>.delayed(const Duration(milliseconds: 200));
    final st = e.c.read(composerFlowProvider(e.key));
    expect(st.submitting, isFalse,
        reason: 'the send button must not spin forever');
    expect(st.error, 'connection');
    expect(e.draft.text, 'never acked',
        reason: 'nothing was confirmed, so the text comes back');
    expect(e.flow.canSend, isTrue,
        reason: 'the composer must take another send');
  });

  test('an ACK lost behind a provider retry settles on the projection', () async {
    // The reference's shape (ConversationComposer.tsx:1930-1950 @82a618d4): a lost ACK is
    // not a lost message. The hub is inside a provider retry loop and never
    // answers the command, but the row the send produced is in the transcript,
    // so the send is done - draft cleared, nothing put back, button live.
    final previous = ComposerFlow.ackTimeout;
    ComposerFlow.ackTimeout = const Duration(seconds: 5);
    addTearDown(() => ComposerFlow.ackTimeout = previous);
    final e = Env();
    await e.live();
    e.draftN.setText('settled by the row');
    e.port.gate = Completer<SendResult>(); // the ACK never comes
    final f = e.flow.submit();
    await pump();
    expect(e.c.read(composerFlowProvider(e.key)).submitting, isTrue);
    // The engine's own row lands: no command id on it, the text we sent.
    e.t.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 2,
                rows: RowsWindow(window: [
                  {
                    'rowId': 7,
                    'kind': 'userInput',
                    'origin': 'realUser',
                    'text': 'settled by the row',
                    'turnId': 't1',
                  },
                ], totalCount: 1, firstRowId: 7),
                rest: {
                  'revision': 10,
                  'control': {'canStop': true},
                  'inputRouting': {'mode': 'startNow'},
                }),
            toSeq: 2));
    e.clock.flushFrames();
    await pump();
    expect(await f, SubmitResult.sent);
    expect(e.draft.text, '', reason: 'an admitted send is never put back');
    expect(e.c.read(composerFlowProvider(e.key)).submitting, isFalse);
    e.draftN.setText('the next message');
    expect(e.flow.canSend, isTrue,
        reason: 'the composer takes the next message');
  });

  test('a row carrying our command id settles the send, whatever its text',
      () async {
    // The bridge stamps the admitted commandId onto the userInput row as
    // sourceCommandId (backend/crates/reev-protocol/src/v4_bridge.rs:118-121,
    // :469), so the id is the proof - not the text. An engine that rewrites the
    // text (trim, strip) must not make the composer call an admitted send lost
    // and hand the words back.
    final previous = ComposerFlow.ackTimeout;
    ComposerFlow.ackTimeout = const Duration(seconds: 5);
    addTearDown(() => ComposerFlow.ackTimeout = previous);
    final e = Env();
    await e.live();
    e.draftN.setText('settle by id');
    e.port.gate = Completer<SendResult>(); // the ACK never comes
    final f = e.flow.submit();
    await pump();
    expect(e.c.read(composerFlowProvider(e.key)).submitting, isTrue);
    e.t.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 2,
                rows: RowsWindow(window: [
                  {
                    'rowId': 9,
                    'kind': 'userInput',
                    'origin': 'realUser',
                    'sourceCommandId': 'cmd-1',
                    // Deliberately not the text we sent: only the id can match.
                    'text': 'settle by id (rewritten by the engine)',
                    'turnId': 't1',
                  },
                ], totalCount: 1, firstRowId: 9),
                rest: {
                  'revision': 11,
                  'control': {'canStop': true},
                  'inputRouting': {'mode': 'startNow'},
                }),
            toSeq: 2));
    e.clock.flushFrames();
    await pump();
    expect(await f, SubmitResult.sent,
        reason: 'the command id proves the row is ours');
    expect(e.draft.text, '', reason: 'an admitted send is never put back');
  });

  test('a flow disposed mid-send leaves no bound behind', () async {
    // The app suite caught this first: home_shot_test's 360x800 sending shot
    // failed with "A Timer is still pending even after the widget tree was
    // disposed", because the send's last-resort bound outlived the composer.
    // Owning the timer means dispose cancels it; this counts what is armed.
    final e = Env();
    await e.live();
    expect(ComposerFlow.liveBounds, 0);
    e.draftN.setText('mid flight');
    e.port.gate = Completer<SendResult>(); // this send never settles
    unawaited(e.flow.submit());
    await pump();
    expect(ComposerFlow.liveBounds, 1,
        reason: 'the bound is armed while the send is out');
    e.c.dispose(); // the composer goes away with the send unanswered
    expect(ComposerFlow.liveBounds, 0,
        reason: 'disposing the flow must cancel the bound');
  });

  test('the first send of a fresh session leaves the composer idle', () async {
    // Ahmed's sequence on 40f26816: first message in a fresh session, send,
    // turn finishes, composer unusable. The state machine is the first thing
    // to rule out - if submitting survived the send, the send button would
    // draw the spinner instead of the arrow and canSend would stay false for
    // the life of the screen.
    final e = Env(session: null); // draft task: the send creates the session
    e.draftN.setText('first message');
    expect(await e.flow.submit(), SubmitResult.sent);
    final st = e.c.read(composerFlowProvider(e.key));
    expect(st.submitting, isFalse, reason: 'the composer is idle again');
    expect(e.draft.text, '', reason: 'the accepted send clears the draft');
    expect(ComposerFlow.liveBounds, 0,
        reason: 'a settled send leaves no bound armed');
    e.draftN.setText('second message');
    expect(e.flow.canSend, isTrue, reason: 'the next message can be sent');
  });

  group('send failure classes', () {
    const notConnected = TransportError(
        TransportErrorKind.runtimeRecycled, 'fault.websocket.connectionClosed: not connected');
    setUp(() => ComposerFlow.retryDelays = const [Duration(milliseconds: 10)]);
    tearDown(() => ComposerFlow.retryDelays = const [Duration(seconds: 2), Duration(seconds: 4), Duration(seconds: 8)]);

    test('classifier', () {
      expect(classifySendError(notConnected).kind, 'connection');
      expect(classifySendError(notConnected).notSent, isTrue);
      final mid = classifySendError(const TransportError(TransportErrorKind.runtimeRecycled, 'fault.websocket.connectionClosed'));
      expect(mid.kind, 'connection');
      expect(mid.notSent, isFalse);
      final cf = classifySendError(const TransportError(TransportErrorKind.runtimeRecycled, 'fault.websocket.connectionClosed: connect failed: refused'));
      expect(cf.notSent, isTrue);
      expect(classifySendError(ArgumentError('createSession needs workspaceId')).kind, 'noWorkspace');
      expect(classifySendError(StateError('x' * 200)).detail.length, lessThanOrEqualTo(80));
    });

    test('not connected: keeps the draft, shows connection, re-sends once back', () async {
      final e = Env();
      await e.live();
      e.draftN.setText('hello');
      e.port.sendError = notConnected;
      expect(await e.flow.submit(), SubmitResult.failed);
      expect(e.draft.text, 'hello');
      expect(e.c.read(composerFlowProvider(e.key)).error, 'connection');
      e.port.sendError = null; // connection is back
      await Future<void>.delayed(const Duration(milliseconds: 60));
      await pump();
      expect(e.port.sent.length, 2);
      expect(e.port.sent.last.text, 'hello');
      expect(e.draft.text, '');
      expect(e.c.read(composerFlowProvider(e.key)).error, isNull);
    });

    test('retry is bounded: still down after the last delay shows the generic line + reason', () async {
      final e = Env();
      await e.live();
      e.draftN.setText('hello');
      e.port.sendError = notConnected;
      await e.flow.submit();
      await Future<void>.delayed(const Duration(milliseconds: 80));
      await pump();
      expect(e.port.sent.length, 2); // original + one retry, then stop
      final st = e.c.read(composerFlowProvider(e.key));
      expect(st.error, 'transport');
      expect(st.errorDetail, contains('not connected'));
      expect(e.draft.text, 'hello');
    });

    test('editing the draft cancels the auto re-send', () async {
      final e = Env();
      await e.live();
      e.draftN.setText('hello');
      e.port.sendError = notConnected;
      await e.flow.submit();
      e.draftN.setText('hello world');
      e.port.sendError = null;
      await Future<void>.delayed(const Duration(milliseconds: 60));
      expect(e.port.sent.length, 1);
      expect(e.draft.text, 'hello world');
    });

    test('a failure that may have reached the server is never auto re-sent', () async {
      final e = Env();
      await e.live();
      e.draftN.setText('hello');
      e.port.sendError = const TransportError(TransportErrorKind.runtimeRecycled, 'fault.websocket.connectionClosed');
      await e.flow.submit();
      e.port.sendError = null;
      await Future<void>.delayed(const Duration(milliseconds: 60));
      expect(e.port.sent.length, 1);
      expect(e.c.read(composerFlowProvider(e.key)).error, 'connection');
      expect(e.draft.text, 'hello');
    });

    test('missing workspace', () async {
      final e = Env();
      await e.live();
      e.draftN.setText('hello');
      e.port.sendError = ArgumentError('createSession needs workspaceId');
      await e.flow.submit();
      expect(e.c.read(composerFlowProvider(e.key)).error, 'noWorkspace');
    });

    test('other errors keep the raw reason (truncated) for the line', () async {
      final e = Env();
      await e.live();
      e.draftN.setText('hello');
      e.port.sendError = StateError('socket exploded');
      await e.flow.submit();
      final st = e.c.read(composerFlowProvider(e.key));
      expect(st.error, 'transport');
      expect(st.errorDetail, contains('socket exploded'));
    });
  });

  test('accepted input arms the projection watchdog (overlay kept until projected)', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('hi');
    await e.flow.submit();
    expect(e.overlay.map((o) => o.commandId), ['cmd-1']);
    // Projection arrives with the real user row: overlay settles.
    final s = ConversationSnapshot(seq: 2, rest: {
      'control': {'canStop': true},
      'inputRouting': {'mode': 'enqueue'},
    }, rows: const RowsWindow(window: [
      {'rowId': 1, 'kind': 'userInput', 'origin': 'realUser', 'sourceCommandId': 'cmd-1', 'turnId': 't'}
    ], totalCount: 1, firstRowId: 1));
    e.t.onFrame!('sub1', ConversationFrame.snapshot(s, toSeq: 2));
    await pump();
    e.clock.flushFrames();
    await pump();
    expect(e.overlay, isEmpty);
  });

  test('canSend gates: empty, reject routing, busy upload, draft-mode', () async {
    final e = Env(snap: snapshotWith(mode: 'reject'));
    await e.live();
    expect(e.flow.canSend, isFalse); // empty
    e.draftN.setText('x');
    expect(e.flow.canSend, isFalse); // reject
    final d = Env(session: null);
    d.draftN.setText('first message');
    expect(d.flow.canSend, isTrue); // draft task needs no snapshot
    final n = Env();
    await n.live();
    n.draftN.setText('x');
    expect(n.flow.canSend, isTrue);
    await n.flow.addAttachment('a1', 'ok.png');
    expect(n.flow.canSend, isTrue);
    await n.flow.addAttachment('a2', 'bad.zip');
    expect(n.flow.canSend, isFalse); // failed upload blocks send
    n.flow.removeAttachment('a2');
    expect(n.flow.canSend, isTrue);
  });

  test('prewarmed session with no snapshot yet can still send (delta-43)', () async {
    // Prewarm keys the home composer with a real session id BEFORE any
    // snapshot arrives; the routing gate must treat it as draft-mode or the
    // first send silently no-ops (merged-40 emulator bug).
    final e = Env(snap: null);
    e.draftN.setText('first message');
    expect(e.flow.canSend, isTrue);
    await e.flow.submit();
    expect(e.port.sent.single.text, 'first message');
    expect(e.port.sent.single.sessionId, 's1');
  });

  test('attachment refs are sent and the strip is cleared on accept', () async {
    final e = Env();
    await e.live();
    await e.flow.addAttachment('a1', 'ok.png');
    expect(e.flow.hasDraftToSubmit, isTrue); // attachment alone is submittable
    await e.flow.submit();
    expect(e.port.sent.single.attachmentRefs, ['ref-a1']);
    expect(e.c.read(attachmentUploadsProvider(scope)), isEmpty);
  });

  test('draft task: attachments wait for the session, then upload when it exists; send blocked meanwhile', () async {
    final d = Env(session: null);
    d.draftN.setText('first message');
    await d.flow.addAttachment('a1', 'ok.png');
    expect(d.c.read(attachmentUploadsProvider(scope)).single.status, UploadStatus.queued);
    expect(d.flow.canSend, isFalse); // waiting for session
    // Session now exists (draft prewarm): the composer is rebuilt with its id.
    final k2 = ComposerKey(ws, scope, 's2');
    d.c.listen(composerFlowProvider(k2), (_, _) {});
    d.c.listen(conversationProvider('s2'), (_, _) {});
    await pump();
    await pump();
    final u = d.c.read(attachmentUploadsProvider(scope)).single;
    expect((u.status, u.ref), (UploadStatus.done, 'ref-a1'));
  });

  group('highspeed send (rows 28/29)', () {
    HighspeedPrepareResult accelerated() => HighspeedPrepareResult(
          kind: 'accelerated',
          card: HighspeedCard(
            cardId: 'c1',
            taskId: 's1',
            provider: 'account:zai-highspeed-card',
            model: 'glm-x',
            issuedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
            expiresAt: DateTime.fromMillisecondsSinceEpoch(600000, isUtc: true),
          ),
          execution: const {
            'modelSelection': {
              'providerId': 'account:zai-highspeed-card',
              'modelId': 'glm-x',
            },
            'requestAuth': {'scheme': 'card', 'token': 't0k'},
            'selectionFallback': {'mode': 'session'},
          },
        );

    test('an accelerated send carries the card execution beside the selection', () async {
      // The far end of the seam: what the port receives, not what submit was
      // handed. The execution must ride beside the selection, in the shape the
      // copy builds (highspeedSend.ts:59-85 @82a618d4), and the draw must be
      // asked for this session on the submit selection.
      final api = FakeHighspeedApi(accelerated());
      final e = Env(snap: levelled(thought: 'high'));
      await e.live();
      e.draftN.setText('ship it');
      expect(await e.flow.submit(highspeed: HighspeedCardController(api: api)),
          SubmitResult.sent);
      final r = e.port.sent.single;
      expect(r.modelExecution, {
        'selectionScope': 'execution',
        'requestAuth': {'scheme': 'card', 'token': 't0k'},
        'selectionFallback': {'mode': 'session'},
      });
      expect(r.modelSelection,
          {'providerId': 'account:zai-highspeed-card', 'modelId': 'glm-x'});
      expect(r.text, 'ship it');
      expect(api.prepares.single, {
        'taskId': 's1',
        'providerId': 'zai',
        'model': 'glm',
        'reasoningLevel': 'high',
        'waitBudgetMs': HighspeedCardController.sendWaitBudgetMs,
      });
    });

    test('a fallback send goes out on the session selection, with no execution', () async {
      final api = FakeHighspeedApi(
          const HighspeedPrepareResult(kind: 'fallback', reason: 'cooldown'));
      final e = Env(snap: levelled(thought: 'high'));
      await e.live();
      e.draftN.setText('still send');
      expect(await e.flow.submit(highspeed: HighspeedCardController(api: api)),
          SubmitResult.sent);
      final r = e.port.sent.single;
      expect(r.modelExecution, isNull);
      expect(r.modelSelection!['modelId'], 'glm');
      expect(r.modelSelection!['options'], {'reasoningLevel': 'high'});
      expect(r.text, 'still send');
    });

    test('a throw during the draw leaves the send running and the draft sent', () async {
      // A card problem must never cost the user their message: the turn goes
      // out on the session's own selection, exactly as if no card existed.
      final api = FakeHighspeedApi.throwing();
      final e = Env(snap: levelled(thought: 'high'));
      await e.live();
      e.draftN.setText('send anyway');
      expect(await e.flow.submit(highspeed: HighspeedCardController(api: api)),
          SubmitResult.sent);
      final r = e.port.sent.single;
      expect(r.modelExecution, isNull);
      expect(r.modelSelection!['modelId'], 'glm');
      expect(r.text, 'send anyway');
      expect(e.draft.text, isEmpty);
    });

    test('an accelerated answer with no execution material sends no execution', () async {
      // The mock draw: accelerated, card and all, but nothing to execute with
      // (highspeedSend.ts:59-88 @82a618d4). The turn must run on the session's
      // own selection - an execution with no credentials claims an accelerated
      // turn the engine cannot run.
      final api = FakeHighspeedApi(HighspeedPrepareResult(
        kind: 'accelerated',
        card: HighspeedCard(
          cardId: 'c1',
          taskId: 's1',
          provider: 'account:zai-highspeed-card',
          model: 'glm-x',
          issuedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
          expiresAt: DateTime.fromMillisecondsSinceEpoch(600000, isUtc: true),
        ),
        execution: const {},
      ));
      final e = Env(snap: levelled(thought: 'high'));
      await e.live();
      e.draftN.setText('mock draw');
      expect(await e.flow.submit(highspeed: HighspeedCardController(api: api)),
          SubmitResult.sent);
      final r = e.port.sent.single;
      expect(r.modelExecution, isNull);
      expect(r.modelSelection!['modelId'], 'glm');
      expect(r.modelSelection!['options'], {'reasoningLevel': 'high'});
    });

    test('a mention and an attachment carry the same execution', () async {
      // The three branches (plain, mentions, attachments) are one submit path,
      // but only this one proves the bag survives the extra context.
      final api = FakeHighspeedApi(accelerated());
      final e = Env(snap: levelled(thought: 'high'));
      await e.live();
      e.draftN.update((d) => d.copyWith(
            text: 'check @readme',
            mention: {'kind': 'file', 'path': 'README.md', 'label': 'README.md'},
          ));
      await e.flow.addAttachment('a1', 'ok.png');
      expect(await e.flow.submit(highspeed: HighspeedCardController(api: api)),
          SubmitResult.sent);
      final r = e.port.sent.single;
      expect(r.mention, isNotNull);
      expect(r.attachmentRefs, ['ref-a1']);
      expect(r.modelExecution!['selectionScope'], 'execution');
      expect(r.modelExecution!['requestAuth'], {'scheme': 'card', 'token': 't0k'});
    });
  });

  test('stop shows only when canStop and nothing to submit; calls port', () async {
    final e = Env(snap: snapshotWith(canStop: true, mode: 'enqueue'));
    await e.live();
    expect(e.flow.showStop, isTrue);
    await e.flow.stop();
    expect(e.port.stops, ['s1']);
    e.draftN.setText('queue this');
    expect(e.flow.showStop, isFalse);
    await e.flow.stop();
    expect(e.port.stops.length, 1);
    final idle = Env();
    await idle.live();
    expect(idle.flow.showStop, isFalse);
  });

  test('held queue (choice): asks first, then sends with the chosen disposition', () async {
    final e = Env(snap: snapshotWith(mode: 'choice', queue: ['q1', 'q2']));
    await e.live();
    e.draftN.setText('go');
    expect(await e.flow.submit(), SubmitResult.needsConfirmation);
    expect(e.port.sent, isEmpty);
    expect(e.draft.text, 'go');
    expect(e.c.read(composerFlowProvider(e.key)).held!.queueItemIds, ['q1', 'q2']);
    expect(await e.flow.confirmHeld(HeldDisposition.keepQueueAndSend), SubmitResult.sent);
    final r = e.port.sent.single;
    expect(r.heldDisposition, HeldDisposition.keepQueueAndSend);
    expect(r.expectedHeldQueueItemIds, ['q1', 'q2']);
    expect(e.c.read(composerFlowProvider(e.key)).held, isNull);
  });

  test('server confirmationRequired restores draft and opens the confirmation', () async {
    final e = Env();
    await e.live();
    e.draftN.setText('maybe');
    e.port.result = const SendResult(SendOutcome.confirmationRequired);
    expect(await e.flow.submit(), SubmitResult.needsConfirmation);
    expect(e.draft.text, 'maybe');
    expect(e.c.read(composerFlowProvider(e.key)).held, isNotNull);
    e.flow.dismissHeld();
    expect(e.c.read(composerFlowProvider(e.key)).held, isNull);
  });

  test('model selection survives in the draft and the draft survives restart', () async {
    final e = Env();
    e.draftN.selectModel(_catalog, _catalog.models[1]);
    e.draftN.flush();
    final s = resolveSelection(_catalog, e.draft.modelSelection)!;
    expect((s.providerId, s.modelId), ('a', 'm2'));
    e.draftN.setText('persist me');
    e.draftN.flush();
    final kv = e.c.read(kvStoreProvider);
    final c2 = ProviderContainer(overrides: [kvStoreProvider.overrideWithValue(kv)]);
    expect(c2.read(composerDraftProvider(scope)).text, 'persist me');
    expect(c2.read(composerDraftProvider(scope)).modelSelection!['modelId'], 'm2');
  });


  test('already-selected levelled model sends with the resolved level, no explicit pick',
      () async {
    // Device 707e384: the send carried no level at all because the composer
    // read the raw draft, which only holds a selection after an explicit pick.
    final e = Env(snap: levelled(thought: 'high'));
    await e.live();
    e.draftN.setText('hello');
    final r = await e.flow.submit();
    expect(r, isNot(SubmitResult.notSent));
    final sel = e.port.sent.single.modelSelection!;
    expect(sel['providerId'], 'zai');
    expect(sel['modelId'], 'glm');
    expect(sel['options'], {'reasoningLevel': 'high'});
  });

  test('already-selected levelled model with no saved level refuses the send', () async {
    final e = Env(snap: levelled());
    await e.live();
    e.draftN.setText('hello');
    final r = await e.flow.submit();
    expect(r, SubmitResult.notSent);
    expect(e.flow.state.error, 'noThought');
    expect(e.port.sent, isEmpty);
  });

  suggestionTests();
}

const _catalog = ModelCatalog([
  ProviderOption('a', 'A'),
  ProviderOption('b', 'B'),
], [
  ModelOption('a', 'm1', 'M1', thoughtLevels: ['Off', 'Low', 'High']),
  ModelOption('a', 'm2', 'M2', thoughtLevels: ['Off', 'High']),
  ModelOption('b', 'm3', 'M3'),
]);


// ---- suggestions / catalog ----
void suggestionTests() {  draftPromotionTests();
}

void draftPromotionTests() {
  group('draft promotion (emulator a4238f1)', () {
    test('accepted send with a promoted session id aliases draft -> real', () async {
      final e = Env(session: 'draft-cmd-1');
      await e.live();
      e.draftN.setText('hello');
      e.port.result = const SendResult(SendOutcome.accepted, sessionId: 'real-9');
      expect(await e.flow.submit(), SubmitResult.sent);
      final aliases = e.c.read(sessionIdAliasesProvider);
      expect(aliases, {'draft-cmd-1': 'real-9'});
      expect(resolveSessionId(aliases, 'draft-cmd-1'), 'real-9');
      expect(e.c.read(composerFlowProvider(e.key)).createdSessionId, 'real-9');
    });

    test('the level picked for one send is still the level of the next send', () async {
    // Device report: effort does not change for any model. A send cleared the
    // whole draft, modelSelection included, so from the second message on the
    // level came from the session fallback instead of the pick.
    final e = Env(snap: levelled(thought: 'high'));
    await e.live();
    e.draftN.update((d) => d.copyWith(modelSelection: {
          'providerId': 'zai',
          'modelId': 'glm',
          'thought': 0,
        }));
    e.draftN.setText('first');
    expect(await e.flow.submit(), SubmitResult.sent);
    expect(e.port.sent.single.modelSelection!['options'], {'reasoningLevel': 'low'});
    e.draftN.setText('second');
    expect(await e.flow.submit(), SubmitResult.sent);
    expect(e.port.sent.last.modelSelection!['options'], {'reasoningLevel': 'low'},
        reason: 'the pick must outlive the send that used it');
  });

  test('same id or no id in the ACK records no alias', () async {
      final e = Env(session: 's1');
      await e.live();
      e.draftN.setText('hello');
      e.port.result = const SendResult(SendOutcome.accepted, sessionId: 's1');
      expect(await e.flow.submit(), SubmitResult.sent);
      expect(e.c.read(sessionIdAliasesProvider), isEmpty);
      expect(e.c.read(composerFlowProvider(e.key)).createdSessionId, 's1');
    });
  });
  group('visible slash commands', () {
    // Reference submission.ts:38 @82a618d4 in packages/shared/src/
    // zcode-protocol-v4 (`parseV4VisibleSlashCommand`): a visible slash
    // command is not
    // consumed at all while the draft carries an attachment. Nothing else
    // refuses it either - the hub claims only /review, /model and /mcp as
    // UI-owned (backend/crates/reev-protocol/src/client_action.rs:102-122) and
    // /compact is engine-forwarded - so a send here compacts over a draft the
    // user believes is part of the command.
    test('a typed /compact with an attachment never reaches the port', () async {
      final e = Env();
      await e.live();
      await e.flow.addAttachment('a1', 'ok.png');
      e.draftN.setText('/compact');
      final r = await e.flow.submit();
      expect(e.port.sent, isEmpty);
      expect(r, SubmitResult.notSent);
      expect(e.draft.text, '/compact', reason: 'the draft is kept');
      final action = e.flow.state.clientAction;
      expect(action?['type'], 'commandResponse');
      expect('${action?['text']}', contains('an attachment'));
    });

    test('a typed /goal with an attachment is refused the same way', () async {
      final e = Env();
      await e.live();
      await e.flow.addAttachment('a1', 'ok.png');
      e.draftN.setText('/goal ship it');
      await e.flow.submit();
      expect(e.port.sent, isEmpty);
    });

    test('the same command without an attachment is sent as it is', () async {
      final e = Env();
      await e.live();
      e.draftN.setText('/compact');
      await e.flow.submit();
      expect(e.port.sent.single.text, '/compact');
    });

    test('a context chip counts as an attachment for the gate', () async {
      // The view passes the chip count: by the time the markdown reaches the
      // flow every chip is a link or a word, so the number cannot be recovered
      // from the text.
      final e = Env();
      await e.live();
      e.draftN.setText('/compact');
      final r = await e.flow.submit(contextAttachmentCount: 1);
      expect(e.port.sent, isEmpty);
      expect(r, SubmitResult.notSent);
    });

    test('ordinary text with an attachment still sends', () async {
      final e = Env();
      await e.live();
      await e.flow.addAttachment('a1', 'ok.png');
      e.draftN.setText('look at this');
      await e.flow.submit();
      expect(e.port.sent.single.text, 'look at this');
    });
  });
}

/// A highspeed service that answers with whatever the test recorded.
class FakeHighspeedApi implements HighspeedCardApi {
  FakeHighspeedApi(this.answer);
  FakeHighspeedApi.throwing() : answer = null;
  final HighspeedPrepareResult? answer;
  final List<Map<String, Object?>> prepares = [];

  @override
  Future<HighspeedSnapshot> snapshot() async => const HighspeedSnapshot();

  @override
  Future<HighspeedPrepareResult> prepareTurn({
    required String taskId,
    required String providerId,
    required String model,
    String? reasoningLevel,
    int? waitBudgetMs,
    String? automationId,
  }) async {
    prepares.add({
      'taskId': taskId,
      'providerId': providerId,
      'model': model,
      'reasoningLevel': reasoningLevel,
      'waitBudgetMs': waitBudgetMs,
    });
    final a = answer;
    if (a == null) throw StateError('service down');
    return a;
  }

  @override
  Future<bool> invalidateCard(String cardId) async => true;

  @override
  Future<HighspeedHealth?> healthy(String cardId) async => null;
}
