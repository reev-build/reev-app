import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/widgets/new_tab_launcher.dart';

/// Whole-screen goldens for the New tab launcher page, 360x800 logical at
/// dpr 1.0625 (382x850 device px, the reference frame). Page at the measured
/// 87.7% width (315.7pt) anchored trailing, over a dimmed session strip on
/// the leading edge. Entry names are FIXTURE values from the recording; the
/// shipped widget is catalog-driven. The loading golden pumps fixed
/// durations only, because the skeleton shimmer is a repeating animation.

const fixtureBuiltin = [
  NewTabEntry(
      id: 'files',
      icon: Icons.folder_outlined,
      name: 'Files',
      description: 'Select a file from the workspace'),
  NewTabEntry(
      id: 'previews',
      icon: Icons.language,
      name: 'Interactive previews',
      description: 'Interactive views and live apps'),
  NewTabEntry(
      id: 'terminal',
      icon: Icons.terminal,
      name: 'Terminal',
      description: 'Run commands and view output'),
  NewTabEntry(
      id: 'review',
      icon: Icons.note_add_outlined,
      name: 'Review',
      description: 'Review code changes and diffs'),
];

const fixturePlugins = [
  NewTabEntry(
      id: 'browser',
      icon: Icons.public,
      name: 'Browser Use',
      description: 'Drive a web browser'),
  NewTabEntry(
      id: 'docs',
      icon: Icons.article_outlined,
      name: 'Documents',
      description: 'Read and write documents'),
];

Widget scene({bool loading = true}) {
  const sz = Size(360, 800);
  return RepaintBoundary(
    key: const Key('shot'),
    child: MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: sz),
        child: Scaffold(
          backgroundColor: const Color(0xFF000000),
          body: Stack(children: [
            // Session backdrop: dimmed timeline mock, full width.
            Positioned.fill(
              child: Padding(
                padding: const EdgeInsets.fromLTRB(11, 110, 11, 0),
                child: Opacity(
                  opacity: 0.45,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      for (final w in [250.0, 300.0, 210.0, 320.0, 180.0, 260.0])
                        Padding(
                          padding: const EdgeInsets.only(bottom: 18),
                          child: Container(
                            width: w,
                            height: 13,
                            decoration: BoxDecoration(
                              color: const Color(0xFF2A2A2A),
                              borderRadius: BorderRadius.circular(4),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ),
            NewTabLauncher(
              builtinTabs: fixtureBuiltin,
              plugins: loading ? const [] : fixturePlugins,
              pluginsLoading: loading,
            ),
          ]),
        ),
      ),
    ),
  );
}

void main() {
  Future<void> phoneView(WidgetTester t) async {
    const sz = Size(360, 800);
    t.view.physicalSize = Size(sz.width * 1.0625, sz.height * 1.0625);
    t.view.devicePixelRatio = 1.0625;
    addTearDown(t.view.reset);
  }

  testWidgets('new tab launcher golden, plugins loading', (t) async {
    await phoneView(t);
    await t.pumpWidget(scene());
    await t.pump();
    await t.pump(const Duration(milliseconds: 600));
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/new_tab_launcher_loading_dark_360x800.png'));
  });

  testWidgets('new tab launcher golden, plugins resolved', (t) async {
    await phoneView(t);
    await t.pumpWidget(scene(loading: false));
    await t.pumpAndSettle();
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/new_tab_launcher_dark_360x800.png'));
  });

  testWidgets('page is 87.7 percent wide, anchored trailing', (t) async {
    await phoneView(t);
    await t.pumpWidget(scene(loading: false));
    await t.pumpAndSettle();
    expect(t.getSize(find.byKey(const Key('new-tab-launcher'))).width,
        moreOrLessEquals(315.7, epsilon: 0.2));
    expect(t.getTopRight(find.byKey(const Key('new-tab-launcher'))).dx, 360.0);
    expect(find.byKey(const Key('new-tab-pill')), findsOneWidget);
    expect(find.byKey(const Key('launcher-tab-files')), findsOneWidget);
    expect(find.byKey(const Key('launcher-plugin-browser')), findsOneWidget);
    expect(find.byKey(const Key('plugin-skeleton-0')), findsNothing);
  });

  testWidgets('loading flag renders skeletons, empty catalog renders empty text',
      (t) async {
    await phoneView(t);
    await t.pumpWidget(scene());
    await t.pump();
    expect(find.byKey(const Key('plugin-skeleton-0')), findsOneWidget);
    expect(find.byKey(const Key('plugin-skeleton-3')), findsOneWidget);
    expect(find.text('No recommended app plugins yet'), findsNothing);
    // resolve: no skeletons, real rows
    await t.pumpWidget(scene(loading: false));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('plugin-skeleton-0')), findsNothing);
    // empty catalog (neither loading nor entries)
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: ReevTheme.zaiDark(),
        home: const MediaQuery(
          data: MediaQueryData(size: Size(360, 800)),
          child: Scaffold(
            body: NewTabLauncher(
                builtinTabs: fixtureBuiltin, plugins: []),
          ),
        ),
      ),
    ));
    await t.pumpAndSettle();
    expect(find.text('No recommended app plugins yet'), findsOneWidget);
  });

  testWidgets('open and chrome callbacks fire', (t) async {
    final hits = <String>[];
    await phoneView(t);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: ReevTheme.zaiDark(),
        home: MediaQuery(
          data: const MediaQueryData(size: Size(360, 800)),
          child: Scaffold(
            body: NewTabLauncher(
              builtinTabs: fixtureBuiltin,
              plugins: fixturePlugins,
              onOpenTab: (id) => hits.add('tab:$id'),
              onOpenPlugin: (id) => hits.add('plugin:$id'),
              onViewAllPlugins: () => hits.add('all'),
              onClose: () => hits.add('close'),
            ),
          ),
        ),
      ),
    ));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('open-terminal')));
    await t.pump();
    await t.tap(find.byKey(const Key('open-docs')));
    await t.pump();
    await t.tap(find.byKey(const Key('view-all-plugins')));
    await t.pump();
    await t.tap(find.byKey(const Key('page-close-button')));
    await t.pump();
    expect(hits, ['tab:terminal', 'plugin:docs', 'all', 'close']);
  });
}
