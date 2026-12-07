import 'dart:async';
import 'dart:math';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/agent_face.dart' as logic;
import '../../logic/workflow_graph.dart';

/// The tile face (WorkflowAgentFace): the app icon's rounded square with two
/// eyes, drawn on the same 20 grid as the original SVG. Identity is the body
/// colour (nine-colour ring by avatarIndex, name hash as fallback); status
/// sets the base expression; an idle motion driver (workflow-face-motion.ts)
/// drifts through blinks, glances and the occasional special expression.
///
/// INFERRED: the wf-face-* CSS keyframes are not in the export, so the motion
/// shapes (blink = closed eyes, glance = -4px glance, hop/float/shake/dots
/// wave) are recreated; every TIMING is the original's exact value.
/// The agent's colour as a Flutter Color: index first (nine-colour ring),
/// name hash as fallback (agentColor in the original).
Color agentFaceColor(int? avatarIndex, String name) =>
    Color(logic.agentColor(avatarIndex, name));

class WorkflowAgentFace extends StatefulWidget {
  const WorkflowAgentFace({
    super.key,
    required this.name,
    required this.status,
    this.avatarIndex,
    this.size = 16,
  });

  final String name;
  final StepRunStatus? status;
  final int? avatarIndex;
  final double size;

  @override
  State<WorkflowAgentFace> createState() => _WorkflowAgentFaceState();
}

class _WorkflowAgentFaceState extends State<WorkflowAgentFace> {
  final _random = Random();
  Timer? _timer;
  logic.EyeExpression _expression = logic.EyeExpression.dots;
  double _eyeDx = 0;
  double _eyeDy = 0;
  int _rounds = 0;
  bool _lookingLeft = false;
  logic.EyeExpression? _previous;

  logic.FaceState get _state => logic.faceState(widget.status);
  logic.EyeExpression get _base => logic.baseExpression[_state]!;

  double _rand(double min, double max) =>
      min + _random.nextDouble() * (max - min);

  void _later(double ms, void Function() action) {
    _timer?.cancel();
    _timer = Timer(Duration(milliseconds: ms.round()), () {
      if (mounted) action();
    });
  }

  void _set(VoidCallback fn) {
    if (mounted) setState(fn);
  }

  void _baseNow() {
    _set(() {
      _expression = _base;
      _eyeDx = 0;
      _eyeDy = _state == logic.FaceState.sad ? 0.3 : 0;
    });
  }

  void _pause() {
    _later(
      switch (_state) {
        logic.FaceState.waiting => _rand(1500, 3000),
        logic.FaceState.scanning => _rand(1500, 3500),
        logic.FaceState.sad => _rand(1800, 4000),
        logic.FaceState.content => _rand(6000, 10000),
      },
      _cycle,
    );
  }

  /// Eyes close to swap outlines (round -> slanted reads as a snap
  /// otherwise); the same path back to the base expression.
  void _morph(logic.EyeExpression expression, void Function() next) {
    _later(80, () {
      _set(() => _expression = expression);
      _later(100, next);
    });
  }

  void _maybeExpression() {
    _rounds++;
    final probability = _state == logic.FaceState.scanning ? 0.45 : 0.25;
    if (_rounds < 2 || _random.nextDouble() >= probability) {
      _pause();
      return;
    }
    final special = logic.specialExpressions[_state]!;
    final choices = special.where((e) => e != _previous).toList();
    // One occasional expression still waits two base cycles between faces.
    final pool = choices.isNotEmpty ? choices : special;
    if (pool.isEmpty) {
      _pause();
      return;
    }
    final expression = pool[_random.nextInt(pool.length)];
    _previous = expression;
    _rounds = 0;
    final hold = expression == logic.EyeExpression.confused
        ? _rand(2200, 3800)
        : _rand(800, 1800);
    _morph(expression, () => _later(hold, () => _morph(_base, _pause)));
  }

  void _glance() {
    // The look travels to the other side of the face; a +/-0.65 nudge read
    // as a tremor, not a look.
    _set(() {
      _lookingLeft = !_lookingLeft;
      _eyeDx = _lookingLeft ? -4 : 0;
    });
    _later(360, _maybeExpression);
  }

  void _cycle() {
    switch (_state) {
      case logic.FaceState.waiting:
        // INFERRED dots-wave: the three dots pulse in turn for 900ms.
        _later(900, _pause);
      case logic.FaceState.sad:
        final floats = _random.nextBool() ? 1 : 2;
        // INFERRED float: a gentle bob.
        _later(floats * 600, () {
          if (_random.nextDouble() >= 0.4) {
            _pause();
            return;
          }
          _morph(logic.EyeExpression.focused, () {
            final shakes = 3 + _random.nextInt(3);
            // INFERRED shake: a small horizontal shiver.
            _later(shakes * 90, () {
              _later(_rand(500, 1000),
                  () => _morph(logic.EyeExpression.sad, _pause));
            });
          });
        });
      case logic.FaceState.content:
        final hops = _random.nextBool() ? 2 : 3;
        // INFERRED hop: 2-3 small jumps, then a blink back to happy.
        _later(hops * 240, () {
          _set(() => _expression = logic.EyeExpression.pill);
          _later(250, () {
            final duration = _rand(260, 320);
            _set(() => _expression = logic.EyeExpression.closed);
            _later(duration, () {
              _set(() => _expression = logic.EyeExpression.happy);
              _pause();
            });
          });
        });
      case logic.FaceState.scanning:
        final blinks = _random.nextBool() ? 2 : 3;
        final duration = _rand(200, 260);
        _blink(0, blinks, duration, _glance);
    }
  }

  void _blink(int done, int total, double ms, void Function() next) {
    _set(() => _expression = logic.EyeExpression.closed);
    _later(ms, () {
      _set(() => _expression = _base);
      if (done + 1 >= total) {
        next();
      } else {
        _later(90, () => _blink(done + 1, total, ms, next));
      }
    });
  }

  void _restart() {
    _timer?.cancel();
    _rounds = 0;
    _lookingLeft = false;
    _previous = null;
    _baseNow();
    if (!MediaQuery.disableAnimationsOf(context)) {
      _later(_rand(1200, 2800), _cycle);
    }
  }

  @override
  void initState() {
    super.initState();
    _expression = _base;
    _eyeDy = _state == logic.FaceState.sad ? 0.3 : 0;
    WidgetsBinding.instance.addPostFrameCallback((_) => _restart());
  }

  @override
  void didUpdateWidget(WorkflowAgentFace old) {
    super.didUpdateWidget(old);
    if (old.status != widget.status) _restart();
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final body = Color(logic.agentColor(widget.avatarIndex, widget.name));
    // INFERRED: --wf-face-eye is not in the export; the eyes sit on a bright
    // tile, so they take the surface's darkest foreground.
    final eye = context.colors.background;
    return SizedBox.square(
      dimension: widget.size,
      child: CustomPaint(
        painter: _FacePainter(body, eye, _expression, _eyeDx, _eyeDy),
      ),
    );
  }
}

class _FacePainter extends CustomPainter {
  _FacePainter(this.body, this.eye, this.expression, this.eyeDx, this.eyeDy);
  final Color body;
  final Color eye;
  final logic.EyeExpression expression;
  final double eyeDx;
  final double eyeDy;

  static const _expressions = logic.EyeExpression.values;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.save();
    canvas.scale(size.width / 20);
    final bodyPaint = Paint()..color = body;
    canvas.drawRRect(
      RRect.fromRectAndRadius(
          const Rect.fromLTWH(0, 0, 20, 20), const Radius.circular(7)),
      bodyPaint,
    );
    final eyePaint = Paint()..color = eye;
    canvas.save();
    canvas.translate(eyeDx, eyeDy);
    _eyes(canvas, eyePaint, expression);
    canvas.restore();
    canvas.restore();
  }

  void _eyes(Canvas canvas, Paint p, logic.EyeExpression e) {
    switch (e) {
      case logic.EyeExpression.dots:
        for (final cx in [5.0, 10.0, 15.0]) {
          canvas.drawCircle(Offset(cx, 10), 1.5, p);
        }
      case logic.EyeExpression.pill:
        for (final x in [7.0, 13.0]) {
          canvas.drawRRect(
              RRect.fromRectAndRadius(
                  Rect.fromLTWH(x, 6, 4, 6), const Radius.circular(2)),
              p);
        }
      case logic.EyeExpression.confused:
        canvas.drawRRect(
            RRect.fromRectAndRadius(
                const Rect.fromLTWH(7, 6, 4, 6), const Radius.circular(2)),
            p);
        canvas.drawRRect(
            RRect.fromRectAndRadius(
                const Rect.fromLTWH(13, 8, 4, 4), const Radius.circular(2)),
            p);
      case logic.EyeExpression.closed:
        for (final x in [7.0, 13.0]) {
          canvas.drawRRect(
              RRect.fromRectAndRadius(
                  Rect.fromLTWH(x, 8, 4, 2), const Radius.circular(1)),
              p);
        }
      case logic.EyeExpression.happy:
        for (final x in [7.0, 13.0]) {
          canvas.drawPath(
              Path()
                ..moveTo(x, 11)
                ..lineTo(x, 8)
                ..arcToPoint(Offset(x + 4, 8),
                    radius: const Radius.circular(2), clockwise: true)
                ..lineTo(x + 4, 11)
                ..close(),
              p);
        }
      case logic.EyeExpression.sleepy:
        canvas.drawPath(
            Path()
              ..moveTo(7, 8)
              ..lineTo(11, 7)
              ..lineTo(11, 9)
              ..arcToPoint(const Offset(7, 9),
                  radius: const Radius.circular(2), clockwise: true)
              ..close(),
            p);
        canvas.drawPath(
            Path()
              ..moveTo(13, 7)
              ..lineTo(17, 8)
              ..lineTo(17, 9)
              ..arcToPoint(const Offset(13, 9),
                  radius: const Radius.circular(2), clockwise: true)
              ..close(),
            p);
      case logic.EyeExpression.focused:
        canvas.drawPath(
            Path()
              ..moveTo(7, 6)
              ..lineTo(11, 8)
              ..lineTo(11, 10)
              ..arcToPoint(const Offset(7, 10),
                  radius: const Radius.circular(2), clockwise: true)
              ..close(),
            p);
        canvas.drawPath(
            Path()
              ..moveTo(13, 8)
              ..lineTo(17, 6)
              ..lineTo(17, 10)
              ..arcToPoint(const Offset(13, 10),
                  radius: const Radius.circular(2), clockwise: true)
              ..close(),
            p);
      case logic.EyeExpression.sad:
        canvas.drawPath(
            Path()
              ..moveTo(7, 8)
              ..lineTo(11, 6)
              ..lineTo(11, 10)
              ..arcToPoint(const Offset(7, 10),
                  radius: const Radius.circular(2), clockwise: true)
              ..close(),
            p);
        canvas.drawPath(
            Path()
              ..moveTo(13, 6)
              ..lineTo(17, 8)
              ..lineTo(17, 10)
              ..arcToPoint(const Offset(13, 10),
                  radius: const Radius.circular(2), clockwise: true)
              ..close(),
            p);
    }
    assert(_expressions.length == 8, 'every expression handled');
  }

  @override
  bool shouldRepaint(_FacePainter old) =>
      old.body != body ||
      old.eye != eye ||
      old.expression != expression ||
      old.eyeDx != eyeDx ||
      old.eyeDy != eyeDy;
}
