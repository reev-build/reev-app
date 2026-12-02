import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show showDialog;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path_provider/path_provider.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_media_preview/reev_media_preview.dart';
import 'package:video_player/video_player.dart';

import '../l10n/app_localization.dart';
import 'host_services.dart';

/// Hub prepare: `host/media-preview/prepare {path, expectedKind}` returns the
/// inline base64 branch only (<= 8 MiB); the hub has no local-url branch.
const mediaPrepareMethod = 'host/media-preview/prepare';

Future<PreparedMedia> prepareMedia(
    HostRpc rpc, String path, MediaKind kind) async {
  final res = await rpc(mediaPrepareMethod, {
    'path': path,
    'expectedKind': kind.name,
  });
  if (res is! Map) throw const FormatException('media preview: bad response');
  return PreparedMedia.fromJson(Map<String, dynamic>.from(res));
}

/// [ReevMediaPlayer] over video_player, playing from a temp file the app
/// writes (the hub only returns bytes). The file is deleted on dispose.
class VideoPlayerAdapter implements ReevMediaPlayer {
  VideoPlayerAdapter(this._c, this._file);
  final VideoPlayerController _c;
  final File _file;

  @override
  Future<void> initialize() => _c.initialize();
  @override
  Future<void> play() => _c.play();
  @override
  Future<void> pause() => _c.pause();
  @override
  Future<void> seekTo(Duration position) => _c.seekTo(position);
  @override
  Duration get position => _c.value.position;
  @override
  Duration get duration => _c.value.duration;
  @override
  bool get isPlaying => _c.value.isPlaying;
  @override
  Object? get error => _c.value.hasError ? _c.value.errorDescription : null;
  @override
  double? get aspectRatio => _c.value.isInitialized ? _c.value.aspectRatio : null;
  @override
  void addListener(void Function() l) => _c.addListener(l);
  @override
  void removeListener(void Function() l) => _c.removeListener(l);
  @override
  Future<void> dispose() async {
    await _c.dispose();
    try {
      if (_file.existsSync()) _file.deleteSync();
    } catch (_) {}
  }

  @override
  Object buildVideo() => VideoPlayer(_c);
}

String _extOf(PreparedMedia m) {
  final i = m.path.lastIndexOf('.');
  return i < 0 ? '.bin' : m.path.substring(i).toLowerCase();
}

/// Writes [media] to a fresh temp file and builds the adapter. [dir] and
/// [controllerFor] are injectable for tests.
Future<ReevMediaPlayer> createMediaPlayer(
  PreparedMedia media,
  MediaKind kind, {
  Directory? dir,
  VideoPlayerController Function(File f)? controllerFor,
}) async {
  final base = dir ?? Directory('${(await getTemporaryDirectory()).path}/reev_media');
  base.createSync(recursive: true);
  final f = File('${base.path}/${DateTime.now().microsecondsSinceEpoch}${_extOf(media)}');
  await f.writeAsBytes(Uint8List.fromList(media.bytes), flush: true);
  final c = (controllerFor ?? VideoPlayerController.file)(f);
  return VideoPlayerAdapter(c, f);
}

ReevMediaHost mediaHost(HostRpc rpc) => ReevMediaHost(
      prepare: (p, k) => prepareMedia(rpc, p, k),
      createPlayer: (m, k) => createMediaPlayer(m, k),
    );

ReevMediaLabels mediaLabels(ReevL10n r) => ReevMediaLabels(
      loading: r.codeViewerLoadingMedia,
      unsupported: r.codeViewerMediaUnsupported,
      loadFailed: r.codeViewerMediaLoadFailed,
      play: r.mediaPreviewPlay,
      pause: r.mediaPreviewPause,
      close: r.commonClose,
      seek: r.mediaPreviewSeek,
    );

/// Opens the dialog; false when [path] is not previewable media or no hub rpc.
Future<bool> openMediaPreview(
    BuildContext context, WidgetRef ref, String path, String title) async {
  if (inferMediaPreview(path) == null) return false;
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return false;
  await showDialog<void>(
    context: context,
    builder: (_) => ReevMediaPreviewDialog(
      host: mediaHost(rpc),
      labels: mediaLabels(context.r),
      path: path,
      title: title,
    ),
  );
  return true;
}
