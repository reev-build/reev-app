import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/turn_navigator.dart';

UserInputRow user(String id, String text, {String origin = 'realUser'}) =>
    UserInputRow(id, text: text, origin: origin);

void main() {
  final s = PaneStrings.forLocale(const Locale("en"));

  group('buildTurnNavigatorItems', () {
    test('one item per real user query, system context excluded', () {
      final items = buildTurnNavigatorItems([
        user('1', 'first question'),
        AssistantTextRow('2', markdown: 'first answer'),
        user('3', 'background context', origin: 'background'),
        user('4', 'second question'),
        AssistantTextRow('5', markdown: 'second answer'),
      ], s);
      expect(items.map((i) => i.rowId), ['1', '4']);
      expect(items[0].userPreview, 'first question');
      expect(items[0].assistantPreview, 'first answer');
      expect(items[0].kind, TurnPreviewKind.text);
    });

    test('running and empty turns get the reference lines', () {
      final items = buildTurnNavigatorItems([
        user('1', 'q1'),
        ReasoningRow('2', text: 'thinking', streaming: true),
        user('3', ''),
      ], s);
      expect(items, hasLength(2));
      expect(items[0].kind, TurnPreviewKind.running);
      expect(items[0].assistantPreview, 'Assistant is still working');
      expect(items[1].kind, TurnPreviewKind.empty);
      expect(items[1].assistantPreview, 'No assistant text yet');
      expect(items[1].userPreview, 'User query');
    });

    test('previews collapse paragraphs and truncate', () {
      final items = buildTurnNavigatorItems([
        user('1', 'line one\n\n\nline two\nline three'),
        AssistantTextRow('2', markdown: 'a' * 400),
      ], s);
      expect(items[0].userPreview, 'line one\nline two line three');
      expect(items[0].assistantPreview.length, 220);
      expect(items[0].assistantPreview.endsWith('...'), isTrue);
    });

    test('arabic strings come from the pane table', () {
      final ar = PaneStrings.forLocale(const Locale("ar"));
      final items = buildTurnNavigatorItems([user('1', '')], ar);
      expect(items[0].userPreview, 'استعلام المستخدم');
      expect(items[0].assistantPreview, 'لا يوجد نص من المساعد بعد');
    });
  });

  group('rail visibility', () {
    Widget host({required double width, required int turns, VoidCallback? onJump}) {
      final items = [
        for (var i = 0; i < turns; i++)
          TurnNavigatorItem(
              rowId: '$i',
              userPreview: 'q$i',
              assistantPreview: 'a$i',
              kind: TurnPreviewKind.text),
      ];
      return MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: Scaffold(
          body: SizedBox(
            width: width,
            height: 700,
            child: Stack(children: [
              PositionedDirectional(
                start: 0,
                top: 0,
                bottom: 0,
                child: TurnNavigatorRail(
                  items: items,
                  activeIndex: 0,
                  width: width,
                  strings: PaneStrings.forLocale(const Locale("en")),
                  onJump: (_) => onJump?.call(),
                ),
              ),
            ]),
          ),
        ),
      );
    }

    testWidgets('hidden below the reference width gate and for one turn', (t) async {
      await t.pumpWidget(host(width: 400, turns: 5));
      expect(find.byKey(const ValueKey('turn-nav-rail')), findsNothing);
      await t.pumpWidget(host(width: 900, turns: 1));
      expect(find.byKey(const ValueKey('turn-nav-rail')), findsNothing);
      await t.pumpWidget(host(width: 900, turns: 5));
      expect(find.byKey(const ValueKey('turn-nav-rail')), findsOneWidget);
      expect(find.byKey(const ValueKey('turn-nav-item-4')), findsOneWidget);
    });

    testWidgets('a bar is a real control: tap fires the jump', (t) async {
      var jumped = false;
      await t.pumpWidget(host(width: 900, turns: 3, onJump: () => jumped = true));
      await t.tap(find.byKey(const ValueKey('turn-nav-item-1')));
      expect(jumped, isTrue);
    });
  });

  group('jump and active marking in a long reversed list', () {
    testWidgets('tapping the first bar scrolls the oldest query into view', (t) async {
      final rows = <ConversationRow>[];
      for (var turn = 0; turn < 6; turn++) {
        rows.add(user('q$turn', 'Question $turn'));
        for (var k = 0; k < 9; k++) {
          rows.add(AssistantTextRow('a$turn-$k', markdown: 'Body $turn-$k'));
        }
      }
      final keys = <String, GlobalKey>{};
      final controller = ScrollController();
      final items = buildTurnNavigatorItems(rows, PaneStrings.forLocale(const Locale("en")));
      expect(items, hasLength(6));

      await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: Scaffold(
          body: SizedBox(
            width: 900,
            height: 600,
            child: Stack(children: [
              ListView.builder(
                key: const ValueKey('viewport'),
                controller: controller,
                reverse: true,
                itemCount: rows.length,
                itemBuilder: (c, i) {
                  final row = rows[rows.length - 1 - i];
                  final child = SizedBox(
                      height: 100,
                      child: Text(row.id, key: ValueKey('text-${row.id}')));
                  if (row is! UserInputRow) return child;
                  return KeyedSubtree(
                    key: keys.putIfAbsent(row.id, () => GlobalKey()),
                    child: child,
                  );
                },
              ),
              PositionedDirectional(
                start: 0,
                top: 0,
                bottom: 0,
                child: TurnNavigatorRail(
                  items: items,
                  activeIndex: 0,
                  width: 900,
                  strings: PaneStrings.forLocale(const Locale("en")),
                  onJump: (item) => TurnNavigatorJump(
                    controller: controller,
                    keysByRowId: keys,
                    rowIds: [for (final i in items) i.rowId],
                  ).jumpTo(item.rowId),
                ),
              ),
            ]),
          ),
        ),
      ));

      expect(find.byKey(const ValueKey('text-q0'), skipOffstage: true), findsNothing);
      await t.tap(find.byKey(const ValueKey('turn-nav-item-0')));
      for (var i = 0; i < 120; i++) {
        await t.pump(const Duration(milliseconds: 16));
      }
      expect(find.byKey(const ValueKey('text-q0'), skipOffstage: true), findsOneWidget);
      expect(controller.offset, greaterThan(0));
      final vp = t.renderObject<RenderBox>(find.byKey(const ValueKey('viewport')));
      final active = resolveActiveTurnIndex(
        rowIds: [for (final i in items) i.rowId],
        keysByRowId: keys,
        viewport: vp,
        thresholdY: vp.size.height * 0.33,
      );
      expect(active, 0);
      controller.dispose();
    });
  });
}
