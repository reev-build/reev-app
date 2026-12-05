import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import '../router.dart';
import 'package:reev_l10n/reev_l10n.dart' show ReevL10n;
import 'package:reev_session_pane/reev_session_pane.dart' show thoughtLevelLabelId;
import 'package:reev_state/reev_state.dart' hide Row;


/// Chat model switcher, rebuilt to the reference's model menu
/// (chat-input-toolbar/ComposerModelMenu.tsx) in its phone form:
///
/// - provider row across the top, the active provider highlighted;
/// - a search field over the whole catalog;
/// - the active provider's models in a fade-scrolled list, the current one
///   checked;
/// - "Reasoning effort" with a slider when that model exposes thought levels,
///   committed with the pick;
/// - "Discover models" opens the settings models surface, which is where the
///   existing discover flow lives (app/lib/shell/provider_hub.dart discoverModels);
/// - empty / removed-model / manage-models states.
///
/// No provider or model id is hard-coded: everything comes from the catalog
/// the hub publishes (`sessionModelCatalogProvider`).
class ModelPickerBody extends ConsumerStatefulWidget {
  const ModelPickerBody(
      {super.key, required this.sessionId, required this.catalog});
  final String sessionId;
  final ModelCatalog catalog;

  /// Visible height of the model list before it scrolls (reference max-h-60
  /// at its scale; on the phone this keeps the sheet under half the screen).
  static const double listMaxHeight = 296;

  @override
  ConsumerState<ModelPickerBody> createState() => _ModelPickerBodyState();
}

class _ModelPickerBodyState extends ConsumerState<ModelPickerBody> {
  String? _providerId;
  int? _thought;

  @override
  void initState() {
    super.initState();
    _providerId = _initialProvider();
  }

  String _initialProvider() {
    final settings = ref
        .read(conversationProvider(widget.sessionId)
            .select((s) => s.snapshot?.rest['settings']));
    final cur = currentSelectionFromSettings(settings, widget.catalog);
    final pid = cur?['providerId'] as String?;
    if (pid != null && widget.catalog.providers.any((p) => p.id == pid)) {
      return pid;
    }
    return widget.catalog.providers.isEmpty
        ? ''
        : widget.catalog.providers.first.id;
  }

  ModelOption? get _selected {
    final settings = ref
        .read(conversationProvider(widget.sessionId)
            .select((s) => s.snapshot?.rest['settings']));
    final cur = currentSelectionFromSettings(settings, widget.catalog);
    if (cur == null) return null;
    for (final m in widget.catalog.models) {
      if (m.providerId == cur['providerId'] && m.id == cur['modelId']) return m;
    }
    return null;
  }

  bool get _removed => currentModelMissing(
      ref.read(conversationProvider(widget.sessionId)
          .select((s) => s.snapshot?.rest['settings'])),
      widget.catalog);

  List<ModelOption> _visible() =>
      widget.catalog.modelsOf(_providerId ?? '');

  void _pick(ModelOption m) {
    // Reference completeNewModelSelection (model-selection-config.ts:65-71):
    // an explicit pick takes the highest level unless the picker passed one.
    final d = _thought ??
        (m.thoughtValues.isEmpty ? null : m.thoughtValues.length - 1);
    // switchModelConfig is a CAS command, so it carries the projection revision
    // this sheet rendered against - read from the snapshot the picker already
    // shows, exactly as the composer's own pick does (view.dart, _pickModel).
    // Without it the transport throws, commitModelConfig answers unavailable,
    // and the tap is dropped in silence: the sheet used to send nothing at all.
    final rev =
        ref.read(conversationProvider(widget.sessionId)).snapshot?.revision;
    final pending = commitModelConfig(ref, widget.sessionId, m,
        thoughtIndex: d, baseRevision: rev);
    Navigator.of(context).pop();
    // Awaited rather than dropped so a refused switch cannot surface as an
    // unhandled future, and deliberately not branched on: this sheet draws
    // nothing optimistic. The check mark, the effort track and the composer's
    // pill all follow the session snapshot, so a rejected pick already shows
    // the model the session holds (the pre-pick selection) and an unavailable
    // one (no revision yet, or a transport that did not settle) is not a
    // refusal at all. Neither gets a banner or a toast - nothing the user
    // caused, and nothing here to undo. If this sheet ever writes the pick
    // ahead of the ack, it must revert on rejected only; the composer's own
    // pick shows that pattern (view.dart, _pickModel, revertToSession).
    unawaited(pending);
  }

  void _discover() {
    final nav = Navigator.of(context);
    nav.pop();
    if (mounted) context.push(Routes.settingsModels);
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final visible = _visible();
    final sel = _selected;
    final thoughtLevels = sel?.thoughtValues ?? const <String>[];
    final wireLabels = sel?.thoughtLevels ?? const <String>[];
    final thoughtLabels = [
      for (var i = 0; i < wireLabels.length; i++)
        _levelLabel(r,
            i < thoughtLevels.length ? thoughtLevels[i] : wireLabels[i],
            wireLabels[i]),
    ];
    // The track shows the level a pick would send: the tentative pick, else
    // the highest level. It must never paint the lowest level as if chosen
    // (the old fallback to 0 did, and nothing had been chosen at all).
    final effortIndex = (_thought ??
            (thoughtLevels.isEmpty ? 0 : thoughtLevels.length - 1))
        .clamp(0, thoughtLevels.isEmpty ? 0 : thoughtLevels.length - 1);
    final selectedModel = visible.where((m) => m.id == sel?.id).firstOrNull;
    return SafeArea(
      child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(20, 12, 12, 4),
          child: Row(children: [
            Expanded(
              child: Text(r.chatToolbarModelLabel,
                  style: TextStyle(
                      fontSize: 16,
                      fontWeight: FontWeight.w600,
                      color: colors.foreground)),
            ),
            TextButton.icon(
              key: const ValueKey('modelPicker.discover'),
              onPressed: _discover,
              icon: const Icon(Icons.travel_explore_outlined, size: 18),
              label: Text(r.settingsModelProviderDiscover),
            ),
          ]),
        ),
        // A saved model the catalog no longer has is treated as UNSET: nothing
        // is checked in the list, and this line asks for a pick instead of
        // showing the dead model as current (requirement: never show it as
        // selected, never send it - see validModelSelection).
        if (_removed)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 20, 8),
            child: Text(r.modelRemovedPickAnother,
                key: const ValueKey('modelPicker.removed'),
                style: TextStyle(fontSize: 13, color: colors.foregroundSubtle)),
          ),
        // Reference ComposerModelMenu.tsx: the provider row sits directly under
        // the header, then a separator and the "Models" label (:207-211). The
        // reference has no search field in this menu.
        SizedBox(
          height: 44,
          child: ListView.builder(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsetsDirectional.symmetric(horizontal: 16),
            itemCount: widget.catalog.providers.length,
            itemBuilder: (context, i) {
              final p = widget.catalog.providers[i];
              return Padding(
                  padding: const EdgeInsetsDirectional.only(end: 8),
                  child: _ProviderChip(
                    key: ValueKey('modelPicker.provider.${p.id}'),
                    label: p.label,
                    selected: p.id == _providerId,
                    onTap: () => setState(() {
                      _providerId = p.id;
                      _thought = null;
                    }),
                  ),
                );
            },
          ),
        ),
        // Reference: a separator, then the Models label over the list
        // (ComposerModelMenu.tsx:205-211).
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(20, 6, 20, 0),
          child: Divider(height: 1, color: colors.border.withValues(alpha: 0.5)),
        ),
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(20, 8, 20, 4),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: Text(r.chatToolbarCombinedModels,
                key: const ValueKey('modelPicker.modelsLabel'),
                style: TextStyle(fontSize: 12, color: colors.foregroundSubtle)),
          ),
        ),
        if (visible.isEmpty)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 16, 20, 16),
            child: Column(children: [
              Text(r.chatToolbarModelEmpty,
                  key: const ValueKey('modelPicker.empty'),
                  style: TextStyle(fontSize: 13, color: colors.foregroundSubtle)),
              const SizedBox(height: 8),
              OutlinedButton.icon(
                key: const ValueKey('modelPicker.empty.discover'),
                onPressed: _discover,
                icon: const Icon(Icons.travel_explore_outlined, size: 18),
                label: Text(r.settingsModelProviderDiscover),
              ),
            ]),
          )
        else
          ConstrainedBox(
            constraints: const BoxConstraints(
                maxHeight: ModelPickerBody.listMaxHeight),
            child: ShaderMask(
              shaderCallback: (rect) => const LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  Colors.transparent,
                  Colors.white,
                  Colors.white,
                  Colors.transparent
                ],
                stops: [0, 0.04, 0.96, 1],
              ).createShader(rect),
              blendMode: BlendMode.dstIn,
              child: ReevLazyShrinkList.builder(
                // Rows are exactly 44dp, so a catalog longer than the 296dp
                // cap renders lazily; a short one stays content-sized.
                minItemExtent: 44,
                itemCount: visible.length,
                itemBuilder: (context, i) {
                  final m = visible[i];
                  final isSel = selectedModel?.id == m.id;
                  // Reference rhythm (its list rows: 8dp vertical padding,
                  // 12dp horizontal, base-size label), not ListTile's
                  // minTileHeight plus its own title padding.
                  return InkWell(
                    key: ValueKey('modelPicker.model.${m.providerId}.${m.id}'),
                    onTap: () => _pick(m),
                    child: SizedBox(
                      height: 44,
                      child: Padding(
                        padding: const EdgeInsetsDirectional.fromSTEB(
                            20, 0, 20, 0),
                        child: Row(children: [
                          Expanded(
                            child: Text(m.label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                    fontSize: 14,
                                    color: colors.foreground,
                                    fontWeight: isSel
                                        ? FontWeight.w600
                                        : FontWeight.w400)),
                          ),
                          if (isSel)
                            Icon(Icons.check, size: 18, color: colors.brand),
                        ]),
                      ),
                    ),
                  );
                },
              ),
            ),
          ),
        // Reference resolveModelThoughtOption: a control whenever the model has
        // any level at all, not only when it has two or more.
        if (thoughtLevels.isNotEmpty)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 10, 20, 6),
            // Reference: separator, then the effort heading (label + current
            // level on one line, ComposerEffortHeading.tsx:9-25), then the
            // segmented track with its stop dots and thumb
            // (ComposerModelMenu.tsx:213-345).
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(children: [
                  Text(r.chatToolbarThoughtLevelLabel,
                      style: TextStyle(
                          fontSize: 12, color: colors.foregroundSubtle)),
                  const SizedBox(width: 8),
                  Text(thoughtLabels[effortIndex],
                      key: const ValueKey('modelPicker.effortValue'),
                      style: TextStyle(
                          fontSize: 14,
                          fontWeight: FontWeight.w500,
                          color: colors.foreground)),
                ]),
                const SizedBox(height: 6),
                ReevEffortTrack(
                  key: const ValueKey('modelPicker.effort'),
                  count: thoughtLevels.length,
                  index: effortIndex,
                  onChanged: (i) => setState(() => _thought = i),
                ),
              ],
            ),
          ),
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(8, 0, 8, 8),
          child: ListTile(
            key: const ValueKey('modelPicker.manage'),
            minTileHeight: 48,
            leading: const Icon(Icons.key_outlined),
            title: Text(r.chatToolbarModelManageModels),
            onTap: () {
              Navigator.of(context).pop();
              if (mounted) context.push(Routes.settingsModels);
            },
          ),
        ),
      ]),
    );
  }
}

/// The reference's effort track (ComposerModelMenu.tsx:222-300): a 24dp
/// rounded bar at 10% foreground, a fill that runs from the first stop to the
/// current one, one 4dp stop dot per level, and a 28dp thumb. Tapping anywhere
/// on the bar picks the nearest stop, so it works as one 44dp target on a
/// phone without the Material slider's own look.
/// The word a level is shown as.
///
/// Reference: chat-input-toolbar/thoughtLevelLabels.ts maps the wire value
/// through the shared level table (off/on/minimal/low/medium/high/xhigh/max/
/// ultra) to a localized word, and shows the provider's own name only when the
/// table has no entry for it. The catalog's label is the level id itself, so
/// without this the row would read "medium" where the reference reads
/// "Medium". `fallback` is that provider name, never blank.
String _levelLabel(ReevL10n r, String value, String fallback) {
  switch (thoughtLevelLabelId(value)) {
    case 'chat.toolbar.thoughtLevel.value.off':
      return r.chatToolbarThoughtLevelValueOff;
    case 'chat.toolbar.thoughtLevel.value.on':
      return r.chatToolbarThoughtLevelValueOn;
    case 'chat.toolbar.thoughtLevel.value.minimal':
      return r.chatToolbarThoughtLevelValueMinimal;
    case 'chat.toolbar.thoughtLevel.value.low':
      return r.chatToolbarThoughtLevelValueLow;
    case 'chat.toolbar.thoughtLevel.value.medium':
      return r.chatToolbarThoughtLevelValueMedium;
    case 'chat.toolbar.thoughtLevel.value.high':
      return r.chatToolbarThoughtLevelValueHigh;
    case 'chat.toolbar.thoughtLevel.value.xhigh':
      return r.chatToolbarThoughtLevelValueXhigh;
    case 'chat.toolbar.thoughtLevel.value.max':
      return r.chatToolbarThoughtLevelValueMax;
    case 'chat.toolbar.thoughtLevel.value.ultra':
      return r.chatToolbarThoughtLevelValueUltra;
    default:
      return fallback;
  }
}
class ReevEffortTrack extends StatelessWidget {
  const ReevEffortTrack(
      {super.key,
      required this.count,
      required this.index,
      required this.onChanged});
  final int count;
  final int index;
  final ValueChanged<int> onChanged;

  static const double _inset = 14;
  static const double _thumb = 28;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final progress = count < 2 ? 0.0 : index / (count - 1);
    return LayoutBuilder(builder: (context, c) {
      final w = c.maxWidth;
      final span = w - _thumb;
      void pick(Offset local) {
        if (count < 2 || span <= 0) return;
        final t = ((local.dx - _inset) / span).clamp(0.0, 1.0);
        onChanged((t * (count - 1)).round());
      }

      return Semantics(
        slider: true,
        value: '${index + 1}/$count',
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (d) => pick(d.localPosition),
          onHorizontalDragUpdate: (d) => pick(d.localPosition),
          child: SizedBox(
            height: 44,
            child: Center(
              child: SizedBox(
                height: 24,
                child: Stack(alignment: Alignment.centerLeft, children: [
                  Positioned.fill(
                    child: Container(
                      decoration: BoxDecoration(
                        color: colors.foreground.withValues(alpha: 0.10),
                        borderRadius: BorderRadius.circular(999),
                        border: Border.all(
                            color: colors.foreground.withValues(alpha: 0.10)),
                      ),
                    ),
                  ),
                  Positioned(
                    left: 0,
                    top: 0,
                    bottom: 0,
                    width: _inset + span * progress,
                    child: DecoratedBox(
                      // At the top level the reference swaps the solid green
                      // for a green-to-blue gradient (composer-thought-slider
                      // .css `.fill[data-max="true"]::before`, blue-500).
                      decoration: BoxDecoration(
                        color: count > 1 && index == count - 1
                            ? null
                            : colors.success,
                        gradient: count > 1 && index == count - 1
                            ? const LinearGradient(
                                colors: [Color(0xFF22C55E), Color(0xFF3B82F6)],
                              )
                            : null,
                        borderRadius: BorderRadius.circular(999),
                      ),
                    ),
                  ),
                  Positioned(
                    left: _inset,
                    right: _inset,
                    top: 0,
                    bottom: 0,
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        for (var i = 0; i < count; i++)
                          Container(
                            width: 4,
                            height: 4,
                            decoration: BoxDecoration(
                              shape: BoxShape.circle,
                              // Reference: filled stops are white at 30%,
                              // unfilled ones foreground-subtlest.
                              color: i <= index
                                  ? Colors.white.withValues(alpha: 0.3)
                                  : colors.foregroundSubtlest,
                            ),
                          ),
                      ],
                    ),
                  ),
                  Positioned(
                    left: span * progress,
                    top: 0,
                    child: Container(
                      width: _thumb,
                      height: _thumb,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        // The reference thumb is white in both themes.
                        color: Colors.white,
                        boxShadow: [
                          BoxShadow(
                              color: Colors.black.withValues(alpha: 0.25),
                              blurRadius: 4,
                              offset: const Offset(0, 1)),
                        ],
                      ),
                    ),
                  ),
                ]),
              ),
            ),
          ),
        ),
      );
    });
  }
}

class _ProviderChip extends StatelessWidget {
  const _ProviderChip(
      {super.key,
      required this.label,
      required this.selected,
      required this.onTap});
  final String label;
  final bool selected;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return InkWell(
      onTap: onTap,
      borderRadius: BorderRadius.circular(999),
      child: Container(
        alignment: Alignment.center,
        padding: const EdgeInsetsDirectional.symmetric(horizontal: 14),
        decoration: BoxDecoration(
          color: selected ? colors.card : Colors.transparent,
          borderRadius: BorderRadius.circular(999),
          border: Border.all(
              color: selected ? colors.cardBorder : colors.border),
        ),
        child: Text(label,
            style: TextStyle(
                fontSize: 13,
                fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                color: selected ? colors.foreground : colors.foregroundSubtle)),
      ),
    );
  }
}
