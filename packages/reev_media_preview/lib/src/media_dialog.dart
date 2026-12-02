import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'media_host.dart';

Future<void> showReevMediaPreview({
  required BuildContext context,
  required ReevMediaHost host,
  required ReevMediaLabels labels,
  required String path,
  required String title,
}) =>
    showReevDialog<void>(
      context: context,
      builder: (_) => ReevMediaPreviewDialog(host: host, labels: labels, path: path, title: title),
    );

class ReevMediaPreviewDialog extends StatefulWidget {
  const ReevMediaPreviewDialog(
      {super.key, required this.host, required this.labels, required this.path, required this.title});
  final ReevMediaHost host;
  final ReevMediaLabels labels;
  final String path, title;

  @override
  State<ReevMediaPreviewDialog> createState() => _State();
}

class _State extends State<ReevMediaPreviewDialog> {
  ReevMediaPlayer? _player;
  String? _error;
  bool _disposed = false;
  late final MediaKind? _kind = inferMediaPreview(widget.path)?.kind;

  @override
  void initState() {
    super.initState();
    if (_kind == null) {
      _error = widget.labels.unsupported;
    } else {
      _load();
    }
  }

  Future<void> _load() async {
    ReevMediaPlayer? p;
    try {
      final media = await widget.host.prepare(widget.path, _kind!);
      p = await widget.host.createPlayer(media, _kind);
      await p.initialize();
      if (_disposed) {
        await p.dispose();
        return;
      }
      p.addListener(_tick);
      setState(() => _player = p);
    } catch (_) {
      await p?.dispose();
      if (!_disposed && mounted) setState(() => _error = widget.labels.loadFailed);
    }
  }

  void _tick() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    _disposed = true;
    final p = _player;
    if (p != null) {
      p.removeListener(_tick);
      p.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final p = _player;
    final Widget body;
    if (_error != null) {
      body = Padding(
        padding: const EdgeInsetsDirectional.symmetric(vertical: ReevSpacing.s4),
        child: Text(_error!, textAlign: TextAlign.center),
      );
    } else if (p == null) {
      body = Padding(
        padding: const EdgeInsetsDirectional.symmetric(vertical: ReevSpacing.s4),
        child: Center(child: Text(widget.labels.loading)),
      );
    } else {
      final err = p.error;
      body = err != null
          ? Text(widget.labels.loadFailed, textAlign: TextAlign.center)
          : _Controls(player: p, kind: _kind!, labels: widget.labels, fg: colors.foreground);
    }
    return ReevDialog(
      semanticLabel: widget.title,
      title: Text(widget.title, maxLines: 2, overflow: TextOverflow.ellipsis),
      content: body,
      actions: [
        ReevButton(
          label: widget.labels.close,
          variant: ReevButtonVariant.ghost,
          onPressed: () => Navigator.of(context).pop(),
        ),
      ],
    );
  }
}

class _Controls extends StatelessWidget {
  const _Controls({required this.player, required this.kind, required this.labels, required this.fg});
  final ReevMediaPlayer player;
  final MediaKind kind;
  final ReevMediaLabels labels;
  final Color fg;

  @override
  Widget build(BuildContext context) {
    final dur = player.duration.inMilliseconds;
    final pos = player.position.inMilliseconds.clamp(0, dur == 0 ? 1 : dur);
    return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (kind == MediaKind.video && player.aspectRatio != null)
        AspectRatio(aspectRatio: player.aspectRatio!, child: player.buildVideo() as Widget),
      const SizedBox(height: ReevSpacing.s2),
      Row(children: [
        ReevButton(
          label: player.isPlaying ? labels.pause : labels.play,
          variant: ReevButtonVariant.ghost,
          onPressed: () => player.isPlaying ? player.pause() : player.play(),
        ),
        Expanded(
          child: Semantics(
            label: labels.seek,
            child: Slider(
              value: pos.toDouble(),
              max: dur == 0 ? 1 : dur.toDouble(),
              onChanged: dur == 0 ? null : (v) => player.seekTo(Duration(milliseconds: v.round())),
            ),
          ),
        ),
      ]),
    ]);
  }
}
