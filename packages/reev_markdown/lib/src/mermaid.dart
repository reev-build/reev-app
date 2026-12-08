import 'dart:async';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'engine.dart' show fnv1a;
import 'mermaid_budget.dart';
import 'theme.dart';

/// Result of one render: a PNG snapshot (rasterised inside the worker; avoids
/// flutter_svg's missing `foreignObject` support) and optional SVG source.
class MermaidOutput {
  const MermaidOutput({required this.png, this.svg, this.width, this.height});
  final Uint8List png;
  final String? svg;
  final double? width, height;
  int get bytes => png.length + (svg?.length ?? 0);
}

class MermaidRenderException implements Exception {
  MermaidRenderException(this.message);
  final String message;
  @override
  String toString() => 'MermaidRenderException: $message';
}

/// Worker contract. The production implementation is a single hidden
/// WebView with bundled mermaid.js (see mermaid_webview.dart); tests use a fake.
abstract class MermaidWorker {
  /// `themeVariables` are plain `#rrggbb` strings resolved in Dart.
  Future<MermaidOutput> render(
    String code, {
    required Map<String, String> themeVariables,
  });
  Future<void> dispose();
}

/// Serial queue (one render at a time), LRU cache by (hash(code), theme) with
/// a byte cap, per-render timeout, budget gate, idle-destroy of the worker.
class MermaidService {
  MermaidService({
    required this.workerFactory,
    this.timeout = const Duration(seconds: 5),
    this.maxCacheBytes = 5 * 1024 * 1024,
    this.idleDispose = const Duration(seconds: 60),
  });

  final MermaidWorker Function() workerFactory;
  final Duration timeout, idleDispose;
  final int maxCacheBytes;

  /// Set from AppLifecycleState: budget skips while backgrounded.
  bool appVisible = true;

  MermaidWorker? _worker;
  Timer? _idle;
  final _cache = <String, MermaidOutput>{};
  int _cacheBytes = 0;
  Future<void> _tail = Future.value();
  int renders = 0, cacheHits = 0, workersCreated = 0;

  static Map<String, String> themeVars(MdTheme t) {
    String hex(Color c) =>
        '#${(c.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0')}';
    return {
      'primaryColor': hex(t.codeHeaderBg),
      'primaryTextColor': hex(t.text),
      'primaryBorderColor': hex(t.border),
      'lineColor': hex(t.muted),
      'secondaryColor': hex(t.codeBg),
      'tertiaryColor': hex(t.codeBg),
      'background': hex(t.codeBg),
      'textColor': hex(t.text),
    };
  }

  String _key(String code, Map<String, String> vars) =>
      '${fnv1a(code)}:${code.length}:${fnv1a(vars.entries.map((e) => '${e.key}=${e.value}').join(';'))}';

  MermaidDecision decide(String code) =>
      resolveMermaidDecision(code, appVisible: appVisible);

  MermaidOutput? cached(String code, Map<String, String> vars) {
    final k = _key(code, vars);
    final v = _cache.remove(k);
    if (v != null) _cache[k] = v;
    return v;
  }

  /// Renders (queued). Throws [MermaidRenderException] on skip-by-budget
  /// unless [force] (the "render anyway" button), failure or timeout.
  Future<MermaidOutput> render(
    String code,
    Map<String, String> vars, {
    bool force = false,
  }) {
    final hit = cached(code, vars);
    if (hit != null) {
      cacheHits++;
      return Future.value(hit);
    }
    if (!force) {
      final d = decide(code);
      if (!d.shouldRender)
        return Future.error(MermaidRenderException('budget:${d.reason!.name}'));
    }
    final done = Completer<MermaidOutput>();
    _tail = _tail.then((_) async {
      // re-check cache: an earlier queued job may have rendered the same source
      final again = cached(code, vars);
      if (again != null) {
        cacheHits++;
        done.complete(again);
        return;
      }
      _idle?.cancel();
      try {
        _worker ??= () {
          workersCreated++;
          return workerFactory();
        }();
        renders++;
        final out = await _worker!
            .render(code, themeVariables: vars)
            .timeout(timeout);
        _put(_key(code, vars), out);
        done.complete(out);
      } on TimeoutException {
        // a hung worker is unsafe to reuse: destroy it
        await _destroyWorker();
        done.completeError(MermaidRenderException('timeout'));
      } catch (e) {
        done.completeError(
          e is MermaidRenderException ? e : MermaidRenderException('$e'),
        );
      } finally {
        _idle = Timer(idleDispose, _destroyWorker);
      }
    });
    return done.future;
  }

  void _put(String k, MermaidOutput o) {
    _cache[k] = o;
    _cacheBytes += o.bytes;
    while (_cacheBytes > maxCacheBytes && _cache.length > 1) {
      final first = _cache.keys.first;
      _cacheBytes -= _cache.remove(first)!.bytes;
    }
  }

  int get cacheBytes => _cacheBytes;
  int get cacheEntries => _cache.length;

  Future<void> _destroyWorker() async {
    final w = _worker;
    _worker = null;
    await w?.dispose();
  }

  Future<void> dispose() async {
    _idle?.cancel();
    await _destroyWorker();
  }
}

/// Inline diagram: loading -> image (tap = full-screen pan/zoom) -> or source
/// fallback with note (+ "render anyway" for budget skips).
class MermaidBlock extends StatefulWidget {
  const MermaidBlock({
    super.key,
    required this.code,
    required this.service,
    required this.theme,
    required this.fallback,
    this.labels = const MdLabels(),
  });
  final MdLabels labels;
  final String code;
  final MermaidService service;
  final MdTheme theme;

  /// Builds the plain code block shown on skip/failure.
  final Widget Function() fallback;

  @override
  State<MermaidBlock> createState() => _MermaidBlockState();
}

enum _St { loading, done, skipped, failed }

class _MermaidBlockState extends State<MermaidBlock> {
  _St _st = _St.loading;
  MermaidOutput? _out;
  String _note = '';
  bool _force = false;

  @override
  void initState() {
    super.initState();
    _start();
  }

  @override
  void didUpdateWidget(MermaidBlock old) {
    super.didUpdateWidget(old);
    if (old.code != widget.code) _start();
  }

  void _start() {
    final vars = MermaidService.themeVars(widget.theme);
    final hit = widget.service.cached(widget.code, vars);
    if (hit != null) {
      _st = _St.done;
      _out = hit;
      return;
    }
    _st = _St.loading;
    final code = widget.code;
    widget.service
        .render(code, vars, force: _force)
        .then((o) {
          if (!mounted || code != widget.code) return;
          setState(() {
            _st = _St.done;
            _out = o;
          });
        })
        .catchError((Object e) {
          if (!mounted || code != widget.code) return;
          final msg = e is MermaidRenderException ? e.message : '$e';
          setState(() {
            _st = msg.startsWith('budget:') ? _St.skipped : _St.failed;
            _note = msg;
          });
        });
  }

  @override
  Widget build(BuildContext context) {
    final t = widget.theme;
    switch (_st) {
      case _St.loading:
        return Container(
          key: const ValueKey('mermaid-loading'),
          height: 120,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: t.codeBg,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: t.border),
          ),
          child: Semantics(
            label: '${widget.labels.diagram}...',
            liveRegion: true,
            child: SizedBox(
              width: 20,
              height: 20,
              // reduced motion (a11y G3): static glyph instead of a spinner
              child: MediaQuery.disableAnimationsOf(context)
                  ? Icon(Icons.hourglass_empty, size: 18, color: t.muted)
                  : const CircularProgressIndicator(strokeWidth: 2),
            ),
          ),
        );
      case _St.done:
        final o = _out!;
        void open() => Navigator.of(context).push(
          ReevPageSlideRoute<void>(
            builder: (_) => Scaffold(
              appBar: AppBar(title: Text(widget.labels.diagram)),
              body: InteractiveViewer(
                minScale: 0.5,
                maxScale: 8,
                child: Center(child: Image.memory(o.png)),
              ),
            ),
          ),
        );
        // The reference puts the preview control in the code block's header
        // action row, next to wrap and copy
        // (packages/ui/src/components/ai-elements/code-block.tsx:212, defined
        // at :438-448 with a Maximize2Icon and the label
        // codeBlock.mermaid.openPreview). A mermaid fence here replaces the
        // code block entirely, so the diagram carries its own header strip and
        // the control sits where the reference's does: the right of that strip.
        // It opens the same full-screen route the tap opens.
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Container(
              color: t.codeHeaderBg,
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      widget.labels.diagram,
                      key: const ValueKey('mermaid-header'),
                      style: t.mono.copyWith(color: t.muted, fontSize: 12),
                    ),
                  ),
                  IconButton(
                    key: const ValueKey('mermaid-preview'),
                    iconSize: 18,
                    tooltip: widget.labels.openDiagram,
                    icon: Icon(Icons.open_in_full, color: t.muted),
                    onPressed: open,
                  ),
                ],
              ),
            ),
            Semantics(
              button: true,
              excludeSemantics: true,
              label: '${widget.labels.diagram}. ${widget.labels.openDiagram}',
              onTap: open,
              child: GestureDetector(
                key: const ValueKey('mermaid-image'),
                onTap: open,
                child: Container(
                  padding: const EdgeInsets.all(8),
                  decoration: BoxDecoration(
                    color: t.codeBg,
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(color: t.border),
                  ),
                  child: Directionality(
                    textDirection: TextDirection.ltr,
                    child: Image.memory(o.png, fit: BoxFit.contain),
                  ),
                ),
              ),
            ),
          ],
        );
      case _St.skipped:
      case _St.failed:
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            widget.fallback(),
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      _st == _St.skipped
                          ? 'Diagram not rendered automatically (${_note.substring(7)}).'
                          : 'Diagram could not be rendered ($_note).',
                      key: const ValueKey('mermaid-note'),
                      style: t.body.copyWith(color: t.muted, fontSize: 12),
                    ),
                  ),
                  if (_st == _St.skipped)
                    TextButton(
                      key: const ValueKey('mermaid-force'),
                      onPressed: () {
                        _force = true;
                        setState(_start);
                      },
                      child: const Text('Render anyway'),
                    ),
                ],
              ),
            ),
          ],
        );
    }
  }
}
