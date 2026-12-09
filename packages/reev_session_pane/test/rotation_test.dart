// Rotation while reading. The list is reverse: true, so its offset is measured
// from the bottom end: shrinking the viewport moves everything up by the delta
// and the row being read walks off the top. Ahmed's ruling: the row keeps its
// position relative to the top of the viewport, in both directions, and a
// reader pinned at the newest row is never dragged off it.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

const _portrait = Size(412, 915);
const _landscape = Size(915, 412);
const _dpr = 2.75;

List<ConversationRow> _rows(int n) => [
      for (var i = 0; i < n; i++)
        i.isEven
            ? AssistantTextRow('r$i', markdown: 'Answer number $i')
            : UserInputRow('r$i', text: 'Question number $i'),
    ];

ScrollPosition _pos(WidgetTester t) =>
    t.state<ScrollableState>(find.byType(Scrollable).first).position;

/// The rows currently mounted, whichever renderer draws them: the pane's own
/// row or the shipped one. This guard is about where a reader is, not about
/// which renderer drew the row under them.
final Finder _mountedRows = find.byWidgetPredicate(
    (w) => w is RowView || w is ReevConversationRowView);

/// The row's id, from whichever row widget is mounted: the pane's row carries
/// it, and a shipped row carries the timeline's own ValueKey<String>.
String? _idOf(Element e) {
  final w = e.widget;
  if (w is RowView) return w.row.id;
  String? id;
  e.visitAncestorElements((a) {
    final k = a.widget.key;
    if (k is ValueKey<String>) {
      id = k.value;
      return false;
    }
    return true;
  });
  return id;
}

/// Id of the row nearest the top of the viewport: the row a reader is on.
String? _topRow(WidgetTester t) {
  String? id;
  double? best;
  for (final e in _mountedRows.evaluate()) {
    final box = e.renderObject as RenderBox?;
    if (box == null || !box.hasSize) continue;
    final top = box.localToGlobal(Offset.zero).dy;
    if (top >= 0 && (best == null || top < best)) {
      best = top;
      id = _idOf(e);
    }
  }
  return id;
}

double? _topOf(WidgetTester t, String? id) {
  if (id == null) return null;
  final f = find.byKey(ValueKey<String>(id));
  return f.evaluate().isEmpty ? null : t.getRect(f).top;
}

Future<void> _mount(WidgetTester t, {double scale = 1.0, int rows = 80}) async {
  t.view.physicalSize = Size(_portrait.width * _dpr, _portrait.height * _dpr);
  t.view.devicePixelRatio = _dpr;
  addTearDown(t.view.reset);
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiLight(),
    locale: const Locale('en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    builder: (ctx, child) => MediaQuery(
      data: MediaQuery.of(ctx).copyWith(textScaler: TextScaler.linear(scale)),
      child: child!,
    ),
    home: Scaffold(body: TimelineView(rows: _rows(rows))),
  ));
  await t.pump(const Duration(milliseconds: 200));
}

Future<void> _rotate(WidgetTester t, Size logical) async {
  t.view.physicalSize = Size(logical.width * _dpr, logical.height * _dpr);
  await t.pump(const Duration(milliseconds: 300));
  await t.pump(const Duration(milliseconds: 300));
}

Future<void> _scrollIntoHistory(WidgetTester t, {int drags = 6}) async {
  for (var i = 0; i < drags; i++) {
    await t.drag(find.byType(Scrollable).first, const Offset(0, 300));
    await t.pump(const Duration(milliseconds: 16));
  }
  await t.pump(const Duration(milliseconds: 200));
}

/// Every overflow or build error surfaces as a test exception.
Future<void> _noErrors(WidgetTester t, Future<void> Function() body) async {
  final errors = <FlutterErrorDetails>[];
  final prev = FlutterError.onError;
  FlutterError.onError = (d) => errors.add(d);
  try {
    await body();
  } finally {
    FlutterError.onError = prev;
  }
  expect(errors, isEmpty, reason: 'rotation must not overflow: ${errors.map((e) => e.exceptionAsString()).join('; ')}');
}

void main() {
  // More than one text scale on purpose: a viewport-height fix that only holds
  // at 1.0 would be the same class of bug as a golden that passes on one
  // machine, and the rows here are taller at larger scales.
  for (final scale in [1.0, 1.6, 2.0]) {
    testWidgets('reading row keeps its place across rotation and back, scale $scale',
        (t) async {
      await _noErrors(t, () async {
        await _mount(t, scale: scale);
        await _scrollIntoHistory(t);
        final anchor = _topRow(t);
        expect(anchor, isNotNull, reason: 'a row is at the top of the viewport');
        final top0 = _topOf(t, anchor);
        final pixels0 = _pos(t).pixels;
        expect(pixels0, greaterThan(0), reason: 'the reader is in history, not at the bottom');

        await _rotate(t, _landscape);
        expect(_topOf(t, anchor), closeTo(top0!, 0.5),
            reason: 'landscape: the row is where the reader left it');
        expect(_pos(t).pixels, isNot(closeTo(pixels0, 0.5)),
            reason: 'the offset moved by the viewport delta, which is the whole fix');

        await _rotate(t, _portrait);
        expect(_topOf(t, anchor), closeTo(top0, 0.5),
            reason: 'portrait again: the row is back exactly where it started');
        expect(_pos(t).pixels, closeTo(pixels0, 0.5),
            reason: 'the offset returns to its original value');
      });
    });

    testWidgets('pinned at the newest row, rotation does not move the reader, scale $scale',
        (t) async {
      await _noErrors(t, () async {
        await _mount(t, scale: scale);
        expect(_pos(t).pixels, closeTo(0, 0.5), reason: 'starts at the newest row');
        await _rotate(t, _landscape);
        expect(_pos(t).pixels, closeTo(0, 0.5),
            reason: 'the anchoring already holds the bottom end; scrolling here would take the reader off the newest message');
        await _rotate(t, _portrait);
        expect(_pos(t).pixels, closeTo(0, 0.5));
      });
    });

    testWidgets('at the top of history, rotation stays at the top, scale $scale',
        (t) async {
      await _noErrors(t, () async {
        await _mount(t, scale: scale, rows: 40);
        await _scrollIntoHistory(t, drags: 40);
        final p = _pos(t);
        expect(p.pixels, closeTo(p.maxScrollExtent, 1.0), reason: 'the reader is at the oldest row');
        await _rotate(t, _landscape);
        expect(_pos(t).pixels, closeTo(_pos(t).maxScrollExtent, 4.0),
            reason: 'the head of history is still the head after rotation');
      });
    });
  }
}
