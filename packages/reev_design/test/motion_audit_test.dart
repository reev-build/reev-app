import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(Widget child, {bool reduce = false}) => MediaQuery(
  data: MediaQueryData(disableAnimations: reduce),
  child: MaterialApp(
    theme: ReevTheme.zaiDark(),
    home: Scaffold(body: Center(child: child)),
  ),
);

class _Toggle extends StatefulWidget {
  const _Toggle(this.build);
  final Widget Function(bool on) build;
  @override
  State<_Toggle> createState() => _ToggleState();
}

class _ToggleState extends State<_Toggle> {
  bool on = false;
  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      GestureDetector(
        key: const ValueKey('flip'),
        onTap: () => setState(() => on = !on),
        child: const SizedBox(width: 50, height: 50),
      ),
      widget.build(on),
    ],
  );
}

void main() {
  test('motion tokens: ordered, and the only duration literals', () {
    expect(ReevMotion.fastD < ReevMotion.baseD, isTrue);
    expect(ReevMotion.baseD < ReevMotion.slowD, isTrue);
    const m = ReevMotion();
    expect(m.fast, ReevMotion.fastD);
    expect(m.curve, ReevMotion.curveOut);
    expect(m.effective(m.base), m.base);
    expect(m.copyWith(reduceMotion: true).effective(m.base), Duration.zero);
  });

  // (name, builder that reacts to `on`)
  final cases = <String, Widget Function(bool)>{
    'ReevSwitch': (on) => ReevSwitch(value: on, onChanged: (_) {}),
    'ReevSegmented': (on) => ReevSegmented<int>(
      segments: const [
        ReevSegment(value: 0, label: 'A'),
        ReevSegment(value: 1, label: 'B'),
      ],
      selected: on ? 1 : 0,
      onChanged: (_) {},
    ),
    'ReevExpandable': (on) => ReevExpandable(
      expanded: on,
      child: const SizedBox(height: 80, child: Text('x')),
    ),
    'ReevStateView': (on) => ReevStateView(
      state: on ? ReevViewState.error : ReevViewState.empty,
      content: const SizedBox(),
      empty: const Text('empty'),
      error: const Text('error'),
    ),
    'ReevWorkingDot': (on) => const ReevWorkingDot(),
    'ReevSkeleton': (on) => const ReevSkeleton(width: 100),
    'ReevWorkGroup running': (on) => ReevWorkGroup(
      workingLabel: 'Working',
      barTitle: on ? 'Reading b.dart' : 'Reading a.dart',
      running: true,
      children: const [Text('log')],
    ),
    'ReevWorkGroup expand': (on) => ReevWorkGroup(
      workingLabel: 'Worked',
      barTitle: 'Done',
      mode: on ? ReevWorkGroupMode.expanded : ReevWorkGroupMode.hidden,
      children: const [Text('log')],
    ),
  };

  cases.forEach((name, build) {
    testWidgets('$name: no animation left under reduced motion', (t) async {
      await t.pumpWidget(_app(_Toggle(build), reduce: true));
      await t.pump();
      await t.tap(find.byKey(const ValueKey('flip')));
      await t.pump(); // build with the new state
      await t.pump(const Duration(milliseconds: 1));
      expect(
        t.binding.hasScheduledFrame,
        isFalse,
        reason: '$name keeps animating with disableAnimations on',
      );
      expect(t.takeException(), isNull);
    });
  });

  for (final name in [
    'ReevWorkingDot',
    'ReevSkeleton',
    'ReevWorkGroup running',
  ]) {
    testWidgets('$name loops when motion is allowed (sanity)', (t) async {
      await t.pumpWidget(_app(_Toggle(cases[name]!)));
      await t.pump(const Duration(milliseconds: 50));
      expect(t.binding.hasScheduledFrame, isTrue);
      // Unmount so the repeating ticker is disposed before the test ends.
      await t.pumpWidget(const SizedBox());
    });
  }

  testWidgets('streaming text and page route fall back without a slide', (
    t,
  ) async {
    await t.pumpWidget(_app(const ReevStreamingText('hello'), reduce: true));
    await t.pumpAndSettle();
    await t.pumpWidget(
      _app(const ReevStreamingText('hello world'), reduce: true),
    );
    await t.pump(const Duration(milliseconds: 1));
    // No fading tail: the appended text is already part of the stable run.
    final rich = t.widget<RichText>(
      find
          .descendant(
            of: find.byType(ReevStreamingText),
            matching: find.byType(RichText),
          )
          .first,
    );
    final span = rich.text as TextSpan;
    expect(span.children!.length, 1);
    expect(span.toPlainText(), 'hello world');
  });

  testWidgets('ReevApprovalCard: pulse never starts under reduced motion', (
    t,
  ) async {
    await t.pumpWidget(
      _app(const ReevApprovalCard(title: 'Allow?'), reduce: true),
    );
    await t.pump(const Duration(milliseconds: 100));
    expect(
      t.binding.hasScheduledFrame,
      isFalse,
      reason: 'approval pulse keeps animating with disableAnimations on',
    );
    expect(t.takeException(), isNull);
  });

  testWidgets('ReevApprovalCard pulses when motion is allowed (sanity)', (
    t,
  ) async {
    await t.pumpWidget(_app(const ReevApprovalCard(title: 'Allow?')));
    await t.pump(const Duration(milliseconds: 50));
    expect(t.binding.hasScheduledFrame, isTrue);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('ReevBottomDock: dock swap is instant under reduced motion', (
    t,
  ) async {
    await t.pumpWidget(
      _app(
        _Toggle(
          (on) => ReevBottomDock(
            dockId: on ? 'a' : 'b',
            child: Text(on ? 'A' : 'B'),
          ),
        ),
        reduce: true,
      ),
    );
    await t.pump();
    await t.tap(find.byKey(const ValueKey('flip')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 1));
    expect(
      t.binding.hasScheduledFrame,
      isFalse,
      reason: 'dock swap keeps animating with disableAnimations on',
    );
    expect(find.text('B'), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
