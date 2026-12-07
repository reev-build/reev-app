import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'flow.dart';

/// Pane-level Escape -> stop.
///
/// Reference v4/SessionPane.tsx:5612-5631: a window keydown listener authorized
/// by pane ownership (`allowEscapeStopOutsidePane` + the pane is in the event
/// path), so Escape keeps stopping the turn after focus leaves the composer -
/// a row's action, the permission dock's own field, a Tab through the timeline.
/// v4/composer/escapeStop.ts:2-23 makes that listener stand down when the event
/// was already handled or a dialog is in the path, and SessionPane keeps the
/// listener in the bubble phase so menus and dialogs get Escape first.
///
/// [ReevComposerView]'s own binding stays the nearest handler while focus is in
/// the composer; this scope is the ancestor that catches the rest of the pane.
/// A dialog or a popup menu route owns its own focus scope, so it takes Escape
/// and this binding is never consulted. Flow.stop() is already a no-op unless
/// a turn can be stopped and the draft is empty (flow.dart:562), so the two
/// bindings cannot disagree about when a stop is allowed.
class ReevEscapeStopScope extends ConsumerWidget {
  const ReevEscapeStopScope({
    super.key,
    required this.composerKey,
    required this.child,
    this.enabled = true,
  });

  final ComposerKey composerKey;
  final Widget child;

  /// False while a surface in the pane owns Escape: an unanswered permission
  /// prompt. The reference's permission surface is a dialog, and
  /// v4/composer/escapeStop.ts:2-23 hands dialogs Escape first, so Escape
  /// there dismisses the prompt instead of stopping the turn underneath it.
  /// Ours is a dock, so the pane has to say so.
  final bool enabled;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (!enabled) return child;
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): () {
          // Read at press time: the provider is autoDispose, so a controller
          // captured at build could be gone by the time a key arrives.
          unawaited(ref.read(composerFlowProvider(composerKey).notifier).stop());
        },
      },
      child: child,
    );
  }
}
