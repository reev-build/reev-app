import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_git/reev_git.dart';
import 'support.dart';

void main() {
  testWidgets(
    'git pane picks up the Reev dark theme from the app (no explicit theme)',
    (t) async {
      useSize(t);
      final c = GitRepositoryController(service: FakeGit(), workspacePath: ws);
      late BuildContext inner;
      await t.pumpWidget(
        MaterialApp(
          theme: ReevTheme.zaiLight(),
          darkTheme: ReevTheme.zaiDark(),
          themeMode: ThemeMode.dark,
          home: Scaffold(
            body: Builder(
              builder: (ctx) {
                inner = ctx;
                return GitPane(controller: c);
              },
            ),
          ),
        ),
      );
      await c.refresh();
      await t.pumpAndSettle();
      final dark = ReevTheme.zaiDark();
      expect(Theme.of(inner).brightness, Brightness.dark);
      expect(inner.colors.background, dark.extension<ReevColors>()!.background);
      expect(
        inner.colors.background,
        isNot(ReevTheme.zaiLight().extension<ReevColors>()!.background),
      );
      expect(find.byType(GitPane), findsOneWidget);
      expect(t.takeException(), isNull);
    },
  );
}
