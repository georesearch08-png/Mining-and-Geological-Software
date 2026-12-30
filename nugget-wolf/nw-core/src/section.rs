//! Section: potongan tegak berazimut bebas atau mendatar lewat blok dan wireframe, dan proyeksi tebal serta kadar ke satu bidang.
use crate::bm::{Sumbu, putar};
use crate::mesh::Mesh;

/// Bidang gambar: sumbu ke kanan, ke atas, dan tegak lurus bidang; koordinat pada tiap sumbu dikurangi `nol`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bidang {
    pub sumbu: [[f64; 3]; 3],
    pub nol: [f64; 3],
}
fn titik(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
impl Bidang {
    /// Bidang tegak; kanan = azimut `az` (derajat). Sumbu tegak lurusnya menghadap ke timur atau utara.
    pub fn tegak(az: f64) -> Bidang {
        let az = az.rem_euclid(360.0);
        // arah mata angin tepat, supaya koordinatnya tepat pula
        let (s, c) = match az {
            0.0 => (0.0, 1.0),
            90.0 => (1.0, 0.0),
            180.0 => (0.0, -1.0),
            270.0 => (-1.0, 0.0),
            _ => libm::sincos(az * std::f64::consts::PI / 180.0),
        };
        let n = if s.abs() > c.abs() { s.signum() } else { -c.signum() };
        Bidang { sumbu: [[s, c, 0.0], [0.0, 0.0, 1.0], [-c * n, s * n, 0.0]], nol: [0.0; 3] }
    }
    /// Bidang mendatar: kanan = timur, atas = utara.
    pub fn datar() -> Bidang {
        Bidang { sumbu: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], nol: [0.0; 3] }
    }
    pub fn ke(&self, p: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| titik(p, self.sumbu[k]) - self.nol[k])
    }
    /// Kebalikan `ke`.
    pub fn dari(&self, q: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|d| (0..3).map(|k| (q[k] + self.nol[k]) * self.sumbu[k][d]).sum())
    }
    /// Batas kotak lapangan (x min, x maks, y min, ...) di sumbu bidang ini.
    pub fn rentang(&self, g: [f64; 6]) -> [[f64; 2]; 3] {
        let mut o = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
        for i in 0..8 {
            let q = self.ke([g[i & 1], g[2 + (i >> 1 & 1)], g[4 + (i >> 2)]]);
            (0..3).for_each(|k| o[k] = [o[k][0].min(q[k]), o[k][1].max(q[k])]);
        }
        o
    }
}

/// Setengah lebar blok sepanjang ketiga sumbu bidang.
pub fn jari(b: &Bidang, uk: [f64; 3], r: &Option<Sumbu>) -> [f64; 3] {
    let e = kotak(b, [0.0; 3], uk, r).1;
    [0, 1, 2].map(|j| e[0][j].abs() + e[1][j].abs() + e[2][j].abs())
}
/// Setengah rusuk blok (tiga vektor) dan pusatnya di koordinat bidang.
fn kotak(b: &Bidang, p: [f64; 3], uk: [f64; 3], r: &Option<Sumbu>) -> ([f64; 3], [[f64; 3]; 3]) {
    let e = [0, 1, 2].map(|k| {
        let mut v = [0.0; 3];
        v[k] = uk[k] / 2.0;
        let v = putar(r, v);
        [0, 1, 2].map(|j| titik(v, b.sumbu[j]))
    });
    (b.ke(p), e)
}
/// Irisan satu blok dengan bidang pada jarak `d`: poligon cembung (3 sampai 6 sudut), atau kosong.
pub fn iris_blok(b: &Bidang, d: f64, p: [f64; 3], uk: [f64; 3], r: &Option<Sumbu>) -> Vec<[f64; 2]> {
    let (c, e) = kotak(b, p, uk, r);
    // digeser sedikit: bidang yang tepat di sisi blok hanya memotong satu dari dua blok yang bersentuhan
    let d = d + 1e-7;
    if (c[2] - d).abs() > e[0][2].abs() + e[1][2].abs() + e[2][2].abs() {
        return vec![];
    }
    let sudut = |i: usize| [0, 1, 2].map(|j| c[j] + (0..3).map(|k| if i >> k & 1 == 1 { e[k][j] } else { -e[k][j] }).sum::<f64>());
    let mut o: Vec<[f64; 2]> = vec![];
    for i in 0..8usize {
        for k in (0..3).filter(|k| i >> k & 1 == 0) {
            let (a, z) = (sudut(i), sudut(i | 1 << k));
            if (a[2] > d) != (z[2] > d) {
                let t = (d - a[2]) / (z[2] - a[2]);
                o.push([a[0] + t * (z[0] - a[0]), a[1] + t * (z[1] - a[1])]);
            }
        }
    }
    let m = [0, 1].map(|j| o.iter().map(|q| q[j]).sum::<f64>() / o.len().max(1) as f64);
    o.sort_by(|a, b| libm::atan2(a[1] - m[1], a[0] - m[0]).total_cmp(&libm::atan2(b[1] - m[1], b[0] - m[0])));
    o
}
/// Garis potong wireframe dengan bidang pada jarak `d`.
pub fn iris_mesh(b: &Bidang, d: f64, m: &Mesh) -> Vec<[[f64; 2]; 2]> {
    let d = d + 1.3e-7;
    let v: Vec<[f64; 3]> = m.v.iter().map(|p| b.ke(*p)).collect();
    m.t.iter()
        .filter_map(|t| {
            let p = t.map(|i| v[i as usize]);
            let mut o = [[0.0; 2]; 2];
            let mut n = 0;
            for (a, z) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                if (a[2] > d) != (z[2] > d) && n < 2 {
                    let t = (d - a[2]) / (z[2] - a[2]);
                    o[n] = [a[0] + t * (z[0] - a[0]), a[1] + t * (z[1] - a[1])];
                    n += 1;
                }
            }
            (n == 2).then_some(o)
        })
        .collect()
}

/// Blok yang diproyeksikan ke kisi di bidang gambar. Tiap sel = satu garis tegak lurus bidang lewat pusat sel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proyeksi {
    pub asal: [f64; 2],
    pub sel: [f64; 2],
    pub n: [usize; 2],
    /// panjang garis di dalam blok (m); 0 = tidak ada blok
    pub tebal: Vec<f64>,
    /// rata-rata nilai berbobot panjang itu; NaN = tidak ada blok bernilai
    pub nilai: Vec<f64>,
}
const MAKS_SEL: f64 = 250_000.0;
/// `blok` = pusat, ukuran, nilai. `sel` = ukuran sel yang diminta; diperbesar bila kisinya terlalu banyak.
pub fn proyeksi(b: &Bidang, blok: &[([f64; 3], [f64; 3], Option<f64>)], r: &Option<Sumbu>, sel: [f64; 2]) -> Proyeksi {
    let mut g = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    let k: Vec<_> = blok.iter().map(|(p, uk, _)| kotak(b, *p, *uk, r)).collect();
    let jari = |e: &[[f64; 3]; 3], j: usize| e[0][j].abs() + e[1][j].abs() + e[2][j].abs();
    for (c, e) in &k {
        (0..2).for_each(|j| g[j] = [g[j][0].min(c[j] - jari(e, j)), g[j][1].max(c[j] + jari(e, j))]);
    }
    if !(g[0][1] > g[0][0] && g[1][1] > g[1][0]) {
        return Proyeksi::default();
    }
    let luas = (g[0][1] - g[0][0]) / sel[0] * ((g[1][1] - g[1][0]) / sel[1]);
    let sel = sel.map(|s| s * (luas / MAKS_SEL).sqrt().max(1.0));
    let n = [0, 1].map(|j| (libm::ceil((g[j][1] - g[j][0]) / sel[j] - 1e-6) as usize).max(1));
    let asal = [g[0][0], g[1][0]];
    let (mut tebal, mut isi, mut jumlah) = (vec![0.0; n[0] * n[1]], vec![0.0; n[0] * n[1]], vec![0.0; n[0] * n[1]]);
    for ((c, e), (_, _, v)) in k.iter().zip(blok) {
        let rg = [0, 1].map(|j| {
            let q = |x: f64| ((x - asal[j]) / sel[j] - 0.5).clamp(-1.0, n[j] as f64);
            (libm::ceil(q(c[j] - jari(e, j)) - 1e-9).max(0.0) as usize, (libm::floor(q(c[j] + jari(e, j)) + 1e-9) + 1.0).max(0.0).min(n[j] as f64) as usize)
        });
        for y in rg[1].0..rg[1].1 {
            for x in rg[0].0..rg[0].1 {
                // digeser sangat sedikit supaya garis tidak tepat di sisi dua blok yang bersentuhan
                let q = [asal[0] + (x as f64 + 0.5) * sel[0] - c[0] + 1.7e-7, asal[1] + (y as f64 + 0.5) * sel[1] - c[1] + 2.3e-7];
                let (mut a, mut z) = (f64::NEG_INFINITY, f64::INFINITY);
                for e in e {
                    let h2 = titik(*e, *e);
                    let (o, d) = ((e[0] * q[0] + e[1] * q[1]) / h2, e[2] / h2);
                    if d.abs() * h2.sqrt() < 1e-9 {
                        if o.abs() > 1.0 {
                            z = f64::NEG_INFINITY;
                        }
                    } else {
                        let (s, t) = ((-1.0 - o) / d, (1.0 - o) / d);
                        (a, z) = (a.max(s.min(t)), z.min(s.max(t)));
                    }
                }
                if z > a {
                    let i = y * n[0] + x;
                    tebal[i] += z - a;
                    if let Some(v) = v {
                        isi[i] += z - a;
                        jumlah[i] += (z - a) * v;
                    }
                }
            }
        }
    }
    Proyeksi { asal, sel, n, tebal, nilai: jumlah.iter().zip(&isi).map(|(j, i)| if *i > 0.0 { j / i } else { f64::NAN }).collect() }
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::padat::balok;

    fn luas(p: &[[f64; 2]]) -> f64 {
        (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>().abs() / 2.0
    }
    /// putaran 30 derajat pada Z lalu miring 20 derajat pada X
    fn miring() -> Option<Sumbu> {
        let ((s, c), (t, d)) = (libm::sincos(0.5235987755982988), libm::sincos(0.3490658503988659));
        Some([[c, -s * d, s * t], [s, c * d, -c * t], [0.0, t, d]])
    }
    #[test]
    fn bidang_tegak_dan_kebalikannya() {
        let b = Bidang::tegak(90.0);
        assert_eq!(b.ke([10.0, 20.0, 30.0]), [10.0, 30.0, 20.0]);
        // 0 derajat: kanan = utara, tegak lurus = timur
        assert_eq!(Bidang::tegak(0.0).ke([10.0, 20.0, 30.0]), [20.0, 30.0, 10.0]);
        for az in [0.0, 24.0, 90.0, 114.0, 294.0] {
            let b = Bidang { nol: [5.0, 0.0, -7.0], ..Bidang::tegak(az) };
            let (p, q) = ([123.0, -45.0, 6.0], b.dari(b.ke([123.0, -45.0, 6.0])));
            assert!((0..3).all(|k| (p[k] - q[k]).abs() < 1e-9), "{az}: {q:?}");
            // azimut 114 = ke timur-tenggara
            assert!(az != 114.0 || (b.sumbu[0][0] > 0.9 && b.sumbu[0][1] < -0.4));
        }
    }
    /// Volume blok = jumlah luas irisannya kali jarak antar irisan, untuk azimut dan putaran model apa pun.
    #[test]
    fn luas_irisan_menjadi_volume() {
        for r in [None, miring()] {
            for b in [Bidang::tegak(90.0), Bidang::tegak(37.0), Bidang::datar()] {
                let v: f64 = (-4000..4000).map(|i| luas(&iris_blok(&b, i as f64 * 0.005 + 0.0025, [1.0, 2.0, 3.0], [10.0, 6.0, 4.0], &r)) * 0.005).sum();
                assert!((v - 240.0).abs() < 0.1, "{v}");
            }
        }
    }
    /// Dua blok bersentuhan: bidang tepat di antaranya hanya memotong satu.
    #[test]
    fn bidang_di_batas_blok() {
        let b = Bidang::datar();
        let n = [0.5, 1.5].iter().filter(|z| !iris_blok(&b, 1.0, [0.0, 0.0, **z], [1.0; 3], &None).is_empty()).count();
        assert_eq!(n, 1);
    }
    #[test]
    fn garis_wireframe() {
        let m = balok([0.0, 0.0, 0.0], [10.0, 20.0, 5.0]);
        let l = iris_mesh(&Bidang::datar(), 2.0, &m);
        let p: f64 = l.iter().map(|s| f64::hypot(s[0][0] - s[1][0], s[0][1] - s[1][1])).sum();
        assert!((p - 60.0).abs() < 1e-9, "keliling {p}");
        assert!(iris_mesh(&Bidang::datar(), 6.0, &m).is_empty());
    }
    /// Tebal kali luas sel = volume; kadar berbobot tebal. Dua lapis blok: 2 m berkadar 1 dan 1 m berkadar 4.
    #[test]
    fn tebal_dan_kadar_proyeksi() {
        let mut l = vec![];
        for i in 0..20 {
            let (x, y) = ((i % 5) as f64 * 10.0, (i / 5) as f64 * 10.0);
            l.push(([x, y, 1.0], [10.0, 10.0, 2.0], Some(1.0)));
            l.push(([x, y, 2.5], [10.0, 10.0, 1.0], Some(4.0)));
        }
        let p = proyeksi(&Bidang::datar(), &l, &None, [5.0, 5.0]);
        assert_eq!(p.n, [10, 8]);
        assert!(p.tebal.iter().all(|t| (t - 3.0).abs() < 1e-9) && p.nilai.iter().all(|v| (v - 2.0).abs() < 1e-9));
        for r in [None, miring()] {
            for b in [Bidang::tegak(90.0), Bidang::tegak(37.0), Bidang::datar()] {
                let p = proyeksi(&b, &l, &r, [0.25, 0.1]);
                let v = p.tebal.iter().sum::<f64>() * p.sel[0] * p.sel[1];
                assert!((v / 6000.0 - 1.0).abs() < 0.01, "{v}");
            }
        }
        // blok tanpa nilai menambah tebal, tidak mengubah kadar
        l.push(([0.0, 0.0, 4.0], [10.0, 10.0, 2.0], None));
        let p = proyeksi(&Bidang::datar(), &l, &None, [10.0, 10.0]);
        assert!((p.tebal[0] - 5.0).abs() < 1e-9 && (p.nilai[0] - 2.0).abs() < 1e-9);
    }
}
