import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// The composer field stops at a height, not a line count (report row 47).
/// The reference caps the editor at `max-h-40` = 160px
/// (LexicalChatInput.tsx:1828). A line count scales with the text, so before
/// this the field grew past 160px at a larger text scale and stopped short of
/// it at a smaller one.
Widget _host(ReevComposerController c, {double scale = 1}) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: MediaQuery(
        data: MediaQueryData(textScaler: TextScaler.linear(scale)),
        child: Scaffold(
          body: ReevComposer(
            controller: c,
            hint: 'Message',
            sendLabel: 'Send',
            stopLabel: 'Stop',
            attachLabel: 'Attach',
            onSend: () {},
          ),
        ),
      ),
    );

const _long = 'one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten';

Future<double> _heightAt(WidgetTester t, double scale) async {
  final c = ReevComposerController()..text = _long;
  await t.pumpWidget(_host(c, scale: scale));
  await t.enterText(find.byType(TextField), _long);
  await t.pump();
  return t.getSize(find.byType(TextField)).height;
}

void main() {
  testWidgets('a ten-line draft stays inside the 160px ceiling', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final h = await _heightAt(t, 1);
    expect(h, lessThanOrEqualTo(161),
        reason: 'the reference caps the editor at 160px, not at 8 lines');
  });

  testWidgets('and it stays inside it at twice the text size', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final h = await _heightAt(t, 2);
    expect(h, lessThanOrEqualTo(161),
        reason: 'a line count would have doubled this past the ceiling');
  });
}
