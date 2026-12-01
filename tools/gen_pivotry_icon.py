#!/usr/bin/env python3
"""Generate Pivotry app icons (SVG, PNG, raw RGBA, Windows ICO, macOS ICNS).

Design: Deep-teal rounded square (#138A80 -> #0A4F4A, matching DS1 Pivotry
Deep Teal) with a 2x2 pivot-grid motif whose top-right cell turns/lifts as a
bright mint-white diamond-accented tile, readable from 16px to 1024px.
"""
from __future__ import annotations

import io
import os
import struct
from pathlib import Path
from PIL import Image, ImageDraw

OUT_DIR = Path(__file__).resolve().parent.parent / "assets" / "icon"

SVG_CONTENT = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#138A80"/>
      <stop offset="1" stop-color="#0A4F4A"/>
    </linearGradient>
  </defs>
  <rect x="32" y="32" width="960" height="960" rx="210" fill="url(#bg)"/>
  <!-- Bottom-left & bottom-right & top-left pivot grid cells -->
  <rect x="196" y="216" width="276" height="276" rx="52" fill="#FFFFFF"/>
  <rect x="196" y="532" width="276" height="276" rx="52" fill="#99F6E4"/>
  <rect x="512" y="532" width="276" height="276" rx="52" fill="#5EEAD4"/>
  <!-- Top-right turning pivot cell -->
  <g transform="translate(674 330) rotate(15)">
    <rect x="-132" y="-132" width="264" height="264" rx="52" fill="#FFFFFF"/>
    <rect x="-48" y="-48" width="96" height="96" rx="22" fill="#0F766E"/>
  </g>
</svg>
"""


def render_master(size: int = 1024) -> Image.Image:
    """Render the Pivotry icon at high resolution with supersampled antialiasing."""
    ss = size * 2
    img = Image.new("RGBA", (ss, ss), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    # Rounded square mask with vertical gradient (#138A80 -> #0A4F4A)
    margin = int(ss * 32 / 1024)
    radius = int(ss * 210 / 1024)
    grad = Image.new("RGBA", (ss, ss), (0, 0, 0, 0))
    gdraw = ImageDraw.Draw(grad)
    top_rgb = (0x13, 0x8A, 0x80)
    bot_rgb = (0x0A, 0x4F, 0x4A)
    span = max(1, ss - 2 * margin)
    for y in range(margin, ss - margin):
        t = (y - margin) / span
        r = int(round(top_rgb[0] * (1.0 - t) + bot_rgb[0] * t))
        g = int(round(top_rgb[1] * (1.0 - t) + bot_rgb[1] * t))
        b = int(round(top_rgb[2] * (1.0 - t) + bot_rgb[2] * t))
        gdraw.line([(margin, y), (ss - margin, y)], fill=(r, g, b, 255))

    mask = Image.new("L", (ss, ss), 0)
    mdraw = ImageDraw.Draw(mask)
    mdraw.rounded_rectangle([margin, margin, ss - margin, ss - margin], radius=radius, fill=255)
    img.paste(grad, (0, 0), mask)

    def s(v: float) -> int:
        return int(round(ss * v / 1024.0))

    # Static 3 cells of the 2x2 pivot grid
    cell_r = s(52)
    draw.rounded_rectangle([s(196), s(216), s(472), s(492)], radius=cell_r, fill=(255, 255, 255, 255))
    draw.rounded_rectangle([s(196), s(532), s(472), s(808)], radius=cell_r, fill=(0x99, 0xF6, 0xE4, 255))
    draw.rounded_rectangle([s(512), s(532), s(788), s(808)], radius=cell_r, fill=(0x5E, 0xEA, 0xD4, 255))

    # Top-right turning cell rotated 15 deg clockwise
    tile_box = s(400)
    tile = Image.new("RGBA", (tile_box, tile_box), (0, 0, 0, 0))
    tdraw = ImageDraw.Draw(tile)
    cx = tile_box // 2
    half = s(132)
    tdraw.rounded_rectangle([cx - half, cx - half, cx + half, cx + half], radius=cell_r, fill=(255, 255, 255, 255))
    ihalf = s(48)
    tdraw.rounded_rectangle([cx - ihalf, cx - ihalf, cx + ihalf, cx + ihalf], radius=s(22), fill=(0x0F, 0x76, 0x6E, 255))
    tile = tile.rotate(-15, resample=Image.Resampling.BICUBIC, expand=False)
    px = s(674) - cx
    py = s(330) - cx
    img.alpha_composite(tile, (px, py))

    return img.resize((size, size), Image.Resampling.LANCZOS)


def write_icns(master: Image.Image, dest: Path) -> None:
    """Write a standard macOS ICNS file containing PNG-encoded 128, 256, and 512px icons."""
    chunks = []
    for tag, px in [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512)]:
        buf = io.BytesIO()
        master.resize((px, px), Image.Resampling.LANCZOS).save(buf, format="PNG")
        data = buf.getvalue()
        chunks.append(tag + struct.pack(">I", len(data) + 8) + data)
    body = b"".join(chunks)
    header = b"icns" + struct.pack(">I", len(body) + 8)
    dest.write_bytes(header + body)


def main() -> None:
    os.makedirs(OUT_DIR, exist_ok=True)
    (OUT_DIR / "pivotry.svg").write_text(SVG_CONTENT, encoding="utf-8")

    master = render_master(1024)
    img256 = master.resize((256, 256), Image.Resampling.LANCZOS)
    img256.save(OUT_DIR / "pivotry_256.png", format="PNG")
    (OUT_DIR / "pivotry_icon_256.rgba").write_bytes(img256.tobytes())

    master.save(
        OUT_DIR / "pivotry.ico",
        format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    write_icns(master, OUT_DIR / "pivotry.icns")
    print("Generated Pivotry icon assets in", OUT_DIR)


if __name__ == "__main__":
    main()
