#!/usr/bin/env python3
"""Fail when a screenshot is a blank frame.

The emu-screens lane captures a screen on a runner emulator and uploads it, and
a capture that caught nothing looked exactly like a screen that drew nothing:
on this app the dark background is pure black (#000000, app.dart `_pureBlack`),
so "the surface never presented a frame" and "the screen painted its background
and stopped" are the same pixels. Neither is evidence about the screen.

Two numbers separate a blank frame from a drawn one, and both are read off the
image rather than assumed:

  ink     the share of pixels that are not the frame's most common colour.
          A blank frame is one colour edge to edge. Measured over the content
          band: the blank 1080x2400 capture 0.000, real screens 0.08-0.23, an
          empty session (the emptiest real screen a test can build) 0.159.
  colours distinct colours in the band. Text and icons are antialiased, so a
          drawn screen has hundreds; a blank one has one. Measured: blank 1,
          real screens 183-295.

Stdlib only: the runner has no Pillow, and a check that needs a package
installed is a check that silently stops running. PNG decoding here is the
subset screencap produces (8-bit, non-interlaced, colour types 0/2/4/6).

Usage:
  scripts/check_shot.py shots/session-01.png [...]
  scripts/check_shot.py --min-ink 0.02 --min-colors 32 shots/*.png
Exit 0 when every file is a drawn frame, 1 when any is blank, 2 on a decode
problem (which is not a pass either).
"""
import argparse
import struct
import sys
import zlib


def decode_png(path):
    """(width, height, channels, bytes) for an 8-bit non-interlaced PNG."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    pos = 8
    idat = []
    w = h = depth = ctype = None
    interlace = 0
    while pos + 8 <= len(data):
        (length,) = struct.unpack(">I", data[pos:pos + 4])
        kind = data[pos + 4:pos + 8]
        body = data[pos + 8:pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            w, h, depth, ctype, _, _, interlace = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.append(body)
        elif kind == b"IEND":
            break
    if depth != 8:
        raise ValueError(f"bit depth {depth}, only 8 is handled")
    if interlace:
        raise ValueError("interlaced PNG")
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(ctype)
    if channels is None:
        raise ValueError(f"colour type {ctype}")
    raw = zlib.decompress(b"".join(idat))
    stride = w * channels
    out = bytearray(stride * h)
    prev = bytearray(stride)
    pos = 0
    for y in range(h):
        filt = raw[pos]
        pos += 1
        line = bytearray(raw[pos:pos + stride])
        pos += stride
        if filt == 1:      # Sub
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 0xFF
        elif filt == 2:    # Up
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif filt == 3:    # Average
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 0xFF
        elif filt == 4:    # Paeth
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = prev[i]
                c = prev[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 0xFF
        elif filt != 0:
            raise ValueError(f"filter {filt}")
        out[y * stride:(y + 1) * stride] = line
        prev = line
    return w, h, channels, bytes(out)


def stats(path, band_top=0.06, band_bottom=0.93):
    """Stats over the content band, not the whole frame.

    The status and navigation bars are drawn by Android, not by the app, and on
    a light system UI they put enough ink in the frame to hide a screen that
    drew nothing (a blank capture measured 0.007 ink whole-frame, all of it in
    the bars). The band starts below the status bar and stops above the
    navigation bar.
    """
    w, h, channels, px = decode_png(path)
    y0, y1 = int(h * band_top), int(h * band_bottom)
    counts = {}
    for y in range(y0, y1):
        row = px[y * w * channels:(y + 1) * w * channels]
        for i in range(0, len(row), channels):
            key = row[i:i + channels]
            counts[key] = counts.get(key, 0) + 1
    total = (y1 - y0) * w
    top = max(counts.values())
    return {
        "path": path,
        "size": f"{w}x{h}",
        "colours": len(counts),
        "ink": (total - top) / total,
        "top": "#" + "".join(f"{b:02x}" for b in max(counts, key=counts.get)),
    }


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--min-ink", type=float, default=0.01)
    ap.add_argument("--band-top", type=float, default=0.06)
    ap.add_argument("--band-bottom", type=float, default=0.93)
    ap.add_argument("--min-colours", type=int, default=24)
    ap.add_argument("shots", nargs="+")
    a = ap.parse_args(argv)
    bad = 0
    for path in a.shots:
        try:
            s = stats(path, a.band_top, a.band_bottom)
        except Exception as e:  # noqa: BLE001 - a decode problem is its own outcome
            print(f"SHOT {path}: could not read ({e}) - nothing was checked")
            bad += 1
            continue
        ok = s["ink"] >= a.min_ink and s["colours"] >= a.min_colours
        verdict = "drawn" if ok else "BLANK"
        print(f"SHOT {path}: {verdict} {s['size']} ink={s['ink']:.3f} "
              f"colours={s['colours']} dominant={s['top']} "
              f"(needs ink>={a.min_ink} colours>={a.min_colours})")
        if not ok:
            bad += 1
    if bad:
        print(f"{bad} of {len(a.shots)} captures drew nothing: the screen never "
              "presented, or it presented an empty frame. This is not a green.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
