import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

/// Golden image tests: catalog primitives in LTR/RTL x Zai Light/Dark
/// (foundations 6.11 layout-test matrix, widget subset).
Widget catalog() {
  return Padding(
    padding: const EdgeInsets.all(16),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const ReevButton(label: 'Continue', icon: Icon(Icons.play_arrow)),
        const SizedBox(height: 12),
        const Wrap(
          spacing: 8,
          runSpacing: 8,
          children: [
            ReevBadge(status: ReevBadgeStatus.success, label: 'Done'),
            ReevBadge(status: ReevBadgeStatus.warning, label: 'Warn'),
            ReevBadge(status: ReevBadgeStatus.destructive, label: 'Fail'),
            ReevBadge(status: ReevBadgeStatus.progress, label: 'Running'),
            ReevBadge(status: ReevBadgeStatus.idle, label: 'Idle'),
          ],
        ),
        const SizedBox(height: 12),
        const Wrap(
          spacing: 8,
          children: [
            ReevChip(kind: ReevChipKind.file, label: 'main.dart'),
            ReevChip(kind: ReevChipKind.skill, label: 'review'),
            ReevChip(kind: ReevChipKind.command, label: '/plan'),
            ReevChip(kind: ReevChipKind.subagent, label: 'scout'),
          ],
        ),
        const SizedBox(height: 12),
        const SizedBox(width: 280, child: ReevTextField(hint: 'Message REEV')),
        const SizedBox(height: 12),
        const ReevFakeGlass(
          padding: EdgeInsets.all(12),
          child: SizedBox(
            width: 248,
            child: Text('FakeGlass surface - no blur'),
          ),
        ),
        const SizedBox(height: 12),
        const ReevButton(
          label: 'Glass action',
          variant: ReevButtonVariant.glass,
          icon: Icon(Icons.bolt),
        ),
      ],
    ),
  );
}

void main() {
  for (final (themeName, theme) in [
    ('light', ReevTheme.zaiLight()),
    ('dark', ReevTheme.zaiDark()),
  ]) {
    for (final (dirName, dir) in [
      ('ltr', TextDirection.ltr),
      ('rtl', TextDirection.rtl),
    ]) {
      testWidgets('catalog $themeName $dirName', (tester) async {
        await tester.pumpWidget(
          MaterialApp(
            theme: theme,
            home: Directionality(
              textDirection: dir,
              child: Scaffold(
                backgroundColor: theme.scaffoldBackgroundColor,
                body: Stack(
                  children: [
                    Padding(
                      padding: EdgeInsets.only(
                        top: ReevGlass.zaiLight.headerSpace + 24,
                      ),
                      child: catalog(),
                    ),
                    const ReevGlassHeader(
                      title: Text('REEV session'),
                      leading: ReevGlassHeaderButton(
                        icon: Icons.arrow_back,
                        tooltip: 'Back',
                      ),
                      trailing: [
                        ReevGlassHeaderButton(
                          icon: Icons.more_vert,
                          tooltip: 'More',
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
        await expectLater(
          find.byType(Scaffold),
          matchesGoldenFile('goldens/catalog_${themeName}_$dirName.png'),
        );
      });
    }
  }
}
