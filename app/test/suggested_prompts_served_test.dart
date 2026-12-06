import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/host_services.dart' show hostRpcProvider;
import 'package:reev_app/widgets/suggested_prompts.dart';
import 'package:reev_app/widgets/suggested_scenes.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// The row is data-driven when the engine answers and local when it does not.
/// Both directions matter: a served list that is ignored is a dead channel, and
/// a channel that fails and empties the row is worse than a static one.
Widget _host(Future<Object?> Function(String, Map<String, dynamic>) rpc) =>
    ProviderScope(
      overrides: [hostRpcProvider.overrideWithValue(rpc)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Scaffold(
          body: SizedBox(
            width: 390,
            child: SuggestedPrompts(onOpenAutomations: () {}),
          ),
        ),
      ),
    );

Map<String, dynamic> _item(String id, String label, String prompt,
        {String? onFinish, String? img}) =>
    {
      'id': id,
      'labels': {'en': label},
      'contents': {'en': prompt},
      if (onFinish != null) 'on_finish': onFinish,
      if (img != null) 'img': img,
    };

Map<String, dynamic> _envelope(List<Map<String, dynamic>> items) => {
      'code': 0,
      'msg': '',
      'data': [
        {
          'namespace': 'zcode',
          'scene': 'draft-suggestion',
          'options': {
            'prompts': {'items': items}
          },
        }
      ],
    };

void main() {
  testWidgets('a served list replaces the four local chips', (t) async {
    t.view.physicalSize = const Size(390, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    var calls = 0;
    await t.pumpWidget(_host((m, p) async {
      calls++;
      expect(m, 'host/client-scenes/list');
      return _envelope([
        _item('a', 'Draft the release note', 'Write the release note for v2'),
        _item('b', 'Off-peak the build', 'Run the build off peak',
            onFinish: 'NAVIGATE:AUTOMATIONS:OFFPEAK', img: 'moon'),
      ]);
    }));
    await t.pumpAndSettle();

    expect(calls, 1);
    expect(find.text('Draft the release note'), findsOneWidget);
    expect(find.text('Off-peak the build'), findsOneWidget);
    // The local four are gone when the service answers.
    final r = ReevL10n.of(t.element(find.byType(SuggestedPrompts)));
    expect(find.text(r.homeSuggestionWeeklySummaryLabel), findsNothing);
  });

  testWidgets('a failed channel falls back to the four local chips',
      (t) async {
    t.view.physicalSize = const Size(390, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host((m, p) async => throw StateError('no channel')));
    await t.pumpAndSettle();

    final r = ReevL10n.of(t.element(find.byType(SuggestedPrompts)));
    expect(find.text(r.homeSuggestionWeeklySummaryLabel), findsOneWidget);
    expect(find.text(r.homeSuggestionErrorFixLabel), findsOneWidget);
  });

  testWidgets('an empty answer falls back too, and a business error with it',
      (t) async {
    t.view.physicalSize = const Size(390, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host((m, p) async => _envelope([])));
    await t.pumpAndSettle();
    final r = ReevL10n.of(t.element(find.byType(SuggestedPrompts)));
    expect(find.text(r.homeSuggestionWeeklySummaryLabel), findsOneWidget);

    await t.pumpWidget(_host((m, p) async => {'code': 7, 'msg': 'nope', 'data': []}));
    await t.pumpAndSettle();
    expect(find.text(r.homeSuggestionWeeklySummaryLabel), findsOneWidget);
  });

  test('the mapper keeps only the draft-suggestion scene, dedupes, and drops dead chips', () {
    final out = sceneSuggestionsFrom({
      'code': 0,
      'data': [
        {
          'scene': 'ai-slides',
          'options': {
            'prompts': {'items': [_item('x', 'Slides', 'make slides')]}
          },
        },
        {
          'scene': 'draft-suggestion',
          'options': {
            'prompts': {
              'items': [
                _item('a', 'One', 'first'),
                _item('a', 'One again', 'dupe'),
                _item('c', 'No prompt', ''),
              ]
            }
          },
        },
      ],
    }, languageCode: 'en');
    expect(out.map((e) => e.id), ['a']);
    expect(out.single.label, 'One');
  });
}
