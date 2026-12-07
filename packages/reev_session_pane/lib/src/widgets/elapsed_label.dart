/// BackgroundTaskElapsedLabel, ported from the original
/// ui/src/BackgroundTaskElapsedLabel.tsx: a monotonic "Running for Xm Ys"
/// label. The baseline is captured per job key (jobId + startedAt +
/// elapsedMs) and the displayed value is max(job-derived, baseline-derived),
/// so a stale job payload never moves the clock backwards.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';

/// Original formatBackgroundTaskElapsedLabel.
String formatBackgroundTaskElapsedLabel(int elapsedMs, PaneStrings s) {
  final totalSeconds = elapsedMs ~/ 1000 < 1 ? 1 : elapsedMs ~/ 1000;
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds % 60;
  if (minutes > 0) {
    return s.tf('elapsedMinutesSeconds',
        {'minutes': '$minutes', 'seconds': '$seconds'});
  }
  return s.tf('elapsedSeconds', {'seconds': '$totalSeconds'});
}

/// The job fields the label needs (ZCodeBackgroundTaskControlItem subset).
class BackgroundTaskJob {
  const BackgroundTaskJob(
      {required this.jobId, this.startedAt, this.elapsedMs});
  final String jobId;

  /// Epoch millis when the job started, when known.
  final int? startedAt;

  /// Server-reported elapsed millis, when known.
  final int? elapsedMs;

  String get baselineKey =>
      '$jobId:${startedAt ?? "no-start"}:${elapsedMs ?? "no-elapsed"}';

  /// getZCodeBackgroundTaskControlItemElapsedMs (shared lib pending in the
  /// drop; INFERRED as elapsedMs ?? now - startedAt ?? 0).
  int elapsedAt(int nowMs) =>
      elapsedMs ?? (startedAt != null ? nowMs - startedAt! : 0);
}

class BackgroundTaskElapsedLabel extends StatefulWidget {
  const BackgroundTaskElapsedLabel({super.key, required this.job, this.nowMs});
  final BackgroundTaskJob job;

  /// Clock override for tests; defaults to DateTime.now().
  final int? nowMs;

  @override
  State<BackgroundTaskElapsedLabel> createState() =>
      _BackgroundTaskElapsedLabelState();
}

class _BackgroundTaskElapsedLabelState
    extends State<BackgroundTaskElapsedLabel> {
  String? _baselineKey;
  int _baselineElapsedMs = 0;
  int _baselineMountedAt = 0;

  @override
  Widget build(BuildContext context) {
    final now = widget.nowMs ?? DateTime.now().millisecondsSinceEpoch;
    final key = widget.job.baselineKey;
    if (_baselineKey != key) {
      _baselineKey = key;
      _baselineElapsedMs = widget.job.elapsedAt(now);
      _baselineMountedAt = now;
    }
    final fromJob = widget.job.elapsedAt(now);
    final fromBaseline =
        _baselineElapsedMs + (now - _baselineMountedAt).clamp(0, 1 << 62);
    final elapsed = fromJob > fromBaseline ? fromJob : fromBaseline;
    return Text(
      formatBackgroundTaskElapsedLabel(elapsed, PaneStrings.of(context)),
      style: TextStyle(
        fontSize: 13,
        color: context.colors.foregroundSubtle,
        fontFeatures: const [FontFeature.tabularFigures()],
      ),
    );
  }
}
