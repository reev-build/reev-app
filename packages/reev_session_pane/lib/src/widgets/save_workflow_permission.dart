/// SaveWorkflowPermissionBlock, ported from
/// ui/src/components/chat/permissionBlocks/SaveWorkflowPermissionBlock.tsx.
/// The gate has no display payload: every row reads the normalized input via
/// logic/workflow_input.dart. Deliberately no Refine option (original
/// comment). No inner scroll containers: long content collapses instead.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/workflow_input.dart';
import 'bidi.dart';

const _noValuePlaceholder = '—';

/// Collapsed args rows: 8 keeps the script toggle on the first screenful.
const _argsPreviewRows = 8;

/// Original ClampedText: 4-line clamp; the toggle only exists when the text
/// is really truncated (measured, never guessed).
class ClampedText extends StatefulWidget {
  const ClampedText({super.key, required this.text});
  final String text;

  @override
  State<ClampedText> createState() => _ClampedTextState();
}

class _ClampedTextState extends State<ClampedText> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final style = TextStyle(fontSize: 13, color: colors.foregroundSubtle);
    return LayoutBuilder(builder: (context, constraints) {
      // Original keeps the collapsed verdict while expanded.
      final clipped = _expanded ||
          (TextPainter(
            text: TextSpan(text: widget.text, style: style),
            maxLines: 4,
            textDirection: Directionality.of(context),
          )..layout(maxWidth: constraints.maxWidth))
              .didExceedMaxLines;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(widget.text,
              maxLines: _expanded ? null : 4,
              overflow: _expanded ? null : TextOverflow.clip,
              style: style),
          if (clipped)
            GestureDetector(
              key: const Key('wf-save-clamp-toggle'),
              behavior: HitTestBehavior.opaque,
              onTap: () => setState(() => _expanded = !_expanded),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 2),
                child: Text(
                  s.t(_expanded ? 'wfSaveShowLess' : 'wfSaveShowMore'),
                  style: TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.w500,
                      color: colors.foregroundSubtlest),
                ),
              ),
            ),
        ],
      );
    });
  }
}

class _MetadataRow extends StatelessWidget {
  const _MetadataRow(
      {required this.label, required this.value, this.mono = false, this.clamp = false});
  final String label;
  final String value;
  final bool mono;
  final bool clamp;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(label,
            style: TextStyle(fontSize: 13, color: colors.foregroundSubtlest)),
        const SizedBox(height: 2),
        if (clamp)
          ClampedText(text: value)
        else
          Text(value,
              style: TextStyle(
                  fontSize: 13,
                  fontFamily:
                      mono ? context.typography.monoBase.fontFamily : null,
                  color: colors.foregroundSubtle)),
      ],
    );
  }
}

/// Original WorkflowArgsTable: name / type / required / default columns,
/// description on its own full-width row. Required as words, not ticks.
class _WorkflowArgsTable extends StatelessWidget {
  const _WorkflowArgsTable({required this.args});
  final List<WorkflowArgDeclaration> args;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final mono = context.typography.monoBase.fontFamily;
    final headStyle = TextStyle(
        fontSize: 12,
        fontWeight: FontWeight.w500,
        color: colors.foregroundSubtlest);
    final cellSubtle = TextStyle(
        fontSize: 13, fontFamily: mono, color: colors.foregroundSubtlest);

    Widget head(String text) => Padding(
        padding: const EdgeInsetsDirectional.only(bottom: 4, end: 12),
        child: Text(text, style: headStyle));

    final rows = <TableRow>[
      TableRow(children: [
        head(s.t('wfSaveArgsName')),
        head(s.t('wfSaveArgsType')),
        head(s.t('wfSaveArgsRequired')),
        head(s.t('wfSaveArgsDefault')),
      ]),
    ];
    for (final arg in args) {
      rows.add(TableRow(children: [
        Padding(
            padding: const EdgeInsetsDirectional.only(top: 6, end: 12),
            child: Text(arg.name,
                style: TextStyle(
                    fontSize: 13,
                    fontFamily: mono,
                    color: colors.foregroundSubtle))),
        Padding(
            padding: const EdgeInsetsDirectional.only(top: 6, end: 12),
            child:
                Text(arg.type ?? _noValuePlaceholder, style: cellSubtle)),
        Padding(
            padding: const EdgeInsetsDirectional.only(top: 6, end: 12),
            child: Text(
                arg.required
                    ? s.t('wfSaveArgsRequiredYes')
                    : s.t('wfSaveArgsRequiredNo'),
                style: TextStyle(
                    fontSize: 13, color: colors.foregroundSubtlest))),
        Padding(
            padding: const EdgeInsetsDirectional.only(top: 6),
            child: Text(
                arg.hasDefault
                    ? formatWorkflowArgValue(arg.defaultValue)
                    : _noValuePlaceholder,
                style: cellSubtle)),
      ]));
      if (arg.description != null) {
        rows.add(TableRow(children: [
          Padding(
              padding: const EdgeInsets.only(bottom: 4, top: 2),
              child: Text(arg.description!,
                  style: TextStyle(
                      fontSize: 13, color: colors.foregroundSubtlest))),
          const SizedBox.shrink(),
          const SizedBox.shrink(),
          const SizedBox.shrink(),
        ]));
      }
    }
    return Table(
      key: const Key('wf-save-args'),
      columnWidths: const {
        0: IntrinsicColumnWidth(),
        1: IntrinsicColumnWidth(),
        2: IntrinsicColumnWidth(),
        3: FlexColumnWidth(),
      },
      defaultVerticalAlignment: TableCellVerticalAlignment.top,
      children: rows,
    );
  }
}

/// Original SaveWorkflowPermissionBlock. Pass the request's raw input map;
/// [resetKey] stands in for requestId-keyed fold-state reset.
class SaveWorkflowPermissionBlock extends StatefulWidget {
  const SaveWorkflowPermissionBlock({
    super.key,
    required this.input,
    this.resetKey,
  });
  final Object? input;
  final Object? resetKey;

  @override
  State<SaveWorkflowPermissionBlock> createState() =>
      _SaveWorkflowPermissionBlockState();
}

class _SaveWorkflowPermissionBlockState
    extends State<SaveWorkflowPermissionBlock> {
  bool _scriptOpen = false;
  bool _allArgsShown = false;

  @override
  void didUpdateWidget(SaveWorkflowPermissionBlock oldWidget) {
    super.didUpdateWidget(oldWidget);
    // PermissionDialog reuses the block across requests: fold state resets
    // per request, never leaks.
    if (oldWidget.resetKey != widget.resetKey) {
      _scriptOpen = false;
      _allArgsShown = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final input = readSaveWorkflowInput(widget.input);
    final title =
        s.t(input.overwrite ? 'wfSaveOverwriteTitle' : 'wfSaveTitle');

    return Column(
      key: const Key('save-workflow-permission-block'),
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(title,
            style: TextStyle(
                fontSize: 14,
                fontWeight: FontWeight.w500,
                height: 20 / 14,
                color: colors.foreground)),
        const SizedBox(height: 12),
        Row(children: [
          Icon(Icons.save_outlined, size: 16, color: colors.foregroundSubtle),
          const SizedBox(width: 8),
          Flexible(
            child: Text(input.name ?? s.t('wfTcWorkflowFallbackName'),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                    fontSize: 14,
                    fontFamily: context.typography.monoBase.fontFamily,
                    color: colors.foregroundSubtle)),
          ),
          if (input.overwrite) ...[
            const SizedBox(width: 8),
            // Original SaveWorkflowOverwriteBadge: warning, engraved mono
            // uppercase micro-label.
            Container(
              padding:
                  const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(2),
                border: Border.all(
                    color: colors.warning.withValues(alpha: 0.4)),
              ),
              child: Text(s.t('wfTcWorkflowSaveOverwrite').toUpperCase(),
                  style: TextStyle(
                      fontSize: 11,
                      fontFamily: context.typography.monoBase.fontFamily,
                      letterSpacing: 0.5,
                      height: 1,
                      color: colors.warning)),
            ),
          ],
        ]),
        if (input.overwrite) ...[
          const SizedBox(height: 12),
          Container(
            key: const Key('workflow-overwrite-hint'),
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
            decoration: BoxDecoration(
              color: colors.warning.withValues(alpha: 0.1),
              borderRadius: BorderRadius.circular(8),
              border:
                  Border.all(color: colors.warning.withValues(alpha: 0.4)),
            ),
            child: Text(s.t('wfSaveOverwriteHint'),
                style: TextStyle(
                    fontSize: 13, color: colors.foregroundSubtle)),
          ),
        ],
        const SizedBox(height: 12),
        Container(
          width: double.infinity,
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
          decoration: BoxDecoration(
            color: colors.surface,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: colors.border),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              if (input.path != null)
                _MetadataRow(
                    label: s.t('wfSavePath'), value: input.path!, mono: true),
              if (input.description != null) ...[
                if (input.path != null) const SizedBox(height: 6),
                _MetadataRow(
                    label: s.t('wfSaveDescription'),
                    value: input.description!,
                    clamp: true),
              ],
              if (input.whenToUse != null) ...[
                if (input.path != null || input.description != null)
                  const SizedBox(height: 6),
                _MetadataRow(
                    label: s.t('wfSaveWhenToUse'),
                    value: input.whenToUse!,
                    clamp: true),
              ],
            ],
          ),
        ),
        if (input.args.isNotEmpty) ...[
          const SizedBox(height: 12),
          Text(s.t('wfSaveArgs'),
              style: TextStyle(
                  fontSize: 13,
                  fontWeight: FontWeight.w500,
                  color: colors.foregroundSubtle)),
          const SizedBox(height: 6),
          _WorkflowArgsTable(
              args: _allArgsShown
                  ? input.args
                  : input.args.take(_argsPreviewRows).toList()),
          if (input.args.length > _argsPreviewRows)
            GestureDetector(
              key: const Key('wf-save-args-toggle'),
              behavior: HitTestBehavior.opaque,
              onTap: () =>
                  setState(() => _allArgsShown = !_allArgsShown),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 2),
                child: Text(
                  _allArgsShown
                      ? s.t('wfSaveArgsShowFewer')
                      : s.tf('wfSaveArgsShowAll',
                          {'count': '${input.args.length}'}),
                  style: TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.w500,
                      color: colors.foregroundSubtlest),
                ),
              ),
            ),
        ],
        if (input.script != null) ...[
          const SizedBox(height: 12),
          GestureDetector(
            key: const Key('wf-save-script-toggle'),
            behavior: HitTestBehavior.opaque,
            onTap: () => setState(() => _scriptOpen = !_scriptOpen),
            child: Row(mainAxisSize: MainAxisSize.min, children: [
              AnimatedRotation(
                turns: _scriptOpen ? 0.25 : 0,
                duration:
                    context.motion.effective(context.motion.fast),
                child: Icon(Icons.chevron_right,
                    size: 14, color: colors.foregroundSubtlest),
              ),
              const SizedBox(width: 4),
              Flexible(
                child: Text(
                  s.t(_scriptOpen ? 'wfHideScript' : 'wfShowScript'),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.w500,
                      color: colors.foregroundSubtlest),
                ),
              ),
            ]),
          ),
          if (_scriptOpen)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: LtrIsland(
                child: Container(
                  width: double.infinity,
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: colors.surface,
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(color: colors.border),
                  ),
                  child: Text(input.script!,
                      style: TextStyle(
                          fontSize: 12,
                          height: 1.5,
                          fontFamily:
                              context.typography.monoBase.fontFamily,
                          color: colors.foregroundSubtle)),
                ),
              ),
            ),
        ],
      ],
    );
  }
}
