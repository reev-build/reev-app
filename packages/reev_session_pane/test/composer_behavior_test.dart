// Composer behavior: multi-line growth, @ mentions, attachment strip, Enter
// to send, RTL direction and caret. LTR and RTL apps.
import 'dart:async';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

class _Src implements ChipSource {
  _Src(this.handler);
  final Future<List<ComposerChip>> Function(String q) handler;
  final queries = <String>[];
  @override
  Future<List<ComposerChip>> suggest(String q) {
    queries.add(q);
    return handler(q);
  }
}

class _Sent {
  final texts = <String>[];
  final chips = <List<ComposerChip>>[];
}

Widget _app(Widget composer, {bool rtl = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: Align(alignment: Alignment.bottomCenter, child: composer)),
    );

Composer _composer(_Sent s,
        {ChipSource? src,
        Future<List<ComposerChip>> Function()? pick,
        void Function(String)? retry,
        bool enter = false,
        GlobalKey<ComposerState>? key}) =>
    Composer(
      key: key,
      enabled: true,
      running: false,
      mode: ApprovalMode.normal,
      onSend: (t, c) async {
        s.texts.add(t);
        s.chips.add(c);
      },
      onStop: () {},
      onModeChanged: (_) {},
      chipSource: src,
      onPickAttachments: pick,
      onRetryAttachment: retry,
      enterToSend: enter,
    );

void _phone(WidgetTester t) {
  t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
  t.view.devicePixelRatio = 2.75;
  addTearDown(t.view.reset);
}

Finder get _field => find.byKey(const Key('composer-field'));
Future<void> _type(WidgetTester t, String s) async {
  await t.enterText(_field, s);
  await t.pump();
}

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';

    testWidgets('multi-line: grows to 8 lines then scrolls; send stays on screen; newlines kept ($tag)', (t) async {
      _phone(t);
      final s = _Sent();
      await t.pumpWidget(_app(_composer(s), rtl: rtl));
      final h1 = t.getSize(_field).height;
      await _type(t, 'a\nb\nc');
      final h3 = t.getSize(_field).height;
      expect(h3, greaterThan(h1));
      await _type(t, List.generate(20, (i) => 'line $i').join('\n'));
      final h20 = t.getSize(_field).height;
      await _type(t, List.generate(40, (i) => 'line $i').join('\n'));
      expect(t.getSize(_field).height, h20, reason: 'capped at 8 lines');
      final send = find.byKey(const Key('send'));
      expect(send, findsOneWidget);
      final r = t.getRect(send);
      expect(r.bottom, lessThanOrEqualTo(915));
      expect(r.width, greaterThanOrEqualTo(44));
      await t.tap(send);
      await t.pump();
      expect(s.texts.single.split('\n').length, 40);
    });

    testWidgets('@ mention: panel, pick adds chip, removes token, keeps surrounding text ($tag)', (t) async {
      _phone(t);
      final s = _Sent();
      final src = _Src((q) async => [
            ComposerChip('f1', 'main.dart', description: 'lib/main.dart'),
            const ComposerChip('f2', 'مدخل.dart', kind: 'file'),
            const ComposerChip('s1', 'review', kind: 'skill'),
          ]);
      await t.pumpWidget(_app(_composer(s, src: src), rtl: rtl));
      await _type(t, 'see @ma');
      await t.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('mention-panel')), findsOneWidget);
      expect(src.queries.last, 'ma');
      expect(find.byKey(const Key('suggestion-option-f1')), findsOneWidget);
      // Video-measured row pitch is 35px in the 382px-wide recording = 33pt on
      // the 360pt screen. 33pt is the video value; the 44pt accessibility
      // floor was consciously set aside (video-exact replica).
      expect(t.getSize(find.byKey(const Key('suggestion-option-f1'))).height, greaterThanOrEqualTo(33));
      await t.tap(find.byKey(const Key('suggestion-option-f1')));
      await t.pump();
      expect(find.byKey(const Key('mention-panel')), findsNothing);
      expect(find.byKey(const Key('chip-f1')), findsOneWidget);
      expect(t.widget<TextField>(_field).controller!.text, 'see ');
      await t.tap(find.byKey(const Key('send')));
      await t.pump();
      expect(s.texts.single, 'see');
      expect(s.chips.single.map((c) => c.id), ['f1']);
    });

    testWidgets('@ mention: not triggered inside an email, closes on space, Arabic query ($tag)', (t) async {
      _phone(t);
      final src = _Src((q) async => [const ComposerChip('f1', 'x.dart')]);
      await t.pumpWidget(_app(_composer(_Sent(), src: src), rtl: rtl));
      await _type(t, 'mail me at a@b');
      await t.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('mention-panel')), findsNothing);
      expect(src.queries, isEmpty);
      await _type(t, '@ab');
      await t.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('mention-panel')), findsOneWidget);
      await _type(t, '@ab ');
      await t.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('mention-panel')), findsNothing);
      await _type(t, 'اقرأ @مل');
      await t.pump(const Duration(milliseconds: 50));
      expect(src.queries.last, 'مل');
      expect(find.byKey(const Key('mention-panel')), findsOneWidget);
    });

    testWidgets('@ mention: loading, empty, error, and stale results are dropped ($tag)', (t) async {
      _phone(t);
      final slow = <String, Completer<List<ComposerChip>>>{};
      final src = _Src((q) {
        if (q == 'err') return Future.error(StateError('x'));
        if (q == 'none') return Future.value(const []);
        return (slow[q] = Completer()).future;
      });
      await t.pumpWidget(_app(_composer(_Sent(), src: src), rtl: rtl));
      await _type(t, '@a');
      await t.pump();
      expect(find.text(rtl ? 'جارٍ البحث...' : 'Searching...'), findsOneWidget);
      await _type(t, '@ab');
      await t.pump();
      // first (stale) answer arrives after the second query started
      slow['a']!.complete([const ComposerChip('old', 'OLD')]);
      await t.pump();
      expect(find.text('OLD'), findsNothing, reason: 'stale result dropped');
      slow['ab']!.complete([const ComposerChip('new', 'NEW')]);
      await t.pump();
      expect(find.text('NEW'), findsOneWidget);
      await _type(t, '@none');
      await t.pump();
      expect(find.text(rtl ? 'لا توجد نتائج مطابقة' : 'No matching results'), findsOneWidget);
      await _type(t, '@err');
      await t.pump();
      expect(find.text(rtl ? 'تعذر البحث' : 'Could not search'), findsOneWidget);
    });

    testWidgets('attachments: strip, upload blocks send, failed chip retries, remove works ($tag)', (t) async {
      _phone(t);
      final s = _Sent();
      final retried = <String>[];
      final key = GlobalKey<ComposerState>();
      await t.pumpWidget(_app(
          _composer(s,
              key: key,
              pick: () async => [
                    const ComposerChip('p1', 'photo.png', kind: 'image', uploading: true),
                    const ComposerChip('p2', 'a-very-long-report-name-final-v2.pdf', kind: 'attachment', failed: true),
                  ],
              retry: retried.add),
          rtl: rtl));
      await t.tap(find.byKey(const Key('attach')));
      await t.pump();
      expect(find.byKey(const Key('chip-strip')), findsOneWidget);
      expect(find.byKey(const Key('chip-p1')), findsOneWidget);
      // send held while uploading or failed
      await _type(t, 'look');
      await t.tap(find.byKey(const Key('send')));
      await t.pump();
      expect(s.texts, isEmpty);
      // 44px targets
      expect(t.getSize(find.byKey(const Key('chip-remove-p1'))).shortestSide, greaterThanOrEqualTo(44));
      expect(t.getSize(find.byKey(const Key('chip-main-p2'))).height, greaterThanOrEqualTo(44));
      // failed chip: tap retries
      await t.tap(find.byKey(const Key('chip-main-p2')));
      expect(retried, ['p2']);
      // upload finished, failed one removed
      key.currentState!.updateChip(const ComposerChip('p1', 'photo.png', kind: 'image'));
      await t.pump();
      await t.tap(find.byKey(const Key('chip-remove-p2')));
      await t.pump();
      expect(find.byKey(const Key('chip-p2')), findsNothing);
      await t.tap(find.byKey(const Key('send')));
      await t.pump();
      expect(s.texts.single, 'look');
      expect(s.chips.single.single.id, 'p1');
      expect(find.byKey(const Key('chip-strip')), findsNothing, reason: 'strip cleared after send');
    });

    testWidgets('attachment chips are announced with state ($tag)', (t) async {
      final h = t.ensureSemantics();
      _phone(t);
      await t.pumpWidget(_app(
          _composer(_Sent(), pick: () async => [const ComposerChip('p1', 'photo.png', kind: 'image', uploading: true)]),
          rtl: rtl));
      await t.tap(find.byKey(const Key('attach')));
      await t.pump();
      expect(find.bySemanticsLabel(RegExp(rtl ? 'photo.png, جارٍ الرفع' : 'photo.png, Uploading')), findsOneWidget);
      h.dispose();
    });
  }

  testWidgets('Enter sends, Shift+Enter is a newline, composing text is left alone (enterToSend)', (t) async {
    _phone(t);
    final s = _Sent();
    await t.pumpWidget(_app(_composer(s, enter: true)));
    await t.tap(_field);
    await _type(t, 'hello');
    await t.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await t.pump();
    expect(s.texts, isEmpty, reason: 'shift+enter must not send');
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    expect(s.texts, ['hello']);
    // composing region: Enter confirms the IME candidate, never sends
    await t.tap(_field);
    t.testTextInput.updateEditingValue(const TextEditingValue(
        text: 'مرحبا', selection: TextSelection.collapsed(offset: 5), composing: TextRange(start: 0, end: 5)));
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    expect(s.texts, ['hello']);
  });

  testWidgets('default: Enter key does not send (soft keyboards keep newline)', (t) async {
    _phone(t);
    final s = _Sent();
    await t.pumpWidget(_app(_composer(s)));
    await t.tap(_field);
    await _type(t, 'hello');
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pump();
    expect(s.texts, isEmpty);
  });

  for (final rtlApp in [false, true]) {
    testWidgets('direction: first strong character decides, caret at the start edge (${rtlApp ? 'rtl' : 'ltr'} app)', (t) async {
      _phone(t);
      await t.pumpWidget(_app(_composer(_Sent()), rtl: rtlApp));
      TextDirection? dir() => t.widget<TextField>(_field).textDirection;
      expect(dir(), isNull, reason: 'empty: ambient');
      await _type(t, 'مرحبا بالعالم');
      expect(dir(), TextDirection.rtl);
      final ed = t.state<EditableTextState>(find.byType(EditableText));
      final ro = ed.renderEditable;
      final start = ro.getLocalRectForCaret(const TextPosition(offset: 0));
      final end = ro.getLocalRectForCaret(const TextPosition(offset: 13));
      expect(start.left, greaterThan(end.left), reason: 'RTL text starts at the right edge');
      await _type(t, 'hello world');
      expect(dir(), TextDirection.ltr);
      final s2 = ro.getLocalRectForCaret(const TextPosition(offset: 0));
      final e2 = ro.getLocalRectForCaret(const TextPosition(offset: 11));
      expect(s2.left, lessThan(e2.left), reason: 'LTR text starts at the left edge');
      await _type(t, '123 مرحبا');
      expect(dir(), TextDirection.rtl, reason: 'digits are neutral: first strong letter wins');
      await _type(t, '');
      expect(dir(), isNull);
    });
  }
}
