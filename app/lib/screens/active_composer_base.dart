import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

/// Composer identity for the active workspace (set after first-run connect).
///
/// Lives on its own because every shell surface reads it: sidebar, router,
/// bootstrap, session screen and the pane tabs. It used to sit in the dead
/// ConversationScreen file, which is why removing that file needed this move
/// first.
final activeComposerBaseProvider =
    StateProvider<({WorkspaceKey workspace, ComposerScope scope})?>((_) => null);
