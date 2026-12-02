#!/usr/bin/env python3
"""Export REEV icon PNG densities from the SVG sources in assets/icon/.

Usage: python3 tool/export_icons.py [out_dir]   (default: build/icons)

Rasterizes with the first available backend: cairosvg, rsvg-convert, inkscape.
Composites foreground over background with Pillow when available, and writes
the Android adaptive-icon layer PNGs plus the Play store icon. The monochrome
layer is exported for the themed icon. SVG sources stay the source of truth;
never edit the PNGs by hand.
"""
import os
import shutil
import subprocess
import sys

ROOT = os.path.join(os.path.dirname(__file__), '..')
SRC = os.path.join(ROOT, 'assets', 'icon')
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, 'build', 'icons')

# density -> (adaptive layer px at 108dp, launcher px at 48dp, splash px)
DENSITIES = {
    'mdpi': (108, 48, 288 // 3),
    'hdpi': (162, 72, 288 // 2),
    'xhdpi': (216, 96, 192),
    'xxhdpi': (324, 144, 288),
    'xxxhdpi': (432, 192, 384),
}


def render(svg_path, px, out_path):
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    if shutil.which('cairosvg') or _try_import_cairosvg():
        import cairosvg
        cairosvg.svg2png(url=svg_path, write_to=out_path,
                         output_width=px, output_height=px)
    elif shutil.which('rsvg-convert'):
        subprocess.run(['rsvg-convert', '-w', str(px), '-h', str(px),
                        '-o', out_path, svg_path], check=True)
    elif shutil.which('inkscape'):
        subprocess.run(['inkscape', svg_path, '-w', str(px), '-h', str(px),
                        '-o', out_path], check=True)
    else:
        sys.exit('No SVG rasterizer: pip install cairosvg, or install '
                 'rsvg-convert / inkscape.')


def _try_import_cairosvg():
    try:
        import cairosvg  # noqa: F401
        return True
    except ImportError:
        return False


def composite(bg_png, fg_png, out_path):
    from PIL import Image
    bg = Image.open(bg_png).convert('RGBA')
    fg = Image.open(fg_png).convert('RGBA').resize(bg.size, Image.LANCZOS)
    bg.alpha_composite(fg)
    bg.save(out_path)


def main():
    bg = os.path.join(SRC, 'reev_icon_background.svg')
    fg = os.path.join(SRC, 'reev_icon_foreground.svg')
    mono = os.path.join(SRC, 'reev_icon_monochrome.svg')
    splash = os.path.join(SRC, 'reev_splash.svg')
    try:
        from PIL import Image  # noqa: F401
        have_pil = True
    except ImportError:
        have_pil = False
        print('Pillow not found: layers exported separately, no composites.')

    for name, (layer_px, launcher_px, splash_px) in DENSITIES.items():
        d = os.path.join(OUT, f'mipmap-{name}')
        render(bg, layer_px, os.path.join(d, 'ic_launcher_background.png'))
        render(fg, layer_px, os.path.join(d, 'ic_launcher_foreground.png'))
        render(mono, layer_px, os.path.join(d, 'ic_launcher_monochrome.png'))
        render(splash, splash_px, os.path.join(
            OUT, f'drawable-{name}', 'ic_splash.png'))
        if have_pil:
            composite(os.path.join(d, 'ic_launcher_background.png'),
                      os.path.join(d, 'ic_launcher_foreground.png'),
                      os.path.join(d, 'ic_launcher.png'))
    if have_pil:
        play = os.path.join(OUT, 'play-store')
        render(bg, 512, os.path.join(play, 'background_512.png'))
        render(fg, 512, os.path.join(play, 'foreground_512.png'))
        composite(os.path.join(play, 'background_512.png'),
                  os.path.join(play, 'foreground_512.png'),
                  os.path.join(play, 'ic_launcher_512.png'))
    print(f'Icons exported to {OUT}')


if __name__ == '__main__':
    main()
