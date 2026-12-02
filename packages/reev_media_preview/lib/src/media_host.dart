import 'dart:convert';
import 'dart:typed_data';

enum MediaKind { video, audio }

/// Port of the shared MEDIA_PREVIEW_FORMATS table (hub `media-preview` channel).
const _formats = <String, (MediaKind, String)>{
  '.mp4': (MediaKind.video, 'video/mp4'),
  '.mov': (MediaKind.video, 'video/quicktime'),
  '.webm': (MediaKind.video, 'video/webm'),
  '.m4v': (MediaKind.video, 'video/x-m4v'),
  '.mp3': (MediaKind.audio, 'audio/mpeg'),
  '.wav': (MediaKind.audio, 'audio/wav'),
  '.m4a': (MediaKind.audio, 'audio/mp4'),
  '.ogg': (MediaKind.audio, 'audio/ogg'),
  '.opus': (MediaKind.audio, 'audio/opus'),
  '.flac': (MediaKind.audio, 'audio/flac'),
  '.weba': (MediaKind.audio, 'audio/webm'),
};

/// Null when the path is not a previewable media file.
({MediaKind kind, String mediaType})? inferMediaPreview(String path) {
  final p = path.replaceAll('\\', '/').toLowerCase();
  for (final e in _formats.entries) {
    if (p.endsWith(e.key)) return (kind: e.value.$1, mediaType: e.value.$2);
  }
  return null;
}

/// Result of `media-preview/prepare` (inline branch; the hub has no local-url branch).
class PreparedMedia {
  PreparedMedia({required this.bytes, required this.mediaType, required this.path});

  factory PreparedMedia.fromJson(Map<String, dynamic> j) {
    if (j['kind'] != 'inline' || j['dataBase64'] is! String) {
      throw const FormatException('media preview: unsupported preparation');
    }
    return PreparedMedia(
      bytes: base64Decode(j['dataBase64'] as String),
      mediaType: (j['mediaType'] as String?) ?? 'application/octet-stream',
      path: (j['path'] as String?) ?? '',
    );
  }
  final Uint8List bytes;
  final String mediaType;
  final String path;
}

/// Playback surface the app supplies (video_player adapter lives in the app).
abstract class ReevMediaPlayer {
  Future<void> initialize();
  Future<void> play();
  Future<void> pause();
  Future<void> seekTo(Duration position);
  Duration get position;
  Duration get duration;
  bool get isPlaying;
  Object? get error;

  /// Null for audio.
  double? get aspectRatio;

  /// Rebuilds listeners when position/state change.
  void addListener(void Function() l);
  void removeListener(void Function() l);
  Future<void> dispose();

  /// The picture (video only).
  Object buildVideo();
}

/// Host services: authenticated prepare + player creation from bytes.
class ReevMediaHost {
  const ReevMediaHost({required this.prepare, required this.createPlayer});
  final Future<PreparedMedia> Function(String path, MediaKind kind) prepare;
  final Future<ReevMediaPlayer> Function(PreparedMedia media, MediaKind kind) createPlayer;
}

/// Caller-fed strings (no English defaults).
class ReevMediaLabels {
  const ReevMediaLabels({
    required this.loading,
    required this.unsupported,
    required this.loadFailed,
    required this.play,
    required this.pause,
    required this.close,
    required this.seek,
  });
  final String loading, unsupported, loadFailed, play, pause, close, seek;
}

/// Mirrors resolveMediaPlaybackErrorMessageId: codes 3/4 mean unsupported media.
bool isUnsupportedPlaybackCode(int? code) => code == 3 || code == 4;
