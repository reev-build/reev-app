/// Port of git-graph/layoutAlgorithm.ts + layout.ts (lane assignment and
/// SVG path generation, "vscode-git-graph" style). Output paths are SVG path
/// strings in the original; here they are lists of segments so the painter
/// can draw them without an SVG parser.
library;

import 'models.dart';

class GraphPoint {
  const GraphPoint(this.laneIndex, this.rowIndex);
  final int laneIndex;
  final int rowIndex;
}

class BranchLineSeed {
  const BranchLineSeed({
    required this.from,
    required this.to,
    required this.laneIndex,
    required this.sourceHash,
    required this.targetHash,
    required this.lockedFirst,
  });
  final GraphPoint from;
  final GraphPoint to;
  final int laneIndex;
  final String sourceHash;
  final String targetHash;
  final bool lockedFirst;
}

class _LaneConnection {
  _LaneConnection(this.target, this.branch);
  final LayoutVertex target;
  final _LayoutBranch branch;
}

class _LayoutBranch {
  _LayoutBranch(this.colourIndex);
  final int colourIndex;
  final List<BranchLineSeed> lines = [];
  int endRowIndex = 0;

  void addLine(
    GraphPoint from,
    GraphPoint to,
    String sourceHash,
    String targetHash,
    bool lockedFirst,
  ) => lines.add(
    BranchLineSeed(
      from: from,
      to: to,
      laneIndex: colourIndex,
      sourceHash: sourceHash,
      targetHash: targetHash,
      lockedFirst: lockedFirst,
    ),
  );
}

class LayoutVertex {
  LayoutVertex(this.id, this.hash);
  final int id;
  final String hash;
  final List<LayoutVertex> _parents = [];
  int _nextParentIndex = 0;
  int? _laneIndex;
  _LayoutBranch? _branch;
  int _nextLaneIndex = 0;
  final List<_LaneConnection?> _connections = [];

  void addParent(LayoutVertex v) => _parents.add(v);
  LayoutVertex? getNextParent() =>
      _nextParentIndex < _parents.length ? _parents[_nextParentIndex] : null;
  void registerParentProcessed() => _nextParentIndex++;
  bool isMerge() => _parents.length > 1;
  bool isNotOnBranch() => _branch == null || _laneIndex == null;

  void addToBranch(_LayoutBranch branch, int laneIndex) {
    if (_branch == null) {
      _branch = branch;
      _laneIndex = laneIndex;
    }
  }

  _LayoutBranch? getBranch() => _branch;
  int getLaneIndex() => _laneIndex ?? 0;
  GraphPoint getPoint() => GraphPoint(getLaneIndex(), id);
  GraphPoint getNextPoint() => GraphPoint(_nextLaneIndex, id);

  GraphPoint? getPointConnectingTo(LayoutVertex target, _LayoutBranch branch) {
    final i = _connections.indexWhere(
      (c) =>
          c != null &&
          identical(c.target, target) &&
          identical(c.branch, branch),
    );
    return i >= 0 ? GraphPoint(i, id) : null;
  }

  void reservePoint(int laneIndex, LayoutVertex target, _LayoutBranch branch) {
    if (laneIndex == _nextLaneIndex) {
      while (_connections.length <= laneIndex) {
        _connections.add(null);
      }
      _connections[laneIndex] = _LaneConnection(target, branch);
      _nextLaneIndex = laneIndex + 1;
    }
  }

  int getWidthLaneIndex() => _nextLaneIndex;
}

const _missingParentId = -1;

({
  LayoutVertex missingParent,
  List<LayoutVertex> vertices,
  Map<String, LayoutVertex> vertexByHash,
})
_createVertices(List<GitCommitGraphCommit> commits) {
  final missing = LayoutVertex(_missingParentId, '__reev_missing_parent__');
  final vertices = [
    for (var i = 0; i < commits.length; i++) LayoutVertex(i, commits[i].hash),
  ];
  final byHash = {for (final v in vertices) v.hash: v};
  for (var i = 0; i < commits.length; i++) {
    for (final ph in commits[i].parents) {
      vertices[i].addParent(byHash[ph] ?? missing);
    }
  }
  return (missingParent: missing, vertices: vertices, vertexByHash: byHash);
}

int _getAvailableColour(int startAt, List<int> available) {
  final i = available.indexWhere((endAt) => startAt > endAt);
  if (i >= 0) return i;
  available.add(0);
  return available.length - 1;
}

void _determineMergePath(
  int startAt,
  List<LayoutVertex> vertices,
  LayoutVertex vertex,
  LayoutVertex parentVertex,
) {
  final parentBranch = parentVertex.getBranch()!;
  var lastPoint = vertex.getPoint();
  for (var row = startAt + 1; row < vertices.length; row++) {
    final current = vertices[row];
    final existing = current.getPointConnectingTo(parentVertex, parentBranch);
    final currentPoint = existing ?? current.getNextPoint();
    final found = existing != null;
    parentBranch.addLine(
      lastPoint,
      currentPoint,
      vertex.hash,
      parentVertex.hash,
      !found && !identical(current, parentVertex)
          ? lastPoint.laneIndex < currentPoint.laneIndex
          : true,
    );
    current.reservePoint(currentPoint.laneIndex, parentVertex, parentBranch);
    lastPoint = currentPoint;
    if (found) {
      vertex.registerParentProcessed();
      break;
    }
  }
}

void _determineNormalPath({
  required int startAt,
  required List<LayoutVertex> vertices,
  required List<_LayoutBranch> branches,
  required List<int> availableColours,
  required LayoutVertex missingParent,
}) {
  var rowIndex = startAt;
  var vertex = vertices[rowIndex];
  var parentVertex = vertex.getNextParent();
  var lastPoint = vertex.isNotOnBranch()
      ? vertex.getNextPoint()
      : vertex.getPoint();
  final branch = _LayoutBranch(_getAvailableColour(startAt, availableColours));
  vertex.addToBranch(branch, lastPoint.laneIndex);
  vertex.reservePoint(lastPoint.laneIndex, vertex, branch);

  for (rowIndex = startAt + 1; rowIndex < vertices.length; rowIndex++) {
    if (parentVertex == null || identical(parentVertex, missingParent)) break;
    final current = vertices[rowIndex];
    final currentPoint =
        identical(parentVertex, current) && !parentVertex.isNotOnBranch()
        ? current.getPoint()
        : current.getNextPoint();
    branch.addLine(
      lastPoint,
      currentPoint,
      vertex.hash,
      parentVertex.hash,
      lastPoint.laneIndex < currentPoint.laneIndex,
    );
    current.reservePoint(currentPoint.laneIndex, parentVertex, branch);
    lastPoint = currentPoint;
    if (identical(parentVertex, current)) {
      vertex.registerParentProcessed();
      final alreadyOnBranch = !parentVertex.isNotOnBranch();
      parentVertex.addToBranch(branch, currentPoint.laneIndex);
      vertex = parentVertex;
      parentVertex = vertex.getNextParent();
      if (identical(parentVertex, missingParent)) {
        vertex.registerParentProcessed();
        break;
      }
      if (parentVertex == null || alreadyOnBranch) break;
    }
  }
  branch.endRowIndex = rowIndex;
  branches.add(branch);
  if (branch.colourIndex < availableColours.length) {
    availableColours[branch.colourIndex] = rowIndex;
  }
}

void _determinePath({
  required int startAt,
  required List<LayoutVertex> vertices,
  required List<_LayoutBranch> branches,
  required List<int> availableColours,
  required LayoutVertex missingParent,
}) {
  final vertex = vertices[startAt];
  final parentVertex = vertex.getNextParent();
  if (identical(parentVertex, missingParent)) {
    vertex.registerParentProcessed();
    return;
  }
  if (parentVertex != null &&
      vertex.isMerge() &&
      !vertex.isNotOnBranch() &&
      !parentVertex.isNotOnBranch()) {
    _determineMergePath(startAt, vertices, vertex, parentVertex);
    return;
  }
  _determineNormalPath(
    startAt: startAt,
    vertices: vertices,
    branches: branches,
    availableColours: availableColours,
    missingParent: missingParent,
  );
}

class GitGraphLayoutModel {
  GitGraphLayoutModel(this.vertices, this.vertexByHash, this.branchLines);
  final List<LayoutVertex> vertices;
  final Map<String, LayoutVertex> vertexByHash;
  final List<BranchLineSeed> branchLines;
}

GitGraphLayoutModel createGitGraphLayoutModel(
  List<GitCommitGraphCommit> commits,
) {
  final v = _createVertices(commits);
  final branches = <_LayoutBranch>[];
  final available = <int>[];
  var index = 0;
  // Guard: the algorithm always advances (registerParentProcessed), the cap
  // only protects against malformed input (cyclic parents).
  var guard = commits.length * 8 + 64;
  while (index < v.vertices.length && guard-- > 0) {
    final vertex = v.vertices[index];
    if (vertex.getNextParent() != null || vertex.isNotOnBranch()) {
      _determinePath(
        startAt: index,
        vertices: v.vertices,
        branches: branches,
        availableColours: available,
        missingParent: v.missingParent,
      );
    } else {
      index++;
    }
  }
  return GitGraphLayoutModel(v.vertices, v.vertexByHash, [
    for (final b in branches) ...b.lines,
  ]);
}

// ---------------------------------------------------------------- layout.ts

class GitGraphLayoutRow {
  const GitGraphLayoutRow({
    required this.commit,
    required this.rowIndex,
    required this.laneIndex,
    required this.x,
    required this.y,
  });
  final GitCommitGraphCommit commit;
  final int rowIndex;
  final int laneIndex;
  final double x;
  final double y;
}

/// One drawn edge: either a straight line (`isCurve == false`) or the cubic
/// Bezier of `buildEdgePath` (c1, c2 are the control points).
class GitGraphEdgePath {
  const GitGraphEdgePath({
    required this.id,
    required this.laneIndex,
    required this.fromX,
    required this.fromY,
    required this.toX,
    required this.toY,
    required this.c1x,
    required this.c1y,
    required this.c2x,
    required this.c2y,
    required this.isCurve,
    required this.relatedHashes,
  });
  final String id;
  final int laneIndex;
  final double fromX, fromY, toX, toY;
  final double c1x, c1y, c2x, c2y;
  final bool isCurve;
  final List<String> relatedHashes;
}

class GitGraphLayout {
  const GitGraphLayout({
    required this.rows,
    required this.paths,
    required this.laneCount,
    required this.width,
    required this.height,
    required this.rowHeight,
    required this.laneGap,
  });
  final List<GitGraphLayoutRow> rows;
  final List<GitGraphEdgePath> paths;
  final int laneCount;
  final double width;
  final double height;
  final double rowHeight;
  final double laneGap;
}

const gitGraphDefaultRowHeight = 44.0;
const gitGraphDefaultLaneGap = 18.0;
const gitGraphDefaultLanePadding = 16.0;
const gitGraphDefaultTopPadding = 20.0;
const gitGraphDefaultBottomPadding = 18.0;

GitGraphLayout layoutGitGraph(
  List<GitCommitGraphCommit> commits, {
  double rowHeight = gitGraphDefaultRowHeight,
  double laneGap = gitGraphDefaultLaneGap,
  double lanePadding = gitGraphDefaultLanePadding,
  double topPadding = gitGraphDefaultTopPadding,
  double bottomPadding = gitGraphDefaultBottomPadding,
}) {
  final model = createGitGraphLayoutModel(commits);
  double px(int lane) => lanePadding + lane * laneGap;
  double py(int row) => topPadding + row * rowHeight;

  final rows = [
    for (var i = 0; i < model.vertices.length; i++)
      GitGraphLayoutRow(
        commit: commits[i],
        rowIndex: i,
        laneIndex: model.vertices[i].getLaneIndex(),
        x: px(model.vertices[i].getLaneIndex()),
        y: py(i),
      ),
  ];
  var maxRowLane = 0;
  for (final r in rows) {
    if (r.laneIndex > maxRowLane) maxRowLane = r.laneIndex;
  }
  var maxWidthLane = 0;
  for (final v in model.vertices) {
    final w = v.getWidthLaneIndex() - 1;
    if (w > maxWidthLane) maxWidthLane = w;
  }
  var maxLineLane = 0;
  for (final l in model.branchLines) {
    if (l.from.laneIndex > maxLineLane) maxLineLane = l.from.laneIndex;
    if (l.to.laneIndex > maxLineLane) maxLineLane = l.to.laneIndex;
  }
  final laneCount = [
    1,
    maxRowLane + 1,
    maxWidthLane + 1,
    maxLineLane + 1,
  ].reduce((a, b) => a > b ? a : b);

  final paths = <GitGraphEdgePath>[];
  for (var i = 0; i < model.branchLines.length; i++) {
    final line = model.branchLines[i];
    final fx = px(line.from.laneIndex), fy = py(line.from.rowIndex);
    final tx = px(line.to.laneIndex), ty = py(line.to.rowIndex);
    final straight = fx == tx;
    final offset = (ty - fy).abs() * 0.38 > 14 ? (ty - fy).abs() * 0.38 : 14.0;
    double c1x, c1y, c2x, c2y;
    if (!line.lockedFirst) {
      c1x = fx;
      c1y = ty - offset;
      c2x = tx;
      c2y = ty - offset;
    } else {
      c1x = fx;
      c1y = fy + offset;
      c2x = tx;
      c2y = fy + offset;
    }
    paths.add(
      GitGraphEdgePath(
        id:
            '${line.sourceHash}:${line.targetHash}:${line.from.rowIndex}:'
            '${line.to.rowIndex}:$i:path',
        laneIndex: line.laneIndex,
        fromX: fx,
        fromY: fy,
        toX: tx,
        toY: ty,
        c1x: c1x,
        c1y: c1y,
        c2x: c2x,
        c2y: c2y,
        isCurve: !straight,
        relatedHashes: line.sourceHash == line.targetHash
            ? [line.sourceHash]
            : [line.sourceHash, line.targetHash],
      ),
    );
  }

  return GitGraphLayout(
    rows: rows,
    paths: paths,
    laneCount: laneCount,
    width: lanePadding * 2 + (laneCount - 1) * laneGap,
    height:
        topPadding +
        (commits.isEmpty ? 0 : (commits.length - 1)) * rowHeight +
        bottomPadding,
    rowHeight: rowHeight,
    laneGap: laneGap,
  );
}
