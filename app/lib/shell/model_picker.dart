import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import '../router.dart';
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
    final d = _thought ??
        (m.defaultThought == null
            ? -1
            : m.thoughtValues.indexOf(m.defaultThought!));
    unawaited(commitModelConfig(ref, widget.sessionId, m,
        thoughtIndex: d >= 0 ? d : null));
    Navigator.of(context).pop();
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
    final thoughtLabels = sel?.thoughtLevels ?? const <String>[];
    final defaultThought = sel == null
        ? -1
        : sel.thoughtValues.indexOf(sel.defaultThought ?? '');
    final effortIndex = (_thought ?? (defaultThought < 0 ? 0 : defaultThought))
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
          child: ListView(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsetsDirectional.symmetric(horizontal: 16),
            children: [
              for (final p in widget.catalog.providers)
                Padding(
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
                ),
            ],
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
              child: ListView.builder(
                shrinkWrap: true,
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
        if (thoughtLevels.length >= 2)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 8, 20, 0),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(children: [
                  Text(r.chatToolbarThoughtLevelLabel,
                      style: TextStyle(
                          fontSize: 12, color: colors.foregroundSubtle)),
                  const SizedBox(width: 8),
                  Text(thoughtLabels[effortIndex],
                      style: TextStyle(
                          fontSize: 12,
                          fontWeight: FontWeight.w600,
                          color: colors.foreground)),
                ]),
                Slider(
                  key: const ValueKey('modelPicker.effort'),
                  value: effortIndex.toDouble(),
                  max: (thoughtLevels.length - 1).toDouble(),
                  divisions: thoughtLevels.length - 1,
                  onChanged: (v) => setState(() => _thought = v.round()),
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
