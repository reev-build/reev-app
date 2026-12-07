import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/stage_lamps.dart';

/// Stroke colours of the track and arc layers (INK_STROKE in the originals):
/// faint is workflow-trace; strong AND march are workflow-trace-strong (a
/// marching edge shows through the march light and the chevrons, not through
/// a louder stroke).
Color railStrokeColor(BuildContext context, TimelineInk ink) => switch (ink) {
      TimelineInk.faint => context.domainColors.workflowTrace,
      TimelineInk.strong ||
      TimelineInk.march =>
        context.domainColors.workflowTraceStrong,
    };

/// Stroke colours of the stream chevrons (STROKE in WorkflowStreamChevrons):
/// the ink of a stream lives ON the chevrons, and march is the warning
/// colour there.
Color chevronStrokeColor(BuildContext context, TimelineInk ink) =>
    switch (ink) {
      TimelineInk.faint => context.domainColors.workflowTrace,
      TimelineInk.strong => context.domainColors.workflowTraceStrong,
      TimelineInk.march => context.colors.warning,
    };
