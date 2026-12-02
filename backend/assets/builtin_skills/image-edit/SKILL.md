---
name: image-edit
description: Edit, convert, resize, crop, composite and annotate images with ImageMagick or Pillow. Use when the user asks to modify a photo or image file.
license: MIT
status: draft
---

# Image editing

Use ImageMagick (`magick` or `convert`) for quick one-shot edits and Pillow (`from PIL import Image`) for scripted or pixel-level work.

## Workflow
1. Inspect first: `identify -verbose file | head -30`, or `Image.open(p).size, .mode`.
2. Never overwrite the original. Write to a new name, e.g. `photo_edit.png`.
3. Apply the edit, then verify by reading the output back (size, format) and viewing it.

## Common ImageMagick commands
- Resize keeping ratio: `magick in.jpg -resize 1280x1280\> out.jpg`
- Crop: `magick in.png -crop 800x600+100+50 +repage out.png`
- Convert format: `magick in.png out.webp`
- Rotate / flip: `-rotate 90`, `-flop`, `-flip`
- Brightness/contrast: `-brightness-contrast 10x15`; blur: `-blur 0x4`; grayscale: `-colorspace Gray`
- Text overlay: `magick in.jpg -gravity south -pointsize 48 -fill white -annotate +0+30 "Caption" out.jpg`
- Composite: `magick base.png overlay.png -gravity center -composite out.png`
- Batch: `mogrify -path out_dir -resize 50% *.jpg`

## Pillow
`Image.open`, `.resize`, `.crop((l,t,r,b))`, `.rotate`, `ImageEnhance`, `ImageDraw.text`, `.save`.

## Notes
- Arabic text: use a font with Arabic glyphs and shape/reorder it first (`arabic_reshaper` + `python-bidi`), otherwise letters render disconnected.
- Large images on a phone: resize before heavy filters.
- Preserve EXIF only when asked.
