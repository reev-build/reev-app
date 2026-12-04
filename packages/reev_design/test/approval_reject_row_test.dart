import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Reference PermissionDialog: every option row draws its label in the normal
/// foreground, a rejection included, and the row's only emphasis is the
/// background it gets on press. Painting Deny in the destructive colour split
/// it from the two grants above it and made the list read as an error.
void main() {
  for (final theme in <String, ThemeData Function()>{
    'dark': ReevTheme.zaiDark,
    'light': ReevTheme.zaiLight,
  }.entries) {
    testWidgets('${theme.key}: a reject row keeps the normal foreground',
        (t) async {
      late ReevColors colors;
      await t.pumpWidget(MaterialApp(
        theme: theme.value(),
        debugShowCheckedModeBanner: false,
        home: Builder(builder: (c) {
          colors = c.colors;
          return Scaffold(
            body: ReevApprovalDock(
              title: 'echo pair-capture',
              riskLabel: 'Medium risk',
              risk: ReevApprovalRisk.medium,
              description: 'Awaiting approval',
              allowLabel: 'Allow',
              denyLabel: 'Deny',
              numberedOptions: [
                ReevApprovalOption(label: 'Allow', onTap: () {}),
                ReevApprovalOption(
                    label: 'Always allow in this session', onTap: () {}),
                ReevApprovalOption(label: 'Deny', reject: true, onTap: () {}),
              ],
            ),
          );
        }),
      ));

      Color? labelColor(String label) =>
          t.widget<Text>(find.text(label)).style?.color;

      expect(labelColor('Deny'), colors.foreground);
      expect(labelColor('Deny'), isNot(colors.destructive));
      expect(labelColor('Allow'), colors.foreground);
      expect(labelColor('Always allow in this session'), colors.foreground);
      // The rejection keeps its own numbered row instead of a stray label.
      expect(find.text('3.'), findsOneWidget);
      expect(find.text('Deny'), findsOneWidget);
    });
  }
}
