import 'package:flutter_test/flutter_test.dart';

import 'sweep.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(Widget body, {bool reduce = false, TextDirection? dir}) =>
    MaterialApp(
      theme: ReevTheme.zaiDark(),
      builder: (c, child) => MediaQuery(
        data: MediaQuery.of(c).copyWith(disableAnimations: reduce),
        child: Directionality(
          textDirection: dir ?? TextDirection.ltr,
          child: child!,
        ),
      ),
      home: Scaffold(body: body),
    );

void main() {
  motionOnTestWidgets(
    'streaming text: one Text, tail fades, settles, static if reduced',
    (t) async {
      Widget w(String s, {bool reduce = false}) =>
          _app(ReevStreamingText(s), reduce: reduce);
      await t.pumpWidget(w('Hello'));
      await t.pumpWidget(w('Hello world'));
      await t.pump(const Duration(milliseconds: 60));
      expect(find.byType(RichText), findsWidgets);
      expect(t.binding.hasScheduledFrame, isTrue);
      await t.pumpAndSettle();
      expect(find.text('Hello world', findRichText: true), findsOneWidget);
      // Fast appends extend the tail without starting a second animation.
      await t.pumpWidget(w('Hello world, and'));
      await t.pump(const Duration(milliseconds: 20));
      await t.pumpWidget(w('Hello world, and more'));
      await t.pumpAndSettle();
      expect(
        find.text('Hello world, and more', findRichText: true),
        findsOneWidget,
      );
      // Shrinking resets.
      await t.pumpWidget(w('New'));
      await t.pumpAndSettle();
      expect(find.text('New', findRichText: true), findsOneWidget);
      // Reduced motion: an append shows at once, with no fading tail.
      await t.pumpWidget(w('A', reduce: true));
      await t.pumpWidget(w('A B', reduce: true));
      await t.pump();
      final rt = t.widget<RichText>(
        find.descendant(
          of: find.byType(ReevStreamingText),
          matching: find.byType(RichText),
        ),
      );
      expect((rt.text as TextSpan).children!.length, 1);
      expect(rt.text.toPlainText(), 'A B');
    },
  );

  motionOnTestWidgets(
    'expandable: collapsed builds nothing visible, haptic on toggle',
    (t) async {
      final kinds = <ReevHapticKind>[];
      ReevHaptics.sink = (k) async => kinds.add(k);
      addTearDown(() {
        ReevHaptics.enabled = true;
      });
      Widget w(bool open) => _app(
        ReevExpandable(
          expanded: open,
          haptics: true,
          child: const SizedBox(height: 100, child: Text('body')),
        ),
      );
      await t.pumpWidget(w(false));
      expect(find.text('body'), findsNothing);
      await t.pumpWidget(w(true));
      await t.pump(const Duration(milliseconds: 110));
      final mid = t.getSize(find.byType(ReevExpandable)).height;
      expect(mid, inInclusiveRange(1, 99));
      await t.pumpAndSettle();
      expect(t.getSize(find.byType(ReevExpandable)).height, 100);
      await t.pumpWidget(w(false));
      await t.pumpAndSettle();
      expect(find.text('body'), findsNothing);
      expect(kinds, [ReevHapticKind.light, ReevHapticKind.light]);
      // Disabled haptics stay silent.
      ReevHaptics.enabled = false;
      await t.pumpWidget(w(true));
      await t.pumpAndSettle();
      expect(kinds.length, 2);
    },
  );

  testWidgets('expandable reduced motion jumps to the end state', (t) async {
    Widget w(bool open) => _app(
      ReevExpandable(
        expanded: open,
        child: const SizedBox(height: 80, child: Text('b')),
      ),
      reduce: true,
    );
    await t.pumpWidget(w(false));
    await t.pumpWidget(w(true));
    await t.pump();
    expect(t.getSize(find.byType(ReevExpandable)).height, 80);
  });

  for (final dir in TextDirection.values) {
    motionOnTestWidgets(
      'page slide enters from the reading-direction end ${dir.name}',
      (t) async {
        final key = GlobalKey<NavigatorState>();
        await t.pumpWidget(
          MaterialApp(
            navigatorKey: key,
            theme: ReevTheme.zaiDark(),
            builder: (c, child) =>
                Directionality(textDirection: dir, child: child!),
            home: const Scaffold(body: Text('home')),
          ),
        );
        key.currentState!.push(
          ReevPageSlideRoute<void>(
            builder: (_) => const Scaffold(body: Center(child: Text('next'))),
          ),
        );
        await t.pump();
        await t.pump(const Duration(milliseconds: 40));
        final x = t.getCenter(find.text('next')).dx;
        final mid = t.view.physicalSize.width / t.view.devicePixelRatio / 2;
        if (dir == TextDirection.ltr) {
          expect(x, greaterThan(mid));
        } else {
          expect(x, lessThan(mid));
        }
        await t.pumpAndSettle();
        expect((t.getCenter(find.text('next')).dx - mid).abs(), lessThan(1));
      },
    );
  }

  testWidgets('reorder proxy scales and haptics fire', (t) async {
    final kinds = <ReevHapticKind>[];
    ReevHaptics.sink = (k) async => kinds.add(k);
    reevReorderLift();
    reevReorderStep();
    expect(kinds, [ReevHapticKind.medium, ReevHapticKind.selection]);
    final items = ['a', 'b', 'c'];
    await t.pumpWidget(
      _app(
        Builder(
          builder: (ctx) => ReorderableListView(
            proxyDecorator: reevReorderProxy(ctx),
            onReorderItem: (_, _) {},
            children: [
              for (final i in items)
                SizedBox(key: ValueKey(i), height: 56, child: Text(i)),
            ],
          ),
        ),
      ),
    );
    final g = await t.startGesture(t.getCenter(find.text('a')));
    await t.pump(const Duration(milliseconds: 600));
    await g.moveBy(const Offset(0, 30));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byType(Transform), findsWidgets);
    await g.up();
    await t.pumpAndSettle();
  });

  group('haptics + press feedback audit', () {
    testWidgets('pressable dims while held; tap fires callback and haptic', (
      t,
    ) async {
      final kinds = <ReevHapticKind>[];
      ReevHaptics.sink = (k) async => kinds.add(k);
      var taps = 0;
      await t.pumpWidget(
        _app(
          Center(
            child: ReevPressable(
              haptic: ReevHapticKind.selection,
              onTap: () => taps++,
              child: const SizedBox(width: 100, height: 100, child: Text('x')),
            ),
          ),
        ),
      );
      AnimatedOpacity ao() =>
          t.widget<AnimatedOpacity>(find.byType(AnimatedOpacity));
      expect(ao().opacity, 1);
      final g = await t.startGesture(t.getCenter(find.text('x')));
      await t.pump();
      expect(ao().opacity, 0.55);
      await g.up();
      await t.pumpAndSettle();
      expect(taps, 1);
      expect(kinds, [ReevHapticKind.selection]);
      expect(ao().opacity, 1);
    });

    testWidgets('pressable dim is instant under reduced motion', (t) async {
      await t.pumpWidget(
        _app(
          Center(
            child: ReevPressable(
              onTap: () {},
              child: const SizedBox(width: 80, height: 80, child: Text('y')),
            ),
          ),
          reduce: true,
        ),
      );
      final ao = t.widget<AnimatedOpacity>(find.byType(AnimatedOpacity));
      expect(ao.duration, Duration.zero);
    });

    testWidgets('switch toggle fires selection haptic', (t) async {
      final kinds = <ReevHapticKind>[];
      ReevHaptics.sink = (k) async => kinds.add(k);
      var value = false;
      await t.pumpWidget(
        _app(
          Center(
            child: ReevSwitch(
              value: value,
              semanticLabel: 'Toggle',
              onChanged: (v) => value = v,
            ),
          ),
        ),
      );
      await t.tap(find.byType(ReevSwitch));
      expect(value, isTrue);
      expect(kinds, [ReevHapticKind.selection]);
    });

    testWidgets('send button fires medium haptic on send', (t) async {
      final kinds = <ReevHapticKind>[];
      ReevHaptics.sink = (k) async => kinds.add(k);
      var sent = 0;
      await t.pumpWidget(
        _app(
          Center(
            child: ReevSendButton(
              state: ReevSendState.idle,
              onPressed: () => sent++,
            ),
          ),
        ),
      );
      await t.tap(find.byType(ReevSendButton));
      expect(sent, 1);
      expect(kinds, [ReevHapticKind.medium]);
    });

    testWidgets('approval allow and deny fire medium haptic', (t) async {
      final kinds = <ReevHapticKind>[];
      ReevHaptics.sink = (k) async => kinds.add(k);
      var allowed = 0, denied = 0;
      await t.pumpWidget(
        _app(
          Center(
            child: ReevApprovalDock(
              title: 'Run a command?',
              riskLabel: 'Medium',
              allowLabel: 'Allow',
              denyLabel: 'Deny',
              onAllow: () => allowed++,
              onDeny: () => denied++,
            ),
          ),
        ),
      );
      await t.tap(find.text('Allow'));
      expect(allowed, 1);
      await t.tap(find.text('Deny'));
      expect(denied, 1);
      expect(kinds, [ReevHapticKind.medium, ReevHapticKind.medium]);
    });
  });
}
