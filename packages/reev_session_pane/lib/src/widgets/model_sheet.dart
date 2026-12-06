import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';

/// Model panel (reference: screen recording of the old app, t=133.5-139.5s,
/// 382x850 px frame measured on a 360pt screen, 1px = 0.94pt, +-1pt).
///
/// Idiom: a RIGHT-ANCHORED floating panel over the same 55% black scrim as
/// the plan/ADD cards, appearing within one frame (no slide, no fade). Left
/// edge 59.4pt, flush to the right screen edge, bottom edge 80.1pt above the
/// screen bottom. Left corners rounded 13pt; the right side is flush.
/// Observed quirk (INFERRED as an old-app layout jump, not a designed
/// transition): on open the panel renders one frame at an upper anchor
/// (top ~86pt) and relocates to the resting position within one frame
/// (<=50ms, no intermediate positions); only the resting position is built.
///
/// Everything renders from the caller's configured catalog: provider label
/// and chip, the model list with optional capability chips, the effort
/// levels. No provider or model name is hard-coded.
class ModelSheetEntry {
  const ModelSheetEntry({
    required this.id,
    required this.label,
    this.chips = const [],
  });
  final String id;
  final String label;

  /// Capability chips shown after the name (e.g. Vision).
  final List<String> chips;
}

class ModelSheetProviderEntry {
  const ModelSheetProviderEntry({
    required this.id,
    required this.label,
    this.chip,
  });
  final String id;
  final String label;

  /// Small chip after the provider name (e.g. API).
  final String? chip;
}

class ModelSheet extends StatefulWidget {
  const ModelSheet({
    super.key,
    required this.provider,
    required this.models,
    required this.providers,
    this.selectedModelId,
    this.activeProviderId,
    this.effortLevels = const [],
    this.effortIndex = 0,
    this.effortShortcut,
    this.onModel,
    this.onProvider,
    this.onEffort,
    this.onManageModels,
    this.onRefresh,
  });

  /// The provider whose models are listed.
  final ModelSheetProviderEntry provider;
  final List<ModelSheetEntry> models;
  final List<ModelSheetProviderEntry> providers;
  final String? selectedModelId;
  final String? activeProviderId;

  /// Ordered effort levels (Min..Max); the slider maps index to position.
  final List<String> effortLevels;
  final int effortIndex;

  /// Keyboard shortcut hint chip (video shows the platform shortcut).
  final String? effortShortcut;

  final ValueChanged<ModelSheetEntry>? onModel;
  final ValueChanged<ModelSheetProviderEntry>? onProvider;
  final ValueChanged<int>? onEffort;
  final VoidCallback? onManageModels;

  /// INFERRED: after returning from the provider sub-list the header
  /// affordance is a refresh icon, not the chevron; wired when set.
  final VoidCallback? onRefresh;

  /// Resting geometry measured from the recording.
  static const double leftEdge = 59.4;
  static const double bottomMargin = 80.1;

  static const Color _cardColor = Color(0xFF101010);
  static const Color _labelColor = Color(0xFF878787);
  static const Color _titleColor = Color(0xFFD8D8D8);
  static const Color _chipBg = Color(0xFF303030);
  static const Color _chipText = Color(0xFF8A8A8A);
  static const Color _dividerColor = Color(0xFF1A1A1A);
  static const Color _checkColor = Color(0xFF7A7A7A);

  static Future<void> show(
    BuildContext context, {
    required ModelSheetProviderEntry provider,
    required List<ModelSheetEntry> models,
    required List<ModelSheetProviderEntry> providers,
    String? selectedModelId,
    String? activeProviderId,
    List<String> effortLevels = const [],
    int effortIndex = 0,
    String? effortShortcut,
    ValueChanged<ModelSheetEntry>? onModel,
    ValueChanged<ModelSheetProviderEntry>? onProvider,
    ValueChanged<int>? onEffort,
    VoidCallback? onManageModels,
    VoidCallback? onRefresh,
  }) {
    return showGeneralDialog<void>(
      context: context,
      barrierDismissible: true,
      barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
      barrierColor: const Color(0x8C000000),
      transitionDuration: const Duration(milliseconds: 35),
      pageBuilder: (dialogContext, _, __) {
        void pop() => Navigator.of(dialogContext).pop();
        return SafeArea(
          child: Align(
            alignment: Alignment.bottomRight,
            child: Padding(
              padding: const EdgeInsets.only(
                  left: leftEdge, bottom: bottomMargin),
              child: ModelSheet(
                provider: provider,
                models: models,
                providers: providers,
                selectedModelId: selectedModelId,
                activeProviderId: activeProviderId,
                effortLevels: effortLevels,
                effortIndex: effortIndex,
                effortShortcut: effortShortcut,
                onModel: (m) {
                  pop();
                  onModel?.call(m);
                },
                onProvider: (p) {
                  pop();
                  onProvider?.call(p);
                },
                onEffort: onEffort,
                onManageModels: () {
                  pop();
                  onManageModels?.call();
                },
                onRefresh: onRefresh,
              ),
            ),
          ),
        );
      },
    );
  }

  @override
  State<ModelSheet> createState() => _ModelSheetState();
}

class _ModelSheetState extends State<ModelSheet> {
  bool _providersPage = false;

  /// INFERRED from the recording: the header affordance is a chevron before
  /// the provider sub-list is opened and a refresh icon after returning.
  bool _visitedProviders = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    return Material(
      color: ModelSheet._cardColor,
      borderRadius: const BorderRadius.only(
        topLeft: Radius.circular(13),
        bottomLeft: Radius.circular(13),
      ),
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxHeight: 335),
        child: _providersPage ? _buildProviders(s) : _buildModels(s),
      ),
    );
  }

  Widget _buildModels(PaneStrings s) {
    final w = widget;
    return Column(mainAxisSize: MainAxisSize.min, children: [
      InkWell(
        key: const Key('model-provider-header'),
        onTap: _visitedProviders
            ? widget.onRefresh
            : () => setState(() {
                  _providersPage = true;
                  _visitedProviders = true;
                }),
        child: SizedBox(
          height: 41.5,
          child: Row(children: [
            const SizedBox(width: 15.1),
            const Icon(Icons.widgets_outlined,
                size: 17, color: ModelSheet._titleColor),
            const SizedBox(width: 9.4),
            BidiText(w.provider.label,
                style: const TextStyle(
                    fontSize: 14.1,
                    fontWeight: FontWeight.w600,
                    color: ModelSheet._titleColor)),
            if (w.provider.chip != null) ...[
              const SizedBox(width: 6.6),
              _chip(w.provider.chip!),
            ],
            const Spacer(),
            Icon(
                _visitedProviders
                    ? Icons.refresh
                    : Icons.chevron_right,
                size: 15,
                color: ModelSheet._checkColor),
            const SizedBox(width: 13.2),
          ]),
        ),
      ),
      const Divider(
          height: 1, thickness: 1, color: ModelSheet._dividerColor),
      Padding(
        padding: const EdgeInsets.fromLTRB(15.1, 9.4, 15.1, 3.8),
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: BidiText(s.t('modelSheetModels'),
              style: const TextStyle(
                  fontSize: 10.4,
                  letterSpacing: 0.6,
                  color: ModelSheet._labelColor)),
        ),
      ),
      _lazyRows(
        count: w.models.length,
        extent: 34.9,
        row: (i) {
            final m = w.models[i];
            return
              InkWell(
                key: Key('model-row-${m.id}'),
                onTap: w.onModel == null ? null : () => w.onModel!(m),
                child: SizedBox(
                  height: 34.9,
                  child: Row(children: [
                    const SizedBox(width: 15.1),
                    BidiText(m.label,
                        style: const TextStyle(
                            fontSize: 13.2,
                            color: ModelSheet._titleColor)),
                    for (final c in m.chips) ...[
                      const SizedBox(width: 6.6),
                      _chip(c),
                    ],
                    const Spacer(),
                    if (m.id == w.selectedModelId)
                      const Padding(
                        padding: EdgeInsetsDirectional.only(end: 13.2),
                        child: Icon(Icons.check,
                            size: 15, color: ModelSheet._checkColor),
                      ),
                  ]),
                ),
              );
        },
      ),
      const Divider(
          height: 1, thickness: 1, color: ModelSheet._dividerColor),
      if (w.effortLevels.isNotEmpty) ...[
        SizedBox(
          height: 32,
          child: Row(children: [
            const SizedBox(width: 15.1),
            BidiText(s.t('modelSheetEffort'),
                style: const TextStyle(
                    fontSize: 11.8, color: ModelSheet._labelColor)),
            const SizedBox(width: 7.5),
            BidiText(w.effortLevels[w.effortIndex],
                style: const TextStyle(
                    fontSize: 11.8,
                    fontWeight: FontWeight.w600,
                    color: ModelSheet._titleColor)),
            const Spacer(),
            if (w.effortShortcut != null)
              Padding(
                padding: const EdgeInsetsDirectional.only(end: 13.2),
                child: _chip(w.effortShortcut!),
              ),
          ]),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(15.1, 0, 15.1, 11.3),
          child: _EffortSlider(
            levels: w.effortLevels.length,
            index: w.effortIndex,
            onChanged: w.onEffort,
          ),
        ),
      ],
    ]);
  }

  Widget _buildProviders(PaneStrings s) {
    final w = widget;
    return Column(mainAxisSize: MainAxisSize.min, children: [
      InkWell(
        key: const Key('model-provider-back'),
        onTap: () => setState(() => _providersPage = false),
        child: SizedBox(
          height: 41.5,
          child: Row(children: [
            const SizedBox(width: 13.2),
            const Icon(Icons.chevron_left,
                size: 17, color: ModelSheet._titleColor),
            const SizedBox(width: 4),
            BidiText(s.t('back'),
                style: const TextStyle(
                    fontSize: 13.2,
                    fontWeight: FontWeight.w600,
                    color: ModelSheet._titleColor)),
          ]),
        ),
      ),
      const Divider(
          height: 1, thickness: 1, color: ModelSheet._dividerColor),
      _lazyRows(
        count: w.providers.length,
        extent: 32,
        row: (i) {
            final p = w.providers[i];
            return
              InkWell(
                key: Key('provider-row-${p.id}'),
                onTap:
                    w.onProvider == null ? null : () => w.onProvider!(p),
                child: SizedBox(
                  height: 32,
                  child: Row(children: [
                    const SizedBox(width: 15.1),
                    BidiText(p.label,
                        style: const TextStyle(
                            fontSize: 13.2,
                            color: ModelSheet._titleColor)),
                    if (p.chip != null) ...[
                      const SizedBox(width: 6.6),
                      _chip(p.chip!),
                    ],
                    const Spacer(),
                    if (p.id == w.activeProviderId)
                      const Padding(
                        padding: EdgeInsetsDirectional.only(end: 13.2),
                        child: Icon(Icons.check,
                            size: 15, color: ModelSheet._checkColor),
                      ),
                  ]),
                ),
              );
        },
      ),
      const Divider(
          height: 1, thickness: 1, color: ModelSheet._dividerColor),
      InkWell(
        key: const Key('model-manage-models'),
        onTap: w.onManageModels,
        child: SizedBox(
          height: 37.7,
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: Padding(
              padding: const EdgeInsetsDirectional.only(start: 15.1),
              child: BidiText(s.t('modelSheetManage'),
                  style: const TextStyle(
                      fontSize: 13.2, color: ModelSheet._titleColor)),
            ),
          ),
        ),
      ),
    ]);
  }

  /// Lazy fixed-height rows that keep the old look: the list is as tall as
  /// its rows up to the space available, then scrolls (only visible rows
  /// are built).
  Widget _lazyRows({
    required int count,
    required double extent,
    required Widget Function(int) row,
  }) =>
      Flexible(
        child: LayoutBuilder(
          builder: (context, box) {
            final h = count * extent;
            return SizedBox(
              height: h < box.maxHeight ? h : box.maxHeight,
              child: ListView.builder(
                padding: EdgeInsets.zero,
                itemExtent: extent,
                itemCount: count,
                itemBuilder: (_, i) => row(i),
              ),
            );
          },
        ),
      );

  Widget _chip(String text) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 5.6, vertical: 1.9),
        decoration: BoxDecoration(
            color: ModelSheet._chipBg,
            borderRadius: BorderRadius.circular(4)),
        child: BidiText(text,
            style: const TextStyle(
                fontSize: 9.4, color: ModelSheet._chipText)),
      );
}

/// The effort slider: rounded gradient track (green -> turquoise -> blue,
/// sampled from the recording) with tick dots and a white thumb.
class _EffortSlider extends StatelessWidget {
  const _EffortSlider(
      {required this.levels, required this.index, this.onChanged});
  final int levels;
  final int index;
  final ValueChanged<int>? onChanged;

  @override
  Widget build(BuildContext context) {
    // The track reads along the reading direction: Min at the leading edge.
    // In RTL that is the right edge, so taps, the gradient, the ticks and the
    // thumb all mirror; the value at a given index does not change.
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return LayoutBuilder(builder: (context, c) {
      void jump(Offset local) {
        if (onChanged == null || levels < 2) return;
        var t = (local.dx / c.maxWidth).clamp(0.0, 1.0);
        if (rtl) t = 1 - t;
        onChanged!((t * (levels - 1)).round());
      }

      return GestureDetector(
        key: const Key('effort-slider'),
        onTapDown: (d) => jump(d.localPosition),
        onHorizontalDragUpdate: (d) => jump(d.localPosition),
        child: SizedBox(
          height: 24.5,
          width: c.maxWidth,
          child: CustomPaint(
            painter: _EffortSliderPainter(
                levels: levels,
                t: levels < 2 ? 0 : index / (levels - 1),
                rtl: rtl),
          ),
        ),
      );
    });
  }
}

class _EffortSliderPainter extends CustomPainter {
  _EffortSliderPainter(
      {required this.levels, required this.t, this.rtl = false});
  final int levels;
  final double t;
  final bool rtl;

  static const _stops = [
    Color(0xFF40BD71),
    Color(0xFF00BE8E),
    Color(0xFF00B8BA),
    Color(0xFF07A4DC),
    Color(0xFF008EFB),
  ];

  @override
  void paint(Canvas canvas, Size size) {
    final track = RRect.fromRectAndRadius(
        Rect.fromLTWH(0, 0, size.width, size.height),
        Radius.circular(size.height / 2));
    canvas.drawRRect(
        track,
        Paint()
          ..shader = LinearGradient(
                  colors: rtl ? _stops.reversed.toList() : _stops)
              .createShader(track.outerRect));
    // Tick dots, evenly spaced, brighter than the track beneath.
    final dot = Paint()..color = const Color(0x66FFFFFF);
    for (var i = 1; i < levels; i++) {
      final x = size.width * (rtl ? 1 - i / levels : i / levels);
      canvas.drawCircle(Offset(x, size.height / 2), 1.6, dot);
    }
    // White thumb, diameter slightly over track height.
    final thumbR = size.height / 2 + 1;
    final cx = (size.width - thumbR * 2) * (rtl ? 1 - t : t) + thumbR;
    canvas.drawCircle(Offset(cx, size.height / 2), thumbR,
        Paint()..color = const Color(0xFFFFFFFF));
  }

  @override
  bool shouldRepaint(_EffortSliderPainter old) =>
      old.t != t || old.levels != levels || old.rtl != rtl;
}
