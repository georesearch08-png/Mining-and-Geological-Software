#!/usr/bin/env python3
"""Ikon Nugget Wolf: siluet kepala serigala warna emas. Menulis ikon.png, ikon.ico, dan ikon_kecil.rgba (bilah menu, 48 x 48 mentah). Perlu Pillow."""
import pathlib
from PIL import Image, ImageDraw

S = 2048
DIR = pathlib.Path(__file__).resolve().parent
KEPALA = [(30, 1), (41, 20), (48, 5), (55, 26), (63, 33), (70, 42), (84, 47), (95, 51), (99, 56), (96, 62), (86, 64), (72, 63), (86, 68), (83, 74),
          (69, 75), (60, 80), (56, 88), (53, 99), (42, 91), (24, 99), (27, 86), (8, 86), (17, 73), (2, 66), (15, 57), (8, 43), (20, 40), (21, 24)]
MATA = [(58, 43), (68, 48), (61, 50)]

im = Image.new("RGBA", (S, S), (0xEE, 0xB4, 0x3C, 0))
d = ImageDraw.Draw(im)
for p, a in ((KEPALA, 255), (MATA, 0)):
    d.polygon([(x * S / 100, y * S / 100) for x, y in p], fill=(0xEE, 0xB4, 0x3C, a))
im.resize((256, 256), Image.LANCZOS).save(DIR / "ikon.png")
im.resize((256, 256), Image.LANCZOS).save(DIR / "ikon.ico", sizes=[(u, u) for u in (16, 20, 24, 32, 48, 64, 128, 256)])
(DIR / "ikon_kecil.rgba").write_bytes(im.resize((48, 48), Image.LANCZOS).tobytes())
