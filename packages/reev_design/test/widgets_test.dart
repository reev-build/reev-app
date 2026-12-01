import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

Widget wrap(
  Widget child, {
  ThemeData? theme,
  TextDirection direction = TextDirection.ltr,
}) {
  return MaterialApp(
    theme: theme ?? ReevTheme.zaiLight(),
    home: Directionality(
      textDirection: direction,
      child: Scaffold(body: Center(child: child)),
    ),
  );
}

void main() {
  group('ReevButton', () {
    testWidgets('variants paint token colors', (tester) async {
      await tester.pumpWidget(
        wrap(
          Column(
            children: const [
              ReevButton(label: 'Primary'),
              ReevButton(
                label: 'Secondary',
                variant: ReevButtonVariant.secondary,
              ),
              ReevButton(label: 'Ghost', variant: ReevButtonVariant.ghost),
              ReevButton(
                label: 'Delete',
                variant: ReevButtonVariant.destructive,
              ),
            ],
          ),
        ),
      );
      final c = ReevColors.zaiLight;
      Container boxOf(String label) => tester.widget<Container>(
        find
            .ancestor(of: find.text(label), matching: find.byType(Container))
            .first,
      );
      expect((boxOf('Primary').decoration! as BoxDecoration).color, c.primary);
      expect(
        (boxOf('Delete').decoration! as BoxDecoration).color,
        c.destructive,
      );
    });

    testWidgets('min touch target 48dp and tap callback', (tester) async {
      var taps = 0;
      await tester.pumpWidget(
        wrap(ReevButton(label: 'Go', onPressed: () => taps++)),
      );
      final size = tester.getSize(find.byType(ReevButton));
      expect(size.height, greaterThanOrEqualTo(48));
      await tester.tap(find.byType(ReevButton));
      expect(taps, 1);
    });

    testWidgets('dark theme uses dark tokens', (tester) async {
      await tester.pumpWidget(
        wrap(const ReevButton(label: 'P'), theme: ReevTheme.zaiDark()),
      );
      final container = tester.widget<Container>(
        find
            .ancestor(of: find.text('P'), matching: find.byType(Container))
            .first,
      );
      expect(
        (container.decoration! as BoxDecoration).color,
        ReevColors.zaiDark.primary,
      );
    });
  });

  group('ReevBadge', () {
    testWidgets('every status shows an icon (never color alone)', (
      tester,
    ) async {
      await tester.pumpWidget(
        wrap(
          Wrap(
            children: const [
              ReevBadge(status: ReevBadgeStatus.success, label: 'Done'),
              ReevBadge(status: ReevBadgeStatus.warning, label: 'Warn'),
              ReevBadge(status: ReevBadgeStatus.destructive, label: 'Fail'),
              ReevBadge(status: ReevBadgeStatus.progress, label: 'Running'),
              ReevBadge(status: ReevBadgeStatus.idle, label: 'Idle'),
            ],
          ),
        ),
      );
      expect(find.byType(Icon), findsNWidgets(5));
      expect(find.text('Running'), findsOneWidget);
    });
  });

  group('ReevChip', () {
    testWidgets('uses domain node colors', (tester) async {
      await tester.pumpWidget(
        wrap(const ReevChip(kind: ReevChipKind.file, label: 'main.dart')),
      );
      final container = tester.widget<Container>(
        find
            .ancestor(
              of: find.text('main.dart'),
              matching: find.byType(Container),
            )
            .first,
      );
      expect(
        (container.decoration! as BoxDecoration).color,
        ReevDomainColors.zaiLight.fileNode,
      );
    });
  });

  group('RTL', () {
    testWidgets('button renders and taps in RTL directionality', (
      tester,
    ) async {
      var taps = 0;
      await tester.pumpWidget(
        wrap(
          ReevButton(
            label: 'تشغيل',
            icon: const Icon(Icons.play_arrow),
            onPressed: () => taps++,
          ),
          direction: TextDirection.rtl,
        ),
      );
      expect(find.text('تشغيل'), findsOneWidget);
      await tester.tap(find.byType(ReevButton));
      expect(taps, 1);
      // directional padding: icon sits at the start edge (right in RTL)
      final iconLeft = tester.getTopLeft(find.byIcon(Icons.play_arrow)).dx;
      final textLeft = tester.getTopLeft(find.text('تشغيل')).dx;
      expect(
        iconLeft,
        greaterThan(textLeft),
        reason: 'in RTL the leading icon is on the right',
      );
    });

    testWidgets('badge and chip render Arabic labels in RTL', (tester) async {
      await tester.pumpWidget(
        wrap(
          Column(
            children: const [
              ReevBadge(status: ReevBadgeStatus.success, label: 'تم'),
              ReevChip(kind: ReevChipKind.skill, label: 'مهارة'),
            ],
          ),
          theme: ReevTheme.zaiDark(),
          direction: TextDirection.rtl,
        ),
      );
      expect(find.text('تم'), findsOneWidget);
      expect(find.text('مهارة'), findsOneWidget);
    });
  });

  group('ReevTextField', () {
    testWidgets('focused border is 2px inputBorderFocused', (tester) async {
      await tester.pumpWidget(wrap(const ReevTextField(hint: 'Type')));
      await tester.tap(find.byType(TextField));
      await tester.pump();
      final field = tester.widget<TextField>(find.byType(TextField));
      final focused = field.decoration!.focusedBorder as OutlineInputBorder;
      expect(focused.borderSide.width, 2);
      expect(focused.borderSide.color, ReevColors.zaiLight.inputBorderFocused);
    });

    testWidgets('mobileInputSafe uses fixed 16px', (tester) async {
      await tester.pumpWidget(wrap(const ReevTextField()));
      final field = tester.widget<TextField>(find.byType(TextField));
      expect(field.style!.fontSize, 16);
    });
  });
}
