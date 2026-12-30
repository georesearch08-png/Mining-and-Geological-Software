# -*- coding: utf-8 -*-
"""Block model .mdl BEROTASI sintetis (blok induk + sub-blok) dan jawaban hitungannya. Data fiktif, koordinat rekaan.

Susunan berkasnya mengikuti ekspor Leapfrog Geo yang dicocokkan dengan CSV pasangannya (30 Des 2026):
  "### Block Model ###\\nVersion 4.0\\nRotated\\n" 0 | nama 0 | deskripsi 0
  int32 x 5  : 2, tingkat blok induk, tingkat minimum X, Y, Z
  float64 x 9: titik asal, ukuran akar, panjang model
  float64 x 16: matriks 4 x 4 per baris; lapangan = asal + R x lokal (kolom R = arah sumbu X, Y, Z model)
  int32 0, int32 jumlah atribut, atribut seperti .mdl biasa, int32 0
  rekaman: kunci 64 bit = (lo << 32) | hi; 4 bit terendah = tingkat, lalu mulai bit 4 per tingkat: bit Z, Y, X;
           sumbu yang sudah mencapai tingkat minimumnya tidak punya bit. Ukuran = akar / 2^min(tingkat, minimum sumbu)
  penutup FF FF FF F0 FF FF FF FF; angka kosong = -1e30
Belum terbukti: berkas yang disimpan Surpac sendiri, dan berkas berotasi dengan sub-blok seragam.
"""
import math
import struct

ASAL, AKAR, AX, INDUK = (5000.0, 8000.0, 400.0), (6400.0, 6400.0, 512.0), (8, 8, 7), 6   # induk 100 x 100 x 8, terkecil 25 x 25 x 4
KOSONG = -1e30


def matriks(azimuth, dip):
    """Kolom = arah sumbu X, Y, Z model. Sumbu Z model miring `dip` derajat dari tegak ke arah `azimuth`."""
    a, d = math.radians(azimuth), math.radians(dip)
    x = (math.sin(a) * math.cos(d), math.cos(a) * math.cos(d), -math.sin(d))
    y = (-math.cos(a), math.sin(a), 0.0)
    z = (math.sin(a) * math.sin(d), math.cos(a) * math.sin(d), math.cos(d))
    return [[x[i], y[i], z[i]] for i in range(3)]


def ukuran(l):
    return [AKAR[k] / 2 ** min(l, AX[k]) for k in range(3)]


def kunci(l, idx):
    k, b = l, 4
    for t in range(1, l + 1):
        for s in (2, 1, 0):                       # Z, Y, X
            if t <= AX[s]:
                k |= (idx[s] >> (min(l, AX[s]) - t) & 1) << b
                b += 1
    return k


def blok():
    """[(tingkat, (ix, iy, iz), au, batuan)]: 3 x 3 x 5 blok induk; induk (1,1,2) dipecah habis ke sub-blok terkecil. au kosong di WST."""
    B = []
    for i in range(3):
        for j in range(3):
            for k in range(5):
                if (i, j, k) != (1, 1, 2):
                    B.append((6, (i, j, k), KOSONG if (i + j + k) % 3 == 0 else 1.0 + k * 0.25, 'WST' if (i + j + k) % 3 == 0 else 'ORE'))
    B += [(8, (4 + a, 4 + b, 4 + c), 5.0 + a, 'VN') for a in range(4) for b in range(4) for c in range(2)]
    return B


def pusat(R, l, idx):
    s = ukuran(l)
    p = [(idx[k] + 0.5) * s[k] for k in range(3)]
    return [ASAL[i] + sum(R[i][k] * p[k] for k in range(3)) for i in range(3)], s


def tulis(path, azimuth=120.0, dip=40.0, des=b'Model fiktif'):
    """Hasil: [((x, y, z) pusat, (sx, sy, sz), au, batuan)] urut seperti di berkas."""
    R = matriks(azimuth, dip)
    M = [v for r in R for v in (*r, 0.0)] + [0.0, 0.0, 0.0, 1.0]
    h = b'### Block Model ###\nVersion 4.0\nRotated\n\0' + b'rotasi_uji.mdl\0' + des + b'\0' + struct.pack('>5i', 2, INDUK, *AX)
    h += struct.pack('>9d', *ASAL, *AKAR, 300.0, 300.0, 40.0) + struct.pack('>16d', *M) + struct.pack('>2i', 0, 3)
    for n, d in (('au', -99.0), ('sg', 2.5)):
        h += n.encode() + b'\0' + struct.pack('>3i', 0, 3, 2) + struct.pack('>d', d) + b'\0'
    h += b'batuan\0' + struct.pack('>3i', 0, 0, 3) + b'\0\0' + struct.pack('>i', 0)
    kode, isi, out = {}, b'', []
    for l, idx, au, bt in blok():
        k = kunci(l, idx)
        isi += struct.pack('>2I2d', k & 0xffffffff, k >> 32, au, 2.5)
        isi += struct.pack('>i', kode[bt]) if bt in kode else struct.pack('>i', -kode.setdefault(bt, len(kode) + 1)) + bt.encode() + b'\0'
        p, s = pusat(R, l, idx)
        out.append((p, s, au, bt))
    open(path, 'wb').write(h + isi + bytes([255, 255, 255, 240, 255, 255, 255, 255]))
    return out


def harapan(azimuth=120.0, dip=40.0, uji=None, bench=5.0, kosong=False):
    """Cara Surpac: tiap sub-blok terkecil dinilai dari pusatnya. uji(x, y, z) = lolos? Hanya blok berkadar, kecuali kosong=True
    (kadar kosong dihitung 0).
    Hasil: volume, kadar tertimbang ton, volume per bench floor(z / bench)."""
    R, mn, V, A, per = matriks(azimuth, dip), ukuran(8), 0.0, 0.0, {}
    v = mn[0] * mn[1] * mn[2]
    for l, idx, au, _ in blok():
        if au == KOSONG:
            if not kosong:
                continue
            au = 0.0
        s = ukuran(l)
        n = [round(s[k] / mn[k]) for k in range(3)]
        for a in range(n[0]):
            for b in range(n[1]):
                for c in range(n[2]):
                    (x, y, z), _s = pusat(R, 8, [idx[0] * n[0] + a, idx[1] * n[1] + b, idx[2] * n[2] + c])
                    if uji is None or uji(x, y, z):
                        V += v
                        A += v * au
                        q = math.floor(z / bench + 1e-9)
                        per[q] = per.get(q, 0.0) + v
    return {'volume': V, 'au': A / V if V else 0.0, 'bench': per}
