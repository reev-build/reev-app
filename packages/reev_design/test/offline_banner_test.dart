import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(
  Widget child,
  TextDirection dir,
  double scale, {
  ThemeData? theme,
}) => MediaQuery(
  data: MediaQueryData(
    size: const Size(390, 300),
    disableAnimations: true,
    textScaler: TextScaler.linear(scale),
  ),
  child: MaterialApp(
    theme: theme ?? ReevTheme.zaiDark(),
    home: Directionality(
      textDirection: dir,
      child: Scaffold(body: SafeArea(child: child)),
    ),
  ),
);

const _ar =
    'غير متصل بالخادم حاليا، تظهر بيانات مخزنة وسيتم تأجيل الإجراءات حتى عودة الاتصال';

void main() {
  testWidgets('reconnect fires and sits under the message', (t) async {
    var n = 0;
    await t.pumpWidget(
      _host(
        ReevOfflineBanner(
          label: 'Offline',
          reconnectLabel: 'Reconnect',
          onReconnect: () => n++,
        ),
        TextDirection.ltr,
        1.0,
      ),
    );
    final msg = t.getRect(find.text('Offline'));
    final btn = t.getRect(find.text('Reconnect'));
    expect(btn.top, greaterThanOrEqualTo(msg.bottom));
    await t.tap(find.text('Reconnect'));
    expect(n, 1);
  });

  testWidgets('no action without onReconnect', (t) async {
    await t.pumpWidget(
      _host(const ReevOfflineBanner(label: 'Offline'), TextDirection.ltr, 1.0),
    );
    expect(find.byType(ReevButton), findsNothing);
  });

  for (final (name, dir, label, action) in [
    (
      'ltr',
      TextDirection.ltr,
      'Offline. Showing cached data, actions are deferred until the connection returns.',
      'Reconnect',
    ),
    ('rtl', TextDirection.rtl, _ar, 'إعادة الاتصال'),
  ]) {
    for (final scale in [1.0, 2.0]) {
      testWidgets('golden offline banner $name x$scale', (t) async {
        t.view.physicalSize = const Size(390, 300);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          _host(
            ReevOfflineBanner(
              label: label,
              reconnectLabel: action,
              onReconnect: () {},
            ),
            dir,
            scale,
          ),
        );
        await t.pump();
        expect(t.takeException(), isNull);
        await expectLater(
          find.byType(Scaffold),
          matchesGoldenFile('goldens/offline_banner_${name}_x$scale.png'),
        );
      });
    }
  }

  // Light theme: the warning icon is corrected to 3:1 on the 12% fill
  // (reevLegibleOn); pin that in a golden in both directions.
  for (final (name, dir, label, action) in [
    (
      'ltr',
      TextDirection.ltr,
      'Offline. Showing cached data, actions are deferred until the connection returns.',
      'Reconnect',
    ),
    ('rtl', TextDirection.rtl, _ar, 'إعادة الاتصال'),
  ]) {
    testWidgets('golden offline banner light $name', (t) async {
      t.view.physicalSize = const Size(390, 300);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        _host(
          ReevOfflineBanner(
            label: label,
            reconnectLabel: action,
            onReconnect: () {},
          ),
          dir,
          1.0,
          theme: ReevTheme.zaiLight(),
        ),
      );
      await t.pump();
      expect(t.takeException(), isNull);
      await expectLater(
        find.byType(Scaffold),
        matchesGoldenFile('goldens/offline_banner_light_$name.png'),
      );
    });
  }
}
