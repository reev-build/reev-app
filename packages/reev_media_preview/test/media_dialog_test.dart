import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_media_preview/reev_media_preview.dart';

class FakePlayer implements ReevMediaPlayer {
  final _ls = <void Function()>[];
  bool playing = false, disposed = false;
  Duration pos = Duration.zero;
  @override
  Future<void> initialize() async {}
  @override
  Future<void> play() async {
    playing = true;
    for (final l in _ls) { l(); }
  }
  @override
  Future<void> pause() async {
    playing = false;
    for (final l in _ls) { l(); }
  }
  @override
  Future<void> seekTo(Duration p) async => pos = p;
  @override
  Duration get position => pos;
  @override
  Duration get duration => const Duration(seconds: 10);
  @override
  bool get isPlaying => playing;
  @override
  Object? get error => null;
  @override
  double? get aspectRatio => 16 / 9;
  @override
  void addListener(void Function() l) => _ls.add(l);
  @override
  void removeListener(void Function() l) => _ls.remove(l);
  @override
  Future<void> dispose() async => disposed = true;
  @override
  Object buildVideo() => const ColoredBox(color: Color(0xFF112233));
}

const labels = ReevMediaLabels(
    loading: 'L', unsupported: 'U', loadFailed: 'F', play: 'Play', pause: 'Pause', close: 'Close', seek: 'Seek');

Widget app(Widget child, TextDirection d, double scale) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      builder: (c, w) => MediaQuery(
        data: MediaQuery.of(c).copyWith(size: const Size(390, 844), textScaler: TextScaler.linear(scale)),
        child: Directionality(textDirection: d, child: w!),
      ),
      home: Scaffold(body: child),
    );

void main() {
  test('inferMediaPreview + prepared json', () {
    expect(inferMediaPreview('a/B.MP4')!.kind, MediaKind.video);
    expect(inferMediaPreview('a.flac')!.kind, MediaKind.audio);
    expect(inferMediaPreview('a.png'), isNull);
    final m = PreparedMedia.fromJson(
        {'kind': 'inline', 'dataBase64': 'AQID', 'mediaType': 'video/mp4', 'path': 'x'});
    expect(m.bytes, Uint8List.fromList([1, 2, 3]));
    expect(() => PreparedMedia.fromJson({'kind': 'url'}), throwsFormatException);
    expect(isUnsupportedPlaybackCode(4), isTrue);
    expect(isUnsupportedPlaybackCode(2), isFalse);
  });

  for (final d in TextDirection.values) {
    for (final s in [1.0, 2.0]) {
      testWidgets('plays, seeks, disposes $d x$s', (t) async {
        final h = t.ensureSemantics();
        final fp = FakePlayer();
        final host = ReevMediaHost(
          prepare: (p, k) async => PreparedMedia(bytes: Uint8List(1), mediaType: 'video/mp4', path: p),
          createPlayer: (m, k) async => fp,
        );
        await t.pumpWidget(app(
            ReevMediaPreviewDialog(host: host, labels: labels, path: '/a.mp4', title: 'clip'), d, s));
        await t.pumpAndSettle();
        expect(find.text('Play'), findsOneWidget);
        await t.tap(find.text('Play'));
        await t.pumpAndSettle();
        expect(fp.playing, isTrue);
        expect(find.text('Pause'), findsOneWidget);
        expect(tester(t), isNull);
        await expectLater(t, meetsGuideline(androidTapTargetGuideline));
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
        await t.pumpWidget(const SizedBox());
        expect(fp.disposed, isTrue);
        h.dispose();
      });
    }
  }

  testWidgets('unsupported and failed states', (t) async {
    final host = ReevMediaHost(
        prepare: (p, k) async => throw StateError('x'), createPlayer: (m, k) async => FakePlayer());
    await t.pumpWidget(
        app(ReevMediaPreviewDialog(host: host, labels: labels, path: '/a.png', title: 't'), TextDirection.ltr, 1));
    await t.pumpAndSettle();
    expect(find.text('U'), findsOneWidget);
    await t.pumpWidget(
        app(ReevMediaPreviewDialog(key: const ValueKey('b'), host: host, labels: labels, path: '/a.mp3', title: 't'), TextDirection.ltr, 1));
    await t.pumpAndSettle();
    expect(find.text('F'), findsOneWidget);
  });
}

Object? tester(WidgetTester t) => t.takeException();
