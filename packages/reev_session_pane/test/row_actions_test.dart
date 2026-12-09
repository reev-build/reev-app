// Row actions: copy 1200ms check state, disabled-empty copy, and the
// INFERRED long-press bottom sheet (same items as the inline row).
// Left on the pane's own row for now: the shipped row has no long-press sheet
// (no onLongPress anywhere in reev_timeline_rows) and no row-action-* keys, so
// the sheet this file asserts is a pane-only affordance. Wiring it would test
// a control the app does not draw.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(SessionPaneController c,
    {required bool rtl, SessionPaneHost? host}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    locale: Locale(rtl ? 'ar' : 'en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(controller: c, host: host ?? const SessionPaneHost()),
  );
}

void _phone(WidgetTester t) {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
}

FixtureController _fixture() => FixtureController(const SessionPaneState(
      title: 'r',
      modelLabel: 'm',
      rows: [
        UserInputRow('u1', text: 'hello user'),
        AssistantTextRow('a1', markdown: 'md body', timeLabel: '01:00 PM'),
      ],
    ));

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';

    testWidgets('copy swaps to a success check for 1200ms ($tag)', (t) async {
      _phone(t);
      String? clipped;
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.setData') {
          clipped = (call.arguments as Map)['text'] as String?;
        }
        return null;
      });
      addTearDown(() => t.binding.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, null));
      await t.pumpWidget(_app(_fixture(), rtl: rtl));
      final copy = find.byTooltip(rtl ? 'نسخ' : 'Copy').first;
      expect(copy, findsOneWidget);
      expect(find.byIcon(Icons.check), findsNothing);
      await t.tap(copy);
      await t.pump();
      expect(clipped, isNotNull);
      expect(find.byIcon(Icons.check), findsOneWidget);
      await t.pump(const Duration(milliseconds: 1199));
      expect(find.byIcon(Icons.check), findsOneWidget);
      await t.pump(const Duration(milliseconds: 2));
      expect(find.byIcon(Icons.check), findsNothing);
      expect(find.byTooltip(rtl ? 'نسخ' : 'Copy').first, findsOneWidget);
    });

    testWidgets('long-press user bubble: sheet with copy + edit ($tag)',
        (t) async {
      _phone(t);
      var edited = '';
      await t.pumpWidget(_app(_fixture(),
          rtl: rtl,
          host: SessionPaneHost(onEditUserMessage: (id) => edited = id)));
      await t.longPress(find.text('hello user'));
      await t.pump(const Duration(milliseconds: 300));
      expect(find.byKey(const Key('row-action-copy')), findsOneWidget);
      expect(find.byKey(const Key('row-action-edit')), findsOneWidget);
      expect(find.byKey(const Key('row-action-fork')), findsNothing);
      await t.tap(find.byKey(const Key('row-action-edit')));
      await t.pumpAndSettle();
      expect(edited, 'u1');
      expect(find.byKey(const Key('row-action-copy')), findsNothing,
          reason: 'sheet popped');
    });

    testWidgets('long-press assistant row: sheet with copy + fork + anchor ($tag)',
        (t) async {
      _phone(t);
      var forked = '';
      var anchored = '';
      await t.pumpWidget(_app(_fixture(),
          rtl: rtl,
          host: SessionPaneHost(
            onForkMessage: (id) => forked = id,
            onAnchorMessage: (id) => anchored = id,
          )));
      await t.longPress(find.text('md body'));
      await t.pump(const Duration(milliseconds: 300));
      expect(find.byKey(const Key('row-action-copy')), findsOneWidget);
      expect(find.byKey(const Key('row-action-fork')), findsOneWidget);
      expect(find.byKey(const Key('row-action-anchor')), findsOneWidget);
      expect(find.byKey(const Key('row-action-edit')), findsNothing);
      await t.tap(find.byKey(const Key('row-action-fork')));
      await t.pumpAndSettle();
      expect(forked, 'a1');
      expect(anchored, isEmpty);
    });

    testWidgets('long-press sheet omits unavailable host actions ($tag)',
        (t) async {
      _phone(t);
      await t.pumpWidget(_app(_fixture(), rtl: rtl));
      await t.longPress(find.text('md body'));
      await t.pump(const Duration(milliseconds: 300));
      expect(find.byKey(const Key('row-action-copy')), findsOneWidget);
      expect(find.byKey(const Key('row-action-fork')), findsNothing);
      expect(find.byKey(const Key('row-action-anchor')), findsNothing);
      await t.tap(find.byKey(const Key('row-action-copy')));
      await t.pumpAndSettle();
      expect(find.byKey(const Key('row-action-copy')), findsNothing);
    });

    testWidgets('retry-stronger shows only on the designated row ($tag)',
        (t) async {
      _phone(t);
      var got = '';
      final label = rtl ? 'أعد المحاولة بنموذج أقوى' : 'Retry with stronger model';
      await t.pumpWidget(_app(_fixture(),
          rtl: rtl,
          host: SessionPaneHost(
              onRetryStronger: (id) => got = id,
              retryStrongerRowId: 'a1')));
      expect(find.byTooltip(label), findsOneWidget);
      expect(t.getSize(find.ancestor(of: find.byTooltip(label), matching: find.byType(SizedBox)).first).height, greaterThanOrEqualTo(44));
      await t.tap(find.byTooltip(label));
      expect(got, 'a1');
      await t.pumpWidget(_app(_fixture(),
          rtl: rtl,
          host: SessionPaneHost(
              onRetryStronger: (id) => got = id,
              retryStrongerRowId: null)));
      expect(find.byTooltip(label), findsNothing);
    });
  }
}
