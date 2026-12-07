/// Port of the artifact data + presentation rules:
/// @zcode/shared zcode-protocol-v4/workflow-runs-artifacts.ts (the closed
/// kind set), ui app-shell/workflow-artifacts/artifactPresentation.tsx
/// (title, truncation, bytes, file badge, detail text, primary resolution,
/// chip caps) and workflow-timeline/WorkflowCompletionArtifacts.tsx
/// (completionArtifactLayout + cell/preview helpers).
/// Verified against zai-org/ZCode v4.0.0 (2026-11-23).
///
/// Terminology (the original's own warning): an artifact is something a
/// script publishes for the user via `artifact.*`, not the engine-internal
/// "script top-level return value".
library;

/// The six artifact kinds (ARTIFACT_KINDS). A summary whose kind is not in
/// this set is unusable: no icon, no renderer dispatch, so it is dropped at
/// the seam, never shown.
enum WorkflowArtifactKind { file, markdown, chart, table, metrics, board }

/// Parse the wire kind string; null when it is not one of the six members.
WorkflowArtifactKind? parseWorkflowArtifactKind(String kind) => switch (kind) {
      'file' => WorkflowArtifactKind.file,
      'markdown' => WorkflowArtifactKind.markdown,
      'chart' => WorkflowArtifactKind.chart,
      'table' => WorkflowArtifactKind.table,
      'metrics' => WorkflowArtifactKind.metrics,
      'board' => WorkflowArtifactKind.board,
      _ => null,
    };

/// The four preset-board members. Content members (file / markdown) have
/// bytes and versions; preset boards report an item count instead.
bool isArtifactPresetKind(WorkflowArtifactKind kind) => switch (kind) {
      WorkflowArtifactKind.chart ||
      WorkflowArtifactKind.table ||
      WorkflowArtifactKind.metrics ||
      WorkflowArtifactKind.board =>
        true,
      _ => false,
    };

/// artifact-kind message key (chat.toolCall.workflow.run.artifacts.kind.*).
String artifactKindMessageKey(WorkflowArtifactKind kind) => switch (kind) {
      WorkflowArtifactKind.file => 'chatToolCallWorkflowRunArtifactsKindFile',
      WorkflowArtifactKind.markdown =>
        'chatToolCallWorkflowRunArtifactsKindMarkdown',
      WorkflowArtifactKind.chart => 'chatToolCallWorkflowRunArtifactsKindChart',
      WorkflowArtifactKind.table => 'chatToolCallWorkflowRunArtifactsKindTable',
      WorkflowArtifactKind.metrics =>
        'chatToolCallWorkflowRunArtifactsKindMetrics',
      WorkflowArtifactKind.board => 'chatToolCallWorkflowRunArtifactsKindBoard',
    };

/// ArtifactPillData: what a pill needs of an artifact.
class WorkflowArtifactData {
  const WorkflowArtifactData({
    required this.id,
    required this.kind,
    this.title,
    this.version,
  });

  final String id;
  final WorkflowArtifactKind kind;
  final String? title;

  /// Latest published version; badges show from v2 (v1 is the norm).
  final int? version;
}

/// WorkflowCompletionArtifact: the summary shape the completion card, tile,
/// row and index read (ArtifactPillData plus the journal/preview fields).
class WorkflowCompletionArtifact extends WorkflowArtifactData {
  const WorkflowCompletionArtifact({
    required super.id,
    required super.kind,
    super.title,
    super.version,
    this.contentType,
    this.bytes,
    this.sourcePath,
    this.itemCount,
    this.description,
    this.primary = false,
  });

  final String? contentType;
  final int? bytes;
  final String? sourcePath;

  /// Items a preset board was fed; absent on notification payloads (only the
  /// live projection / journal backfill knows it).
  final int? itemCount;

  /// The author's one or two lines; only the delivery row speaks it.
  final String? description;

  /// The run's delivery artifact. The single-item rule is UI-only; the
  /// protocol never infers the flag.
  final bool primary;
}

/// The artifact-data seam the host fills (shell wire-up spec section 3):
/// per-run summaries, or null while the session carries no artifact feed.
/// Widgets never see this lookup; callers resolve it and hand strips lists.
typedef WorkflowArtifactLookup = List<WorkflowCompletionArtifact>? Function(
    String workflowRunId);

/// artifactDisplayTitle: the author's title wins, trimmed; fall back to the
/// id (the facade's default title IS the id).
String artifactDisplayTitle({required String id, String? title}) {
  final t = title?.trim() ?? '';
  return t.isNotEmpty ? t : id;
}

/// Chip title cap (ARTIFACT_CHIP_TITLE_MAX_LENGTH).
const int artifactChipTitleMaxLength = 24;

/// Chips per row before the fold (ARTIFACT_CHIP_MAX_VISIBLE).
const int artifactChipMaxVisible = 3;

/// truncateArtifactChipTitle.
String truncateArtifactChipTitle(String title) =>
    title.length > artifactChipTitleMaxLength
        ? '${title.substring(0, artifactChipTitleMaxLength)}…'
        : title;

/// formatArtifactBytes: `872 B` / `4.0 KB` / `1.20 MB`.
String formatArtifactBytes(int bytes) {
  if (bytes < 0) return '';
  if (bytes < 1024) return '$bytes B';
  if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
  return '${(bytes / 1024 / 1024).toStringAsFixed(2)} MB';
}

/// artifactFileBadge: the extension from sourcePath (`out/report.PDF` ->
/// `PDF`), else a known contentType subtype (MD/TXT/JSON/CSV/HTML/PDF), else
/// a short uppercased subtype; undefined when nothing is sayable.
String? artifactFileBadge({String? sourcePath, String? contentType}) {
  final m = RegExp(r'\.([a-z0-9]{1,5})$', caseSensitive: false)
      .firstMatch(sourcePath ?? '');
  if (m != null) return m.group(1)!.toUpperCase();
  final parts = contentType?.split('/');
  final subtype =
      parts != null && parts.length > 1 ? parts[1].split(';').first.trim() : '';
  if (subtype.isEmpty) return null;
  const known = <String, String>{
    'x-markdown': 'MD',
    'markdown': 'MD',
    'plain': 'TXT',
    'json': 'JSON',
    'csv': 'CSV',
    'html': 'HTML',
    'pdf': 'PDF',
  };
  return known[subtype] ?? (subtype.length <= 5 ? subtype.toUpperCase() : null);
}

/// artifactDetailText: `PDF · 4.0 KB` for files (badge optional), the bare
/// size for documents, `N items` for preset boards; null = no detail slot.
String? artifactDetailText(
  WorkflowCompletionArtifact artifact, {
  required String Function(int count) itemsCount,
}) {
  if (isArtifactPresetKind(artifact.kind)) {
    final n = artifact.itemCount;
    return n == null ? null : itemsCount(n);
  }
  final bytes = artifact.bytes;
  if (bytes == null) return null;
  final badge = artifact.kind == WorkflowArtifactKind.file
      ? artifactFileBadge(
          sourcePath: artifact.sourcePath, contentType: artifact.contentType)
      : null;
  final size = formatArtifactBytes(bytes);
  return badge == null ? size : '$badge · $size';
}

/// resolvePrimaryArtifact: the flagged one; with no flag, a single-item list
/// makes that item the delivery (UI-only rule). Two or more unflagged items:
/// no delivery artifact.
T? resolvePrimaryArtifact<T extends WorkflowCompletionArtifact>(
        List<T> artifacts) =>
    artifacts.where((a) => a.primary).firstOrNull ??
    (artifacts.length == 1 ? artifacts.single : null);

/// orderArtifactsPrimaryFirst: delivery leads, the rest keep their order.
List<T> orderArtifactsPrimaryFirst<T extends WorkflowCompletionArtifact>(
    List<T> artifacts) {
  final i = artifacts.indexWhere((a) => a.primary);
  if (i <= 0) return List.of(artifacts);
  return [
    artifacts[i],
    ...artifacts.sublist(0, i),
    ...artifacts.sublist(i + 1)
  ];
}

/// The completion card's index cap (COMPLETION_INDEX_MAX), also the unfolded
/// cap; with a "more" door one row goes to the door.
const int completionIndexMax = 6;
const int _completionIndexWithMore = completionIndexMax - 1;

/// CompletionArtifactLayout: the completion card artifact section's single
/// layout decision; pacing, byte-fetch gating and rendering all read it.
class CompletionArtifactLayout {
  const CompletionArtifactLayout({
    this.primary,
    required this.lines,
    required this.folded,
    required this.more,
  });

  /// The delivery artifact; absent = the index owns the section.
  final WorkflowCompletionArtifact? primary;

  /// The artifacts rendered as index lines (delivery excluded).
  final List<WorkflowCompletionArtifact> lines;

  /// How many did not render (the "more" door's N).
  final int folded;

  /// Render the "N more" door: folded items exist, or the list was cut on
  /// the emission side (N unknowable, written `…`).
  final bool more;
}

/// completionArtifactLayout.
CompletionArtifactLayout completionArtifactLayout(
  List<WorkflowCompletionArtifact> artifacts, {
  required bool truncated,
}) {
  if (artifacts.isEmpty) {
    return const CompletionArtifactLayout(lines: [], folded: 0, more: false);
  }
  final primary = resolvePrimaryArtifact(artifacts);
  final rest = primary == null
      ? List.of(artifacts)
      : artifacts.where((a) => !identical(a, primary)).toList();
  final more = rest.length > completionIndexMax || truncated;
  final lines =
      rest.take(more ? _completionIndexWithMore : completionIndexMax).toList();
  return CompletionArtifactLayout(
    primary: primary,
    lines: lines,
    folded: rest.length - lines.length,
    more: more,
  );
}

/// completionArtifactCellCount: rendered cells (delivery = 1, each line = 1,
/// the door = 1); the four-figure numbers land after them.
int completionArtifactCellCount(CompletionArtifactLayout layout) =>
    (layout.primary == null ? 0 : 1) +
    layout.lines.length +
    (layout.more ? 1 : 0);

/// completionPreviewIds: only the delivery's frame reads bytes; index lines
/// and the door never do.
Set<String> completionPreviewIds(CompletionArtifactLayout layout) =>
    {if (layout.primary != null) layout.primary!.id};
