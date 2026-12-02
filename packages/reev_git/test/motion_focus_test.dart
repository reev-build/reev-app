import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  testWidgets('spinner is static under disableAnimations', (t) async {
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: const MediaQuery(
          data: MediaQueryData(disableAnimations: true),
          child: Scaffold(body: GitSpinner()),
        ),
      ),
    );
    expect(find.byType(CircularProgressIndicator), findsNothing);
    expect(find.byIcon(Icons.more_horiz), findsOneWidget);
  });

  testWidgets(
    'branch picker footer actions are keyboard focusable and labeled',
    (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      await t.pumpWidget(
        host(
          Center(
            child: GitBranchSwitcher(
              service: FakeGit(),
              workspacePath: ws,
              summary: summary,
              dirtyFileCount: 0,
              onRefreshGit: () {},
              onOpenGraph: () {},
            ),
          ),
        ),
      );
      await t.tap(find.byType(GitBranchSwitcher));
      await t.pumpAndSettle();
      expect(find.byType(ReevFocusRing), findsWidgets);
      expect(find.bySemanticsLabel('Git Graph'), findsWidgets);
      for (var i = 0; i < 4; i++) {
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pump();
      }
      expect(t.takeException(), isNull);
      h.dispose();
    },
  );
}
