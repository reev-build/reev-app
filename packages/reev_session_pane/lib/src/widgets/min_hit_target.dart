/// The 44pt hit-target wrapper lives in the design system now: the row and the
/// pane both draw controls whose measured visual is smaller than the tap floor,
/// and a copy per package is how one of them stops getting fixed. This file
/// stays so the imports that point here keep working.
library;

export 'package:reev_design/reev_design.dart' show MinHitTarget;
