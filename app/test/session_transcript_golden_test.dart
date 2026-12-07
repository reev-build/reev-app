import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

import 'support.dart';
import 'support/test_sessions_index.dart';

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

void main() {
  setUpAll(loadReevTestFonts);

Future<FakeTransport> mountTr(WidgetTester t, {List<Row>? rowsIn, String lang = 'en', double w = 390, double h = 844, double scale = 1, List<Map<String, dynamic>> pending = const [], List<Map<String, dynamic>> queue = const [], Map<String, dynamic> rest = const {}, bool hookGate = false}) async {
    t.view.physicalSize = Size(w * 2, h * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = FakeTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
      demoSessionsIndexOverride,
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
        child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1'))),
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
  testWidgets('shipped transcript: markdown answer', (t) async {
    await mountTr(t);
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_transcript_en_390x844.png'));
  });

  testWidgets('shipped transcript: markdown answer, RTL', (t) async {
    await mountTr(t, lang: 'ar');
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_transcript_ar_390x844.png'));
  });

  testWidgets('shipped transcript: tool call group', (t) async {
    await mountTr(t, rowsIn: _rowsTools());
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_transcript_tools_en_390x844.png'));
  });

  testWidgets('shipped transcript: tool call group, RTL', (t) async {
    await mountTr(t, rowsIn: _rowsTools(), lang: 'ar');
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_transcript_tools_ar_390x844.png'));
  });

  testWidgets('shipped transcript: permission dock', (t) async {
    await mountTr(t, pending: [_ask()]);
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_transcript_permission_en_390x844.png'));
  });

  testWidgets('shipped transcript: permission dock, RTL', (t) async {
    await mountTr(t, pending: [_ask()], lang: 'ar');
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_transcript_permission_ar_390x844.png'));
  });

  testWidgets('shipped transcript: Arabic body text', (t) async {
    await mountTr(t, rowsIn: _rowsAr(), lang: 'ar');
    await expectLater(find.byType(ReevApp),
        matchesGoldenFile('goldens/session_transcript_body_ar_390x844.png'));
  });
}
