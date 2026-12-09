import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_state/reev_state.dart' as rs;

const _workflowToolNames = {
  'createworkflow',
  'amendworkflow',
  'fillworkflowhole',
};

/// True for SaveWorkflow. The reference classifies it by tool name FIRST
/// (PermissionDialog.tsx:286-291 @ REEV archive 2026-12-01, copy c7735821),
/// because the workflow family would give a write to disk the run-confirm
/// block (graph plus Refine), "entirely the wrong language". Same name
/// tolerance as [isWorkflowPermissionToolName].
bool isSaveWorkflowPermissionToolName(String? toolName) {
  if (toolName == null) return false;
  final n = toolName.toLowerCase().replaceAll(RegExp(r'[^a-z0-9]'), '');
  return n.endsWith('saveworkflow');
}

/// True when [toolName] is one of the run-confirm workflow tools whose permission ask the
/// pane's WorkflowPermissionBlock renders (the original's
/// matchesWorkflowToolName: case and separators ignored, any `mcp__x__` style
/// prefix tolerated).
bool isWorkflowPermissionToolName(String? toolName) {
  if (toolName == null) return false;
  final n = toolName.toLowerCase().replaceAll(RegExp(r'[^a-z0-9]'), '');
  for (final w in _workflowToolNames) {
    if (n == w || n.endsWith(w)) return true;
  }
  return false;
}

/// Block shown above the permission dock for a workflow confirmation: builds
/// the host model catalog from the session's registry-backed catalog
/// (synthesized current-model entries excluded, raw model ids, never composer
/// labels) and reports the settings draft and the blocked state upward.
class WorkflowPermissionHeader extends ConsumerWidget {
  const WorkflowPermissionHeader({
    super.key,
    required this.sessionId,
    required this.request,
    required this.onSettingsChange,
    required this.onSettingsBlockedChange,
  });

  final String sessionId;
  final pane.WorkflowPermissionRequest request;
  final ValueChanged<pane.WorkflowAskSettingsContent?> onSettingsChange;
  final ValueChanged<bool> onSettingsBlockedChange;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final catalog = ref.watch(sessionModelCatalogProvider(sessionId));
    final settings = ref.watch(rs.conversationProvider(sessionId)
        .select((s) => s.snapshot?.rest['settings']));
    final s = pane.PaneStrings.of(context);
    final real = [for (final m in catalog.models) if (!m.synthesized) m];
    final built = real.isEmpty
        ? null
        : pane.buildWorkflowSettingsModelCatalog(
            providers: [
              for (final p in catalog.providers)
                (providerId: p.id, providerName: p.label),
            ],
            models: [
              for (final m in real)
                pane.WorkflowCatalogModel(
                  providerId: m.providerId,
                  modelId: m.id,
                  thoughtValues: m.thoughtValues,
                ),
            ],
            format: (id, [values]) => pane.workflowPermissionFormatMessage(s, id, values),
          );
    return pane.WorkflowPermissionBlock(
      request: request,
      modelCatalog: built,
      sessionModel: _sessionModelOf(settings),
      onSettingsChange: onSettingsChange,
      onSettingsBlockedChange: onSettingsBlockedChange,
    );
  }
}

({String providerId, String modelId})? _sessionModelOf(Object? settings) {
  if (settings is! Map) return null;
  final model = settings['model'];
  if (model is! Map) return null;
  final cur = model['current'];
  if (cur is! Map) return null;
  final ref = cur['ref'] is Map ? cur['ref'] as Map : cur;
  final pid = '${ref['providerId'] ?? ''}';
  final mid = '${ref['modelId'] ?? ''}';
  if (pid.isEmpty || mid.isEmpty) return null;
  return (providerId: pid, modelId: mid);
}
