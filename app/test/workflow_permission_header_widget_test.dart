import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/shell/workflow_permission_header.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_state/reev_state.dart' as rs;

class _Conv extends rs.ConversationController {
  @override
  rs.ConversationState build(String sessionId) => rs.ConversationState(
        snapshot: rs.ConversationSnapshot(seq: 1, rest: {
          'settings': {
            'model': {
              'current': {
                'ref': {'providerId': 'zai', 'modelId': 'ghost-1'},
              },
            },
          },
        }),
      );
}

const _request = pane.WorkflowPermissionRequest(
  requestId: 'w1',
  kind: 'CreateWorkflow',
  input: {
    'script': 'ask x',
    'adjustable_settings': {'subagent_model': true, 'concurrency_ceiling': 8},
  },
);

Widget _host({required ModelCatalog catalog, void Function(bool)? onBlocked}) =>
    ProviderScope(
      overrides: [
        modelCatalogProvider.overrideWithValue(catalog),
        rs.conversationProvider.overrideWith(_Conv.new),
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiLight(),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        home: Scaffold(
          body: SingleChildScrollView(
            child: SizedBox(
              width: 390,
              child: WorkflowPermissionHeader(
                sessionId: 's',
                request: _request,
                onSettingsChange: (_) {},
                onSettingsBlockedChange: onBlocked ?? (_) {},
              ),
            ),
          ),
        ),
      ),
    );

void main() {
  testWidgets('real catalog: block renders, model line is a menu with the raw registry ids, synthesized current model excluded', (t) async {
    t.view.physicalSize = const Size(412, 915);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(
      catalog: const ModelCatalog(
        [ProviderOption('zai', 'Z.ai'), ProviderOption('oa', 'OpenAI')],
        [
          ModelOption('zai', 'glm-5', 'GLM 5 (display)'),
          ModelOption('oa', 'gpt-5', 'GPT-5 (display)'),
        ],
      ),
    ));
    await t.pump();
    expect(find.byType(pane.WorkflowPermissionBlock), findsOneWidget);
    expect(find.text('Subagents stay on the session model'), findsNothing);
    await t.tap(find.byKey(const Key('workflow-permission-settings-model-trigger')));
    await t.pumpAndSettle();
    final items = [
      for (final e in t.allWidgets)
        if (e.key is ValueKey<String> && (e.key! as ValueKey<String>).value.startsWith('workflow-ask-model-item:'))
          (e.key! as ValueKey<String>).value.substring('workflow-ask-model-item:'.length),
    ];
    expect(items.any((v) => v.contains('glm-5')), isTrue, reason: '$items');
    expect(items.any((v) => v.contains('gpt-5')), isTrue, reason: '$items');
    expect(items.any((v) => v.contains('ghost-1')), isFalse, reason: 'synthesized current model must not be offered: $items');
    expect(find.text('gpt-5'), findsWidgets, reason: 'raw model id, not the composer display label');
    expect(find.text('GPT-5 (display)'), findsNothing);
  });

  testWidgets('empty catalog: block renders with the non-selectable model sentence, no picker', (t) async {
    t.view.physicalSize = const Size(412, 915);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(_host(catalog: const ModelCatalog([], [])));
    await t.pump();
    expect(find.byType(pane.WorkflowPermissionBlock), findsOneWidget);
    expect(find.text('Subagents stay on the session model'), findsOneWidget);
    expect(find.byKey(const Key('workflow-permission-settings-model-trigger')), findsNothing);
  });
}
