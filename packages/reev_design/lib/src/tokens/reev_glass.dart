import 'package:material_ui/material_ui.dart';

/// Glassmorphism tokens. Product direction: glass everywhere, in the style
/// of the OtlobX floating header. Convention (shared with the tool-cards
/// implementation):
///  * Real backdrop blur only on the floating header and bottom nav: ONE
///    blurred layer per bar, sigma default 9, hard cap 12 (mobile GPU budget).
///  * Every other glass surface is FakeGlass: translucent tint + top
///    highlight + 1px light border, NO BackdropFilter.
///  * Under MediaQuery.highContrast glass drops to an opaque tint.
///
/// OtlobX reference values (liquid glass header): tint rgba(255,251,245,.6),
/// blur(18px) saturate(1.6), white 60% border, soft shadow, 52px height,
/// 20px radius. The tint/border hexes are replaced by Zai theme colors here;
/// blur is capped to the agreed budget (Flutter BackdropFilter has no
/// saturate; the tint carries the brightness instead).
class ReevGlass extends ThemeExtension<ReevGlass> {
  const ReevGlass({
    required this.headerTint,
    required this.headerTintOpaque,
    required this.headerBorder,
    required this.headerHighlight,
    required this.headerShadow,
    required this.surfaceTint,
    required this.surfaceBorder,
    required this.surfaceHighlight,
    this.headerHeight = 52,
    this.headerRadius = 20,
    this.headerGap = 10,
    this.headerTop = 4,
    this.blurSigma = 9,
    this.maxBlurSigma = 12,
    this.underlayAlpha = 0.985,
    this.rimLight = const Color(0x40FFFFFF),
    this.rimDim = const Color(0x0FFFFFFF),
    this.sheenTop = const Color(0x12FFFFFF),
    this.sheenBottom = const Color(0x05FFFFFF),
    this.liquidShadow = const [
      BoxShadow(color: Color(0x59000000), offset: Offset(0, 8), blurRadius: 22),
    ],
    this.liquidBlurFillAlpha = 0.62,
  });

  /// Liquid Glass (neutral palette only). Inner 1px
  /// specular rim: [rimLight] at the top-start corner fading to [rimDim].
  final Color rimLight;
  final Color rimDim;

  /// Whisper-level neutral sheen (top to bottom) on glass fills; never a hue.
  final Color sheenTop;
  final Color sheenBottom;

  /// Soft outside-only shadow under floating glass.
  final List<BoxShadow> liquidShadow;

  /// Fill alpha used ONLY on the few surfaces that opt into real blur
  /// (header, nav, floating controls); everything else uses [underlayAlpha].
  final double liquidBlurFillAlpha;

  /// Header/nav blur tint (translucent).
  final Color headerTint;

  /// Solid substitute used with highContrast or when blur is unavailable.
  final Color headerTintOpaque;

  /// 1px light border on the blurred header.
  final Color headerBorder;

  /// Inner top highlight line color (liquid-glass edge).
  final Color headerHighlight;

  final List<BoxShadow> headerShadow;

  /// FakeGlass surface background (translucent tint, no blur).
  final Color surfaceTint;
  final Color surfaceBorder;

  /// Top-highlight gradient start for FakeGlass (fades to transparent).
  final Color surfaceHighlight;

  final double headerHeight;
  final double headerRadius;

  /// Inset from screen edges (otlobx --hdr-gap).
  final double headerGap;

  /// Offset below the safe-area top (otlobx --hdr-top).
  final double headerTop;

  /// Blur budget: default sigma and hard cap.
  final double blurSigma;
  final double maxBlurSigma;

  /// Minimum alpha of the fill under any glass surface. A translucent tint
  /// (0.6-0.85) let page text ghost through headers, buttons and panels;
  /// 0.985 (same as the session pane's PaneGlass) makes text behind fully
  /// illegible while keeping the tint hue. highContrast uses the opaque tint.
  final double underlayAlpha;

  Color _underlay(Color c) =>
      c.a >= underlayAlpha ? c : c.withValues(alpha: underlayAlpha);

  /// Fill for the floating header / nav bar.
  Color headerFill(bool highContrast) =>
      highContrast ? headerTintOpaque : _underlay(headerTint);

  /// Fill for FakeGlass surfaces (cards, sheets, dialogs, toasts, glass buttons).
  Color surfaceFill(bool highContrast) =>
      highContrast ? headerTintOpaque : _underlay(surfaceTint);

  static const zaiLight = ReevGlass(
    headerTint: Color(
      0xB3FFFFFF,
    ), // card white at 70% (was washed out at 60% on pale pages)
    headerTintOpaque: Color(0xFFFFFFFF),
    headerBorder: Color(0x99FFFFFF), // white 60%
    headerHighlight: Color(0xBFFFFFFF),
    headerShadow: [
      BoxShadow(color: Color(0x290D0D0D), offset: Offset(0, 8), blurRadius: 24),
    ],
    // Light mode: raised alpha + stronger border so glass reads on pale pages
    // (tool-cards feedback: 70% white on #F8F8F8 washed out).
    surfaceTint: Color(0xD9FFFFFF), // card white at 85%
    surfaceBorder: Color(0x400D0D0D), // border at 25%
    surfaceHighlight: Color(0x80FFFFFF),
    rimLight: Color(0xE6FFFFFF),
    rimDim: Color(0x66FFFFFF),
    sheenTop: Color(0x66FFFFFF),
    sheenBottom: Color(0x00FFFFFF),
    liquidShadow: [
      BoxShadow(color: Color(0x140D0D0D), offset: Offset(0, 3), blurRadius: 16),
    ],
    liquidBlurFillAlpha: 0.72,
  );

  static const zaiDark = ReevGlass(
    headerTint: Color(0x99202020), // panel #202020 at 60%
    headerTintOpaque: Color(0xFF202020),
    headerBorder: Color(0x26FFFFFF), // white ~15%
    headerHighlight: Color(0x1AFFFFFF),
    headerShadow: [
      BoxShadow(color: Color(0x66000000), offset: Offset(0, 8), blurRadius: 24),
    ],
    surfaceTint: Color(0xB32B2B2B), // card #2B2B2B at 70%
    surfaceBorder: Color(0x1AFFFFFF), // border token equivalent
    surfaceHighlight: Color(0x14FFFFFF),
  );

  double clampSigma(double sigma) => sigma.clamp(0, maxBlurSigma).toDouble();

  /// Space a page must reserve at the top when a floating header overlays it
  /// (otlobx --hdr-space; excludes the safe-area inset).
  double get headerSpace => headerTop + headerHeight + 12;

  @override
  ReevGlass copyWith({
    Color? headerTint,
    Color? headerTintOpaque,
    Color? headerBorder,
    Color? headerHighlight,
    List<BoxShadow>? headerShadow,
    Color? surfaceTint,
    Color? surfaceBorder,
    Color? surfaceHighlight,
    double? headerHeight,
    double? headerRadius,
    double? headerGap,
    double? headerTop,
    double? blurSigma,
    double? maxBlurSigma,
    double? underlayAlpha,
    Color? rimLight,
    Color? rimDim,
    Color? sheenTop,
    Color? sheenBottom,
    List<BoxShadow>? liquidShadow,
    double? liquidBlurFillAlpha,
  }) => ReevGlass(
    rimLight: rimLight ?? this.rimLight,
    rimDim: rimDim ?? this.rimDim,
    sheenTop: sheenTop ?? this.sheenTop,
    sheenBottom: sheenBottom ?? this.sheenBottom,
    liquidShadow: liquidShadow ?? this.liquidShadow,
    liquidBlurFillAlpha: liquidBlurFillAlpha ?? this.liquidBlurFillAlpha,
    headerTint: headerTint ?? this.headerTint,
    headerTintOpaque: headerTintOpaque ?? this.headerTintOpaque,
    headerBorder: headerBorder ?? this.headerBorder,
    headerHighlight: headerHighlight ?? this.headerHighlight,
    headerShadow: headerShadow ?? this.headerShadow,
    surfaceTint: surfaceTint ?? this.surfaceTint,
    surfaceBorder: surfaceBorder ?? this.surfaceBorder,
    surfaceHighlight: surfaceHighlight ?? this.surfaceHighlight,
    headerHeight: headerHeight ?? this.headerHeight,
    headerRadius: headerRadius ?? this.headerRadius,
    headerGap: headerGap ?? this.headerGap,
    headerTop: headerTop ?? this.headerTop,
    blurSigma: blurSigma ?? this.blurSigma,
    maxBlurSigma: maxBlurSigma ?? this.maxBlurSigma,
    underlayAlpha: underlayAlpha ?? this.underlayAlpha,
  );

  @override
  ReevGlass lerp(ThemeExtension<ReevGlass>? other, double t) {
    if (other is! ReevGlass) return this;
    return t < 0.5 ? this : other;
  }
}
