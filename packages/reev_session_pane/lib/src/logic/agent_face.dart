// Port of the pure part of WorkflowAgentFace.tsx + workflow-face-motion.ts:
// the tile face. The app icon's rounded square minus the Z, plus two eyes.
// The subagent's avatar is exactly this face: pills, roster grids and the
// sidebar's folded avatar strip share it.
//
// Identity is the body colour: nine fixed HEX colours taken by avatarIndex,
// cycling from the tenth; without an index it falls back to a name hash.
// Status defines the base expression; the random idle motion (glances,
// blinks, hops, floats) is a widget-side driver over these same states.
import 'workflow_graph.dart';

const List<int> faceColors = [
  0xFF54B9A6,
  0xFFF19D38,
  0xFF6464EF,
  0xFF885CF5,
  0xFF3C82F6,
  0xFFED712E,
  0xFFEB4699,
  0xFF5BC67A,
  0xFFEA4045,
];

/// Name-hash colour (base-31 hash mod 360, mapped onto the nine-colour
/// palette); the fallback only when there is no avatarIndex.
int avatarColor(String name) {
  var hash = 0;
  for (final rune in name.runes) {
    hash = (hash * 31 + rune) % 360;
  }
  return faceColors[hash % faceColors.length];
}

/// An agent's colour: the index first (nine-colour ring, cycling), else the
/// name hash. The pill's hover stroke and the face share it.
int agentColor(int? avatarIndex, String name) {
  if (avatarIndex == null) return avatarColor(name);
  final n = faceColors.length;
  return faceColors[((avatarIndex % n) + n) % n];
}

enum FaceState { waiting, scanning, content, sad }

enum EyeExpression { dots, pill, happy, sleepy, focused, sad, confused, closed }

FaceState faceState(StepRunStatus? status) => switch (status) {
      StepRunStatus.running => FaceState.scanning,
      StepRunStatus.done => FaceState.content,
      StepRunStatus.failed => FaceState.sad,
      _ => FaceState.waiting,
    };

const Map<FaceState, EyeExpression> baseExpression = {
  FaceState.waiting: EyeExpression.dots,
  FaceState.scanning: EyeExpression.pill,
  FaceState.content: EyeExpression.happy,
  FaceState.sad: EyeExpression.sad,
};

/// The occasional expressions a state can drift into (the widget-side motion
/// driver picks from these after at least two base cycles).
const Map<FaceState, List<EyeExpression>> specialExpressions = {
  FaceState.scanning: [EyeExpression.focused, EyeExpression.confused],
  FaceState.waiting: [],
  FaceState.content: [],
  FaceState.sad: [],
};
