# -*- coding: utf-8 -*-
"""Jawaban acuan untuk menghitung KE DALAM block model berotasi: kriging, blok tambahan, kerangka blok, pecah blok, uji skenario, lapisan.
Dihitung dari rumus baku tanpa kode GC-Ex. Data fiktif. Pakai: python tools/uji/rotasi_estimasi.py  ->  uji_emas/rotasi/jawaban_estimasi.json

Aturannya: pusat blok, titik diskretisasi, titik uji batas solid, dan blok baru selalu mengikuti sumbu block model, lalu diputar ke lapangan.
Sampel, variogram, solid, topografi, dan batas area tetap di lapangan."""
import itertools
import json
import math
from pathlib import Path

import mdl_rotasi as MR

AZ, DIP, BUANG = 120.0, 40.0, ((0, 1, 2), (2, 2, 3), (1, 0, 1))
RM = MR.matriks(AZ, DIP)
RS = MR.matriks(130.0, 48.0)                      # arah solid dan variogram: lain dari arah model
SETENGAH = (125.0, 110.0, 16.0)                   # setengah panjang solid di sumbunya sendiri
C0, CS, A, B, CN = 0.15, (0.45, 0.4), (90.0, 190.0), (60.0, 130.0), (9.0, 24.0)
PASS = ((0.6, 6, 12, 3), (1.2, 4, 12, 3), (3.0, 2, 8, 0))   # faktor, min, maks, maks per lubang
ND = (3, 3, 2)


def ke(p, R=RM, o=MR.ASAL):
    return [o[i] + sum(R[i][k] * p[k] for k in range(3)) for i in range(3)]


def dari(p, R, o):
    d = [p[i] - o[i] for i in range(3)]
    return [sum(R[i][k] * d[i] for i in range(3)) for k in range(3)]


PUSAT = ke((150.0, 150.0, 20.0))


def di_solid(p):
    return all(abs(v) < h for v, h in zip(dari(p, RS, PUSAT), SETENGAH))


def lubang():
    """[(nama, x, y, z collar, [(dari, sampai, kadar)])], semuanya tegak."""
    O = []
    for n, (u, v) in enumerate(itertools.product((-95.0, -30.0, 35.0, 100.0), (-75.0, 5.0, 80.0))):
        x, y, z = ke((u, v, 0.0), RS, PUSAT)
        O.append(('RT-%02d' % (n + 1), round(x, 2), round(y, 2), round(z, 2) + 30.0,
                  [(10.0 + 8 * i, 18.0 + 8 * i, round(2.0 + 1.5 * math.sin(n * 1.7 + i) + 0.4 * i, 3)) for i in range(5)]))
    return O


def sampel():
    return [(n, [x, y, z - (a + b) / 2], g) for n, x, y, z, L in lubang() for a, b, g in L]


def kov(d):
    if d == [0.0, 0.0, 0.0]:
        return 1.0
    e = [sum(RS[i][k] * d[i] for i in range(3)) for k in range(3)]
    c = 0.0
    for s, a, b, n in zip(CS, A, B, CN):
        h = math.sqrt((e[0] / a) ** 2 + (e[1] / b) ** 2 + (e[2] / n) ** 2)
        if h < 1:
            c += s * (1 - 1.5 * h + 0.5 * h ** 3)
    return c


def selesai(M, b):
    n = len(b)
    M = [r[:] + [v] for r, v in zip(M, b)]
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(M[r][c]))
        M[c], M[p] = M[p], M[c]
        for r in range(n):
            if r != c:
                f = M[r][c] / M[c][c]
                M[r] = [x - f * y for x, y in zip(M[r], M[c])]
    return [M[i][n] / M[i][i] for i in range(n)]


def krige(p, s, S, tr=lambda q: q):
    """Kriging blok berpusat p (lapangan), ukuran s di sumbu model. tr = lapangan -> ruang tempat jarak dihitung.
    Hasil (est, kv, pass, jumlah sampel) atau None."""
    D = [tr(ke([((q[k] + 0.5) / ND[k] - 0.5) * s[k] for k in range(3)], RM, p)) for q in itertools.product(*map(range, ND))]
    P = tr(p)
    R = (max(A), max(B), max(CN))
    beda = lambda a, b: [a[i] - b[i] for i in range(3)]
    for np, (f, mn, mx, mph) in enumerate(PASS):
        J = []
        for i, (n, q, g) in enumerate(S):
            e = [sum(RS[a][k] * (q[a] - P[a]) for a in range(3)) / (R[k] * f) for k in range(3)]
            h = sum(v * v for v in e)
            if h <= 1:
                J.append((h, i))
        J.sort()
        pilih, per = [], {}
        for _, i in J:
            if len(pilih) == mx:
                break
            per[S[i][0]] = per.get(S[i][0], 0) + 1
            if not mph or per[S[i][0]] <= mph:
                pilih.append(i)
        if len(pilih) < mn:
            continue
        n = len(pilih)
        M = [[kov(beda(S[i][1], S[j][1])) for j in pilih] + [1.0] for i in pilih] + [[1.0] * n + [0.0]]
        b = [sum(kov(beda(S[i][1], d)) for d in D) / len(D) for i in pilih] + [1.0]
        w = selesai(M, b)
        cbb = sum(kov(beda(a, c)) for a in D for c in D) / len(D) ** 2
        return sum(w[k] * S[i][2] for k, i in enumerate(pilih)), cbb - sum(w[k] * b[k] for k in range(n)) - w[n], np + 1, n
    return None


def silang(p, s, n=3, f=0.98):
    """0 di luar, 1 di dalam, 2 menyeberang: kisi 27 titik di kotak blok."""
    d = sum(di_solid(ke([(q[k] - 1) * s[k] / 2 * f for k in range(3)], RM, p)) for q in itertools.product(range(3), repeat=3))
    return 0 if d == 0 else 1 if d == 27 else 2


def jawaban(BL):
    S = sampel()
    J = {'azimuth': AZ, 'dip': DIP, 'asal': MR.ASAL, 'lubang': lubang(),
         'model': {'vM': [r[0] for r in RS], 'vS': [r[1] for r in RS], 'vN': [r[2] for r in RS], 'c0': C0, 'cs': CS, 'A': A, 'B': B, 'Cn': CN},
         'pass': [dict(zip(('mult', 'min', 'max', 'mph'), p)) for p in PASS], 'nd': ND}
    J['solid'] = {'titik': [ke([(1 if k >> a & 1 else -1) * SETENGAH[a] for a in range(3)], RS, PUSAT) for k in range(8)],
                  'segitiga': [t for q in ((0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)) for t in ((q[0], q[1], q[2]), (q[0], q[2], q[3]))]}
    # 1. blok yang pusatnya di dalam solid; lalu sel kosong model (blok induk yang tidak ada) diisi ukuran yang paling banyak di dalam solid
    dalam = [(p, s) for p, s, _, _ in BL if di_solid(p)]
    uk = {}
    for _, s in dalam:
        uk[tuple(s)] = uk.get(tuple(s), 0) + 1
    u = max(uk, key=uk.get)
    baru, induk = [], MR.ukuran(MR.INDUK)
    for b in BUANG:
        n = [round(induk[k] / u[k]) for k in range(3)]
        baru += [(ke([b[k] * induk[k] + (q[k] + 0.5) * u[k] for k in range(3)]), list(u)) for q in itertools.product(*map(range, n))]
    J['blok'] = [[*p, *s, j, *(krige(p, s, S) or (None,) * 4)] for L, j in ((dalam, 1), ([b for b in baru if di_solid(b[0])], 2)) for p, s in L]
    # 1b. waste: blok di luar solid, variogram dan sampel yang sama
    J['waste'] = [[*p, *s, *(krige(p, s, S) or (None,) * 4)] for p, s, _, _ in BL if not di_solid(p)]
    # 2. uji skenario: tonase di atas cut-off, SG 2,5, hanya blok yang sudah ada
    J['cutoff'] = [0.0, 1.5, 2.5, 3.5]
    e = [(b[7], b[3] * b[4] * b[5]) for b in J['blok'] if b[6] == 1 and b[7] is not None]
    J['skenario'] = [[c, sum(1 for g, _ in e if g >= c), sum(v for g, v in e if g >= c), sum(v * g for g, v in e if g >= c) / (sum(v for g, v in e if g >= c) or 1)] for c in J['cutoff']]
    # 3. pecah blok 2 x 2 x 2 satu tingkat; blok dominan = blok induk, jadi sub-blok yang sudah lebih halus dibiarkan
    P = []
    for i, (p, s, _, _) in enumerate(BL):
        if silang(p, s) == 2 and all(s[k] / 2 >= induk[k] / 2 for k in range(3)):
            P += [(ke([a * s[k] / 4 for k, a in enumerate(q)], RM, p), [v / 2 for v in s], i) for q in itertools.product((-1, 1), repeat=3)]
        else:
            P.append((p, s, i))
    J['pecah'] = [[*p, *s, i] for p, s, i in P]
    J['proporsi'] = []
    for p, s, _ in P:
        k = silang(p, s)
        J['proporsi'].append(k if k < 2 else sum(di_solid(ke([((q[a] + 0.5) / 10 - 0.5) * s[a] for a in range(3)], RM, p)) for q in itertools.product(range(10), repeat=3)) / 1000)
    # 4. kerangka blok: sel kosong di kisi model yang pusatnya di dalam area, dengan dan tanpa topografi z = a + b (x - xc) + c (y - yc)
    area = [PUSAT[0] - 180, PUSAT[0] + 180, PUSAT[1] - 170, PUSAT[1] + 170, PUSAT[2] - 110, PUSAT[2] + 100]
    topo = [PUSAT[2] + 30.0, 0.1, -0.05]
    ada = {(i, j, k) for i in range(3) for j in range(3) for k in range(5)} - set(BUANG)
    K = {'area': area, 'topo': topo, 'tanpa': [], 'dengan': []}
    for q in itertools.product(range(-8, 9), range(-8, 9), range(-60, 61)):
        p = ke([(q[k] + 0.5) * induk[k] for k in range(3)])
        if q in ada or not all(area[2 * k] <= p[k] <= area[2 * k + 1] for k in range(3)):
            continue
        K['tanpa'].append(p)
        if p[2] <= topo[0] + topo[1] * (p[0] - PUSAT[0]) + topo[2] * (p[1] - PUSAT[1]):
            K['dengan'].append(p)
    J['kerangka'] = K
    # 5. lapisan datar: kedalaman di bawah atap, diregangkan ke tebal rujukan (ruang unfold "prop")
    atap, tebal, ruj = PUSAT[2] + 45.0, 90.0, 45.0
    tr = lambda q: [q[0], q[1], (atap - q[2]) / tebal * ruj]
    SL = [(n, tr(q), g) for n, q, g in S]
    J['lapisan'] = {'atap': atap, 'tebal': tebal, 'rujukan': ruj, 'est': [(krige(p, s, SL, tr) or (None,))[0] if atap - tebal < p[2] <= atap else None for p, s, _, _ in BL]}
    return J


if __name__ == '__main__':
    d = Path(__file__).resolve().parents[2] / 'uji_emas' / 'rotasi'
    J = jawaban(MR.tulis(d / 'rotasi_estimasi.mdl', AZ, DIP, buang=BUANG))
    (d / 'jawaban_estimasi.json').write_text(json.dumps(J, indent=None), encoding='utf-8')
    e = [b for b in J['blok'] if b[7] is not None]
    print(len(J['blok']), 'blok di solid,', len(e), 'terduga, pass', [sum(b[9] == k for b in e) for k in (1, 2, 3)], 'tambahan', sum(b[6] == 2 for b in e),
          '| skenario', J['skenario'], '| pecah', len(J['pecah']), 'dari', len(J['lapisan']['est']), '| kerangka', len(J['kerangka']['tanpa']), len(J['kerangka']['dengan']),
          '| waste', len(J['waste']), sum(b[6] is not None for b in J['waste']),
          '| lapisan', sum(v is not None for v in J['lapisan']['est']))
