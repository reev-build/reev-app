import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;

/// Selected access mode for the home (draft) composer. The server confirms
/// via the session config; that mapping is not read back yet, so this is the
/// local choice until then.
final draftAccessModeProvider =
    StateProvider<pane.ApprovalMode>((_) => pane.ApprovalMode.normal);

/// Original wire ids (GLM set): pane `normal` is the server's 'default'.
String accessModeId(pane.ApprovalMode m) => switch (m) {
      pane.ApprovalMode.normal => 'default',
      pane.ApprovalMode.guarded => 'guarded',
      pane.ApprovalMode.plan => 'plan',
      pane.ApprovalMode.twop => 'twop',
      pane.ApprovalMode.yolo => 'yolo',
    };
