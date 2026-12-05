import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'file_link.dart';
import 'theme.dart';

/// Port of packages/shared/src/markdown-artifact-images.ts.
const artifactRenderPrefix = '/__zcode_artifact_image__/';
final _fence = RegExp(r'^( {0,3})(`{3,}|~{3,})(.*)$');
final _artifactImage = RegExp(
  r'''!\[[^\]\n]*\]\(\s*(?:<)?(zcode-artifact://[^\s)>]+)(?:>)?(?:\s+(?:"[^"]*"|'[^']*'|\([^)]*\)))?\s*\)''',
);

String _mapOutsideFences(String md, String Function(String) f) {
  String? marker;
  var len = 0;
  return md
      .split('\n')
      .map((line) {
        final m = _fence.firstMatch(line);
        if (m != null && m.group(2) != null) {
          final run = m.group(2)!;
          final mk = run[0];
          final suffix = m.group(3) ?? '';
          if (marker == mk && run.length >= len && suffix.trim().isEmpty) {
            marker = null;
            len = 0;
          } else if (marker == null && (mk == '~' || !suffix.contains('`'))) {
            marker = mk;
            len = run.length;
          }
          return line;
        }
        return marker != null ? line : f(line);
      })
      .join('\n');
}

List<String> extractArtifactImageRefs(String md) {
  final refs = <String>{};
  _mapOutsideFences(md, (line) {
    for (final m in _artifactImage.allMatches(line)) {
      if (m.group(1) != null) refs.add(m.group(1)!);
    }
    return line;
  });
  return refs.toList();
}

String rewriteArtifactImageSources(String md) {
  if (!md.contains('zcode-artifact://')) return md;
  return _mapOutsideFences(
    md,
    (line) => line.replaceAllMapped(_artifactImage, (m) {
      final ref = m.group(1)!;
      return m
          .group(0)!
          .replaceFirst(
            ref,
            '$artifactRenderPrefix${Uri.encodeComponent(ref)}',
          );
    }),
  );
}

String? decodeArtifactImageSource(String src) {
  if (!src.startsWith(artifactRenderPrefix)) return null;
  try {
    final ref = Uri.decodeComponent(src.substring(artifactRenderPrefix.length));
    return ref.startsWith('zcode-artifact://') ? ref : null;
  } catch (_) {
    return null;
  }
}

final _imageExt = RegExp(
  r'\.(png|jpe?g|gif|webp|bmp|svg|avif|heic)$',
  caseSensitive: false,
);
bool isImagePreviewPath(String p) => _imageExt.hasMatch(p);

/// Host services for images. The server bearer token never reaches here:
/// the host performs the authenticated read and returns bytes.
class MdImageResolver {
  const MdImageResolver({
    this.readArtifact,
    this.readLocalImage,
    this.sessionId,
    this.maxBytes = 20 * 1024 * 1024,
  });
  final String? sessionId;
  final Future<Uint8List> Function(String sessionId, String ref)? readArtifact;
  final Future<Uint8List> Function(String path)? readLocalImage;
  final int maxBytes;
}

/// Image for http(s) URL / workspace file / artifact ref. Never fetches
/// `file://` directly. Decodes with cacheWidth to bound memory.
class MarkdownImageView extends StatefulWidget {
  const MarkdownImageView({
    super.key,
    required this.src,
    required this.alt,
    required this.ctx,
    required this.theme,
  });
  final String src, alt;
  final MdContext ctx;
  final MdTheme theme;

  @override
  State<MarkdownImageView> createState() => _MarkdownImageViewState();
}

class _MarkdownImageViewState extends State<MarkdownImageView> {
  Future<Uint8List>? _future;
  String? _httpUrl;
  bool _blocked = false;

  @override
  void initState() {
    super.initState();
    _resolve();
  }

  @override
  void didUpdateWidget(MarkdownImageView old) {
    super.didUpdateWidget(old);
    if (old.src != widget.src) _resolve();
  }

  void _resolve() {
    _future = null;
    _httpUrl = null;
    _blocked = false;
    final src = widget.src;
    final r = widget.ctx.images;
    final ref = decodeArtifactImageSource(src);
    if (ref != null) {
      if (r?.sessionId == null || r?.readArtifact == null) {
        _blocked = true;
      } else {
        _future = r!.readArtifact!(r.sessionId!, ref);
      }
      return;
    }
    if (RegExp(r'^https?://', caseSensitive: false).hasMatch(src)) {
      _httpUrl = src;
      return;
    }
    final link = resolveFileLink(
      widget.ctx.workspacePath,
      src,
      homePath: widget.ctx.homePath,
    );
    if (link != null &&
        isImagePreviewPath(link.path) &&
        r?.readLocalImage != null) {
      _future = r!.readLocalImage!(link.path);
      return;
    }
    _blocked = true; // data:, file:, javascript:, out-of-workspace...
  }

  Widget _placeholder(String text, {bool error = false}) => Semantics(
    liveRegion: error, // a11y A5: failures are announced once
    child: Container(
      key: ValueKey(error ? 'image-error' : 'image-loading'),
      padding: const EdgeInsets.all(8),
      decoration: BoxDecoration(
        border: Border.all(color: widget.theme.border),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Text(
        text,
        style: widget.theme.body.copyWith(
          color: widget.theme.muted,
          fontSize: 12,
        ),
      ),
    ),
  );

  Widget _img(ImageProvider p) {
    final L = widget.ctx.labels;
    final name = widget.alt.isEmpty ? L.image : widget.alt;
    return Semantics(
      button: true,
      excludeSemantics: true,
      label: '$name. ${L.openImage}',
      onTap: () => _open(p),
      child: GestureDetector(
        onTap: () => _open(p),
        child: ConstrainedBox(
          constraints: const BoxConstraints(
            maxHeight: 360,
            maxWidth: 480,
            minHeight: 44,
            minWidth: 44,
          ),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(8),
            child: Image(image: p, fit: BoxFit.contain),
          ),
        ),
      ),
    );
  }

  void _open(ImageProvider p) => Navigator.of(context).push(
    ReevPageSlideRoute<void>(
      builder: (_) => Scaffold(
        appBar: AppBar(
          title: Text(
            widget.alt.isEmpty ? widget.ctx.labels.image : widget.alt,
            overflow: TextOverflow.ellipsis,
          ),
        ),
        body: InteractiveViewer(
          minScale: 0.5,
          maxScale: 8,
          child: Center(child: Image(image: p)),
        ),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final label = widget.alt.isEmpty ? 'image' : widget.alt;
    if (_blocked) return _placeholder('[$label]', error: true);
    if (_httpUrl != null) {
      return _img(ResizeImage(NetworkImage(_httpUrl!), width: 960));
    }
    return FutureBuilder<Uint8List>(
      future: _future,
      builder: (c, s) {
        if (s.hasError)
          return _placeholder('[$label] (failed to load)', error: true);
        if (!s.hasData) return _placeholder('[$label] ...');
        if (s.data!.length > (widget.ctx.images?.maxBytes ?? 1 << 30))
          return _placeholder('[$label] (too large)', error: true);
        return _img(ResizeImage(MemoryImage(s.data!), width: 960));
      },
    );
  }
}
