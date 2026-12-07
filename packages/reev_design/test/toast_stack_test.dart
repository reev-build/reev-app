import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Parity row 104: the reference keeps a list of toasts (toast.tsx:136-165
/// @82a618d4), each with its own timer and its own close control, and replaces
/// a toast that shares a `dedupeKey` (toast.tsx:53-56). These tests fail if the
/// toaster goes back to one slot or loses the hand-dismiss control.
Widget _app(Widget home) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      home: home,
    );

/// Pumps a host and hands back a context under the app's Overlay.
Future<BuildContext> _host(WidgetTester t) async {
  late BuildContext ctx;
  await t.pumpWidget(_app(Builder(builder: (c) {
    ctx = c;
    return const Scaffold(body: SizedBox.expand());
  })));
  return ctx;
}

void main() {
  testWidgets('a second toast joins the first instead of wiping it',
      (t) async {
    final ctx = await _host(t);
    ReevToaster.show(ctx, message: 'One');
    ReevToaster.show(ctx, message: 'Two');
    await t.pump();
    expect(find.text('One'), findsOneWidget,
        reason: 'the first toast must still be on screen');
    expect(find.text('Two'), findsOneWidget);
    ReevToaster.dismiss();
    await t.pump();
    expect(find.text('One'), findsNothing);
    expect(find.text('Two'), findsNothing);
  });

  testWidgets('a toast with the same dedupeKey replaces the earlier one',
      (t) async {
    final ctx = await _host(t);
    ReevToaster.show(ctx, message: 'Saving', dedupeKey: 'save');
    ReevToaster.show(ctx, message: 'Saved', dedupeKey: 'save');
    await t.pump();
    expect(find.text('Saving'), findsNothing,
        reason: 'one key, one message: the newer result replaces it');
    expect(find.text('Saved'), findsOneWidget);
    // A different key is a different message and stacks alongside.
    ReevToaster.show(ctx, message: 'Copied', dedupeKey: 'copy');
    await t.pump();
    expect(find.text('Saved'), findsOneWidget);
    expect(find.text('Copied'), findsOneWidget);
    ReevToaster.dismiss();
    await t.pump();
  });

  testWidgets('each toast can be dismissed by hand, and only that one goes',
      (t) async {
    final ctx = await _host(t);
    ReevToaster.show(ctx, message: 'First', duration: const Duration(hours: 1));
    ReevToaster.show(ctx, message: 'Second', duration: const Duration(hours: 1));
    await t.pump();
    expect(find.byIcon(Icons.close), findsNWidgets(2),
        reason: 'every toast carries its own close control');
    await t.tap(find.byIcon(Icons.close).first);
    await t.pump();
    expect(find.text('First'), findsNothing);
    expect(find.text('Second'), findsOneWidget,
        reason: 'closing one toast must not close the stack');
    ReevToaster.dismiss();
    await t.pump();
  });

  testWidgets('each toast keeps its own timer', (t) async {
    final ctx = await _host(t);
    ReevToaster.show(ctx, message: 'Quick', duration: const Duration(seconds: 1));
    ReevToaster.show(ctx, message: 'Slow', duration: const Duration(seconds: 30));
    await t.pump();
    expect(find.text('Quick'), findsOneWidget);
    await t.pump(const Duration(seconds: 2));
    expect(find.text('Quick'), findsNothing);
    expect(find.text('Slow'), findsOneWidget,
        reason: 'a short toast expiring must not take the long one with it');
    ReevToaster.dismiss();
    await t.pump();
  });
}
