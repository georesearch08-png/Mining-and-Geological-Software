//! Information effect: saat menambang, ore dan waste dipilih dari taksiran grade control, bukan dari kadar SMU yang sebenarnya.
//!
//! Taksiran SMU dari data grade control di kisi `jarak` dihitung dengan simple kriging. Taksiran itu tidak bias bersyarat
//! (E[kadar sebenarnya | taksiran] = taksiran), jadi tonase dan metal yang benar-benar terpilih mengikuti sebaran taksirannya:
//! change of support yang sama, dengan f diganti varians taksiran / varians komposit.
use crate::bm::{Sumbu, putar};
use crate::kriging::{cholesky, maju, titik_blok};
use crate::vario::Variogram;

/// titik grade control terdekat yang dipakai menaksir satu SMU
const MAKS: usize = 64;
/// letak kisi grade control terhadap SMU, per arah; hasilnya dirata-rata
const GESER: usize = 3;
/// titik diskretisasi SMU per arah
const SISI: usize = 4;

/// Titik grade control di sekitar SMU yang berpusat di titik nol, terdekat dulu. `geser` = bagian dari jarak kisi.
fn titik(v: &Variogram, smu: [f64; 3], jarak: [f64; 3], geser: [f64; 3], r: &Option<Sumbu>) -> Vec<[f64; 3]> {
    let sumbu = v.sumbu();
    let n = [0, 1, 2].map(|k| (smu[k] / 2.0 / jarak[k]).ceil() as i64 + 3);
    let mut l = vec![];
    for z in -n[2]..=n[2] {
        for y in -n[1]..=n[1] {
            for x in -n[0]..=n[0] {
                let p = [(x, 0), (y, 1), (z, 2)].map(|(i, k)| (i as f64 + geser[k]) * jarak[k]);
                // jarak ke tepi SMU; titik di dalamnya nol
                let luar = [0, 1, 2].map(|k| p[k].signum() * (p[k].abs() - smu[k] / 2.0).max(0.0));
                let q = crate::hitung::satuan(v, &sumbu, putar(r, luar));
                l.push((q.iter().map(|q| q * q).sum::<f64>(), putar(r, p)));
            }
        }
    }
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    l.truncate(MAKS);
    l.into_iter().map(|l| l.1).collect()
}
/// Kisi yang jauh lebih rapat daripada SMU tidak menambah informasi yang berarti, tetapi melewati `MAKS` titik.
fn rapat(smu: [f64; 3], jarak: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| jarak[k].max(smu[k] / SISI as f64))
}
/// Faktor Cholesky kovarians antar titik (L), dan L^-1 kali kovarians titik dengan rata-rata SMU.
fn sistem(v: &Variogram, smu: [f64; 3], t: &[[f64; 3]], r: &Option<Sumbu>) -> (Vec<f64>, Vec<f64>) {
    let (sumbu, m) = (v.sumbu(), t.len());
    let kov = |a: [f64; 3], b: [f64; 3]| v.kovarians([a[0] - b[0], a[1] - b[1], a[2] - b[2]], &sumbu);
    let mut k = vec![0.0; m * m];
    for i in 0..m {
        for j in 0..=i {
            k[i * m + j] = kov(t[i], t[j]);
        }
        k[i * m + i] += v.nugget + 1e-9 * v.sill();
    }
    cholesky(&mut k, m);
    let isi = titik_blok([0.0; 3], smu, SISI, r);
    let mut u: Vec<f64> = t.iter().map(|t| isi.iter().map(|p| kov(*p, *t)).sum::<f64>() / isi.len() as f64).collect();
    maju(&k, m, &mut u);
    (k, u)
}
/// Varians taksiran SMU dari data grade control berjarak `jarak`, dibagi varians komposit. Tidak lebih dari `faktor_f`.
pub fn faktor_info(v: &Variogram, smu: [f64; 3], jarak: [f64; 3], r: &Option<Sumbu>) -> f64 {
    let j = rapat(smu, jarak);
    let n = GESER * GESER * GESER;
    let s: f64 = (0..n)
        .map(|q| [q % GESER, q / GESER % GESER, q / GESER / GESER].map(|i| (i as f64 + 0.5) / GESER as f64))
        .map(|g| sistem(v, smu, &titik(v, smu, j, g, r), r).1.iter().map(|u| u * u).sum::<f64>())
        .sum();
    (s / n as f64 / v.sill()).min(v.faktor_f(smu))
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::dukungan::dgm;
    use crate::vario::{Jenis, Struktur};

    fn vario(nugget: f64, sill: f64, range: [f64; 3]) -> Variogram {
        Variogram { nugget, struktur: vec![Struktur { jenis: Jenis::Spherical, sill, range }], ..Default::default() }
    }
    #[test]
    fn makin_jarang_makin_kecil() {
        let v = vario(0.3, 0.7, [60.0, 40.0, 12.0]);
        let f = v.faktor_f([5.0; 3]);
        let l: Vec<f64> = [1.0, 5.0, 10.0, 20.0, 40.0, 400.0].iter().map(|j| faktor_info(&v, [5.0; 3], [*j, *j, 5.0], &None)).collect();
        assert!(l.windows(2).all(|w| w[1] < w[0]) && l[0] < f && l[0] > 0.85 * f && l[5] < 0.1 * f, "f {f}: {l:?}");
        // tanpa nugget dan sangat rapat: taksirannya hampir sempurna
        let v = vario(0.0, 1.0, [60.0; 3]);
        assert!(faktor_info(&v, [5.0; 3], [1.0; 3], &None) > 0.98 * v.faktor_f([5.0; 3]));
        // nugget murni tidak bisa ditaksir
        assert!(faktor_info(&vario(1.0, 0.0, [1.0; 3]), [5.0; 3], [5.0; 3], &None) < 1e-9);
        // satu titik tepat di tengah SMU yang sangat kecil: varians = C(0)^2 / (C(0) + nugget)
        let v = vario(0.5, 0.5, [10.0; 3]);
        let u = sistem(&v, [1e-6; 3], &[[0.0; 3]], &None).1;
        assert!((u[0] * u[0] - 0.25).abs() < 1e-6);
    }
    /// Penambangan tiruan: kadar SMU sebenarnya diketahui, SMU dipilih dari taksiran grade control yang bernugget, lalu tonase dan metal
    /// sebenarnya dijumlahkan. Metal yang hilang terhadap pemilihan sempurna harus sama dengan yang diramalkan.
    #[test]
    fn sama_dengan_penambangan_tiruan() {
        let mut s = 99u64;
        let mut u = move || { s = s.wrapping_add(0x9E3779B97F4A7C15); let mut z = s; z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 };
        let mut g = move || libm::sqrt(-2.0 * libm::log(1.0 - u())) * libm::cos(std::f64::consts::TAU * u());
        // log kadar: nugget 0,35 dan medan berkovarians exp(-h^2 / a^2): variogramnya gaussian dengan range praktis a akar 3
        let (s2, n, a, smu, jarak) = (0.7f64, 0.35f64, 25.0f64, [10.0; 3], [20.0, 20.0, 10.0]);
        let c = |r: f64| (libm::exp(s2 * (1.0 - n) * r) - 1.0) / (libm::exp(s2) - 1.0);
        let mut v = vario(1.0 - c(1.0), c(1.0), [a * libm::sqrt(3.0); 3]);
        v.struktur[0].jenis = Jenis::Gaussian;
        const M: usize = 150;
        // tonase dan metal: dipilih dari taksiran, lalu dipilih dari kadar sebenarnya
        let (cut, mut nyata, mut semua) = ([1.0, 1.5, 2.5], [[0.0; 4]; 3], 0.0);
        for m in 0..M {
            let om: Vec<([f64; 3], f64)> = (0..250).map(|_| ([0; 3].map(|_| g() * libm::sqrt(2.0) / a), g() * 50.0)).collect();
            let medan = |p: [f64; 3]| om.iter().map(|(w, f)| libm::cos(w[0] * p[0] + w[1] * p[1] + w[2] * p[2] + f)).sum::<f64>() * libm::sqrt(2.0 / 250.0);
            let geser = [m % 3, m / 3 % 3, m / 9 % 3].map(|i| (i as f64 + 0.5) / 3.0);
            let t = titik(&v, smu, jarak, geser, &None);
            let (l, u) = sistem(&v, smu, &t, &None);
            for q in 0..36 {
                let p = [(q % 6) as f64 * 90.0, (q / 6) as f64 * 90.0, 0.0];
                let kadar = |d: &[f64; 3], e: f64, n: f64| libm::exp(libm::sqrt(s2) * (libm::sqrt(1.0 - n) * medan([0, 1, 2].map(|k| p[k] + d[k])) + libm::sqrt(n) * e) - s2 / 2.0);
                let isi = titik_blok([0.0; 3], smu, 3, &None);
                // rata-rata nugget di dalam SMU = harapannya
                let benar = isi.iter().map(|d| libm::exp(libm::sqrt(s2 * (1.0 - n)) * medan([0, 1, 2].map(|k| p[k] + d[k])) - s2 * (1.0 - n) / 2.0)).sum::<f64>() / isi.len() as f64;
                let mut z: Vec<f64> = t.iter().map(|d| kadar(d, g(), n) - 1.0).collect();
                maju(&l, t.len(), &mut z);
                let taksir = 1.0 + z.iter().zip(&u).map(|(a, b)| a * b).sum::<f64>();
                semua += 1.0;
                for (o, c) in nyata.iter_mut().zip(cut) {
                    for (k, _) in [taksir, benar].iter().enumerate().filter(|x| *x.1 >= c) {
                        (o[2 * k], o[2 * k + 1]) = (o[2 * k] + 1.0, o[2 * k + 1] + benar);
                    }
                }
            }
        }
        // histogram teoretis, supaya selisihnya bukan karena sampel
        let h: Vec<(f64, f64)> = (0..4000).map(|i| (libm::exp(libm::sqrt(s2) * crate::dukungan::kuantil((i as f64 + 0.5) / 4000.0) - s2 / 2.0), 1.0)).collect();
        let (f, fi) = (v.faktor_f(smu), faktor_info(&v, smu, jarak, &None));
        let (tanpa, dengan) = (dgm(&h, f).unwrap(), dgm(&h, fi).unwrap());
        println!("f {f:.3}, dengan information effect {fi:.3}; {} SMU", semua);
        let mut hilang = [0.0; 2];
        for (c, n) in cut.iter().zip(nyata) {
            let (a, b) = (tanpa.di_atas(*c), dengan.di_atas(*c));
            let n = n.map(|n| n / semua);
            println!("cut-off {c}: nyata T {:.3} Q {:.3} (sempurna {:.3} {:.3}) | tanpa {:.3} {:.3} | dengan {:.3} {:.3}", n[0], n[1], n[2], n[3], a.0, a.1, b.0, b.1);
            // metal yang hilang karena memilih dari taksiran, teori lawan tiruan
            hilang[0] += a.1 - b.1;
            hilang[1] += n[3] - n[1];
        }
        println!("metal hilang, jumlah tiga cut-off: teori {:.4}, tiruan {:.4}", hilang[0], hilang[1]);
        assert!(fi < 0.85 * f && hilang[1] > 0.05 && (hilang[0] / hilang[1] - 1.0).abs() < 0.2);
    }
}
