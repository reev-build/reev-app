import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:intl/date_symbol_data_local.dart'
    show initializeDateFormatting;
import 'package:intl/intl.dart' as intl;
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show TimelineScrollMemory;
import 'package:reev_state/reev_state.dart';
import 'package:reev_test_support/testing.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevRowClock;

import 'support.dart';
import 'support/test_sessions_index.dart';

/// The clock these masters are cut against: an absolute instant, deliberately
/// built from literals with no reference to the current date.
///
/// A pin derived from now() would shift at midnight and red the morning after
/// it was cut, with the same shape of failure as the wall clock it replaced, and
/// a run an hour later would never see it. The stamp and the label both read
/// this clock, so the label is the time alone in every locale, no date reaches a
/// pixel, and the drawn hour does not depend on the runner's time zone either.
///
/// A golden that contains a clock is not a golden, it is a photograph of today.
DateTime pinnedSessionClock() => DateTime(2026, 1, 1, 21, 33);

/// The label the reply row must draw for [pinnedSessionClock], formatted through
/// intl in the scene's locale, which is the path the row itself takes in
/// clockTime. The date symbols are loaded in setUpAll, so intl cannot fall back
/// to MaterialLocalizations and quietly format something else.
String pinnedReplyLabel(String lang) =>
    intl.DateFormat.jm(lang).format(pinnedSessionClock());

const _md = '''## Summary

The module uses `inline code` and a [link](https://example.com).
This is **bold text** inside a sentence.

```python
def fib(n):
    return n if n < 2 else fib(n - 1) + fib(n - 2)
```

| Module | Status | Tests |
| --- | --- | --- |
| app.py | ok | 12 |
| util.py | warn | 3 |

Inline math \$E=mc^2\$ and a block:

\$\$\\int_0^1 x^2 dx = \\frac{1}{3}\$\$

- first point
- second point

> A blockquote.
''';

const _planRest = <String, dynamic>{
  'plan': {
    'items': [
      {'id': 'p1', 'content': 'Step one', 'status': 'inProgress'},
      {'id': 'p2', 'content': 'Step two', 'status': 'pending'},
    ],
  },
};

List<Row> _rows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Analyze the project and show tools please', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': "I'll inspect the project first.", 'turnId': 't1'},
      {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'inputText': 'ls -la && cat README.md', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'assistantText', 'text': _md, 'turnId': 't1'},
    ];



const _mdAr = """## الملخص

يستخدم هذا الملف inline code ورابطاً.

```python
def fib(n):
    return n if n < 2 else fib(n - 1) + fib(n - 2)
```

| الوحدة | الحالة | الاختبارات |
| --- | --- | --- |
| app.py | سليم | 12 |
| util.py | تحذير | 3 |

- النقطة الأولى
- النقطة الثانية
""";

List<Row> _rowsAr() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'حلّل المشروع واعرض الأدوات من فضلك', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'سأفحص المشروع أولاً.', 'turnId': 't1'},
      {'rowId': 4, 'kind': 'assistantText', 'text': _mdAr, 'turnId': 't1'},
    ];

List<Row> _rowsTools() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Analyze the project and show tools please', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': "I'll inspect the project first.", 'turnId': 't1'},
      {'rowId': 4, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'success', 'inputText': 'ls -la && cat README.md', 'turnId': 't1'},
      {'rowId': 5, 'kind': 'toolCall', 'toolName': 'Read', 'status': 'success', 'inputText': 'pubspec.yaml', 'turnId': 't1'},
      {'rowId': 6, 'kind': 'toolCall', 'toolName': 'Bash', 'status': 'running', 'inputText': 'flutter test', 'turnId': 't1'},
    ];

Map<String, dynamic> _ask() => {
      'interactionId': 'i1',
      'kind': 'permission',
      'createdAt': 1,
      'payload': {
        'kind': 'permission',
        'toolName': 'Bash',
        'reason': 'Run command: echo stability-check-1',
        'detail': {'command': 'echo stability-check-1'},
        'options': [
          {'optionId': 'a1', 'label': 'Allow once', 'kind': 'allowOnce'},
          {'optionId': 'd', 'label': 'Deny', 'kind': 'deny'},
        ],
      },
    };

/// The most a transcript master may differ from its render, as a fraction of
/// the image's pixels (what GoldenFileComparator.diffPercent reports: 0.0001 is
/// 0.01%, about 33 of a 390x844 frame's 329160).
///
/// These are the frames a person reads: the reply body, its markdown, the
/// permission prompt, and the time label beside each one, in both directions at
/// three widths. The framework default of 0.01 is 3291 of those pixels, which
/// is wider than a whole time label, so a word that moved or a glyph that
/// dropped out would pass. The bound is a hair above the 0 this file's masters
/// measure at on both the runner and the sandbox, not a margin of comfort.
const double sessionTranscriptGoldenTolerance = 0.0001;

void main() {
  setUpAll(loadReevTestFonts);
  setUpAll(() => useBoundedGolden('test/session_transcript_golden_test.dart',
      tolerance: sessionTranscriptGoldenTolerance));
  // intl raises for a locale whose symbols were never loaded, and the app only
  // loads them in main(), which these tests do not run.
  setUpAll(() async => initializeDateFormatting());
  // TimelineView keeps each session's reading position in a process-wide store,
  // so without this these scenes inherit the offset the previous one left and
  // the masters would be pictures of an inherited frame.
  setUp(TimelineScrollMemory.shared.clear);

Future<FakeTransport> mountTr(WidgetTester t, {List<Row>? rowsIn, String lang = 'en', double w = 390, double h = 844, double scale = 1, List<Map<String, dynamic>> pending = const [], List<Map<String, dynamic>> queue = const [], Map<String, dynamic> rest = const {}, bool hookGate = false}) async {
    t.view.physicalSize = Size(w * 2, h * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = FakeTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
      demoSessionsIndexOverride,
        sessionClockProvider.overrideWithValue(pinnedSessionClock),
        localeProvider.overrideWith((_) => Locale(lang)),
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        conversationTransportProvider.overrideWithValue(tr),
        composerPortProvider.overrideWithValue(FakePort()),
        activeComposerBaseProvider.overrideWith((_) =>
            (workspace: const WorkspaceKey('/w'), scope: const ComposerScope('ns', 'host', 'p'))),
        hookReviewGateProvider.overrideWith((_) => hookGate),
      ],
      child: MediaQuery(
        data: MediaQueryData(size: Size(w, h), textScaler: TextScaler.linear(scale), disableAnimations: true),
        child: ReevRowClock(
            now: pinnedSessionClock,
            child: ReevApp(
                router: buildRouter(initialLocation: Routes.session('s1')))),
      ),
    ));
    for (var i = 0; i < 3; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final rows = rowsIn ?? _rows();
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1),
                queueItems: queue,
                rest: {
                  'revision': 7,
                  if (pending.isNotEmpty) 'pendingInteractions': pending,
                  ...rest,
                }),
            toSeq: 1));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
      return tr;
  }

  Future<void> scrollUp(WidgetTester t) async {
    await t.drag(find.byType(Scrollable).first, const Offset(0, 260));
    await t.pump(const Duration(milliseconds: 250));
  }

  // The shipped transcript, mounted the way the app mounts it: the real router,
  // the real SessionScreen and its own rowBuilder. The pane's own goldens mount
  // SessionPane with no rowBuilder and therefore render row_view.dart, which the
  // app never draws - see packages/reev_session_pane/test/goldens/README.md.
  // One place that says which sizes we cover. 390x844 is an iPhone; 412x915 and
  // 430x932 are the Android widths closest to the device this ships to.
  const sizes = <(double, double)>[(390, 844), (412, 915), (430, 932)];
  final scenes = <String, ({List<Row>? rows, bool pending, String lang})>{
    'markdown': (rows: null, pending: false, lang: 'en'),
    'markdown_rtl': (rows: null, pending: false, lang: 'ar'),
    'tools': (rows: null, pending: false, lang: 'en'),
    'tools_rtl': (rows: null, pending: false, lang: 'ar'),
    'permission': (rows: null, pending: true, lang: 'en'),
    'permission_rtl': (rows: null, pending: true, lang: 'ar'),
    'body_ar': (rows: null, pending: false, lang: 'ar'),
  };

  List<Row>? rowsFor(String name) {
    if (name.startsWith('tools')) return _rowsTools();
    if (name == 'body_ar') return _rowsAr();
    return null;
  }

  for (final (w, h) in sizes) {
    for (final name in scenes.keys) {
      final sc = scenes[name]!;
      final label = '${w.toInt()}x${h.toInt()}';
      testWidgets('shipped transcript: $name $label', (t) async {
        await mountTr(t,
            w: w,
            h: h,
            rowsIn: rowsFor(name),
            lang: sc.lang,
            pending: sc.pending ? [_ask()] : const []);
        await expectLater(find.byType(ReevApp),
            matchesGoldenFile('goldens/session_transcript_${name}_$label.png'));
      });
    }
  }

  testWidgets('a drawn reply time is the injected clock, not the wall clock',
      (t) async {
    await mountTr(t);
    expect(find.textContaining(pinnedReplyLabel('en')), findsWidgets,
        reason: 'the reply time must come from the injected clock; if this fails the '
            'injection is gone and the master is a photograph of today, '
            'which reds at the next minute');
  });

  testWidgets('the Arabic reply time is the injected clock too', (t) async {
    await mountTr(t, lang: 'ar');
    expect(find.textContaining(pinnedReplyLabel('ar')), findsWidgets,
        reason: 'the reply time must come from the injected clock; if this fails the '
            'injection is gone and the master is a photograph of today, '
            'which reds at the next minute');
  });
}
