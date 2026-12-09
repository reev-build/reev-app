import 'dart:async';

import 'package:reev_screens/reev_screens.dart';

import '../l10n/app_localization.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'ansi.dart';
import 'host_terminal.dart';
import 'hub_error_text.dart';

/// Stopgap terminal tab body over host/terminal: scrollback (SGR colors) +
/// one-line input. The full track replaces this with an xterm-grade view.
/// Shell output is always LTR, even under the Arabic UI.
class TerminalView extends ConsumerStatefulWidget {
  const TerminalView({super.key, this.workspacePath, this.terminals});

  /// Optional overrides for tests; default = hostTerminalsProvider.
  final HostTerminals? terminals;
  final String? workspacePath;

  @override
  ConsumerState<TerminalView> createState() => _TerminalViewState();
}

class _TerminalViewState extends ConsumerState<TerminalView> {
  final _scrollback = AnsiScrollback();
  final _input = TextEditingController();
  HostTerminal? _t;
  StreamSubscription<String>? _out;
  Object? _error;
  Object? _writeError;
  int? _exit;
  int _version = 0; // bump to rebuild on output

  @override
  void initState() {
    super.initState();
    unawaited(_start());
  }

  Future<void> _start() async {
    final mgr = widget.terminals ?? ref.read(hostTerminalsProvider);
    if (mgr == null) return; // placeholder text below
    try {
      final t = await mgr.create(
        cols: 80,
        rows: 24,
        cwd: widget.workspacePath,
        pollInterval: const Duration(milliseconds: 200),
      );
      if (!mounted) {
        await t.dispose();
        return;
      }
      _t = t;
      _out = t.output.listen((chunk) {
        _scrollback.write(chunk);
        if (mounted) setState(() => _version++);
      });
      unawaited(t.exitCode.then((code) {
        if (mounted) setState(() => _exit = code);
      }));
      if (mounted) setState(() {});
    } catch (e) {
      if (mounted) setState(() => _error = e);
    }
  }

  @override
  void dispose() {
    unawaited(_out?.cancel());
    unawaited(_t?.dispose());
    _input.dispose();
    super.dispose();
  }

  void _submit() {
    final text = _input.text;
    if (text.isEmpty || _t == null || _exit != null) return;
    _input.clear();
    unawaited(_write(text));
  }

  /// host/terminal/write; a hub failure surfaces as an error row instead of
  /// the command vanishing into a blank pane.
  Future<void> _write(String text) async {
    try {
      await _t!.write('$text\n');
      if (mounted && _writeError != null) setState(() => _writeError = null);
    } catch (e) {
      if (mounted) setState(() => _writeError = e);
    }
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final mono = context.typography.monoBase.copyWith(
      fontSize: 12,
      height: 1.35,
      color: colors.foreground,
    );

    if (_error != null) {
      // Show the real failure reason under the title (emulator finding: the
      // panel showed only the generic line while BE needed the cause).
      final detail = hubErrorText(context, _error!);
      return _CenteredNote(
        ScreensL10n.of(context).terminalStartFailed,
        detail: detail == ScreensL10n.of(context).terminalStartFailed
            ? null
            : detail,
      );
    }
    final mgr = widget.terminals ?? ref.watch(hostTerminalsProvider);
    if (mgr == null) {
      return _CenteredNote(ScreensL10n.of(context).terminalUnavailable);
    }

    final lines = _scrollback.lines;
    // The scrollback always holds at least one (possibly empty) line.
    final hasOutput =
        lines.any((l) => l.any((sp) => sp.text.trim().isNotEmpty));
    return Column(children: [
      Expanded(
        child: ColoredBox(
          color: colors.background,
          // Empty state: explain the scope (tester note: the tab shows the
          // local interactive shell only, not the agent's command runs).
          child: !hasOutput
              ? Center(
                  child: Padding(
                    padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
                    child: Text(
                      ScreensL10n.of(context).terminalLocalShellHint,
                      textAlign: TextAlign.center,
                      style: context.typography.sm
                          .copyWith(color: colors.foregroundSubtle),
                    ),
                  ),
                )
              // Shell output is LTR regardless of the UI locale.
              : Directionality(
                  textDirection: TextDirection.ltr,
                  child: ListView.builder(
                    reverse: true, // pinned to the newest line
                    padding: const EdgeInsetsDirectional.all(ReevSpacing.s2),
                    itemCount: lines.length,
                    itemBuilder: (_, ri) {
                      final spans = lines[lines.length - 1 - ri];
                      return SelectableText.rich(
                        TextSpan(
                          style: mono,
                          children: [
                            if (spans.isEmpty) const TextSpan(text: ' '),
                            for (final sp in spans)
                              TextSpan(
                                text: sp.text,
                                style: mono.copyWith(
                                  color: sp.style.fg ?? mono.color,
                                  backgroundColor: sp.style.bg,
                                  fontWeight: sp.style.bold
                                      ? FontWeight.w700
                                      : mono.fontWeight,
                                ),
                              ),
                          ],
                        ),
                      );
                    },
                  ),
                ),
        ),
      ),
      ColoredBox(
        color: colors.background,
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(
              ReevSpacing.s2, 0, ReevSpacing.s2, ReevSpacing.s2),
          child: Row(children: [
            Expanded(
              // Command entry is LTR too; the label/hint follow the locale.
              child: Directionality(
                textDirection: TextDirection.ltr,
                child: TextField(
                  controller: _input,
                  enabled: _t != null && _exit == null,
                  style: mono,
                  cursorColor: colors.brand,
                  textInputAction: TextInputAction.go,
                  onSubmitted: (_) => _submit(),
                  decoration: InputDecoration(
                    isCollapsed: true,
                    border: InputBorder.none,
                    hintText: context.r.quickPickPlaceholder,
                    hintStyle: mono.copyWith(color: colors.foregroundSubtle),
                  ),
                ),
              ),
            ),
            Semantics(
              button: true,
              label: ScreensL10n.of(context).terminalRun,
              onTap: _submit,
              excludeSemantics: true,
              child: InkWell(
                onTap: _submit,
                borderRadius: context.shape.xlRadius,
                child: SizedBox(
                  width: ReevSpacing.minTouchTarget,
                  height: ReevSpacing.minTouchTarget,
                  child: Icon(
                    Icons.keyboard_return,
                    color: _t != null && _exit == null
                        ? colors.foregroundSubtle
                        : colors.foregroundSubtle.withValues(alpha: 0.4),
                  ),
                ),
              ),
            ),
          ]),
        ),
      ),
      if (_writeError != null)
        ColoredBox(
          color: colors.background,
          child: Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(
                ReevSpacing.s2, 0, ReevSpacing.s2, ReevSpacing.s1),
            child: Row(children: [
              Icon(Icons.error_outline,
                  size: 16, color: colors.destructive),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  hubErrorText(context, _writeError!,
                      fallback:
                          ScreensL10n.of(context).terminalUnavailable),
                  style: context.typography.sm
                      .copyWith(color: colors.destructive),
                ),
              ),
            ]),
          ),
        ),
      if (_exit != null)
        ColoredBox(
          color: colors.background,
          child: Padding(
            padding:
                const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
            child: Text(
              ScreensL10n.of(context).terminalExitedWithCode('$_exit'),
              style: context.typography.sm
                  .copyWith(color: colors.foregroundSubtle),
            ),
          ),
        ),
    ]);
  }
}

class _CenteredNote extends StatelessWidget {
  const _CenteredNote(this.text, {this.detail});
  final String text;

  /// Real error reason, selectable so it can be copied into a bug report.
  final String? detail;
  @override
  Widget build(BuildContext context) => ColoredBox(
        color: context.colors.background,
        child: Center(
          child: Padding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
            child: Column(mainAxisSize: MainAxisSize.min, children: [
              Text(text,
                  textAlign: TextAlign.center,
                  style: context.typography.sm
                      .copyWith(color: context.colors.foregroundSubtle)),
              if (detail != null && detail!.isNotEmpty) ...[
                const SizedBox(height: ReevSpacing.s2),
                SelectableText(detail!,
                    textAlign: TextAlign.center,
                    style: context.typography.xs
                        .copyWith(color: context.colors.foregroundSubtle)),
              ],
            ]),
          ),
        ),
      );
}
