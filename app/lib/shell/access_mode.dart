import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;

/// Selected access mode for the home (draft) composer. A live session's mode is
/// not taken from here: the engine reports it back in the session snapshot
/// (`settings.mode.current`) and the composer reads it through
/// [approvalModeFromId]. This provider holds the home composer's choice until
/// its draft session exists.
final draftAccessModeProvider =
    StateProvider<pane.ApprovalMode>((_) => pane.ApprovalMode.normal);

/// Wire ids for the composer's rows. `normal` sends 'build' - the reference's own
/// default and the value its composer sends (`draftConfig.mode ?? "build"`). The
/// engine still accepts the legacy alias 'default' (reev-agent-core/src/types.rs:145,
/// reev-protocol/src/engine_executor.rs:303), so an older client or a stored draft
/// that still says 'default' keeps working; we just stop relying on it.
String accessModeId(pane.ApprovalMode m) => switch (m) {
      pane.ApprovalMode.normal => 'build',
      pane.ApprovalMode.guarded => 'guarded',
      pane.ApprovalMode.plan => 'plan',
      pane.ApprovalMode.twop => 'twop',
      pane.ApprovalMode.yolo => 'yolo',
    };

/// The inverse of [accessModeId], for the mode the engine reports back in the
/// session snapshot. 'build' and its legacy alias 'default' are our "Ask before
/// changes" row. 'edit' and 'auto' have no row of their own (the reference hides
/// Edit in the new menu and auto is runtime-internal), so they render as the
/// nearest row rather than leaving the control blank. An unknown id returns null
/// so the caller keeps the mode it already had.
pane.ApprovalMode? approvalModeFromId(String id) => switch (id) {
      'default' || 'build' || 'edit' || 'auto' => pane.ApprovalMode.normal,
      'guarded' => pane.ApprovalMode.guarded,
      'plan' => pane.ApprovalMode.plan,
      'twop' => pane.ApprovalMode.twop,
      'yolo' => pane.ApprovalMode.yolo,
      _ => null,
    };
