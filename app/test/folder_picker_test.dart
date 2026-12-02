import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/folder_picker.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);

  /// Fake hub file channel: / has [home, etc], /home has [ahmed].
  Future<Object?> fakeRpc(String method, Map<String, dynamic> params) async {
    if (method == 'host/system/info') return {'homedir': '/home'};
    if (method == 'host/file/readdir') {
      final p = params['path'];
      if (p == '/home') {
        return [
          {'path': '/home/ahmed', 'name': 'ahmed', 'type': 'directory'},
          {'path': '/home/notes.txt', 'name': 'notes.txt', 'type': 'file'},
        ];
      }
      return [
        {'path': '/home', 'name': 'home', 'type': 'directory'},
        {'path': '/etc', 'name': 'etc', 'type': 'directory',
            'isSymbolicLink': true},
      ];
    }
    throw StateError('unexpected $method');
  }

  Future<void> mount(WidgetTester t,
      {required void Function(String) onSelect, String lang = 'en'}) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final c = ProviderContainer(
        overrides: [hostRpcProvider.overrideWith((_) => fakeRpc)]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: Locale(lang),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          body: Consumer(
            builder: (ctx, ref, _) => FilledButton(
              onPressed: () =>
                  showFolderPickerSheet(context: ctx, ref: ref, onSelect: onSelect),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 100));
  }

  testWidgets('opens at homedir, lists dirs only, select returns path',
      (t) async {
    String? picked;
    await mount(t, onSelect: (p) => picked = p);
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    // homedir /home: dir row present, file row filtered out.
    expect(find.text('ahmed'), findsOneWidget);
    expect(find.text('notes.txt'), findsNothing);
    // Confirm selects the current path.
    await t.tap(find.text('Open workspace here'));
    await t.pumpAndSettle();
    expect(picked, '/home');
  });

  testWidgets('navigates up to / and into a subdir', (t) async {
    String? picked;
    await mount(t, onSelect: (p) => picked = p);
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    await t.tap(find.text('..'));
    await t.pumpAndSettle();
    expect(find.text('etc'), findsOneWidget);
    await t.tap(find.text('home'));
    await t.pumpAndSettle();
    expect(find.text('ahmed'), findsOneWidget);
    await t.tap(find.text('ahmed'));
    await t.pumpAndSettle();
    // /home/ahmed has no subdirs -> empty state.
    await t.tap(find.text('Open workspace here'));
    await t.pumpAndSettle();
    expect(picked, '/home/ahmed');
  });
}
