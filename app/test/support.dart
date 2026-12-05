import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import 'network_fakes.dart';
import 'support/test_sessions_index.dart';

class FakeTransport implements ConversationTransport {
  void Function(String, ConversationFrame)? onFrame;
  int subs = 0;
  final unsubbed = <String>[];
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    subs++;
    this.onFrame = onFrame;
    return SubscribeAck('sub$subs');
  }

  @override
  Future<void> unsubscribe(String id) async => unsubbed.add(id);
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];
}

class FakePort implements ComposerPort {
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async => const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'r';
}


List<Override> fakeTransportOverrides() => [
      conversationTransportProvider.overrideWithValue(FakeTransport()),
      composerPortProvider.overrideWithValue(FakePort()),
      // Connectivity: never the real channels. Flutter's EventChannel reports
      // a missing plugin through FlutterError, which fails the test instead of
      // degrading, so every shell test gets the fake source by default.
      ...networkOverrides(),
      // The launcher's recent-tasks work reaches the sessions index, which
      // throws unless something overrides it. Tests that fake the transport
      // get a fake index with it, in this one place.
      demoSessionsIndexOverride,
    ];
