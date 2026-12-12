import 'package:reev_screens/reev_screens.dart' show lookupScreensL10n;
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/connect_screen.dart';
import 'package:reev_app/shell/connection.dart';
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_app/shell/file_kv_store.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_test_support/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';

final _en = lookupScreensL10n(const Locale('en'));

/// The most a connect-screen master may differ from its render, as a fraction
/// of the image's pixels (what GoldenFileComparator.diffPercent reports: 0.0001
/// is 0.01%).
///
/// This is the first screen a person sees, before the app has ever connected:
/// the server field, the token field and the button that commits them. A
/// shifted field or a dropped label is the difference between connecting and
/// giving up, so it compares through the shared `BoundedGolden` rather than at
/// the framework default of 0.01.
const double connectGoldenTolerance = 0.0001;

void main() {
  setUpAll(loadReevTestFonts);
  setUpAll(() => useBoundedGolden('test/connect_screen_test.dart',
      tolerance: connectGoldenTolerance));

  Future<List<HubConnection>> mount(WidgetTester t, String lang,
      {double w = 390, double h = 844, double scale = 1, HubConnection? initial}) async {
    t.view.physicalSize = Size(w * 3, h * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final got = <HubConnection>[];
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: Locale(lang),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      builder: (c, child) => MediaQuery(
          data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale), disableAnimations: true),
          child: child!),
      home: Scaffold(
          body: ConnectScreen(clientId: 'app-1', initial: initial, onConnect: got.add)),
    ));
    await t.pump();
    return got;
  }

  Future<void> fill(WidgetTester t, {String url = '', String token = '', String origin = ''}) async {
    await t.enterText(find.byKey(const ValueKey('connect.url')), url);
    await t.enterText(find.byKey(const ValueKey('connect.token')), token);
    await t.enterText(find.byKey(const ValueKey('connect.origin')), origin);
    await t.tap(find.byKey(const ValueKey('connect.submit')));
    await t.pump();
  }

  String err(WidgetTester t) => t.widget<Text>(find.byKey(const ValueKey('connect.error'))).data!;

  testWidgets('empty url, bad scheme, missing token, relay link', (t) async {
    final got = await mount(t, 'en');
    await fill(t);
    expect(err(t), _en.connectErrEmpty);
    await fill(t, url: 'ftp://host/x', token: 'x');
    expect(err(t), _en.connectErrScheme);
    await fill(t, url: 'wss://host:1', token: '');
    expect(err(t), _en.connectErrToken);
    await fill(t, url: 'https://relay.example/remote/v4?sid=abc', token: 'x');
    expect(err(t), _en.connectRelayUnsupported);
    expect(got, isEmpty);
  });

  testWidgets('valid input maps http to ws and passes token, clientId, origin', (t) async {
    final got = await mount(t, 'en');
    await fill(t, url: 'http://10.0.0.5:8080/ws', token: ' tok ', origin: 'https://o.example');
    expect(got, hasLength(1));
    expect(got.single.uri.toString(), 'ws://10.0.0.5:8080/ws');
    expect(got.single.token, 'tok');
    expect(got.single.clientId, 'app-1');
    expect(got.single.origin, 'https://o.example');
  });

  testWidgets('blank origin becomes null', (t) async {
    final got = await mount(t, 'en');
    await fill(t, url: 'wss://h', token: 't');
    expect(got.single.origin, isNull);
  });

  for (final (w, h) in [(390.0, 844.0), (412.0, 915.0), (430.0, 932.0)]) {
    for (final l in ['ar', 'en']) {
      testWidgets('no overflow $l ${w}x$h, 1.0 and 2.0 text scale, with error', (t) async {
        await mount(t, l, w: w, h: h, scale: 2);
        await fill(t, url: 'https://r.example/remote/v4?sid=1', token: 'x');
        expect(t.takeException(), isNull);
        await mount(t, l, w: w, h: h);
        await fill(t, url: 'https://r.example/remote/v4?sid=1', token: 'x');
        expect(t.takeException(), isNull);
        if (w == 390) {
          // The master is named for a language; this is the assertion that
          // makes the name true. Without it the frame proves the locale was
          // set and nothing about where the copy came from.
          if (l == 'ar') {
            expectArabicRender(t,
                subject: find.byType(ConnectScreen),
                text: lookupReevL10n(const Locale('ar')).connectTitle);
          }
          await expectLater(find.byType(ConnectScreen), matchesGoldenFile('goldens/connect_$l.png'));
        }
      });
    }
  }

  group('persistence', () {
    test('clientId is generated once and stable', () {
      final kv = MemoryKvStore();
      final a = ConnectionRepository(kv).clientId();
      expect(a, startsWith('app-'));
      expect(ConnectionRepository(kv).clientId(), a);
    });

    test('save/load roundtrip, clear, corrupt value ignored', () {
      final kv = MemoryKvStore();
      final r = ConnectionRepository(kv);
      expect(r.load(), isNull);
      r.save(HubConnection(uri: Uri.parse('wss://h/ws'), token: 't', clientId: 'x', origin: 'https://o'));
      final c = r.load()!;
      expect(c.uri.toString(), 'wss://h/ws');
      expect(c.token, 't');
      expect(c.origin, 'https://o');
      expect(c.clientId, r.clientId());
      r.clear();
      expect(r.load(), isNull);
      kv.setItem(ConnectionRepository.key, '{oops');
      expect(r.load(), isNull);
    });

    test('FileKvStore persists across opens and survives a corrupt file', () async {
      final dir = Directory.systemTemp.createTempSync('kv');
      addTearDown(() => dir.deleteSync(recursive: true));
      final f = File('${dir.path}/kv.json');
      final a = await FileKvStore.open(f);
      a.setItem('k', 'v');
      a.setItem('k2', 'w');
      a.removeItem('k2');
      await a.flushed;
      final b = await FileKvStore.open(f);
      expect(b.getItem('k'), 'v');
      expect(b.getItem('k2'), isNull);
      await f.writeAsString('not json');
      final c = await FileKvStore.open(f);
      expect(c.keys(), isEmpty);
    });
  });
}
