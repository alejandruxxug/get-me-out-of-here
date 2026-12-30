#!/usr/bin/env python3
"""Draws the icon and the animated banner, pixel by pixel. Needs Pillow.

    python3 docs/art/make_art.py
"""

import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
FONT = HERE.parent.parent / "app/assets/fonts/Jersey10-Regular.ttf"

INK, NIGHT, DUSK, EDGE = "#120e26", "#1a1238", "#2c2058", "#4a3a8c"
CREAM, WARM, LAMP, MINT, QUIET = "#fff4e0", "#ffa866", "#ffd58a", "#7fe0b0", "#b9a8e8"
GROUND, GROUND_2, WOOD, STEEL, STEEL_2 = "#3b2a5e", "#2a1d48", "#c07a4a", "#d8d4ee", "#9a92c4"


# x, top and width of each building
CITY = [(256, 78, 11), (268, 64, 13), (282, 48, 14), (297, 70, 11), (309, 58, 11)]


def door(d, x, y):
    """An open door with light coming out. 16 x 24."""
    d.rectangle((x, y, x + 15, y + 23), fill=INK)
    d.rectangle((x + 1, y + 1, x + 14, y + 23), fill=WOOD)
    d.rectangle((x + 3, y + 3, x + 12, y + 23), fill=LAMP)
    d.rectangle((x + 5, y + 6, x + 12, y + 23), fill=CREAM)
    # The door itself, swung to the left.
    d.polygon([(x + 3, y + 3), (x - 3, y + 5), (x - 3, y + 25), (x + 3, y + 23)], fill=WARM)
    d.line((x - 3, y + 5, x - 3, y + 25), fill=WOOD)
    d.point((x - 1, y + 15), fill=INK)


def shovel(d, x, y):
    """A shovel standing in the ground. x, y is the top of the handle."""
    d.rectangle((x - 2, y, x + 3, y + 1), fill=WARM)
    d.rectangle((x, y + 2, x + 1, y + 13), fill=WOOD)
    d.rectangle((x - 3, y + 14, x + 4, y + 19), fill=STEEL)
    d.rectangle((x + 2, y + 14, x + 4, y + 19), fill=STEEL_2)
    d.rectangle((x - 2, y + 20, x + 3, y + 21), fill=STEEL_2)


def icon():
    size = 48
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((0, 0, 47, 47), 9, fill=INK)
    d.rounded_rectangle((1, 1, 46, 46), 8, fill=NIGHT)
    for x, y in [(6, 9), (12, 5), (40, 8), (35, 14), (8, 19), (42, 22), (21, 6)]:
        d.point((x, y), fill=QUIET)
    d.rectangle((2, 38, 45, 40), fill=EDGE)
    d.rounded_rectangle((1, 40, 46, 46), 7, fill=GROUND)
    d.rectangle((1, 40, 46, 42), fill=GROUND)
    # Light on the ground, then the door over it.
    d.polygon([(22, 38), (33, 38), (39, 45), (15, 45)], fill=LAMP)
    door(d, 19, 15)
    shovel(d, 39, 22)
    d.rectangle((35, 41, 44, 44), fill=GROUND_2)
    return img


def arc(t, a, b, lift):
    x = a[0] + (b[0] - a[0]) * t
    y = a[1] + (b[1] - a[1]) * t - math.sin(math.pi * t) * lift
    return x, y


PLANE = ["#....", "###..", ".####", "###..", "#...."]


def banner_frame(n, frames, stars, windows):
    w, h = 320, 112
    img = Image.new("RGB", (w, h), NIGHT)
    d = ImageDraw.Draw(img)
    for y in range(h):
        if y > 60:
            mix = (y - 60) / 52
            low, high = (0x2C, 0x20, 0x58), (0x1A, 0x12, 0x38)
            d.line((0, y, w, y), fill=tuple(int(a * mix + b * (1 - mix)) for a, b in zip(low, high)))
    for x, y, phase in stars:
        on = (n + phase) % frames < frames * 0.8
        d.point((x, y), fill=QUIET if on else EDGE)
    # The city that is waiting, on the right.
    for x, top, wide in CITY:
        d.rectangle((x, top, x + wide - 1, 100), fill=INK)
        d.line((x, top, x + wide - 1, top), fill=EDGE)
    for i, (x, y) in enumerate(windows):
        lit = (n * 2 + i * 7) % (frames * 2) < frames * 1.5
        d.rectangle((x, y, x + 1, y + 1), fill=LAMP if lit else GROUND_2)
    # Ground, and the way out on the left.
    d.rectangle((0, 98, w, h), fill=GROUND)
    d.line((0, 98, w, 98), fill=EDGE)
    for x in range(3, w, 17):
        d.rectangle((x, 103 + x % 5, x + 3, 103 + x % 5), fill=GROUND_2)
    glow = 1 if n % 12 < 6 else 0
    d.polygon([(29, 98), (40, 98), (48 + glow, 108), (20 - glow, 108)], fill=LAMP)
    door(d, 26, 75)
    shovel(d, 58, 80)
    d.rectangle((53, 99, 65, 102), fill=GROUND_2)
    # Every email is a shot: dots along the way, then the plane.
    start, end = (46, 78), (287, 46)
    t = n / (frames - 14)
    for i in range(1, 46):
        at = i / 46
        if at < t and i % 2:
            x, y = arc(at, start, end, 34)
            d.rectangle((x, y, x + 1, y), fill=WARM)
    if t <= 1:
        x, y = arc(t, start, end, 34)
        for r, row in enumerate(PLANE):
            for c, mark in enumerate(row):
                if mark == "#":
                    d.point((int(x) + c - 2, int(y) + r - 2), fill=CREAM)
    else:
        # It landed.
        d.rectangle((287, 38, 288, 47), fill=STEEL)
        d.rectangle((289, 38, 296, 42), fill=MINT)
    return img


def words(img, k):
    """The title, on the big picture so the letters stay sharp."""
    d = ImageDraw.Draw(img)
    big, small = ImageFont.truetype(str(FONT), 25 * k), ImageFont.truetype(str(FONT), 12 * k)
    x, y = 78 * k, 52 * k
    for dx, dy, color in [(0, k, INK), (0, 0, CREAM)]:
        d.text((x + dx, y + dy), "get me out of here", font=big, fill=color)
    d.text((x + k, y + 25 * k), "Feeling stuck? Pick up the job shovel.", font=small, fill=WARM)
    return img


def banner():
    dice = random.Random(7)
    stars = [(dice.randrange(320), dice.randrange(66), dice.randrange(60)) for _ in range(70)]
    windows = [
        (x + 2 + 4 * c, y)
        for x, top, wide in CITY
        for c in range((wide - 2) // 4)
        for y in range(top + 4, 94, 6)
        if dice.random() < 0.6
    ]
    k, frames = 4, 60
    return [
        words(banner_frame(n, frames, stars, windows).resize((320 * k, 112 * k), Image.NEAREST), k)
        for n in range(frames)
    ]


if __name__ == "__main__":
    small = icon()
    small.resize((480, 480), Image.NEAREST).save(HERE / "icon.png", optimize=True)
    frames = banner()
    frames[-1].save(HERE / "banner.png", optimize=True)
    palette = frames[-1].quantize(80, dither=Image.Dither.NONE)
    flat = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    flat[0].save(HERE / "banner.gif", save_all=True, append_images=flat[1:], duration=90, loop=0, optimize=True)
    print("icon.png, banner.png, banner.gif")
