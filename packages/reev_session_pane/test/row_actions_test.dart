// Row actions: the shipped row's action bar, which is what the app draws.
//
// The reference has no message long-press menu (zero hits for onLongPress
// anywhere under packages/ui/src). Its action row is revealed at the turn tail
// on a completed assistant row (v4/ConversationRowView.tsx:1712-1731 @82a618d4:
// copy with a 1200ms check state, fork only when a fork target exists, hook
// details, the timestamp as a read-only label, connected-bot delivery). The
// pane's own long-press sheet was an affordance the reference does not have, so
// it was deleted rather than covered; this file now draws the shipped row and
// pins the bar in its place.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget _app(SessionPaneController c,
    {required bool rtl, SessionPaneHost? host}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    locale: Locale(rtl ? 'ar' : 'en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(
      rowBuilder: shippedRowBuilder(),
      controller: c,
      host: host ?? const SessionPaneHost(),
    ),
  );
}

/// The pane's own row, with no rowBuilder: the only path that ever drew the
/// long-press sheet, and the one the deletion touched.
Widget _paneRowApp(SessionPaneController c, {required bool rtl}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    locale: Locale(rtl ? 'ar' : 'en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(controller: c),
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

    testWidgets('long-press opens no menu: the sheet is gone ($tag)',
        (t) async {
      _phone(t);
      await t.pumpWidget(_paneRowApp(_fixture(), rtl: rtl));
      await t.longPress(find.text('md body'));
      await t.pump(const Duration(milliseconds: 300));
      // The deleted sheet's own keys, and the sheet itself: neither the bar's
      // controls nor a sheet surface may appear from a long press. This mounts
      // the pane's own row because that is the row that had the sheet; before
      // the deletion this finds row-action-copy and a ReevSheet.
      expect(find.byKey(const Key('row-action-copy')), findsNothing);
      expect(find.byKey(const Key('row-action-fork')), findsNothing);
      expect(find.byType(ReevSheet), findsNothing);
    });

    testWidgets('fork sits in the bar only when a fork target exists ($tag)',
        (t) async {
      _phone(t);
      var forked = '';
      final label = rtl ? 'تفريع' : 'Fork';
      await t.pumpWidget(_app(_fixture(),
          rtl: rtl, host: SessionPaneHost(onForkMessage: (id) => forked = id)));
      expect(find.byTooltip(label), findsOneWidget);
      await t.tap(find.byTooltip(label));
      expect(forked, 'a1');
      await t.pumpWidget(_app(_fixture(), rtl: rtl));
      expect(find.byTooltip(label), findsNothing,
          reason: 'no fork target, no fork action (ConversationRowView.tsx:1723)');
    });

    testWidgets('edit on a sent user row is in the bar ($tag)', (t) async {
      _phone(t);
      var edited = '';
      final label = rtl ? 'تعديل' : 'Edit';
      await t.pumpWidget(_app(_fixture(),
          rtl: rtl,
          host: SessionPaneHost(onEditUserMessage: (id) => edited = id)));
      expect(find.byTooltip(label), findsOneWidget);
      await t.tap(find.byTooltip(label));
      expect(edited, 'u1');
    });

    testWidgets('retry-stronger shows only on the designated row ($tag)',
        (t) async {
      _phone(t);
      final semantics = t.ensureSemantics();
      var got = '';
      final label = rtl ? 'أعد المحاولة بنموذج أقوى' : 'Retry with stronger model';
      await t.pumpWidget(_app(_fixture(),
          rtl: rtl,
          host: SessionPaneHost(
              onRetryStronger: (id) => got = id,
              retryStrongerRowId: 'a1')));
      expect(find.byTooltip(label), findsOneWidget);
      // The shipped bar keeps the visual at 33dp and grows the target to 44
      // (MinHitTarget: layout and paint unchanged, hit test and semantics rect
      // expanded), so the 44dp rule is measured on the semantics rect.
      expect(t.getSize(find.ancestor(of: find.byTooltip(label), matching: find.byType(MinHitTarget)).first).height, 33.0);
      expect(t.getSemantics(find.byTooltip(label)).rect.height, greaterThanOrEqualTo(44));
      semantics.dispose();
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
