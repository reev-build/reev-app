import 'package:reev_git/reev_git.dart' show GitStrings;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_code/reev_code.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_screens/reev_screens.dart';

import '../l10n/app_localization.dart';
import 'code_theme.dart';
import 'app_state.dart';
import 'files_ops.dart';
import 'host_services.dart';
import 'side_pane_drawer.dart';

/// One file's source, as a side-pane tab (the original PreviewPane's code
/// viewer).
///
/// Read-only on purpose: the app already has one editor with revision-checked
/// saves, in the Files tab, and a second write path with its own conflict
/// rules would be a second place for a save to be wrong. What this adds is
/// what the tree's viewer cannot do: read a large file windowed, find inside
/// it, and cross to the same file's diff.
class CodePane extends ConsumerStatefulWidget {
  const CodePane({
    super.key,
    required this.path,
    this.onViewDiff,
    this.onOpenBlame,
    this.rpc,
  });

  /// Absolute path of the file.
  final String path;

  /// Opens the same file's diff tab. Null hides the action rather than
  /// showing a button that does nothing.
  final VoidCallback? onViewDiff;

  /// Opens the same file's blame. Null hides the action rather than showing a
  /// button that does nothing.
  final VoidCallback? onOpenBlame;

  /// Test seam: a host with no transport passes a stub. Null falls back to
  /// the live host RPC.
  final HostRpc? rpc;

  @override
  ConsumerState<CodePane> createState() => _CodePaneState();
}

class _CodePaneState extends ConsumerState<CodePane> {
  /// Appearance > Code size, and the line box it implies. The line box keeps the
  /// 20 px it has always had: that is the reference's own row pitch too, which
  /// passes only the font size and leaves the diff library's
  /// `--diffs-line-height` at its 20 px default. It only grows once the setting
  /// makes the glyph bigger than 20 px, so a descender never clips and the jump
  /// target stays exact.
  double get _lineHeight {
    final needed = ref.read(codeFontSizeProvider) * 1.45;
    return needed < 20 ? 20 : needed;
  }

  final _scroll = ScrollController();
  final _query = TextEditingController();

  TextFileRead? _read;
  List<String> _lines = const [];
  List<int> _lineStarts = const [0];
  bool _loading = true;
  bool _missing = false;
  String? _error;

  bool _finding = false;
  List<TextRange> _matches = const [];
  int _index = -1;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(CodePane old) {
    super.didUpdateWidget(old);
    if (old.path != widget.path) {
      _query.clear();
      _matches = const [];
      _index = -1;
      _loading = true;
      _error = null;
      _missing = false;
      _load();
    }
  }

  @override
  void dispose() {
    _scroll.dispose();
    _query.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final rpc = widget.rpc ?? ref.read(hostRpcProvider);
    if (rpc == null) {
      // No transport is not an error the user can act on: the file is simply
      // not reachable yet.
      setState(() {
        _loading = false;
        _missing = true;
      });
      return;
    }
    try {
      final res = await FilesOps(
        rpc,
      ).readTextFile(widget.path, length: kTextReadMaxBytes);
      if (!mounted) return;
      final text = res.isBinary ? '' : res.content;
      setState(() {
        _read = res;
        _lines = text.split('\n');
        _lineStarts = _startsOf(text);
        _loading = false;
        _missing = false;
        _error = null;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _error = e.toString();
      });
    }
  }

  void _reload() {
    setState(() {
      _loading = true;
      _error = null;
      _missing = false;
    });
    _load();
  }

  static List<int> _startsOf(String text) {
    final starts = <int>[0];
    for (var i = 0; i < text.length; i++) {
      if (text.codeUnitAt(i) == 0x0A) starts.add(i + 1);
    }
    return starts;
  }

  /// 0-based line of [offset]: the last line start at or before it.
  int _lineOf(int offset) {
    var lo = 0;
    var hi = _lineStarts.length - 1;
    while (lo < hi) {
      final mid = (lo + hi + 1) ~/ 2;
      if (_lineStarts[mid] <= offset) {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    return lo;
  }

  void _find(String q) {
    final text = _read?.content ?? '';
    final m = findMatches(text, CodeFindOptions(query: q));
    setState(() {
      _matches = m;
      _index = m.isEmpty ? -1 : 0;
    });
    if (m.isNotEmpty) _reveal(m.first.start);
  }

  void _go(int delta) {
    if (_matches.isEmpty) return;
    final next = _index < 0
        ? (delta > 0 ? 0 : _matches.length - 1)
        : (_index + delta) % _matches.length;
    setState(() => _index = next);
    _reveal(_matches[next].start);
  }

  /// Scrolls the hit to a third of the way down the pane, so its context is
  /// visible above and below rather than the hit sitting on an edge.
  void _reveal(int offset) {
    if (!_scroll.hasClients) return;
    final target =
        _lineOf(offset) * _lineHeight - MediaQuery.sizeOf(context).height / 3;
    _scroll.animateTo(
      target.clamp(0.0, _scroll.position.maxScrollExtent),
      duration: context.motion.fast,
      curve: context.motion.curve,
    );
  }

  int? get _hitLine => _index >= 0 && _index < _matches.length
      ? _lineOf(_matches[_index].start)
      : null;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final t = context.typography;
    final name = _displayName(widget.path);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 4, 0),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.sm.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              PaneRoundButton(
                k: 'codeFind',
                icon: Icons.search,
                label: CodeStrings.of(context).t('find'),
                onTap: () => setState(() {
                  _finding = !_finding;
                  if (!_finding) {
                    _query.clear();
                    _matches = const [];
                    _index = -1;
                  }
                }),
              ),
              if (widget.onOpenBlame != null)
                PaneRoundButton(
                  k: 'codeBlame',
                  icon: Icons.person_outline,
                  label: GitStrings.of(context).t('git.blame.title'),
                  onTap: widget.onOpenBlame!,
                ),
              if (widget.onViewDiff != null)
                PaneRoundButton(
                  k: 'codeViewDiff',
                  icon: Icons.difference_outlined,
                  label: r.codeViewerViewDiff,
                  onTap: widget.onViewDiff!,
                ),
            ],
          ),
        ),
        if (_finding) _findRow(context),
        Expanded(child: _body(context)),
      ],
    );
  }

  Widget _findRow(BuildContext context) {
    final s = CodeStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final count = _matches.isEmpty
        ? (_query.text.isEmpty ? '' : s.t('noMatches'))
        : s.t('matchOf', {'i': '${_index + 1}', 'n': '${_matches.length}'});
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(12, 0, 4, 0),
      child: Row(
        children: [
          Expanded(
            child: TextField(
              controller: _query,
              autofocus: true,
              onChanged: _find,
              style: t.sm.copyWith(color: colors.foreground),
              decoration: InputDecoration(
                isDense: true,
                hintText: s.t('find'),
                hintStyle: t.sm.copyWith(color: colors.foregroundSubtle),
                border: InputBorder.none,
              ),
            ),
          ),
          Text(count, style: t.xs.copyWith(color: colors.foregroundSubtle)),
          PaneRoundButton(
            k: 'codeFindPrev',
            icon: Icons.keyboard_arrow_up,
            label: s.t('prev'),
            onTap: () => _go(-1),
          ),
          PaneRoundButton(
            k: 'codeFindNext',
            icon: Icons.keyboard_arrow_down,
            label: s.t('next'),
            onTap: () => _go(1),
          ),
        ],
      ),
    );
  }

  Widget _body(BuildContext context) {
    final r = context.r;
    if (_loading) {
      return Center(
        child: Text(
          r.codeViewerLoadingFile,
          style: context.typography.sm.copyWith(
            color: context.colors.foregroundSubtle,
          ),
        ),
      );
    }
    if (_missing) {
      return ReevEmptyState(
        icon: Icons.description_outlined,
        title: r.codeViewerFileMissing,
        action: ReevButton(
          label: ScreensL10n.of(context).screensRetry,
          variant: ReevButtonVariant.secondary,
          onPressed: _reload,
        ),
      );
    }
    final error = _error;
    if (error != null) {
      return ReevEmptyState(
        icon: Icons.error_outline,
        title: r.codeViewerFileMissing,
        body: error,
        action: ReevButton(
          label: ScreensL10n.of(context).screensRetry,
          variant: ReevButtonVariant.secondary,
          onPressed: _reload,
        ),
      );
    }
    if (_read?.isBinary ?? false) {
      return ReevEmptyState(icon: Icons.data_object, title: r.codeViewerBinary);
    }
    if (_read?.content.isEmpty ?? true) {
      return ReevEmptyState(
        icon: Icons.description_outlined,
        title: r.codeViewerEmpty,
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_read?.truncated ?? false)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 12, 4),
            child: Text(
              r.codeViewerFileTooLarge,
              style: context.typography.xs.copyWith(
                color: context.colors.foregroundSubtle,
              ),
            ),
          ),
        Expanded(
          child: ReevCodeViewer(
            source: InMemoryLineSource(
              _read!.content,
              revision: _read!.revision ?? 'unversioned',
            ),
            path: widget.path,
            highlighter: KeywordHighlighter(_lines),
            lineHeight: _lineHeight,
            highlightedLine: _hitLine,
            controller: _scroll,
            // Appearance > Code: the same settings the diff pane follows.
            fontSize: ref.watch(codeFontSizeProvider),
            palette: activeCodePalette(ref, context),
            showLineNumbers: ref.watch(codeShowLineNumbersProvider),
            wrapLongLines: ref.watch(codeWrapLongLinesProvider),
          ),
        ),
      ],
    );
  }

  static String _displayName(String path) {
    final p = path.replaceAll('\\', '/');
    final i = p.lastIndexOf('/');
    return i < 0 ? p : p.substring(i + 1);
  }
}
