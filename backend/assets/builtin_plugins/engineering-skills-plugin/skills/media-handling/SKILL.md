---
name: media-handling
description: Inspect, convert, and extract media — images, audio, video — via ffmpeg/ffprobe and image tools. Use when the user shares media files or asks about durations, metadata, formats, thumbnails, or conversions.
---

# Media Handling

## Probe first (never guess what a file contains)

```bash
ffprobe -v quiet -print_format json -show_format -show_streams file.ext   # any A/V container
identify image.png            # ImageMagick: dimensions/format
file media.ext                # cheap first check
```

Report back: container, codecs, resolution/duration/bitrate, number of streams — then act on what the user actually wants.

## Common operations (ffmpeg)

- Convert/remux: `ffmpeg -i in.mov -c:v libx264 -crf 23 out.mp4` (crf ~23 quality/size balance).
- Extract audio: `ffmpeg -i in.mp4 -vn -c:a libmp3lame -q:a 2 out.mp3`.
- Trim without re-encode: `ffmpeg -ss 00:01:00 -to 00:02:00 -i in.mp4 -c copy out.mp4`.
- Thumbnail: `ffmpeg -ss 5 -i in.mp4 -frames:v 1 thumb.jpg` (5s in).
- Gif from clip: `ffmpeg -ss 3 -t 4 -i in.mp4 -vf "fps=10,scale=480:-1:flags=lanczos" out.gif`.
- Compress for sharing: scale down (`-vf scale=1280:-2`) + `-crf 26`.
- Screen-record frames → video: `ffmpeg -framerate 10 -i frame-%03d.png out.mp4`.

## Audio specifics

- Loudness normalize: `ffmpeg -i in.wav -af loudnorm -c:a libmp3lame out.mp3`.
- Transcription: if a speech tool is unavailable, extract a 16kHz mono wav (`-ar 16000 -ac 1`) — that's the standard input for transcription services/models.

## Images

- View them directly (agents can read images natively) before writing any analysis.
- Resize: `convert in.jpg -resize 1600x1600 out.jpg`. Compress: `-quality 82`.
- Screenshots for docs/UI: prefer PNG (lossless) for UI, JPEG for photos.

## Rules

- Never overwrite the user's source file — always write a new file.
- Check available disk space before long conversions; print the output path at the end.
- Long media: act on segments (`-ss`/`-t`) instead of loading everything.
