import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_terminal.dart';
import 'package:reev_app/shell/terminal_view.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> mount(
    WidgetTester t, {
    required Locale locale,
    double width = 390,
    double scale = 1,
  }) async {
    t.view.physicalSize = Size(width * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    t.view.platformDispatcher.textScaleFactorTestValue = scale;
    addTearDown(t.view.reset);
    var reads = 0;
    Future<Object?> rpc(String method, Map<String, dynamic> params) async {
      if (method == 'host/terminal/create') {
        return {'id': '0', 'shell': '/bin/zsh', 'fontFamily': 'monospace'};
      }
      if (method == 'host/terminal/read') {
        reads++;
        return {
          'data': reads == 1
              ? '\x1b[32mahmed@hub\x1b[0m:\x1b[1;34m~/reev\x1b[0m\$ git status\n'
                  'On branch \x1b[36mmain\x1b[0m\n'
                  'Changes not staged for commit:\n'
                  '  \x1b[31mmodified:   app.py\x1b[0m\n'
                  '\x1b[32mahmed@hub\x1b[0m:\x1b[1;34m~/reev\x1b[0m\$ '
              : '',
          'exited': false,
          'exitCode': null,
        };
      }
      return null;
    }

    await t.pumpWidget(ProviderScope(
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: locale,
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: Scaffold(
          body: TerminalView(
            workspacePath: '/w',
            terminals: HostTerminals(rpc, null),
          ),
        ),
      ),
    ));
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 250));
    }
  }

  testWidgets('terminal shows colored scrollback, input writes, always LTR',
      (t) async {
    await mount(t, locale: const Locale('ar'));
    expect(find.textContaining('git status', findRichText: true), findsOneWidget);
    expect(find.textContaining('app.py', findRichText: true), findsOneWidget);
    // Output block is LTR even under the Arabic UI.
    final lv = t.widget<ListView>(find.byType(ListView));
    final dir = t.widget<Directionality>(
      find
          .ancestor(of: find.byType(ListView), matching: find.byType(Directionality))
          .first,
    );
    expect(dir.textDirection, TextDirection.ltr);
    expect(lv.reverse, isTrue);

    await t.enterText(find.byType(TextField), 'ls -la');
    await t.testTextInput.receiveAction(TextInputAction.go);
    await t.pump();
    expect(t.widget<TextField>(find.byType(TextField)).controller!.text, isEmpty);
    expect(t.takeException(), isNull);
  });

  testWidgets('a failed command write shows an error row', (t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    Future<Object?> rpc(String method, Map<String, dynamic> params) async {
      if (method == 'host/terminal/create') {
        return {'id': '0', 'shell': '/bin/zsh'};
      }
      if (method == 'host/terminal/write') {
        throw Exception('socket closed');
      }
      return {'data': '', 'exited': false};
    }

    await t.pumpWidget(ProviderScope(
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: Scaffold(
          body: TerminalView(
            workspacePath: '/w',
            terminals: HostTerminals(rpc, null),
          ),
        ),
      ),
    ));
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 250));
    }
    expect(find.byIcon(Icons.error_outline), findsNothing);
    await t.enterText(find.byType(TextField), 'ls');
    await t.testTextInput.receiveAction(TextInputAction.go);
    await t.pump();
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byIcon(Icons.error_outline), findsOneWidget);
    expect(find.text('Terminal unavailable'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('empty terminal shows the local-shell scope hint, en+ar',
      (t) async {
    for (final (locale, expected) in [
      (const Locale('en'), 'Interactive local shell.'),
      (const Locale('ar'), 'طرفية محلية تفاعلية.'),
    ]) {
      t.view.physicalSize = const Size(390 * 2, 844 * 2);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      Future<Object?> rpc(String method, Map<String, dynamic> params) async {
        if (method == 'host/terminal/create') {
          return {'id': '0', 'shell': '/bin/zsh'};
        }
        return {'data': '', 'exited': false, 'exitCode': null};
      }

      await t.pumpWidget(ProviderScope(
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: locale,
          supportedLocales: AppL10n.supportedLocales,
          localizationsDelegates: AppL10n.delegates,
          home: Scaffold(
            body: TerminalView(
              workspacePath: '/w',
              terminals: HostTerminals(rpc, null),
            ),
          ),
        ),
      ));
      for (var i = 0; i < 4; i++) {
        await t.pump(const Duration(milliseconds: 250));
      }
      expect(find.textContaining(expected), findsOneWidget);
      expect(t.takeException(), isNull);
    }
  });

  for (final (name, locale) in [
    ('en', const Locale('en')),
    ('ar', const Locale('ar')),
  ]) {
    testWidgets('golden terminal tab $name', (t) async {
      await mount(t, locale: locale);
      await expectLater(
          find.byType(Scaffold), matchesGoldenFile('goldens/terminal_$name.png'));
    });
  }

  testWidgets('no overflow at 430x932 x2.0', (t) async {
    t.view.physicalSize = const Size(430 * 2, 932 * 2);
    await mount(t, locale: const Locale('ar'), width: 430, scale: 2);
    expect(t.takeException(), isNull);
  });
}
