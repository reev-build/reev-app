# App icon, splash and adaptive icon pipeline

SVG sources are the single source of truth; PNGs are generated, never edited.

## Sources (assets/icon/)

- reev_icon_background.svg: 108x108 neutral dark with a whisper sheen.
- reev_icon_foreground.svg: 108x108 panda inside the 66dp adaptive safe zone
  (0.58x scale of the brand geometry, light-outlined ears so the silhouette
  reads on the dark background).
- reev_icon_monochrome.svg: panda silhouette, single color, for the Android
  13 themed icon.
- reev_splash.svg: 288x288 panda for the Android 12+ splash screen.
- assets/brand/reev_panda.svg: the full-color mascot (empty states,
  onboarding).

## Export

    python3 tool/export_icons.py [out_dir]   # default build/icons

Rasterizes with cairosvg, rsvg-convert or inkscape (first found) and
composites with Pillow:

- mipmap-{mdpi..xxxhdpi}/ic_launcher.png (48-192px, foreground over
  background)
- ic_launcher_foreground/background/monochrome.png at each 108dp density
- drawable-{density}/ic_splash.png
- play-store/ic_launcher_512.png

## Wiring (android/app)

- res/mipmap-anydpi-v26/ic_launcher.xml:
  adaptive-icon with background @mipmap/ic_launcher_background, foreground
  @mipmap/ic_launcher_foreground, monochrome @mipmap/ic_launcher_monochrome.
- Legacy ic_launcher.png files come from the per-density composites.
- Splash: styles.xml windowSplashScreenBackground #121316,
  windowSplashScreenAnimatedIcon @drawable/ic_splash; keep the panda within
  the inner 2/3 so the circular mask never crops it.

## Rules

- The monochrome layer must stay a pure silhouette: Android tints it.
- Never add hue to the background; the sheen stays neutral.
- Re-run the script after any SVG change and commit only the SVGs.
