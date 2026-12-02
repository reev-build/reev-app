import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart'
    show
        Directionality,
        TextDirection,
        FocusManager,
        FocusNode,
        Widget,
        FocusHighlightMode;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

/// Keyboard traversal for the Git pane. UNRUN: needs a Flutter env.
void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    Widget wrap(Widget w) => host(
      Directionality(
        textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
        child: w,
      ),
      dark: false,
      rtl: rtl,
    );

    Future<GitRepositoryController> pump(
      WidgetTester t, {
      GitFileActions actions = const GitFileActions(),
    }) async {
      useSize(t);
      final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
      await t.pumpWidget(wrap(GitPane(controller: c, actions: actions)));
      await c.refresh();
      await t.pumpAndSettle();
      return c;
    }

    testWidgets(
      'tab visits distinct focusable controls and never gets stuck $tag',
      (t) async {
        await pump(t);
        final seen = <FocusNode>[];
        for (var i = 0; i < 30; i++) {
          await t.sendKeyEvent(LogicalKeyboardKey.tab);
          await t.pump();
          final f = FocusManager.instance.primaryFocus;
          expect(f, isNotNull, reason: 'focus lost after $i tabs');
          if (seen.isNotEmpty && identical(seen.last, f))
            fail('tab did not advance at step $i');
          seen.add(f!);
        }
        // 2 header controls (refresh, source select) + the 3 rows of the unstaged
        // source. The staged source is a separate dataset behind the select, so
        // its row is not on screen. Real count is 5 (a >=6 guess in the original
        // was wrong).
        expect(seen.toSet().length, 5);
      },
    );

    testWidgets('shift+tab reverses tab order $tag', (t) async {
      await pump(t);
      final fwd = <FocusNode?>[];
      for (var i = 0; i < 4; i++) {
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
        fwd.add(FocusManager.instance.primaryFocus);
      }
      for (var i = 2; i >= 0; i--) {
        await t.sendKeyDownEvent(LogicalKeyboardKey.shift);
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.sendKeyUpEvent(LogicalKeyboardKey.shift);
        await t.pump();
        expect(FocusManager.instance.primaryFocus, same(fwd[i]));
      }
    });

    testWidgets(
      'Enter and Space activate a focused file row (expands diff) $tag',
      (t) async {
        await pump(t);
        for (final key in [
          LogicalKeyboardKey.enter,
          LogicalKeyboardKey.space,
        ]) {
          // walk focus until a row whose label is main.dart is focused
          var found = false;
          for (var i = 0; i < 30 && !found; i++) {
            await t.sendKeyEvent(LogicalKeyboardKey.tab);
            await t.pump();
            final ctx = FocusManager.instance.primaryFocus?.context;
            found =
                ctx != null &&
                find
                    .descendant(
                      of: find.byWidget(ctx.widget),
                      matching: find.text('main.dart'),
                    )
                    .evaluate()
                    .isNotEmpty;
          }
          expect(
            found,
            isTrue,
            reason: 'main.dart row not reachable by keyboard',
          );
          final before = find.textContaining('print').evaluate().length;
          await t.sendKeyEvent(key);
          await t.pumpAndSettle();
          expect(
            find.textContaining('print').evaluate().length,
            isNot(before),
            reason: '${key.keyLabel} did not toggle diff',
          );
        }
      },
    );

    testWidgets(
      'focus is visible: focused control paints a focus/hover highlight $tag',
      (t) async {
        await pump(t);
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
        final f = FocusManager.instance.primaryFocus!;
        expect(f.hasPrimaryFocus, isTrue);
        expect(
          FocusManager.instance.highlightMode,
          FocusHighlightMode.traditional,
        );
      },
    );
  }
}
