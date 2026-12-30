# -*- coding: utf-8 -*-
"""Agregasi laporan block model (tonase x kadar) -- versi Python.

Padanan JavaScript: rpRun() di web-src/rpbm.js (dipakai juga oleh rppit.js untuk laporan per
desain pit dan progres topo-ke-topo). Angkanya WAJIB sama; paritasnya diuji di
backend/tests/test_laporan.py terhadap keluaran JS asli yang dibekukan.

Yang dihitung: tiap blok disaring constraint berurutan, lalu tonase (volume x SG x proporsi
sb_frac) dan kadar rata-rata BERBOBOT TONASE dijumlahkan per cut-off dan per grup (total, bench
RL, atau kategori).

URUTAN PENYARINGAN DIPERTAHANKAN SAMA DENGAN JS, karena bukan hanya hasil akhirnya yang dipakai:
jumlah blok yang terbuang di tiap tahap (nOut) ditampilkan ke pemakai sebagai alasan "kenapa
tonasenya sekian". Urutannya: rentang RL -> poligon -> filter atribut -> permukaan atas/bawah ->
batas DTM tambahan -> domain -> kadar tidak sah -> SG tidak sah -> proporsi nol.

BLOK INDUK OCTREE (0.24.125; per kolom sejak 0.24.129): blok yang lebih besar dari ukuran sub-blok minimum dipecah menjadi
sub-sel berukuran minimum (sama dengan rpSubMin / rpSubN di web-src/rpsub.js; ukurannya dari opsi.subMin, bila kosong = blok
terkecil yang dikirim) dan tiap sub-sel dinilai dari pusatnya. Di sini blok dimekarkan menjadi KOLOM XY (urutan: blok, lalu
sumbu x, y -- sama dengan loop JS). Batas RL dan permukaan tiap kolom menjadi satu rentang Z, dan banyaknya pusat sub-sel di dalam
rentang itu dihitung langsung, jadi tidak ada batas jumlah sub-sel. Bagian volume = jumlah sub-sel lolos / jumlah sub-sel;
bench dari pusat sub-sel; jumlah blok (n) dihitung sekali per blok, di grup sub-sel PERTAMA yang lolos; blok yang seluruh
sub-selnya terbuang dicatat dengan alasan sub-sel PERTAMA. Blok berukuran minimum = satu titik di pusatnya.

Nilai permukaan diambil di koordinat pusat kolom yang sebenarnya, sama dengan JS (sebelum 0.24.129 kuncinya dibulatkan 0,5 m).
"""
from __future__ import annotations

import math
import time
from typing import Any, Dict, List, Optional, Sequence, Tuple

import numpy as np

NEG = -90.0          # nilai <= -90 dianggap "tidak ada data" (sama dengan JS)


# ---------------------------------------------------------------------------
# Permukaan
# ---------------------------------------------------------------------------
class Idw:
    """Permukaan dari titik sebaran (topografi / desain pit), padanan rpSurf().

    IDW 1/d^2 pada sel 10 m: radius dilebarkan R = 1, 2, 3 sel sampai dapat >= 3 titik; bila
    tetap kurang, hasilnya None (di luar jangkauan data). Titik yang berjarak < 0,01 m dipakai
    apa adanya.
    """

    B = 10.0

    def __init__(self, o: Dict[str, Any]) -> None:
        x = np.asarray([v for v in o["x"]], dtype=np.float64)
        y = np.asarray([v for v in o["y"]], dtype=np.float64)
        z = np.asarray([v for v in o["z"]], dtype=np.float64)
        baik = np.isfinite(x) & np.isfinite(y) & np.isfinite(z)
        self.x, self.y, self.z = x[baik], y[baik], z[baik]
        cx = np.floor(self.x / self.B).astype(np.int64)
        cy = np.floor(self.y / self.B).astype(np.int64)
        self.kode = (cx + 50000) * 100000 + cy + 50000
        urut = np.argsort(self.kode, kind="stable")
        self.urut = urut
        self.kode_urut = self.kode[urut]

    def nilai(self, X: np.ndarray, Y: np.ndarray) -> np.ndarray:
        """Hasil: larik z; NaN berarti di luar jangkauan data (padanan null di JS).

        Radius dicoba R = 1, 2, 3 dengan urutan sel yang sama seperti JS, supaya titik yang
        "tepat di lokasi" (d < 0,01 m) yang dipakai juga titik yang sama.
        """
        out = np.full(X.size, np.nan)
        sisa = np.arange(X.size)
        for R in (1, 2, 3):
            if sisa.size == 0:
                break
            rm = (R * self.B) * (R * self.B)
            cx = np.floor(X[sisa] / self.B).astype(np.int64)
            cy = np.floor(Y[sisa] / self.B).astype(np.int64)
            sw = np.zeros(sisa.size)
            sz = np.zeros(sisa.size)
            npt = np.zeros(sisa.size, dtype=np.int64)
            tepat = np.full(sisa.size, np.nan)
            for da in range(-R, R + 1):
                for db in range(-R, R + 1):
                    kode = (cx + da + 50000) * 100000 + (cy + db) + 50000
                    aw = np.searchsorted(self.kode_urut, kode, side="left")
                    ak = np.searchsorted(self.kode_urut, kode, side="right")
                    cacah = ak - aw
                    tot = int(cacah.sum())
                    if tot == 0:
                        continue
                    pid = np.repeat(np.arange(sisa.size), cacah)
                    geser = np.arange(tot, dtype=np.int64) - np.repeat(np.cumsum(cacah) - cacah, cacah)
                    tid = self.urut[np.repeat(aw, cacah) + geser]
                    dx = self.x[tid] - X[sisa][pid]
                    dy = self.y[tid] - Y[sisa][pid]
                    d2 = dx * dx + dy * dy
                    pakai = d2 <= rm
                    if not pakai.any():
                        continue
                    pid = pid[pakai]; d2 = d2[pakai]; zt = self.z[tid[pakai]]
                    dekat = d2 < 1e-4
                    if dekat.any():
                        # JS langsung mengembalikan nilai titik itu; yang pertama ditemukan menang
                        for q, v in zip(pid[dekat], zt[dekat]):
                            if math.isnan(tepat[q]):
                                tepat[q] = v
                    jauh = ~dekat
                    if jauh.any():
                        w = 1.0 / d2[jauh]
                        np.add.at(sw, pid[jauh], w)
                        np.add.at(sz, pid[jauh], w * zt[jauh])
                        np.add.at(npt, pid[jauh], 1)
            ada = ~np.isnan(tepat)
            cukup = npt >= 3
            hasil = np.where(ada, tepat, np.where(cukup, sz / np.where(sw == 0, 1.0, sw), np.nan))
            siap = ada | cukup
            out[sisa[siap]] = hasil[siap]
            sisa = sisa[~siap]
        return out


class Tin:
    """DTM segitiga (koordinat dunia) -> [z minimum, z maksimum] di (x,y), padanan rpTinFn()."""

    def __init__(self, T: Dict[str, Any]) -> None:
        V = np.asarray(T["v"], dtype=np.float64).reshape(-1, 3)
        Tr = np.asarray(T["t"], dtype=np.int64).reshape(-1, 3)
        self.A = V[Tr[:, 0]]; self.Bv = V[Tr[:, 1]]; self.C = V[Tr[:, 2]]
        self.nt = Tr.shape[0]
        self.x0, self.x1 = float(V[:, 0].min()), float(V[:, 0].max())
        self.y0, self.y1 = float(V[:, 1].min()), float(V[:, 1].max())
        B = max(1.0, min(100.0, math.sqrt(max(1.0, (self.x1 - self.x0) * (self.y1 - self.y0))
                                          / max(1, self.nt)) * 2))
        self.B = B
        self.nx = int((self.x1 - self.x0) // B) + 1
        gx0 = np.floor((np.minimum.reduce([self.A[:, 0], self.Bv[:, 0], self.C[:, 0]]) - self.x0) / B).astype(np.int64)
        gx1 = np.floor((np.maximum.reduce([self.A[:, 0], self.Bv[:, 0], self.C[:, 0]]) - self.x0) / B).astype(np.int64)
        gy0 = np.floor((np.minimum.reduce([self.A[:, 1], self.Bv[:, 1], self.C[:, 1]]) - self.y0) / B).astype(np.int64)
        gy1 = np.floor((np.maximum.reduce([self.A[:, 1], self.Bv[:, 1], self.C[:, 1]]) - self.y0) / B).astype(np.int64)
        lebar = gx1 - gx0 + 1
        tinggi = gy1 - gy0 + 1
        ulang = lebar * tinggi
        tri = np.repeat(np.arange(self.nt, dtype=np.int64), ulang)
        pos = np.arange(int(ulang.sum()), dtype=np.int64) - np.repeat(np.cumsum(ulang) - ulang, ulang)
        lb = np.repeat(lebar, ulang)
        kode = (np.repeat(gy0, ulang) + pos // lb) * self.nx + (np.repeat(gx0, ulang) + pos % lb)
        urut = np.argsort(kode, kind="stable")
        self.kode = kode[urut]
        self.tri = tri[urut]

    def nilai(self, X: np.ndarray, Y: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
        """Hasil: (lo, hi); NaN berarti tidak ada segitiga di bawah / atas titik itu."""
        lo = np.full(X.size, np.nan)
        hi = np.full(X.size, np.nan)
        dalam = (X >= self.x0) & (X <= self.x1) & (Y >= self.y0) & (Y <= self.y1)
        idx = np.flatnonzero(dalam)
        if idx.size == 0:
            return lo, hi
        kode = np.floor((Y[idx] - self.y0) / self.B).astype(np.int64) * self.nx \
            + np.floor((X[idx] - self.x0) / self.B).astype(np.int64)
        a = np.searchsorted(self.kode, kode, side="left")
        b = np.searchsorted(self.kode, kode, side="right")
        n = b - a
        if n.sum() == 0:
            return lo, hi
        pid = np.repeat(np.arange(idx.size), n)
        geser = np.arange(int(n.sum()), dtype=np.int64) - np.repeat(np.cumsum(n) - n, n)
        T = self.tri[np.repeat(a, n) + geser]
        X1 = self.A[T, 0]; Y1 = self.A[T, 1]
        X2 = self.Bv[T, 0]; Y2 = self.Bv[T, 1]
        X3 = self.C[T, 0]; Y3 = self.C[T, 1]
        d = (Y2 - Y3) * (X1 - X3) + (X3 - X2) * (Y1 - Y3)
        ok = np.abs(d) >= 1e-12
        dd = np.where(ok, d, 1.0)
        px = X[idx][pid]; py = Y[idx][pid]
        l1 = ((Y2 - Y3) * (px - X3) + (X3 - X2) * (py - Y3)) / dd
        l2 = ((Y3 - Y1) * (px - X3) + (X1 - X3) * (py - Y3)) / dd
        l3 = 1.0 - l1 - l2
        e = -1e-9
        kena = ok & (l1 >= e) & (l2 >= e) & (l3 >= e)
        if not kena.any():
            return lo, hi
        z = l1 * self.A[T, 2] + l2 * self.Bv[T, 2] + l3 * self.C[T, 2]
        p = pid[kena]; zv = z[kena]
        L = np.full(idx.size, np.inf)
        H = np.full(idx.size, -np.inf)
        np.minimum.at(L, p, zv)
        np.maximum.at(H, p, zv)
        ada = np.isfinite(H)
        lo[idx[ada]] = L[ada]
        hi[idx[ada]] = H[ada]
        return lo, hi


def _sub_n(SX: np.ndarray, SY: np.ndarray, SZ: np.ndarray, mins: Optional[Sequence[float]] = None) -> np.ndarray:
    """Jumlah sub-sel per sumbu (n x 3) -- padanan rpSubN (web-src/rpsub.js): n = Math.round(s / min), paling sedikit 1.
    mins = ukuran minimum per sumbu; None = terkecil (> 0) di larik ini."""
    N = np.ones((SX.size, 3), dtype=np.int64)
    for a, S in enumerate((SX, SY, SZ)):
        if mins is not None:                              # ukuran minimum dari luar (mis. seluruh file .mdl)
            mn = float(mins[a])
        else:
            pos = S[np.isfinite(S) & (S > 0)]
            if pos.size == 0:
                continue
            mn = float(pos.min())
        with np.errstate(invalid="ignore", divide="ignore"):
            k = np.floor(S / mn + 0.5)                      # Math.round (setengah dibulatkan ke atas)
        N[:, a] = np.where(np.isfinite(k) & (k > 1), k, 1).astype(np.int64)
    return N


def _kolom_unik(X: np.ndarray, Y: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
    """Kolom XY yang persis sama (blok bertumpuk) cukup dinilai sekali: (indeks wakil, peta kolom -> wakil)."""
    ix = np.unique(X, return_inverse=True)[1]
    uy, iy = np.unique(Y, return_inverse=True)
    _, wakil, balik = np.unique(ix.astype(np.int64) * uy.size + iy, return_index=True, return_inverse=True)
    return wakil, balik


def _pertama(uji, n: np.ndarray, tebak: np.ndarray) -> np.ndarray:
    """c terkecil di 0..n yang uji(c, indeks) benar (n = tidak ada); uji salah lalu benar menurut c. `tebak` hanya titik awal:
    hasilnya dibetulkan dengan perbandingan pusat yang sebenarnya, sama dengan rpRentang di web-src/rpsub.js."""
    c = np.clip(np.nan_to_num(tebak, nan=0.0, posinf=4e18, neginf=0.0), 0, n).astype(np.int64)
    k = np.flatnonzero(c > 0)
    while k.size:                                         # terlalu jauh: mundur
        k = k[uji(c[k] - 1, k)]
        c[k] -= 1
        k = k[c[k] > 0]
    k = np.flatnonzero(c < n)
    while k.size:                                         # belum sampai: maju
        k = k[~uji(c[k], k)]
        c[k] += 1
        k = k[c[k] < n[k]]
    return c


def _pip(P: np.ndarray, X: np.ndarray, Y: np.ndarray) -> np.ndarray:
    """Titik di dalam poligon (ray crossing), padanan rpPip() termasuk aturan tepinya."""
    c = np.zeros(X.size, dtype=bool)
    n = P.shape[0]
    for i in range(n):
        j = (i - 1) % n
        ax, ay = float(P[i, 0]), float(P[i, 1])
        bx, by = float(P[j, 0]), float(P[j, 1])
        if ay == by:
            continue                      # sisi mendatar: (a[1]>y) !== (b[1]>y) tidak mungkin benar
        silang = (ay > Y) != (by > Y)
        if not silang.any():
            continue
        xx = (bx - ax) * (Y - ay) / (by - ay) + ax
        c ^= silang & (X < xx)
    return c


def _poligon(rings: Sequence[Sequence[Sequence[float]]], X: np.ndarray, Y: np.ndarray) -> np.ndarray:
    """Di dalam SALAH SATU ring (tiap ring punya kotak pembatas sendiri, sama dengan rpPoly)."""
    out = np.zeros(X.size, dtype=bool)
    for ring in rings:
        P = np.asarray(ring, dtype=np.float64)
        if P.shape[0] < 3:
            continue
        kotak = ((X >= P[:, 0].min()) & (X <= P[:, 0].max())
                 & (Y >= P[:, 1].min()) & (Y <= P[:, 1].max()))
        sisa = np.flatnonzero(kotak & ~out)
        if sisa.size == 0:
            continue
        out[sisa] = _pip(P, X[sisa], Y[sisa])
    return out


# ---------------------------------------------------------------------------
def run(payload: Dict[str, Any]) -> Dict[str, Any]:
    """Titik masuk HTTP.

    payload:
      blocks : {x, y, z, sx, sy, sz}           -- koordinat dunia
      off    : [offX, offY]                     -- geseran ke koordinat lokal
      rot    : {ex, ey, ez}                     -- arah sumbu blok di lapangan (model berotasi); kosong = sejajar sumbu lapangan
      num    : {nama_atribut: [nilai per blok]}
      cat    : {nama: {codes: [...], dict: [...]}}   (opsional, untuk grup kategori / domain)
      opsi   : {cuts:[...], gr, atts:[...], unit:{}, grp:'none'|'bench'|'cat', bh, bref,
                catAttr, z0, z1, subMin:[x, y, z] (ukuran sub-blok minimum), frac, fA, fOp, fV, sg, sgCol, sgZero, sgRep,
                poly:[[[x,y],...]], polyOut, dom:{mode:'all'|'cat'|'wf', attr, pilih:[...]},
                surf:{atas:{idw|tin}, bawah:{idw|tin}, atasTegas, bawahTegas},
                sx:[{tin:{v,t}, side:'above'|'below'}]}
    hasil   : {rows:[{c, G:{grup:{n, v, t, s:{att:{tw, w}}}}}], nb, nOut, nPart, ms}
    """
    t0 = time.perf_counter()
    B = payload.get("blocks") or {}
    X = np.asarray(B.get("x") or [], dtype=np.float64)
    Y = np.asarray(B.get("y") or [], dtype=np.float64)
    Z = np.asarray(B.get("z") or [], dtype=np.float64)
    SXb = np.asarray(B.get("sx") or [], dtype=np.float64)
    SYb = np.asarray(B.get("sy") or [], dtype=np.float64)
    SZb = np.asarray(B.get("sz") or [], dtype=np.float64)
    n = X.size
    if not (n == Y.size == Z.size == SXb.size == SYb.size == SZb.size):
        raise ValueError("panjang larik blok tidak sama")
    if n == 0:
        raise ValueError("tidak ada blok")
    o = payload.get("opsi") or {}
    num = payload.get("num") or {}
    cat = payload.get("cat") or {}
    off = payload.get("off") or [0.0, 0.0]
    xl = X - float(off[0])
    yl = Y - float(off[1])

    gr = o.get("gr")
    if not gr or gr not in num:
        raise ValueError("atribut kadar untuk cut-off tidak ada")
    atts = [a for a in (o.get("atts") or []) if a in num]
    if gr not in atts:
        atts.insert(0, gr)
    cuts = sorted(float(c) for c in (o.get("cuts") or [0]) if np.isfinite(float(c)))
    if not cuts:
        cuts = [0.0]
    G = np.asarray(num[gr], dtype=np.float64)

    # ---- blok induk octree -> titik sub-sel (lihat docstring modul) ----
    S0 = o.get("surf") or {}
    posisi = (o.get("z0") not in (None, "") or o.get("z1") not in (None, "") or bool(o.get("poly"))
              or bool(S0.get("atas") or S0.get("bawah")) or bool(o.get("sx"))
              or (o.get("dom") or {}).get("mode") == "wf" or (o.get("grp") or "none") == "bench")
    Nsel = _sub_n(SXb, SYb, SZb, o.get("subMin")) if posisi else np.ones((n, 3), dtype=np.int64)
    nPar = int(np.count_nonzero(Nsel.prod(axis=1) > 1))
    rot = payload.get("rot")
    if not rot and not (o.get("poly") or S0.get("atas") or S0.get("bawah") or o.get("sx") or (o.get("dom") or {}).get("mode") == "wf"):
        Nsel[:, :2] = 1                                  # hanya letak tegaknya yang menentukan
    Nc = Nsel.prod(axis=1)
    kol = Nc if rot else Nsel[:, 0] * Nsel[:, 1]         # kolom XY per blok; blok berotasi: tiap sub-blok berdiri sendiri
    if int(kol.sum()) > 50_000_000:
        raise ValueError("Sub-blok minimum terlalu kecil untuk model ini.")
    par = np.repeat(np.arange(n, dtype=np.int64), kol)
    awal = np.cumsum(kol) - kol                          # indeks kolom pertama tiap blok
    t = np.arange(par.size, dtype=np.int64) - awal[par]
    ny = Nsel[par, 1]

    def sumbu(C, S, nn, ii):
        d = S / nn
        return np.where(nn > 1, C - S / 2 + d / 2 + ii * d, C)
    if rot:                                              # dibagi di sumbu blok, lalu diputar (padanan BMR.pecah di web-src/bmrot.js)
        nzb = Nsel[par, 2]
        ii = (t // nzb // ny, t // nzb % ny, t % nzb)
        L = [(i + 0.5) * (S / Nsel[:, a])[par] - S[par] / 2 for a, (i, S) in enumerate(zip(ii, (SXb, SYb, SZb)))]
        E = [list(rot["ex"]) + [0.0], list(rot["ey"]) + [0.0], rot.get("ez") or [0.0, 0.0, 1.0]]
        X, Y, Zr = (C[par] + sum(L[a] * float(E[a][k]) for a in range(3)) for k, C in enumerate((X, Y, Z)))
    else:
        X, Y = sumbu(X[par], SXb[par], Nsel[par, 0], t // ny), sumbu(Y[par], SYb[par], ny, t % ny)
    xl = X - float(off[0])
    yl = Y - float(off[1])
    nz = np.ones(par.size, dtype=np.int64) if rot else Nsel[par, 2]
    dz = (SZb / Nsel[:, 2])[par]
    Z0 = Zr if rot else sumbu(Z, SZb, Nsel[:, 2], 0)[par]               # pusat sub-sel terbawah; pusat ke-c = Z0 + c * dz

    # rentang Z yang lolos per kolom: z >= lo, z > loK, z <= hi, z < hiK
    lo, loK = np.full(par.size, -np.inf), np.full(par.size, -np.inf)
    hi, hiK = np.full(par.size, np.inf), np.full(par.size, np.inf)
    hidup = np.ones(par.size, dtype=bool)
    nOut: Dict[str, int] = {"dom": 0, "surf": 0, "ext": 0, "z": 0, "poly": 0, "f": 0,
                            "nan": 0, "sg": 0, "frac": 0}
    KUNCI = list(nOut)
    alasan = np.full(n, -1, dtype=np.int64)              # alasan sub-sel PERTAMA tiap blok (indeks KUNCI); -1 = lolos
    zp = Z0[awal]

    def catat(kunci: str, buruk: np.ndarray) -> None:
        """Alasan sub-sel pertama tiap blok: yang pertama mengenai yang dicatat, seperti `return` di JS."""
        alasan[(alasan < 0) & buruk] = KUNCI.index(kunci)

    def per_blok(kunci: str, buruk: np.ndarray) -> None:
        """Syarat milik blok, sama untuk semua sub-selnya."""
        catat(kunci, buruk)
        hidup[buruk[par]] = False

    # 1. rentang RL
    z0 = o.get("z0")
    z1 = o.get("z1")
    if z0 not in (None, ""):
        lo[:] = float(z0)
    if z1 not in (None, ""):
        hi[:] = float(z1)
    catat("z", (zp < lo[awal]) | (zp > hi[awal]))

    # 2. poligon area
    rings = o.get("poly")
    if rings:
        buruk = _poligon(rings, xl, yl) == bool(o.get("polyOut"))
        catat("poly", buruk[awal])
        hidup[buruk] = False

    # 3. filter atribut
    fA = o.get("fA")
    if fA and fA in num:
        fv = float(o.get("fV"))
        op = o.get("fOp") or "ge"
        fa = np.asarray(num[fA], dtype=np.float64)
        if op == "ge":
            buruk = ~np.isfinite(fa) | (fa < fv)
        elif op == "le":
            buruk = ~np.isfinite(fa) | (fa > fv)
        elif op == "eq":
            buruk = ~np.isfinite(fa) | (np.abs(fa - fv) > 1e-9)
        else:
            buruk = ~np.isfinite(fa)
        per_blok("f", buruk)

    # 4. permukaan atas (topografi / topo progres) & bawah (desain pit), lalu 5. batas DTM tambahan. Kolom di luar jangkauan
    #    permukaan SELALU dibuang, seperti Surpac dan JS (0.24.68 / 0.24.81).
    def batasi(nilai, kunci_z) -> None:
        """nilai(k) = ketinggian permukaan di kolom k (NaN = di luar jangkauan); kunci_z menyempitkan rentang Z."""
        perlu = np.zeros(wakil.size, dtype=bool)
        perlu[balik[hidup]] = True
        zu = np.full(wakil.size, np.nan)
        zu[perlu] = nilai(wakil[perlu])
        zs = np.where(hidup, zu[balik], np.nan)
        kosong = np.isnan(zs)
        catat("ext", kosong[awal])
        hidup[kosong] = False
        catat("surf", kunci_z(zs))

    def di_bawah(zs):
        np.minimum(hi, zs, out=hi, where=hidup)
        return zp > zs[awal]

    def di_atas(zs):
        np.maximum(lo, zs, out=lo, where=hidup)
        return zp < zs[awal]

    def di_atas_ketat(zs):
        np.maximum(loK, zs, out=loK, where=hidup)
        return zp <= zs[awal]

    def di_bawah_ketat(zs):
        np.minimum(hiK, zs, out=hiK, where=hidup)
        return zp >= zs[awal]

    def permukaan(spek, sisi):
        """sisi: 1 = sisi atas permukaan bertumpuk, 0 = sisi bawah -- sama dengan zf() di rppit.js."""
        if spek.get("tin"):
            W = Tin(spek["tin"])
            return lambda k: W.nilai(X[k], Y[k])[sisi]
        W = Idw(spek["idw"])
        return lambda k: W.nilai(xl[k], yl[k])

    if S0.get("atas") or S0.get("bawah") or o.get("sx"):
        wakil, balik = _kolom_unik(X, Y)
    if S0.get("atas"):
        batasi(permukaan(S0["atas"], 1), di_bawah)
    if S0.get("bawah"):
        batasi(permukaan(S0["bawah"], 0), di_atas)
    for q in o.get("sx") or []:
        if (q.get("side") or "below") == "above":
            batasi(permukaan(q, 0), di_atas_ketat)
        else:
            batasi(permukaan(q, 1), di_bawah_ketat)

    # 6. domain
    dom = o.get("dom") or {}
    mode = dom.get("mode") or "all"
    lab = "semua blok"
    W = None
    if mode == "cat":
        C = cat.get(dom.get("attr"))
        if not C:
            raise ValueError("atribut kategori domain tidak ada")
        pilih = set(dom.get("pilih") or C["dict"])
        kode = np.asarray(C["codes"], dtype=np.int64)
        ikut = np.array([s in pilih for s in C["dict"]], dtype=bool)
        per_blok("dom", ~((kode != 65535) & ikut[np.clip(kode, 0, len(C["dict"]) - 1)]))
        lab = "%s = %s" % (dom.get("attr"), ", ".join(s for s in C["dict"] if s in pilih))
    elif mode == "wf":
        from . import subblok
        W = subblok.Mesh(dom["mesh"])
        k = np.flatnonzero(alasan < 0)
        buruk = np.zeros(n, dtype=bool)
        buruk[k] = ~W.inside(np.stack([xl[awal[k]], yl[awal[k]], zp[k]], axis=1))
        catat("dom", buruk)
        lab = "di dalam wireframe %s" % (dom.get("name") or "")

    # 7. kadar tidak sah
    per_blok("nan", ~np.isfinite(G) | (G <= NEG))

    # 8. SG
    sgCol = o.get("sgCol")
    sg_tetap = float(o.get("sg") or 2.6)
    if sgCol and sgCol in num:
        v = np.asarray(num[sgCol], dtype=np.float64)
        baik = np.isfinite(v) & (v > 0)
        # SG kosong / <= 0 (0.24.70): '' / 'mdl' (bawaan, seperti Surpac) = nilai bawaan atribut di .mdl (sgBawaan,
        # tanpa header .mdl = 0); 'zero' = 0; 'rep' = SG pengganti (cara GC-Ex) -- padanan bxSGv / bxSGeff di web-src/sgfix.js
        mode = o.get("sgZero") or "mdl"
        if mode == "zero":
            ganti = 0.0
        elif mode == "rep":
            r = float(o.get("sgRep") or 0)
            ganti = r if r > 0 else sg_tetap
        else:
            d = float(o.get("sgBawaan") or 0)
            ganti = d if (math.isfinite(d) and d > 0) else 0.0
        SG = np.where(baik, v, ganti)
    else:
        SG = np.full(n, sg_tetap)
    # SG 0 tetap dilaporkan (volume ada, tonase 0) seperti Surpac; yang dibuang hanya SG negatif / tidak sah
    per_blok("sg", ~(SG >= 0))

    # 9. proporsi volume sub-blok (sb_frac)
    FR = np.ones(n)
    if o.get("frac") is not False and "sb_frac" in num:
        fr = np.asarray(num["sb_frac"], dtype=np.float64)
        FR = np.where(np.isfinite(fr) & (fr >= 0) & (fr <= 1), fr, 1.0)
        per_blok("frac", FR <= 0)

    # ---- ruas yang lolos: (kolom, pusat sub-sel pertama, banyaknya) ----
    k = np.flatnonzero(hidup)
    zk = lambda c, i: Z0[k[i]] + c * dz[k[i]]
    a = _pertama(lambda c, i: (zk(c, i) >= lo[k[i]]) & (zk(c, i) > loK[k[i]]), nz[k],
                 np.ceil((np.maximum(lo, loK)[k] - Z0[k]) / dz[k]))
    b = _pertama(lambda c, i: (zk(c, i) > hi[k[i]]) | (zk(c, i) >= hiK[k[i]]), nz[k],
                 np.floor((np.minimum(hi, hiK)[k] - Z0[k]) / dz[k]) + 1)
    isi = b > a
    k, a, b = k[isi], a[isi], b[isi]
    grp = o.get("grp") or "none"
    bh = max(0.1, float(o.get("bh") or 5))
    br = float(o.get("bref") or 0)

    def urai(m):
        """Ulangi tiap ruas m kali; hasil: indeks ruas dan nomor urutnya."""
        i = np.repeat(np.arange(m.size, dtype=np.int64), m)
        return i, np.arange(i.size, dtype=np.int64) - np.repeat(np.cumsum(m) - m, m)
    if W is not None:                                    # solid: tiap pusat sub-sel di dalam rentang diuji
        i, j = urai(b - a)
        k, a = k[i], a[i] + j
        di = W.inside(np.stack([xl[k], yl[k], Z0[k] + a * dz[k]], axis=1)) if k.size else np.zeros(0, dtype=bool)
        k, a = k[di], a[di]
        b = a + 1
    elif grp == "bench" and k.size:                      # dibelah di batas bench
        kb = lambda c, i: np.floor((Z0[k[i]] + c * dz[k[i]] - br) / bh + 1e-9)
        semua = np.arange(k.size)
        k0 = kb(a, semua)
        i, j = urai((kb(b - 1, semua) - k0).astype(np.int64) + 1)
        tepi = _pertama(lambda c, q: kb(c, i[q]) >= k0[i[q]] + j[q], b[i],
                        np.ceil(((k0[i] + j) * bh + br - Z0[k[i]]) / dz[k[i]]))
        aw = np.maximum(tepi, a[i])
        ak = np.append(aw[1:], 0)
        akhir = np.append(i[1:] != i[:-1], True)
        ak[akhir] = b[i[akhir]]
        isi = ak > aw
        k, a, b = k[i][isi], aw[isi], ak[isi]
    pk = par[k]

    # ---- alasan terbuang per BLOK: blok tanpa sub-sel lolos dicatat dengan alasan sub-sel PERTAMANYA ----
    lolos_blok = np.zeros(n, dtype=bool)
    lolos_blok[pk] = True
    for j, nama in enumerate(KUNCI):
        nOut[nama] += int(np.count_nonzero(alasan[~lolos_blok] == j))
    nPart = int(np.count_nonzero(FR[lolos_blok] < 0.999))

    # ---- agregasi ----
    w = (b - a) / Nc[pk]                                 # bagian volume ruas ini (blok biasa: 1)
    vol = SXb[pk] * SYb[pk] * SZb[pk] * FR[pk] * w
    ton = SXb[pk] * SYb[pk] * SZb[pk] * SG[pk] * FR[pk] * w
    _, ip = np.unique(pk, return_index=True)
    satu = np.zeros(k.size)
    satu[ip] = 1.0                                       # jumlah blok: sekali per blok, di sub-sel lolos pertama
    if grp == "bench":
        kunci = np.floor((Z0[k] + a * dz[k] - br) / bh + 1e-9).astype(np.int64).astype(str)
    elif grp == "cat":
        C = cat.get(o.get("catAttr")) or {}
        if C:
            kode = np.asarray(C["codes"], dtype=np.int64)[pk]
            nama = np.array(list(C["dict"]) + ["(kosong)"], dtype=object)
            kunci = nama[np.where(kode == 65535, len(C["dict"]), np.clip(kode, 0, len(C["dict"]) - 1))]
            kunci = np.asarray([str(s) for s in kunci])
        else:
            kunci = np.full(k.size, "Total")
    else:
        kunci = np.full(k.size, "Total")

    A = {a: np.asarray(num[a], dtype=np.float64)[pk] for a in atts}
    gk = G[pk]
    grup_unik, gidx = np.unique(kunci, return_inverse=True)
    rows = []
    for c in cuts:
        pakai = gk >= c
        Gd: Dict[str, Any] = {}
        if pakai.any():
            gi = gidx[pakai]
            cacah = np.rint(np.bincount(gi, weights=satu[pakai], minlength=grup_unik.size)).astype(np.int64)
            v = np.bincount(gi, weights=vol[pakai], minlength=grup_unik.size)
            t = np.bincount(gi, weights=ton[pakai], minlength=grup_unik.size)
            S2 = {}
            for a, va in A.items():
                av = va[pakai]
                sah = np.isfinite(av) & (av > NEG)
                tw = np.bincount(gi[sah], weights=(ton[pakai] * av)[sah], minlength=grup_unik.size)
                w = np.bincount(gi[sah], weights=ton[pakai][sah], minlength=grup_unik.size)
                S2[a] = (tw, w)
            ada = np.bincount(gi, minlength=grup_unik.size)
            for j, nama in enumerate(grup_unik):
                if ada[j] == 0:
                    continue
                Gd[str(nama)] = {
                    "n": int(cacah[j]), "v": float(v[j]), "t": float(t[j]),
                    "s": {a: {"tw": float(S2[a][0][j]), "w": float(S2[a][1][j])}
                          for a in atts if S2[a][1][j] > 0 or S2[a][0][j] != 0},
                }
        rows.append({"c": c, "G": Gd})

    return {"ok": True, "rows": rows, "cuts": cuts, "atts": atts, "nb": int(ip.size),
            "nOut": nOut, "nPart": nPart, "nPar": nPar, "lab": lab, "grp": grp, "bh": bh, "br": br,
            "nTot": int(n), "ms": int(round((time.perf_counter() - t0) * 1000))}
