import 'package:material_ui/material_ui.dart';

/// Palette for the hero visuals, from openWorkspacePageThemeHero.tsx
/// (zai light / zai dark resolved variants).
class ReevHeroPalette {
  const ReevHeroPalette({
    required this.meshBase,
    required this.meshLight,
    required this.heading,
    required this.description,
  });

  final Color meshBase;
  final Color meshLight;
  final Color heading;
  final Color description;

  static const zaiLight = ReevHeroPalette(
    meshBase: Color(0xFFF8F8F8),
    meshLight: Color(0xFF80BEFF),
    heading: Color(0xFF0D0D0D),
    description: Color(0xCC5C5C5C), // text-[#5C5C5C] at /80 alpha
  );

  static const zaiDark = ReevHeroPalette(
    meshBase: Color(0xFF001D3D),
    meshLight: Color(0xFF80BEFF),
    heading: Color(0xFFF8F8F8),
    description: Color(0xFFADADAD),
  );

  static ReevHeroPalette of(BuildContext context) =>
      Theme.of(context).brightness == Brightness.dark ? zaiDark : zaiLight;
}

/// Hero backdrop. The web renders an animated WebGL gradient mesh
/// (onboardingMeshRenderer.ts, 24fps, paused under reduced motion); the
/// Flutter port uses a static two-stop radial blend of the same palette
/// colors. Documented approximation: no animation, same colors and mood.
class ReevHeroVisual extends StatelessWidget {
  const ReevHeroVisual({super.key, this.borderRadius, this.child});

  final BorderRadius? borderRadius;
  final Widget? child;

  @override
  Widget build(BuildContext context) {
    final palette = ReevHeroPalette.of(context);
    return ClipRRect(
      borderRadius: borderRadius ?? BorderRadius.zero,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: palette.meshBase,
          gradient: RadialGradient(
            center: const Alignment(0.6, -0.7),
            radius: 1.4,
            colors: [
              palette.meshLight.withValues(alpha: 0.55),
              palette.meshBase,
            ],
            stops: const [0.0, 0.75],
          ),
        ),
        child: child,
      ),
    );
  }
}

/// Brand logo shell used on the welcome and login screens: fixed dark
/// gradient background (linear-gradient(180deg,#000000 0%,#151718 100%)),
/// 10%-white inner border, white foreground. Intentionally does NOT follow
/// the light theme (original comment: the border would be too heavy).
class ReevBrandLogoShell extends StatelessWidget {
  const ReevBrandLogoShell({
    super.key,
    required this.size,
    required this.child,
    this.semanticLabel,
  });

  final double size;
  final Widget child;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final radius = BorderRadius.circular(size * (16 / 64));
    return Semantics(
      label: semanticLabel,
      image: true,
      child: Container(
        width: size,
        height: size,
        decoration: BoxDecoration(
          gradient: const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color(0xFF000000), Color(0xFF151718)],
          ),
          borderRadius: radius,
          border: Border.all(color: const Color(0x1AFFFFFF)),
          boxShadow: [
            BoxShadow(
              color: const Color(0xFF000000).withValues(alpha: 0.2),
              blurRadius: size / 4,
              offset: Offset(0, size / 16),
            ),
          ],
        ),
        alignment: Alignment.center,
        child: IconTheme.merge(
          data: IconThemeData(color: Colors.white, size: size * 0.55),
          child: child,
        ),
      ),
    );
  }
}
