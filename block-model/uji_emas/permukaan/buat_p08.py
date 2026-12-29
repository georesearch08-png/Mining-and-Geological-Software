"""Uji emas P08 (4a-4d, lihat spesifikasi/03_BATAS_PERMUKAAN.md): model .mdl kecil rekaan dan jawabannya. Angka dihitung per pusat
sub-blok dengan numpy, tanpa kode GC-Ex. Dipakai uji_regresi_bm.py (JavaScript), test_laporan.py (Python), dan batas_permukaan.rs (Rust).
Pakai: python buat_p08.py     Hasil: p08_*.mdl dan jawaban_p08.json"""
import json
from pathlib import Path
import numpy as np
import mdl_tulis
D = Path(__file__).resolve().parent; O = np.array([2000., 7000., 100.])
SG = 2.5

def kisi(asal, u, n):
    """n = (nx, ny, nz) blok berukuran u mulai sudut O + asal"""
    g = np.stack(np.meshgrid(*[np.arange(k) for k in n], indexing='ij'), -1).reshape(-1, 3)
    return [(*(O + np.array(asal) + (i + .5) * np.array(u)), *map(float, u)) for i in g]
def tulis(nama, mn, luas, blok):
    B = [(*b, [round(.4 + .3 * (i % 7), 2), SG]) for i, b in enumerate(blok)]
    mdl_tulis.tulis(str(D / (nama + '.mdl')), nama, O, mn, luas, [('au', 3, 0.0), ('sg', 2, 0.0)], B)
    return [[*b[:6], b[6][0]] for b in B]
def bidang(k, x, y):
    return k[0] + k[1] * (x - O[0]) + k[2] * (y - O[1])
def dalam(P, x, y):
    c = np.zeros(x.shape, bool)
    for (ax, ay), (bx, by) in zip(P, P[-1:] + P[:-1]):
        if ay != by: c ^= ((ay > y) != (by > y)) & (x < (bx - ax) * (y - ay) / (by - ay) + ax)
    return c
def harap(B, mn, topo=None, z1=None, poly=None, bh=None):
    v = t = m = 0.; n = 0; R = {}
    for b in B:
        c, s = np.array(b[:3]), np.array(b[3:6]); k = np.maximum(1, np.rint(s / mn)).astype(int); d = s / k
        x, y, z = (c[a] - s[a] / 2 + (np.arange(k[a]) + .5) * d[a] for a in range(3))
        X, Y = np.meshgrid(x, y, indexing='ij'); ok = np.ones((*X.shape, len(z)), bool)
        if topo:
            H = bidang(topo, X, Y)[..., None]; assert np.abs(z - H).min() > 1e-7, 'pusat sub-blok tepat di permukaan'
            ok &= z <= H
        if z1 is not None: ok &= z <= z1
        if poly: ok &= dalam(poly, X, Y)[..., None]
        q = int(ok.sum()); w = float(np.prod(d)); n += q > 0; v += q * w; t += q * w * SG; m += q * w * SG * b[6]
        if bh:
            for zz, j in zip(z, ok.sum((0, 1))):
                if j: e = int(np.floor(zz / bh + 1e-9)); R[e] = R.get(e, 0.) + float(j) * w
    return {'blok': n, 'volume': v, 'ton': t, 'au': m / t, **({'bench': {str(k): R[k] for k in sorted(R)}} if bh else {})}

M, K = {}, []
def kasus(nama, model, ukuran, asal, dimuat=None, isian=None, header=True, seluruh=True, lo=None, pit=None, bh=None, **q):
    """header = tingkat di header terbaca; seluruh = ukuran blok terkecil di seluruh berkas tercatat; lo / pit = filter saat impor"""
    B = M[model] if dimuat is None else dimuat
    K.append({'nama': nama, 'model': model, 'header': header, 'seluruh': seluruh, 'lo': lo, 'pit': pit, 'isian': isian, 'lapor': {'bh': bh, **q},
              'harap': {'dimuat': len(B), 'ukuran': list(ukuran), 'asal': asal, **harap(B, np.array(ukuran), bh=bh, **q)}})

# Tiap model 4b dan 4d juga berisi satu sub-blok minimum, jadi ukurannya sudah benar di versi lama dan yang diuji hanya pokoknya.
# 4b: sub-blok 0,25 m pada permukaan miring; kunci permukaan yang dibulatkan 0,5 m memakai ketinggian kolom tetangganya
M['p08_lereng'] = tulis('p08_lereng', (.25, .25, .25), (16., 16., 8.25), kisi((0, 0, 0), (8, 8, 8), (2, 2, 1)) + kisi((0, 0, 8), (.25, .25, .25), (1, 1, 1)))
kasus('4b sub-blok 0,25 m, permukaan miring', 'p08_lereng', (.25, .25, .25), 'header', topo=[101.31317, .371373, .217191], bh=1)
# 4d: satu blok 128 x 128 x 64 m = 2.097.152 sub-blok (batas lama 65.536)
M['p08_besar'] = tulis('p08_besar', (1., 1., .5), (192., 128., 64.5), kisi((0, 0, 0), (128, 128, 64), (1, 1, 1)) + kisi((128, 0, 0), (64, 64, 32), (1, 2, 2)) + kisi((0, 0, 64), (1, 1, .5), (1, 1, 1)))
kasus('4d blok 2.097.152 sub-blok, permukaan miring', 'p08_besar', (1., 1., .5), 'header', topo=[109.13711, .271317, .139133], bh=5)
kasus('4d blok 2.097.152 sub-blok, hanya batas RL', 'p08_besar', (1., 1., .5), 'header', z1=131.3, bh=5)
# 4c: blok induk 48 x 48 x 24 m yang pusatnya di luar cincin pit, tetapi kotaknya menyentuhnya; sub-blok 6 m tetap menurut pusatnya
CR = [[1940., 6976.], [2018., 6976.], [2018., 7072.], [1940., 7072.]]
M['p08_tepi'] = tulis('p08_tepi', (6., 6., 3.), (192., 96., 24.), kisi((0, 0, 0), (48, 48, 24), (2, 1, 1)) + kisi((0, 48, 0), (6, 6, 3), (8, 4, 8)))
PIT = [[*p, 101.] for p in CR + CR[:1]]
kasus('4c blok induk 48 m, pusatnya di luar area', 'p08_tepi', (6., 6., 3.), 'header', pit=PIT, poly=CR,
      dimuat=[b for b in M['p08_tepi'] if (b[0] < 2018 if b[3] == 6 else b[0] - 24 < 2018)])
# 4a: urutan asal ukuran sub-blok minimum. Lapis bawah sub-blok 5 x 5 x 2,5 m, dua lapis atas blok induk 20 x 20 x 10 m
M['p08_rl'] = tulis('p08_rl', (5., 5., 2.5), (40., 40., 30.), kisi((0, 0, 0), (5, 5, 2.5), (8, 8, 4)) + kisi((0, 0, 10), (20, 20, 10), (2, 2, 2)))
ATAS = [b for b in M['p08_rl'] if b[2] > 110]; T = [112.21717, .113131, .071719]
for nama, u, asal, o in (('4a isian pemakai didahulukan', (10., 10., 5.), 'isi', {'isian': [10, 10, 5]}),
                         ('4a isian satu sumbu, sisanya header', (5., 5., 5.), 'isi', {'isian': [None, None, 5]}),
                         ('4a header .mdl', (5., 5., 2.5), 'header', {}),
                         ('4a header tidak terbaca: blok terkecil di seluruh berkas', (5., 5., 2.5), 'berkas', {'header': False}),
                         ('4a tanpa keduanya: blok terkecil yang dimuat', (20., 20., 10.), 'muat', {'header': False, 'seluruh': False})):
    kasus(nama, 'p08_rl', u, asal, dimuat=ATAS, lo=110, topo=T, bh=5, **o)
json.dump({'sg': SG, 'asal': O.tolist(), 'blok': M, 'kasus': K}, open(D / 'jawaban_p08.json', 'w'), separators=(',', ':'))
for k in K: print(k['nama'], {q: v for q, v in k['harap'].items() if q != 'bench'})
