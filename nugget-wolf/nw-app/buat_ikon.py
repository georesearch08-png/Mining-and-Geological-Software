#!/usr/bin/env python3
"""Ikon Nugget Wolf: siluet nugget emas. Menulis ikon.png, ikon.ico, dan ikon_kecil.rgba (bilah menu, 48 x 48 mentah). Perlu Pillow."""
import pathlib
from PIL import Image, ImageChops, ImageDraw

S = 2048
DIR = pathlib.Path(__file__).resolve().parent
NUGGET = [(3, 66), (5, 53), (15, 47), (19, 34), (31, 25), (43, 28), (51, 20), (64, 14), (79, 17), (87, 27), (85, 37), (95, 45), (97, 58),
          (88, 67), (76, 66), (68, 75), (56, 73), (47, 82), (31, 86), (17, 82), (8, 77)]
KILAU = [(24, 46), (29, 35), (39, 32), (45, 35), (37, 39), (31, 45), (28, 52)]


def kurva(p, n=24):
    """Lengkung Catmull-Rom tertutup melalui titik-titik p."""
    m = len(p)
    for i in range(m):
        a, b, c, d = (p[(i + k) % m] for k in (-1, 0, 1, 2))
        for t in (j / n for j in range(n)):
            yield tuple(.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * t * t + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * t ** 3) for k in (0, 1))


def topeng(p, dx=0, dy=0):
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).polygon([(x * S / 100 + dx, y * S / 100 + dy) for x, y in kurva(p)], fill=255)
    return m


im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
siluet = topeng(NUGGET)
im.paste((0xB9, 0x7A, 0x1E, 255), (0, 0), siluet)
im.paste((0xEE, 0xB4, 0x3C, 255), (0, 0), ImageChops.multiply(siluet, topeng(NUGGET, 0, -170)))
im.paste((0xFB, 0xDD, 0x8A, 255), (0, 0), topeng(KILAU))
im.resize((256, 256), Image.LANCZOS).save(DIR / "ikon.png")
im.resize((256, 256), Image.LANCZOS).save(DIR / "ikon.ico", sizes=[(u, u) for u in (16, 20, 24, 32, 48, 64, 128, 256)])
(DIR / "ikon_kecil.rgba").write_bytes(im.resize((48, 48), Image.LANCZOS).tobytes())
