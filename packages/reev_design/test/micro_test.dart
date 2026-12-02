import 'package:flutter_test/flutter_test.dart';

import 'sweep.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(
  Widget child, {
  TextDirection dir = TextDirection.ltr,
  bool reduceMotion = false,
  Size size = const Size(400, 800),
}) {
  return MediaQuery(
    data: MediaQueryData(size: size, disableAnimations: reduceMotion),
    child: Directionality(
      textDirection: dir,
      child: Theme(
        data: ReevTheme.zaiDark(),
        child: Scaffold(body: Center(child: child)),
      ),
    ),
  );
}

void _view(WidgetTester t, Size s) {
  t.view.physicalSize = s;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

void main() {
  group('ReevSendButton', () {
    testWidgets('idle taps fire onPressed', (t) async {
      var taps = 0;
      await t.pumpWidget(_host(ReevSendButton(onPressed: () => taps++)));
      await t.tap(find.byType(ReevSendButton));
      expect(taps, 1);
      expect(find.byIcon(Icons.arrow_upward_rounded), findsOneWidget);
    });

    testWidgets('sending shows progress and does not fire', (t) async {
      var taps = 0;
      await t.pumpWidget(
        _host(
          ReevSendButton(state: ReevSendState.sending, onPressed: () => taps++),
        ),
      );
      await t.tap(find.byType(ReevSendButton));
      expect(taps, 0);
      expect(find.byType(CircularProgressIndicator), findsOneWidget);
      await t.pump(const Duration(milliseconds: 300));
    });

    testWidgets('sent pops a check, reduced motion swaps instantly', (t) async {
      await t.pumpWidget(
        _host(const ReevSendButton(state: ReevSendState.sent)),
      );
      expect(find.byIcon(Icons.check_rounded), findsOneWidget);
      await t.pump(const Duration(milliseconds: 300));
      await t.pumpWidget(
        _host(
          const ReevSendButton(state: ReevSendState.sent),
          reduceMotion: true,
        ),
      );
      expect(find.byIcon(Icons.check_rounded), findsOneWidget);
      await t.pump();
    });

    testWidgets('disabled idle keeps a 48 hit area', (t) async {
      await t.pumpWidget(_host(const ReevSendButton()));
      expect(
        t.getSize(find.byType(ReevSendButton)),
        const Size(ReevSpacing.minTouchTarget, ReevSpacing.minTouchTarget),
      );
    });
  });

  group('ReevApprovalCard', () {
    testWidgets('title, body and both actions', (t) async {
      var approved = 0, denied = 0;
      await t.pumpWidget(
        _host(
          ReevApprovalCard(
            title: 'Run tests?',
            body: 'The agent wants to run: flutter test',
            onApprove: () => approved++,
            onDeny: () => denied++,
          ),
        ),
      );
      expect(find.text('Run tests?'), findsOneWidget);
      expect(find.text('The agent wants to run: flutter test'), findsOneWidget);
      await t.tap(find.text('Approve'));
      await t.tap(find.text('Deny'));
      expect(approved, 1);
      expect(denied, 1);
      await t.pump(const Duration(seconds: 3));
    });

    testWidgets('renders statically under reduced motion', (t) async {
      await t.pumpWidget(
        _host(const ReevApprovalCard(title: 'Allow edit?'), reduceMotion: true),
      );
      expect(find.text('Allow edit?'), findsOneWidget);
      await t.pump();
    });
  });

  group('ReevStreamingCursor', () {
    testWidgets('breathes without settling, static under reduced motion', (
      t,
    ) async {
      await t.pumpWidget(_host(const ReevStreamingCursor()));
      await t.pump(const Duration(milliseconds: 400));
      await t.pump(const Duration(milliseconds: 400));
      expect(find.byType(ReevStreamingCursor), findsOneWidget);
      await t.pumpWidget(
        _host(const ReevStreamingCursor(), reduceMotion: true),
      );
      await t.pump();
      expect(find.byType(ReevStreamingCursor), findsOneWidget);
    });
  });

  group('ReevEmptyState', () {
    testWidgets('title, hint, action and panda', (t) async {
      var acted = 0;
      await t.pumpWidget(
        _host(
          ReevEmptyState(
            icon: Icons.forum_outlined,
            illustration: const ReevPanda(breathing: true),
            title: 'No sessions yet',
            body: 'Start a new session to chat with your agent.',
            action: ReevButton(label: 'New session', onPressed: () => acted++),
          ),
        ),
      );
      expect(find.byType(ReevPanda), findsOneWidget);
      expect(find.text('No sessions yet'), findsOneWidget);
      await t.tap(find.text('New session'));
      expect(acted, 1);
      await t.pump(const Duration(seconds: 2));
    });
  });

  group('goldens', () {
    testWidgets('send button states', (t) async {
      _view(t, const Size(400, 120));
      await t.pumpWidget(
        _host(
          const Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              ReevSendButton(),
              ReevSendButton(state: ReevSendState.sending),
              ReevSendButton(state: ReevSendState.sent),
            ],
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 100));
      await expectLater(
        find.byType(Row),
        matchesGoldenFile('goldens/micro_send_states.png'),
      );
    });

    motionOnTestWidgets('approval card ltr and rtl', (t) async {
      _view(t, const Size(400, 220));
      for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
        await t.pumpWidget(
          _host(
            const ReevApprovalCard(
              title: 'Run flutter test?',
              body: 'Uses the device for 2 minutes.',
            ),
            dir: dir,
          ),
        );
        await t.pump(const Duration(milliseconds: 100));
        await expectLater(
          find.byType(ReevApprovalCard),
          matchesGoldenFile('goldens/micro_approval_${dir.name}.png'),
        );
      }
    });

    testWidgets('empty state ltr and rtl', (t) async {
      _view(t, const Size(400, 480));
      for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
        await t.pumpWidget(
          _host(
            const ReevEmptyState(
              icon: Icons.forum_outlined,
              illustration: ReevPanda(breathing: true),
              title: 'No sessions yet',
              body: 'Start a new session to chat with your agent.',
              action: ReevButton(label: 'New session'),
            ),
            dir: dir,
            size: const Size(400, 480),
          ),
        );
        await t.pump(const Duration(milliseconds: 100));
        await expectLater(
          find.byType(Scaffold),
          matchesGoldenFile('goldens/micro_empty_${dir.name}.png'),
        );
      }
    });

    testWidgets('panda color and monochrome', (t) async {
      _view(t, const Size(400, 160));
      await t.pumpWidget(
        _host(
          const Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              ReevPanda(size: 96),
              SizedBox(width: 24),
              ReevPanda(size: 96, monochrome: Color(0xFFFFFFFF)),
            ],
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 100));
      await expectLater(
        find.byType(Row),
        matchesGoldenFile('goldens/micro_panda.png'),
      );
    });
  });
}
