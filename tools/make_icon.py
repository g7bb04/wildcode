#!/usr/bin/env python3
"""Generate the Ye IDE icon set from one drawing routine.

Outputs (repository root):
  assets/icon.png      1024x1024 master artwork
  assets/icon.ico      Windows icon, 16..256 px entries (embedded by build.rs)
  assets/icon64.rgba   64x64 raw RGBA for the runtime window icon

Usage:  py tools/make_icon.py
Requires Pillow:  py -m pip install pillow
"""

from __future__ import annotations

import struct
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"

SIZE = 1024
RADIUS = 190

# Palette: dark blue-grey panel, emerald chip, mint "Y".
PANEL_TOP = (26, 44, 66)
PANEL_BOTTOM = (12, 20, 34)
CHIP = (60, 230, 160)
CHIP_PIN = (43, 184, 134)
Y_TOP = (168, 255, 224)
Y_BOTTOM = (31, 201, 126)

# Chip outline box and stroke.
CHIP_BOX = (262, 262, 762, 762)
CHIP_STROKE = 28
CHIP_RADIUS = 64
PIN_LEN = 74
PIN_WIDTH = 22
PIN_FRACTIONS = (0.24, 0.41, 0.59, 0.76)

# The "Y" of Ye (pinyin of 野): two arms meeting a stem, drawn as three
# thick round-capped strokes that fit inside the chip outline.
Y_LEFT = (340, 328)
Y_RIGHT = (684, 328)
Y_JOIN = (512, 512)
Y_BOTTOM_PT = (512, 696)
Y_STROKE = 76

ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
RUNTIME_ICON_SIZE = 64


def vertical_gradient(size: int, top, bottom) -> Image.Image:
    strip = Image.new("RGB", (1, size))
    px = strip.load()
    for y in range(size):
        t = y / (size - 1)
        px[0, y] = tuple(round(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
    return strip.resize((size, size), Image.Resampling.NEAREST)


def rounded_mask(size: int, radius: int) -> Image.Image:
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, size - 1, size - 1], radius=radius, fill=255
    )
    return mask


def thick_line(draw: ImageDraw.ImageDraw, p0, p1, width: int, fill) -> None:
    draw.line([p0, p1], fill=fill, width=width)
    r = width / 2
    for x, y in (p0, p1):
        draw.ellipse([x - r, y - r, x + r, y + r], fill=fill)


def draw_chip(draw: ImageDraw.ImageDraw) -> None:
    """Crisp chip outline plus its pins."""
    left, top, right, bottom = CHIP_BOX
    draw.rounded_rectangle(
        [left, top, right, bottom],
        radius=CHIP_RADIUS,
        outline=CHIP,
        width=CHIP_STROKE,
    )
    for frac in PIN_FRACTIONS:
        x = left + (right - left) * frac
        y = top + (bottom - top) * frac
        thick_line(draw, (x, top - PIN_LEN), (x, top + 8), PIN_WIDTH, CHIP_PIN)
        thick_line(draw, (x, bottom - 8), (x, bottom + PIN_LEN), PIN_WIDTH, CHIP_PIN)
        thick_line(draw, (left - PIN_LEN, y), (left + 8, y), PIN_WIDTH, CHIP_PIN)
        thick_line(draw, (right - 8, y), (right + PIN_LEN, y), PIN_WIDTH, CHIP_PIN)


def chip_mask(size: int) -> Image.Image:
    mask = Image.new("L", (size, size), 0)
    draw_chip(ImageDraw.Draw(mask))
    return mask


def draw_y(draw: ImageDraw.ImageDraw, fill, width: int = Y_STROKE) -> None:
    """The Ye initial: left arm, right arm and stem of the letter Y."""
    thick_line(draw, Y_LEFT, Y_JOIN, width, fill)
    thick_line(draw, Y_RIGHT, Y_JOIN, width, fill)
    thick_line(draw, Y_JOIN, Y_BOTTOM_PT, width, fill)


def draw_icon() -> Image.Image:
    # Background panel with a soft top-left sheen.
    base = vertical_gradient(SIZE, PANEL_TOP, PANEL_BOTTOM).convert("RGBA")
    sheen_mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(sheen_mask).ellipse([-320, -520, 1120, 480], fill=26)
    sheen_mask = sheen_mask.filter(ImageFilter.GaussianBlur(160))
    sheen = Image.new("RGBA", (SIZE, SIZE), (255, 255, 255, 0))
    sheen.putalpha(sheen_mask)
    base = Image.alpha_composite(base, sheen)

    # Chip glow, then the crisp chip and pins.
    chip_outline = Image.new("L", (SIZE, SIZE), 0)
    left, top, right, bottom = CHIP_BOX
    ImageDraw.Draw(chip_outline).rounded_rectangle(
        [left, top, right, bottom],
        radius=CHIP_RADIUS,
        outline=255,
        width=CHIP_STROKE,
    )
    # Pins live on a separate layer so their round caps survive the blur.
    pins = Image.new("L", (SIZE, SIZE), 0)
    pin_draw = ImageDraw.Draw(pins)
    for frac in PIN_FRACTIONS:
        x = left + (right - left) * frac
        y = top + (bottom - top) * frac
        thick_line(pin_draw, (x, top - PIN_LEN), (x, top + 8), PIN_WIDTH, 255)
        thick_line(pin_draw, (x, bottom - 8), (x, bottom + PIN_LEN), PIN_WIDTH, 255)
        thick_line(pin_draw, (left - PIN_LEN, y), (left + 8, y), PIN_WIDTH, 255)
        thick_line(pin_draw, (right - 8, y), (right + PIN_LEN, y), PIN_WIDTH, 255)
    chip_glow_mask = ImageChops.add(chip_outline, pins)
    chip_glow_mask = chip_glow_mask.filter(ImageFilter.GaussianBlur(24))
    chip_glow = Image.new("RGBA", (SIZE, SIZE), CHIP + (0,))
    chip_glow.putalpha(chip_glow_mask.point(lambda v: min(255, int(v * 0.75))))
    base = Image.alpha_composite(base, chip_glow)

    chip_layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    draw_chip(ImageDraw.Draw(chip_layer))
    base = Image.alpha_composite(base, chip_layer)

    # The Y of Ye with its own glow, drawn over the chip.
    y_mask = Image.new("L", (SIZE, SIZE), 0)
    draw_y(ImageDraw.Draw(y_mask), 255)
    y_glow = y_mask.filter(ImageFilter.GaussianBlur(46))
    y_glow = y_glow.point(lambda v: min(255, int(v * 0.75)))
    y_glow_layer = Image.new("RGBA", (SIZE, SIZE), Y_BOTTOM + (0,))
    y_glow_layer.putalpha(y_glow)
    base = Image.alpha_composite(base, y_glow_layer)

    grad = vertical_gradient(SIZE, Y_TOP, Y_BOTTOM).convert("RGBA")
    y_layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    y_layer.paste(grad, (0, 0), y_mask)
    base = Image.alpha_composite(base, y_layer)

    # Finally round the corners.
    base.putalpha(rounded_mask(SIZE, RADIUS))
    return base


def ico_entry(img: Image.Image) -> bytes:
    """Pack one RGBA image as an uncompressed 32-bit BMP icon entry."""
    size = img.size[0]
    header = struct.pack(
        "<IiiHHIIiiII",
        40,  # BITMAPINFOHEADER size
        size,
        size * 2,  # height counts XOR + AND
        1,  # planes
        32,  # bits per pixel
        0,  # BI_RGB
        size * size * 4,
        0,
        0,
        0,
        0,
    )
    pixels = img.load()
    rows = []
    for y in range(size - 1, -1, -1):  # bottom-up
        row = bytearray()
        for x in range(size):
            r, g, b, a = pixels[x, y]
            row += bytes((b, g, r, a))
        rows.append(bytes(row))
    stride = ((size + 31) // 32) * 4  # AND mask padded to 32-bit rows
    and_mask = b"\x00" * (stride * size)
    return header + b"".join(rows) + and_mask


def write_ico(master: Image.Image, path: Path) -> None:
    entries = []
    for size in ICO_SIZES:
        frame = master.resize((size, size), Image.Resampling.LANCZOS)
        entries.append((size, ico_entry(frame.convert("RGBA"))))

    count = len(entries)
    out = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    directory = b""
    for size, data in entries:
        directory += struct.pack(
            "<BBBBHHII",
            size if size < 256 else 0,
            size if size < 256 else 0,
            0,  # palette colors
            0,  # reserved
            1,  # color planes
            32,  # bits per pixel
            len(data),
            offset,
        )
        offset += len(data)
    path.write_bytes(out + directory + b"".join(data for _, data in entries))


def main() -> int:
    ASSETS.mkdir(exist_ok=True)
    master = draw_icon()
    master.save(ASSETS / "icon.png")

    write_ico(master, ASSETS / "icon.ico")

    runtime = master.resize(
        (RUNTIME_ICON_SIZE, RUNTIME_ICON_SIZE), Image.Resampling.LANCZOS
    )
    (ASSETS / f"icon{RUNTIME_ICON_SIZE}.rgba").write_bytes(runtime.tobytes())

    print(f"wrote {ASSETS / 'icon.png'}")
    print(f"wrote {ASSETS / 'icon.ico'} ({', '.join(map(str, ICO_SIZES))} px)")
    print(f"wrote {ASSETS / ('icon%d.rgba' % RUNTIME_ICON_SIZE)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
