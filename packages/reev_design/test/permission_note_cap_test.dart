import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Row 96: the deny-with-a-note row is capped. The reference caps the same
/// row at MAX_PERMISSION_FEEDBACK_CHARS and holds it to five visible lines
/// with the field scrolling inside (PermissionDialog.tsx:1215-1252). Ours had
/// no cap at all, so a pasted paragraph pushed the option rows and Confirm off
/// the sheet. Reverting the cap makes both tests fail.

Widget _app(Widget body) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  home: Scaffold(
    body: SingleChildScrollView(padding: const EdgeInsets.all(12), child: body),
  ),
);

Widget _dock({ValueChanged<String>? onFreeText}) => ReevApprovalDock(
  title: 'Run command',
  riskLabel: 'Medium',
  allowLabel: 'Allow',
  denyLabel: 'Deny',
  risk: ReevApprovalRisk.medium,
  meta: const [],
  numberedOptions: const [
    ReevApprovalOption(label: 'Allow'),
    ReevApprovalOption(label: 'Deny', reject: true),
  ],
  confirmLabel: 'Confirm',
  onConfirm: () {},
  freeTextHint: 'Tell the model what to do instead...',
  freeTextSendLabel: 'Send',
  onFreeText: onFreeText ?? (_) {},
);

void main() {
  testWidgets('the note field is capped and grows to five lines', (t) async {
    await t.pumpWidget(_app(_dock()));

    final field = t.widget<TextField>(find.byType(TextField));
    expect(field.maxLength, kPermissionNoteMaxChars,
        reason: 'an uncapped note can push the options and Confirm off screen');
    expect(field.maxLines, kPermissionNoteVisibleLines,
        reason: 'the field scrolls inside itself past five lines');
  });

  testWidgets('a pasted paragraph is truncated at the cap', (t) async {
    String? sent;
    await t.pumpWidget(_app(_dock(onFreeText: (v) => sent = v)));

    final long = 'x' * (kPermissionNoteMaxChars + 500);
    await t.enterText(find.byType(TextField), long);
    await t.pump();

    final field = t.widget<TextField>(find.byType(TextField));
    expect(field.controller!.text.length, kPermissionNoteMaxChars);
    expect(sent, isNull);
  });

  testWidgets('a normal note still sends', (t) async {
    String? sent;
    await t.pumpWidget(_app(_dock(onFreeText: (v) => sent = v)));

    await t.enterText(find.byType(TextField), 'use the read-only replica');
    await t.pump();
    await t.tap(find.byIcon(Icons.arrow_upward));
    await t.pump();

    expect(sent, 'use the read-only replica');
  });
}
