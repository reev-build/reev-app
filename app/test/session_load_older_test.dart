import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'support/test_sessions_index.dart';

class _Transport implements ConversationTransport {
  void Function(String, ConversationFrame)? onFrame;
  final calls = <int>[];
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    this.onFrame = onFrame;
    return const SubscribeAck('sub1');
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
      {required int beforeRowId, required int limit}) async {
    calls.add(beforeRowId);
    final start = (beforeRowId - limit).clamp(1, beforeRowId - 1);
    return [for (var id = start; id < beforeRowId; id++) _row(id)];
  }
}

Row _row(int id) => id.isEven
    ? {'rowId': id, 'kind': 'assistantText', 'text': 'Older answer $id', 'state': 'complete'}
    : {'rowId': id, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Older query $id'};

class _Port implements ComposerPort {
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

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a long conversation loads older rows from the server', (t) async {
    t.view.physicalSize = const Size(1170, 2532);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final tr = _Transport();
    await t.pumpWidget(ProviderScope(
      overrides: [
      demoSessionsIndexOverride,
        localeProvider.overrideWith((_) => const Locale('en')),
        conversationTransportProvider.overrideWithValue(tr),
        composerPortProvider.overrideWithValue(_Port()),
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        activeComposerBaseProvider.overrideWith((_) => (
              workspace: const WorkspaceKey('/w'),
              scope: const ComposerScope('mobile', 'host', null),
            )),
      ],
      child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1'))),
    ));
    await t.pump(const Duration(milliseconds: 400));
    final window = [for (var id = 151; id <= 300; id++) _row(id)];
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(window: window, totalCount: 300, firstRowId: 1)),
            toSeq: 1));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 120));
    }

    final ctl = t.state<ScrollableState>(find.byType(Scrollable).first).position;
    var found = false;
    for (var k = 0; k < 20 && !found; k++) {
      ctl.jumpTo(ctl.maxScrollExtent);
      await t.pump(const Duration(milliseconds: 60));
      found = find.byKey(const Key('load-older')).evaluate().isNotEmpty;
    }
    expect(found, isTrue, reason: 'Older control at the top of the loaded window');
    // Reference behaviour: reaching the top pages history by itself - no press.
    for (var i = 0; i < 12; i++) {
      await t.pump(const Duration(milliseconds: 80));
    }
    expect(tr.calls, isNotEmpty, reason: 'scrolling to the top fetched an older page');
    expect(tr.calls.first, 151, reason: 'asked for rows before the window start');
    // The older rows are now in the list.
    expect(find.textContaining('Older answer'), findsWidgets);
  });
}
