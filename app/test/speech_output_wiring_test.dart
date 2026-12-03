import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/shell/speech_output_controller.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

class _Gateway implements SpeechOutputGateway {
  final spoken = <(String, String?)>[];
  var stops = 0;
  Completer<bool>? current;
  Object? failWith;

  @override
  Future<bool> speak(String text, {String? languageTag}) {
    spoken.add((text, languageTag));
    if (failWith != null) return Future.error(failWith!);
    current = Completer<bool>();
    return current!.future;
  }

  @override
  Future<void> stop() async {
    stops++;
    current?.complete(true);
  }
}

Map<String, Object?> _reply(int id, String text) => {
      'rowId': id,
      'kind': 'assistantText',
      'turnId': 't1',
      'state': 'complete',
      'text': text,
    };

class _Harness extends ConsumerWidget {
  const _Harness();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final speaking = ref.watch(speakingReplyProvider);
    return ListView(children: [
      for (final r in [_reply(1, '# Title\nHello **world** `x`'), _reply(2, 'مرحبا بالعالم')])
        ReevConversationRowView(
          row: r,
          onSpeakAssistant: (rowId, text) =>
              ref.read(speakingReplyProvider.notifier).toggle('s1', rowId, text),
          speakingRowId: speaking?.sessionId == 's1' ? speaking!.rowId : null,
        ),
    ]);
  }
}

Future<ProviderContainer> _mount(WidgetTester t, _Gateway gw) async {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  final c = ProviderContainer(overrides: [speechOutputGatewayProvider.overrideWithValue(gw)]);
  addTearDown(c.dispose);
  await t.pumpWidget(UncontrolledProviderScope(
    container: c,
    child: MaterialApp(
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: const Scaffold(body: _Harness()),
    ),
  ));
  return c;
}

void main() {
  testWidgets('tapping Read aloud on a real reply row calls the gateway; second tap stops', (t) async {
    final gw = _Gateway();
    await _mount(t, gw);
    final first = find.descendant(of: find.byKey(const ValueKey('row-1')), matching: find.byKey(const ValueKey('message-speak')));
    expect(first, findsOneWidget);
    expect(find.bySemanticsLabel('Read aloud'), findsNWidgets(2));
    await t.tap(first);
    await t.pump();
    expect(gw.spoken, [('Title Hello world x', null)]);
    expect(find.bySemanticsLabel('Stop reading'), findsOneWidget);
    await t.tap(first);
    await t.pump();
    expect(gw.stops, 1);
    expect(find.bySemanticsLabel('Stop reading'), findsNothing);
    expect(find.bySemanticsLabel('Read aloud'), findsNWidgets(2));
  });

  testWidgets('reading another reply replaces the first; Arabic reply gets the ar tag', (t) async {
    final gw = _Gateway();
    await _mount(t, gw);
    await t.tap(find.descendant(of: find.byKey(const ValueKey('row-1')), matching: find.byKey(const ValueKey('message-speak'))));
    await t.pump();
    await t.tap(find.descendant(of: find.byKey(const ValueKey('row-2')), matching: find.byKey(const ValueKey('message-speak'))));
    await t.pump();
    expect(gw.spoken.last, ('مرحبا بالعالم', 'ar'));
    gw.current!.complete(false);
    await t.pump();
    expect(find.bySemanticsLabel('Stop reading'), findsNothing);
  });

  testWidgets('a failed speak clears the speaking state (no stuck Stop)', (t) async {
    final gw = _Gateway()..failWith = Exception('TTS_ERROR');
    final c = await _mount(t, gw);
    await t.tap(find.descendant(of: find.byKey(const ValueKey('row-1')), matching: find.byKey(const ValueKey('message-speak'))));
    await t.pump();
    await t.pump();
    expect(c.read(speakingReplyProvider), isNull);
    expect(find.bySemanticsLabel('Stop reading'), findsNothing);
    expect(find.bySemanticsLabel('Read aloud'), findsNWidgets(2));
  });

  test('speechTextOf drops code blocks and markdown marks; language tag by script', () {
    expect(speechTextOf('Intro\n```dart\nvar a;\n```\n- [link](http://x) _end_'), 'Intro link end');
    expect(speechTextOf('```only code```'), '');
    expect(speechLanguageTagOf('hello'), isNull);
    expect(speechLanguageTagOf('مرحبا بكم hello'), 'ar');
    expect(speechLanguageTagOf('123'), isNull);
  });
}
