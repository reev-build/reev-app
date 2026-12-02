---
name: video-render
description: Create and convert video and animation: ffmpeg for cutting, concatenating, encoding, GIFs and audio, and Manim for programmatic math/motion graphics. Use for rendering clips or motion graphics.
license: MIT
status: draft
---

# Video and motion graphics rendering

## ffmpeg (preferred, lightweight)
- Inspect: `ffprobe -hide_banner file.mp4`
- Trim without re-encode: `ffmpeg -ss 00:00:05 -to 00:00:15 -i in.mp4 -c copy out.mp4`
- Re-encode for sharing: `ffmpeg -i in.mov -c:v libx264 -crf 23 -preset veryfast -c:a aac out.mp4`
- Frames to video: `ffmpeg -framerate 30 -i frame_%04d.png -c:v libx264 -pix_fmt yuv420p out.mp4`
- Video to GIF: `ffmpeg -i in.mp4 -vf "fps=12,scale=480:-1:flip=0" out.gif`
- Extract audio: `ffmpeg -i in.mp4 -vn -c:a libmp3lame out.mp3`
- Burn subtitles: `-vf subtitles=subs.srt`
- Concatenate: list files in `list.txt` as `file 'a.mp4'`, then `ffmpeg -f concat -safe 0 -i list.txt -c copy out.mp4`

## Motion graphics with Pillow/numpy + ffmpeg
Draw each frame with Pillow, save numbered PNGs, then encode with ffmpeg. Works without Manim.

## Manim (optional)
`manim -ql scene.py SceneName` (low quality is fast; use `-qm` or `-qh` only if asked). Needs cairo and pango dev libs. LaTeX is needed only for MathTex; use `Text` otherwise.

## Notes
- Phone hardware: render low quality first, confirm with the user, then render final.
- Always write to a new file; check duration and size with ffprobe after.
- Do not install packages yourself: if a tool is missing, tell the user the skill needs setup.
