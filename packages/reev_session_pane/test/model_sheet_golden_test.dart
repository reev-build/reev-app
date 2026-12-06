import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/widgets/model_sheet.dart';

/// Whole-screen goldens for the model panel, 360x800 logical at dpr 1.0625
/// (382x850 device px, the reference frame). Panel at the measured resting
/// position (left 59.4pt, bottom 80.1pt, flush right) over a manual 55%
/// scrim and placeholder backdrop. Provider/model names are FIXTURE values
/// from the recording; the shipped widget renders the configured catalog.

const fixtureProvider =
    ModelSheetProviderEntry(id: 'regolo', label: 'regolo', chip: 'API');

const fixtureModels = [
  ModelSheetEntry(id: 'glm', label: 'glm5.2'),
  ModelSheetEntry(id: 'qwen122', label: 'qwen3.5-122b'),
  ModelSheetEntry(id: 'qwen27', label: 'qwen3.8-27b'),
  ModelSheetEntry(id: 'gemma', label: 'gemma4-31b'),
  ModelSheetEntry(
      id: 'deepseek', label: 'deepseek-v4.1-flash', chips: ['Vision']),
];

const fixtureProviders = [
  ModelSheetProviderEntry(id: 'logflare', label: 'logflare', chip: 'API'),
  ModelSheetProviderEntry(
      id: 'gas-rest', label: 'Google AI Studio (REST)', chip: 'API'),
  ModelSheetProviderEntry(
      id: 'gas-live', label: 'Google AI Studio (Live API)', chip: 'API'),
  ModelSheetProviderEntry(id: 'new1', label: 'New provider', chip: 'API'),
  ModelSheetProviderEntry(id: 'new3', label: 'New provider 3', chip: 'API'),
  fixtureProvider,
  ModelSheetProviderEntry(
      id: 'tokenrouter', label: 'tokenrouter', chip: 'API'),
];

Widget scene({bool providersPage = false, Locale locale = const Locale('en')}) {
  const sz = Size(360, 800);
  final panel = providersPage
      ? const ModelSheet(
          provider: fixtureProvider,
          models: fixtureModels,
          providers: fixtureProviders,
          selectedModelId: 'deepseek',
          activeProviderId: 'regolo',
          effortLevels: ['Min', 'Low', 'Medium', 'High', 'Max'],
          effortIndex: 4,
          effortShortcut: 'Ctrl+T',
        )
      : const ModelSheet(
          provider: fixtureProvider,
          models: fixtureModels,
          providers: fixtureProviders,
          selectedModelId: 'deepseek',
          activeProviderId: 'regolo',
          effortLevels: ['Min', 'Low', 'Medium', 'High', 'Max'],
          effortIndex: 4,
          effortShortcut: 'Ctrl+T',
        );
  return RepaintBoundary(
    key: const Key('shot'),
    child: MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: sz),
        child: Scaffold(
          backgroundColor: const Color(0xFF000000),
          body: Stack(children: [
            Positioned.fill(
              child: Padding(
                padding: const EdgeInsets.fromLTRB(11, 110, 11, 0),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    for (final w in [250.0, 300.0, 210.0, 320.0, 180.0])
                      Padding(
                        padding: const EdgeInsets.only(bottom: 28),
                        child: Container(
                            height: 13,
                            width: w,
                            decoration: BoxDecoration(
                                color: const Color(0xFF9A9A9A),
                                borderRadius: BorderRadius.circular(3))),
                      ),
                  ],
                ),
              ),
            ),
            const Positioned.fill(
                child: ColoredBox(color: Color(0x8C000000))),
            Positioned(
              left: ModelSheet.leftEdge,
              right: 0,
              bottom: ModelSheet.bottomMargin,
              child: providersPage
                  ? const _ProvidersScene()
                  : panel,
            ),
          ]),
        ),
      ),
    ),
  );
}

/// The providers sub-page, rendered by driving the real page flip.
class _ProvidersScene extends StatefulWidget {
  const _ProvidersScene();
  @override
  State<_ProvidersScene> createState() => _ProvidersSceneState();
}

class _ProvidersSceneState extends State<_ProvidersScene> {
  @override
  Widget build(BuildContext context) {
    return const ModelSheet(
      provider: fixtureProvider,
      models: fixtureModels,
      providers: fixtureProviders,
      selectedModelId: 'deepseek',
      activeProviderId: 'regolo',
      effortLevels: ['Min', 'Low', 'Medium', 'High', 'Max'],
      effortIndex: 4,
      effortShortcut: 'Ctrl+T',
    );
  }
}

void main() {
  testWidgets('L: 500 models build only the visible rows', (t) async {
    t.view.physicalSize = const Size(382, 850);
    t.view.devicePixelRatio = 1.0625;
    addTearDown(t.view.reset);
    final models = [
      for (var i = 0; i < 500; i++) ModelSheetEntry(id: 'm$i', label: 'model-$i'),
    ];
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Align(
          alignment: Alignment.bottomRight,
          child: SizedBox(
            width: 290,
            child: ModelSheet(
              provider: fixtureProvider,
              models: models,
              providers: fixtureProviders,
              selectedModelId: 'm0',
              activeProviderId: 'regolo',
              effortLevels: const ['Min', 'Low', 'Medium', 'High', 'Max'],
              effortIndex: 4,
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    final built = find.byWidgetPredicate(
        (w) => w.key is Key && (w.key.toString().contains('model-row-'))).evaluate().length;
    // ignore: avoid_print
    print('MODEL_COUNT built rows: $built of 500');
    expect(built, lessThan(40));
    expect(built, greaterThan(0));
  });

  Future<void> shot(WidgetTester t, String name,
      {bool flipToProviders = false, Locale locale = const Locale('en')}) async {
    const sz = Size(360, 800);
    t.view.physicalSize = Size(sz.width * 1.0625, sz.height * 1.0625);
    t.view.devicePixelRatio = 1.0625;
    addTearDown(t.view.reset);
    await t.pumpWidget(scene(providersPage: flipToProviders, locale: locale));
    if (flipToProviders) {
      await t.tap(find.byKey(const Key('model-provider-header')));
    }
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/${name}_360x800.png'));
  }

  testWidgets('model panel', (t) => shot(t, 'model_sheet_dark'));

  // Arabic: the effort slider reads along the reading direction (Min at the
  // right edge, Max at the left), and the sheet's own rows mirror. New
  // master, not a re-cut of the en shot.
  testWidgets('model panel ar',
      (t) => shot(t, 'model_sheet_ar', locale: const Locale('ar')));

  testWidgets('model panel providers sub-list',
      (t) => shot(t, 'model_sheet_providers_dark', flipToProviders: true));

  testWidgets('page flip, refresh affordance, callbacks', (t) async {
    const sz = Size(360, 800);
    t.view.physicalSize = sz;
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    ModelSheetEntry? picked;
    int? effort;
    var refreshed = false;
    await t.pumpWidget(MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: sz),
        child: Scaffold(
          body: Align(
            alignment: Alignment.bottomRight,
            child: Padding(
              padding: const EdgeInsets.only(
                  left: ModelSheet.leftEdge,
                  bottom: ModelSheet.bottomMargin),
              child: ModelSheet(
                provider: fixtureProvider,
                models: fixtureModels,
                providers: fixtureProviders,
                selectedModelId: 'deepseek',
                activeProviderId: 'regolo',
                effortLevels: const ['Min', 'Low', 'Medium', 'High', 'Max'],
                effortIndex: 4,
                effortShortcut: 'Ctrl+T',
                onModel: (m) => picked = m,
                onEffort: (i) => effort = i,
                onRefresh: () => refreshed = true,
              ),
            ),
          ),
        ),
      ),
    ));
    await t.pumpAndSettle();
    // Chevron opens the providers page.
    await t.tap(find.byKey(const Key('model-provider-header')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('provider-row-regolo')), findsOneWidget);
    // Back returns; the affordance is now refresh (INFERRED behavior).
    await t.tap(find.byKey(const Key('model-provider-back')));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('model-row-glm')), findsOneWidget);
    await t.tap(find.byKey(const Key('model-provider-header')));
    await t.pumpAndSettle();
    expect(refreshed, isTrue);
    // Model row reports.
    await t.tap(find.byKey(const Key('model-row-qwen27')));
    expect(picked?.id, 'qwen27');
    // Effort slider tap jumps to a level.
    // Slider sits just above the panel's bottom padding: panel bottom at
    // 800-80.1=719.9, slider vertical span ~684.1-708.6, x 74.5-344.9.
    await t.tapAt(const Offset(180, 696));
    expect(effort, isNotNull);
  });
}
