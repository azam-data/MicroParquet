#!/usr/bin/env python3
"""Builds a labelled 4x4 contact sheet from a directory of canonical screen PNGs,
or a before/after side-by-side comparison contact sheet between two phase directories.

Usage:
  contact_sheet.py <shots_dir> <suffix: "" | "-dark"> <out_png>
  contact_sheet.py --compare <before_dir> <after_dir> <suffix: "" | "-dark"> <out_png>
"""
import os
import sys
from PIL import Image, ImageDraw


SCREENS = [
    ("s01_start", "S01 Start"),
    ("s02_data_table", "S02 Data table"),
    ("s03_schema_dialog", "S03 Schema dialog"),
    ("s04_pivot_builder", "S04 Pivot builder"),
    ("s05_chart_studio", "S05 Chart studio"),
    ("s06_chart_tab", "S06 Chart tab"),
    ("s07_dashboard_12", "S07 12-tile dashboard"),
    ("s08_report_view", "S08 Report view"),
    ("s09_model", "S09 Model"),
    ("s10_assistant", "S10 Assistant"),
    ("s11_settings", "S11 Settings"),
    ("s12_command_palette", "S12 Command palette"),
    ("s13_export_dialog", "S13 Export dialog"),
    ("s14_notices", "S14 Notices"),
    ("s15_explore_result", "S15 Explore (baseline)"),
    ("s16_kit_gallery", "S16 Kit gallery (baseline)"),
]


def build_grid(shots_dir: str, suffix: str, out_png: str) -> None:
    thumb_w, thumb_h = 440, 247
    label_h = 26
    pad = 16
    cols, rows = 4, 4
    dark = suffix == "-dark"
    bg = (24, 28, 36) if dark else (238, 241, 246)
    fg = (230, 236, 245) if dark else (25, 35, 48)
    border = (60, 68, 82) if dark else (196, 204, 216)

    sheet_w = pad + cols * (thumb_w + pad)
    sheet_h = pad + rows * (thumb_h + label_h + pad)
    sheet = Image.new("RGB", (sheet_w, sheet_h), bg)
    draw = ImageDraw.Draw(sheet)

    for idx, (stem, title) in enumerate(SCREENS):
        r, c = divmod(idx, cols)
        x = pad + c * (thumb_w + pad)
        y = pad + r * (thumb_h + label_h + pad)
        draw.text((x + 2, y + 4), title, fill=fg)
        img_path = os.path.join(shots_dir, f"{stem}{suffix}.png")
        box = (x, y + label_h, x + thumb_w, y + label_h + thumb_h)
        if os.path.exists(img_path):
            im = Image.open(img_path).convert("RGB").resize((thumb_w, thumb_h), Image.Resampling.LANCZOS)
            sheet.paste(im, (x, y + label_h))
        else:
            draw.rectangle(box, fill=(80, 40, 40))
            draw.text((x + 12, y + label_h + 12), f"MISSING: {stem}{suffix}.png", fill=(255, 220, 220))
        draw.rectangle([box[0] - 1, box[1] - 1, box[2], box[3]], outline=border)

    os.makedirs(os.path.dirname(os.path.abspath(out_png)), exist_ok=True)
    sheet.save(out_png)


def build_compare(before_dir: str, after_dir: str, suffix: str, out_png: str) -> None:
    thumb_w, thumb_h = 440, 247
    label_h = 24
    pad = 14
    dark = suffix == "-dark"
    bg = (24, 28, 36) if dark else (238, 241, 246)
    fg = (230, 236, 245) if dark else (25, 35, 48)
    border = (60, 68, 82) if dark else (196, 204, 216)

    sheet_w = pad + 2 * (thumb_w + pad)
    sheet_h = pad + len(SCREENS) * (thumb_h + label_h + pad)
    sheet = Image.new("RGB", (sheet_w, sheet_h), bg)
    draw = ImageDraw.Draw(sheet)

    for idx, (stem, title) in enumerate(SCREENS):
        y = pad + idx * (thumb_h + label_h + pad)
        for col, (label, d) in enumerate([("BEFORE", before_dir), ("AFTER", after_dir)]):
            x = pad + col * (thumb_w + pad)
            draw.text((x + 2, y + 4), f"{title} — {label}", fill=fg)
            p = os.path.join(d, f"{stem}{suffix}.png")
            if os.path.exists(p):
                im = Image.open(p).convert("RGB").resize((thumb_w, thumb_h), Image.Resampling.LANCZOS)
                sheet.paste(im, (x, y + label_h))
            draw.rectangle([x - 1, y + label_h - 1, x + thumb_w, y + label_h + thumb_h], outline=border)

    os.makedirs(os.path.dirname(os.path.abspath(out_png)), exist_ok=True)
    sheet.save(out_png)


def main() -> None:
    if len(sys.argv) >= 2 and sys.argv[1] == "--compare":
        build_compare(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5])
    else:
        build_grid(sys.argv[1], sys.argv[2], sys.argv[3])


if __name__ == "__main__":
    main()
