"""Uji emas desurvey: tiga cara menghitung jejak lubang bor yang sama. Data rekaan. Pakai: python buat.py"""
import csv, json, math
from pathlib import Path
D = Path(__file__).resolve().parent
COL = {'DS-01': (2010., 7010., 150., 120.), 'DS-02': (2060., 7020., 152., 150.), 'DS-03': (2110., 7030., 148., 200.)}
SV = {'DS-01': [(0, -90, 0)],
      'DS-02': [(0, -60, 90), (50, -57, 94), (100, -52, 99), (150, -46, 105)],
      'DS-03': [(0, -75, 350), (40, -70, 355), (80, -64, 2), (120, -57, 10), (160, -50, 19), (200, -44, 27)]}
def arah(dip, az): d, a = math.radians(abs(dip)), math.radians(az); return (math.cos(d) * math.sin(a), math.cos(d) * math.cos(a), -math.sin(d))
def jejak(h, cara):
    x, y, z, T = COL[h]; S = list(SV[h]); P = [(0., x, y, z)]
    if S[-1][0] < T: S.append((T,) + S[-1][1:])
    for (d0, i0, a0), (d1, i1, a1) in zip(S, S[1:]):
        u, v, L = arah(i0, a0), arah(i1, a1), d1 - d0
        if cara == 'tangen': w = u
        elif cara == 'seimbang': w = tuple((p + q) / 2 for p, q in zip(u, v))
        else:
            b = math.acos(max(-1, min(1, sum(p * q for p, q in zip(u, v))))); f = 1 if b < 1e-9 else 2 / b * math.tan(b / 2)
            w = tuple((p + q) / 2 * f for p, q in zip(u, v))
        x, y, z = x + w[0] * L, y + w[1] * L, z + w[2] * L; P.append((float(d1), x, y, z))
    return P
if __name__ == '__main__':
    with open(D / 'D_collar.csv', 'w', newline='') as f:
        w = csv.writer(f); w.writerow(['Hole_ID', 'Northing', 'Easting', 'RL', 'Max_depth']); [w.writerow([h, y, x, z, t]) for h, (x, y, z, t) in COL.items()]
    with open(D / 'D_survey.csv', 'w', newline='') as f:
        w = csv.writer(f); w.writerow(['Hole_ID', 'Depth', 'Dip', 'Azimuth']); [w.writerow([h, *s]) for h, L in SV.items() for s in L]
    J = {h: {c: [round(v, 4) for v in jejak(h, k)[-1][1:]] for c, k in (('tangen (GC-Ex 0.24.134)', 'tangen'), ('balanced tangential', 'seimbang'), ('minimum curvature', 'mincurv'))} for h in COL}
    (D / 'jawaban_desurvey.json').write_text(json.dumps(J, indent=1))
    for h, v in J.items(): print(h, v)
