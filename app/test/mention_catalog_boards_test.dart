import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/mention_hub.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_app/shell/whiteboard_store.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

/// The hub catalog with no transport: the rows a device would show without a
/// server, which is the state the composition has to survive.
class _Hub extends HubMentionCatalog {
  @override
  MentionCatalog build() =>
      const MentionCatalog(sessions: [MentionEntry('s1', 'Session one')]);
}

void main() {
  test('a board on the device reaches the @ catalog beside the sessions', () {
    final container = ProviderContainer(
      overrides: [
        hubMentionCatalogProvider.overrideWith(_Hub.new),
        activeComposerBaseProvider.overrideWith(
          (ref) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('ns', 'host'),
          ),
        ),
        whiteboardBoardsProvider.overrideWith(
          (ref, key) => const [
            WhiteboardBoard(id: 'b1', name: 'Launch plan', updatedAt: 0),
          ],
        ),
      ],
    );
    addTearDown(container.dispose);

    final catalog = container.read(sessionMentionCatalogProvider);
    expect(catalog.sessions.map((e) => e.label), ['Session one']);
    expect(catalog.boards.map((e) => e.label), ['Launch plan']);
    expect(catalog.boards.single.id, 'b1');
  });

  test('with no board stored the hub catalog is handed back unchanged', () {
    final container = ProviderContainer(
      overrides: [
        hubMentionCatalogProvider.overrideWith(_Hub.new),
        activeComposerBaseProvider.overrideWith((ref) => null),
        whiteboardBoardsProvider.overrideWith((ref, key) => const []),
      ],
    );
    addTearDown(container.dispose);

    final catalog = container.read(sessionMentionCatalogProvider);
    expect(catalog.boards, isEmpty);
    expect(catalog.sessions.map((e) => e.label), ['Session one']);
  });
}
