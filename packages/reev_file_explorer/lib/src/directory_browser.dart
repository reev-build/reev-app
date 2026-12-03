import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'bidi_text.dart';
import 'model.dart';
import 'strings.dart';

abstract interface class DirectoryService {
  Future<String> homeDir();
  Future<List<DirEntry>> readDirectory(String path, {bool includeHidden = false});
}

/// Server-side directory picker (DirectoryBrowser.tsx). [embedded] renders
/// inside a parent dialog with a bordered surface; otherwise it fills the
/// given space as the dialog body. Request guard drops stale responses.
class DirectoryBrowser extends StatefulWidget {
  const DirectoryBrowser({
    super.key,
    required this.service,
    required this.strings,
    required this.onSelect,
    this.onCancel,
    this.initialPath,
    this.embedded = false,
    this.showSelectionActions = true,
    this.selectLabel,
    this.selecting,
  });
  final DirectoryService service;
  final ExplorerStrings strings;
  final ValueChanged<String> onSelect;
  final VoidCallback? onCancel;
  final String? initialPath;
  final bool embedded;
  final bool showSelectionActions;
  final String? selectLabel;
  final bool? selecting;

  @override
  State<DirectoryBrowser> createState() => _DirectoryBrowserState();
}

class _DirectoryBrowserState extends State<DirectoryBrowser> {
  final _input = TextEditingController();
  String _current = '';
  List<DirEntry> _entries = const [];
  bool _loading = true;
  String _error = '';
  bool _hidden = false;
  int _req = 0;

  @override
  void initState() {
    super.initState();
    _start();
  }

  Future<void> _start() async {
    try {
      final p = widget.initialPath ?? await widget.service.homeDir();
      await _navigate(p);
    } catch (_) {
      if (mounted) setState(() { _loading = false; _error = 'Failed to get system info'; });
    }
  }

  Future<void> _navigate(String path, {bool? hidden}) async {
    final id = ++_req;
    setState(() { _loading = true; _error = ''; });
    try {
      final list = await widget.service.readDirectory(path, includeHidden: hidden ?? _hidden);
      if (id != _req || !mounted) return; // stale response
      setState(() {
        _current = path;
        _input.text = path;
        _entries = filterDirectoryBrowserEntries(list);
        _loading = false;
      });
    } catch (e) {
      if (id != _req || !mounted) return;
      setState(() { _loading = false; _error = 'Failed to read directory: $e'; });
    }
  }

  void _up() {
    final n = normalizePath(_current);
    final i = n.lastIndexOf('/');
    _navigate(i <= 0 ? '/' : n.substring(0, i));
  }

  @override
  void dispose() {
    _input.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final s = widget.strings;
    final shape = context.shape;

    final list = Container(
      decoration: BoxDecoration(
        color: colors.background,
        borderRadius: widget.embedded ? shape.mdRadius : shape.lgRadius,
        border: widget.embedded ? null : Border.all(color: colors.border),
      ),
      clipBehavior: Clip.antiAlias,
      child: Builder(builder: (context) {
        final hasUp = _current.isNotEmpty && _current != '/';
        final placeholder = _loading || _entries.isEmpty;
        final count = (hasUp ? 1 : 0) + (placeholder ? 1 : _entries.length);
        return ListView.builder(
          padding: EdgeInsets.zero,
          itemCount: count,
          itemBuilder: (context, i) {
            if (hasUp) {
              if (i == 0) {
                return _DirRow(icon: Icons.folder_outlined, label: '..', height: 40, onTap: _up);
              }
              i--;
            }
            if (placeholder) {
              return Padding(
                padding: const EdgeInsets.all(16),
                child: Text(_loading ? s.loading : s.dirNoSubdirs,
                    textAlign: TextAlign.center,
                    style: t.base.copyWith(color: colors.foregroundSubtle)),
              );
            }
            final e = _entries[i];
            return _DirRow(
              key: ValueKey('dir-${e.path}'),
              icon: isSymlinkDirectory(e) ? Icons.drive_file_move_outlined : Icons.folder_outlined,
              label: e.name,
              onTap: () => _navigate(e.path),
            );
          },
        );
      }),
    );

    final field = Row(
      crossAxisAlignment: CrossAxisAlignment.center,
      children: [
        Expanded(
          child: Directionality(
            textDirection: TextDirection.ltr, // paths are LTR data
            child: TextField(
              controller: _input,
              onSubmitted: (v) => v.trim().isEmpty ? null : _navigate(v.trim()),
              style: t.monoBase.copyWith(color: colors.foreground),
              decoration: InputDecoration(
                isDense: true,
                hintText: s.dirPathPlaceholder,
                hintStyle: t.base.copyWith(color: colors.foregroundSubtlest),
                filled: true,
                fillColor: colors.input,
                contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
                border: OutlineInputBorder(borderRadius: shape.lgRadius, borderSide: BorderSide(color: colors.inputBorder)),
                enabledBorder: OutlineInputBorder(borderRadius: shape.lgRadius, borderSide: BorderSide(color: colors.inputBorder)),
                focusedBorder: OutlineInputBorder(borderRadius: shape.lgRadius, borderSide: BorderSide(color: colors.inputBorderFocused)),
              ),
            ),
          ),
        ),
        const SizedBox(width: 8),
        _SmallBtn(label: s.dirGo, filled: true, onTap: () => _navigate(_input.text.trim())),
      ],
    );

    final hiddenBtn = Align(
      alignment: AlignmentDirectional.centerStart,
      child: _SmallBtn(
        label: _hidden ? s.dirHideHidden : s.dirShowHidden,
        filled: _hidden,
        onTap: () {
          setState(() => _hidden = !_hidden);
          _navigate(_current, hidden: _hidden);
        },
      ),
    );

    final content = Container(
      padding: widget.embedded ? const EdgeInsets.all(12) : EdgeInsets.zero,
      decoration: widget.embedded
          ? BoxDecoration(
              color: colors.surface,
              borderRadius: shape.mdRadius,
              border: Border.all(color: colors.border),
            )
          : null,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!widget.embedded) ...[
            Text(s.dirTitle, style: t.base.copyWith(color: colors.foregroundSubtle)),
            const SizedBox(height: 4),
          ],
          field,
          const SizedBox(height: 8),
          hiddenBtn,
          const SizedBox(height: 12),
          if (_error.isNotEmpty) ...[
            Text(_error, style: t.base.copyWith(color: colors.destructive)),
            const SizedBox(height: 12),
          ],
          Expanded(child: list),
        ],
      ),
    );

    final canSelect = _current.trim().isNotEmpty && !_loading && _error.isEmpty && widget.selecting != true;
    return Column(
      children: [
        Expanded(child: content),
        if (widget.showSelectionActions)
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                _SmallBtn(label: s.cancel, filled: false, onTap: widget.onCancel, height: 40),
                const SizedBox(width: 8),
                _SmallBtn(
                  label: widget.selecting == true ? s.dirOpening : (widget.selectLabel ?? s.dirSelect),
                  filled: true,
                  primary: true,
                  height: 40,
                  onTap: canSelect ? () => widget.onSelect(_current) : null,
                ),
              ],
            ),
          ),
      ],
    );
  }
}

class _DirRow extends StatelessWidget {
  const _DirRow({super.key, required this.icon, required this.label, required this.onTap, this.height});
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  final double? height;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return InkWell(
      onTap: onTap,
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: height ?? 36),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: Row(
            children: [
              Icon(icon, size: 16, color: colors.foregroundSubtle),
              const SizedBox(width: 8),
              Expanded(
                child: BidiName(label, style: context.typography.base.copyWith(color: colors.foreground)),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _SmallBtn extends StatelessWidget {
  const _SmallBtn({required this.label, required this.filled, this.onTap, this.primary = false, this.height = 36});
  final String label;
  final bool filled;
  final bool primary;
  final double height;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final bg = primary ? colors.primary : (filled ? colors.secondary : null);
    final fg = primary ? colors.primaryForeground : colors.foreground;
    return Opacity(
      opacity: onTap == null ? 0.5 : 1,
      child: Material(
        color: bg ?? const Color(0x00000000),
        borderRadius: context.shape.lgRadius,
        child: InkWell(
          onTap: onTap,
          borderRadius: context.shape.lgRadius,
          child: ConstrainedBox(
            constraints: BoxConstraints(minHeight: height),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
              child: Center(
                widthFactor: 1,
                child: Text(label, textAlign: TextAlign.center, style: context.typography.base.copyWith(color: fg)),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
