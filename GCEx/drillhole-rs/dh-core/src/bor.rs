//! Data bor siap tampil: port `SA.build` dan bagian awal viewer (offset, jejak, rentang).
use crate::jejak::{self, P3, Stasiun, Survei};
use crate::tabel::{self as t, Tabel, angka, kode, teks};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Assay {
    pub dari: f64,
    pub ke: f64,
    pub sampel: String,
    /// satu nilai per unsur; NaN = tidak ada data
    pub kadar: Vec<f64>,
    pub p: [P3; 2],
}
#[derive(Debug, Clone)]
pub struct Geo {
    pub dari: f64,
    pub ke: f64,
    /// indeks kode per atribut
    pub kode: Vec<Option<u16>>,
}
#[derive(Debug, Clone)]
pub struct Lubang {
    pub id: String,
    /// koordinat lokal (asli dikurangi offset)
    pub collar: P3,
    /// kedalaman di tabel collar; 0 bila tidak ada
    pub td: f64,
    /// `td` atau ujung assay terdalam
    pub dasar: f64,
    pub survei: Vec<Survei>,
    pub jejak: Vec<Stasiun>,
    pub assay: Vec<Assay>,
    pub geo: Vec<Geo>,
}
impl Lubang {
    pub fn titik(&self, dalam: f64) -> P3 {
        jejak::titik(&self.jejak, dalam)
    }
    /// Garis jejak dari collar sampai dasar.
    pub fn garis(&self) -> Vec<P3> {
        let mut g: Vec<P3> = self.jejak.iter().filter(|s| s.dalam < self.dasar).map(|s| s.p).collect();
        g.push(self.titik(self.dasar));
        if g.len() < 2 {
            g.insert(0, self.collar);
        }
        g
    }
}

/// Baris yang tidak ikut ditampilkan, dengan sebabnya.
#[derive(Debug, Clone, Default)]
pub struct Buangan {
    pub collar_kosong: Vec<String>,
    pub collar_ganda: Vec<String>,
    pub survei: Vec<(String, [Option<f64>; 3])>,
    pub assay_tanpa_sela: usize,
    pub assay: Vec<(String, f64, f64)>,
    /// kolom unsur yang memuat teks bukan angka: nama, jumlah, contoh
    pub bukan_angka: Vec<(String, usize, Vec<String>)>,
    pub sampel_kosong: usize,
    pub geo_tanpa_sela: usize,
    pub geo: Vec<(String, f64, f64)>,
    /// jumlah interval / survei per lubang yang tidak ada di collar
    pub assay_yatim: HashMap<String, usize>,
    pub geo_yatim: HashMap<String, usize>,
    pub survei_yatim: HashMap<String, usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Bor {
    pub nama: String,
    pub offset: [f64; 2],
    pub lubang: Vec<Lubang>,
    pub unsur: Vec<String>,
    /// atribut geologi: nama dan daftar kodenya
    pub atribut: Vec<(String, Vec<String>)>,
    /// x0 x1 y0 y1 z0 z1 lokal
    pub batas: [f64; 6],
    pub buangan: Buangan,
}

/// Empat tabel sesuai urutan `tabel::PERAN`.
#[derive(Debug, Clone, Default)]
pub struct Masukan {
    pub tabel: [Option<Tabel>; 4],
}

enum Sela {
    Kosong,
    Salah(f64, f64),
    Sah(f64, f64),
}
fn sela(tb: &Tabel, i: usize, dari: Option<usize>, ke: Option<usize>) -> Sela {
    match (angka(tb.sel(i, dari)), angka(tb.sel(i, ke))) {
        (Some(a), Some(b)) if b > a && a >= 0.0 => Sela::Sah(a, b),
        (Some(a), Some(b)) => Sela::Salah(a, b),
        _ => Sela::Kosong,
    }
}

impl Bor {
    pub fn susun(nama: &str, m: &Masukan) -> Result<Bor, String> {
        let [Some(tc), ts, ta, tg] = &m.tabel else { return Err("Data collar belum dipilih.".into()) };
        let mut b = Bor { nama: nama.into(), ..Default::default() };
        let k = [tc.cari_atau(t::HOLE, 0), tc.cari_atau(t::EAST, 1), tc.cari_atau(t::NORTH, 2), tc.cari_atau(t::RL, 3)];
        let (kt, kd, ka) = (tc.cari(t::TD), tc.cari(t::DIP), tc.cari(t::AZI));
        let mut letak: HashMap<String, usize> = HashMap::new();
        let mut asli: Vec<P3> = vec![];
        for i in 0..tc.r.len() {
            let id = teks(tc.sel(i, k[0])).to_string();
            if id.is_empty() {
                continue;
            }
            if letak.contains_key(&id) {
                b.buangan.collar_ganda.push(id);
                continue;
            }
            let (Some(x), Some(y), Some(z)) = (angka(tc.sel(i, k[1])), angka(tc.sel(i, k[2])), angka(tc.sel(i, k[3]))) else {
                b.buangan.collar_kosong.push(id);
                continue;
            };
            let td = angka(tc.sel(i, kt)).unwrap_or(0.0);
            letak.insert(id.clone(), b.lubang.len());
            asli.push([x, y, z]);
            b.lubang.push(Lubang { id, collar: [0.0; 3], td, dasar: td, survei: vec![], jejak: vec![], assay: vec![], geo: vec![] });
        }
        if b.lubang.is_empty() {
            return Err("Tidak ada collar yang sah. Periksa kolom Easting, Northing, dan RL.".into());
        }
        let nol = |s: usize| (asli.iter().map(|p| p[s]).fold(f64::INFINITY, f64::min) / 1000.0).floor() * 1000.0;
        b.offset = [nol(0), nol(1)];
        if let Some(ts) = ts {
            let k = [ts.cari_atau(t::HOLE, 0), ts.cari_atau(t::SDEP, 1), ts.cari_atau(t::DIP, 2), ts.cari_atau(t::AZI, 3)];
            for i in 0..ts.r.len() {
                let id = teks(ts.sel(i, k[0]));
                let v = [1, 2, 3].map(|q| angka(ts.sel(i, k[q])));
                match v {
                    _ if id.is_empty() => {}
                    [Some(dalam), Some(dip), Some(az)] if dalam >= 0.0 && dip.abs() <= 90.0 && (-360.0..=720.0).contains(&az) => match letak.get(id) {
                        Some(&q) => b.lubang[q].survei.push(Survei { dalam, dip, az }),
                        None => *b.buangan.survei_yatim.entry(id.into()).or_default() += 1,
                    },
                    _ => b.buangan.survei.push((id.into(), v)),
                }
            }
        } else if kd.is_some() && ka.is_some() {
            for i in 0..tc.r.len() {
                if let (Some(&q), Some(dip), Some(az)) = (letak.get(teks(tc.sel(i, k[0]))), angka(tc.sel(i, kd)), angka(tc.sel(i, ka))) {
                    b.lubang[q].survei.push(Survei { dalam: 0.0, dip, az });
                }
            }
        }
        for (l, p) in b.lubang.iter_mut().zip(&asli) {
            l.collar = [p[0] - b.offset[0], p[1] - b.offset[1], p[2]];
            l.jejak = jejak::bangun(l.collar, l.survei.clone());
        }
        if let Some(ta) = ta {
            let (h, d, e, s) = (ta.cari_atau(t::HOLE, 0), ta.cari_atau(t::FROM, 1), ta.cari_atau(t::TO, 2), ta.cari(t::SAMP));
            let unsur = ta.kolom_unsur(&[h, d, e, s]);
            b.unsur = unsur.iter().map(|k| ta.h[*k].clone()).collect();
            for &k in &unsur {
                let salah: Vec<&str> = (0..ta.r.len()).map(|i| ta.sel(i, Some(k))).filter(|v| !kode(*v).is_empty() && angka(*v).is_none()).map(teks).collect();
                if !salah.is_empty() {
                    b.buangan.bukan_angka.push((ta.h[k].clone(), salah.len(), salah.iter().take(3).map(|s| s.to_string()).collect()));
                }
            }
            for i in 0..ta.r.len() {
                let id = teks(ta.sel(i, h));
                if id.is_empty() {
                    continue;
                }
                match sela(ta, i, d, e) {
                    Sela::Kosong => b.buangan.assay_tanpa_sela += 1,
                    Sela::Salah(x, y) => b.buangan.assay.push((id.into(), x, y)),
                    Sela::Sah(dari, ke) => {
                        let Some(&q) = letak.get(id) else {
                            *b.buangan.assay_yatim.entry(id.into()).or_default() += 1;
                            continue;
                        };
                        let l = &mut b.lubang[q];
                        l.dasar = l.dasar.max(ke);
                        if s.is_some() && teks(ta.sel(i, s)).is_empty() {
                            b.buangan.sampel_kosong += 1;
                        }
                        let kadar = unsur.iter().map(|k| angka(ta.sel(i, Some(*k))).unwrap_or(f64::NAN)).collect();
                        l.assay.push(Assay { dari, ke, sampel: teks(ta.sel(i, s)).into(), kadar, p: [l.titik(dari), l.titik(ke)] });
                    }
                }
            }
        }
        if let Some(tg) = tg {
            let (h, d, e) = (tg.cari_atau(t::HOLE, 0), tg.cari_atau(t::FROM, 1), tg.cari_atau(t::TO, 2));
            let kat = tg.kolom_kategori(&[h, d, e]);
            let nomor: Vec<HashMap<&str, u16>> = kat.iter().map(|(_, d)| d.iter().enumerate().map(|(i, s)| (s.as_str(), i as u16)).collect()).collect();
            for i in 0..tg.r.len() {
                let id = teks(tg.sel(i, h));
                if id.is_empty() {
                    continue;
                }
                match sela(tg, i, d, e) {
                    Sela::Kosong => b.buangan.geo_tanpa_sela += 1,
                    Sela::Salah(x, y) => b.buangan.geo.push((id.into(), x, y)),
                    Sela::Sah(dari, ke) => match letak.get(id) {
                        Some(&q) => b.lubang[q].geo.push(Geo { dari, ke, kode: kat.iter().zip(&nomor).map(|((k, _), n)| n.get(kode(tg.sel(i, Some(*k)))).copied()).collect() }),
                        None => *b.buangan.geo_yatim.entry(id.into()).or_default() += 1,
                    },
                }
            }
            b.atribut = kat.iter().map(|(k, d)| (tg.h[*k].clone(), d.clone())).collect();
        }
        let mut g = [f64::INFINITY, f64::NEG_INFINITY].repeat(3);
        for p in b.lubang.iter().flat_map(|l| [l.collar, l.titik(l.dasar)]) {
            for s in 0..3 {
                g[2 * s] = g[2 * s].min(p[s]);
                g[2 * s + 1] = g[2 * s + 1].max(p[s]);
            }
        }
        b.batas = g.try_into().unwrap();
        Ok(b)
    }
    /// Unsur yang ditampilkan pertama kali: Au bila ada.
    pub fn unsur_awal(&self) -> usize {
        self.unsur.iter().position(|u| u.to_uppercase().starts_with("AU")).unwrap_or(0)
    }
    pub fn pusat(&self) -> P3 {
        [0, 1, 2].map(|s| (self.batas[2 * s] + self.batas[2 * s + 1]) / 2.0)
    }
    pub fn n_assay(&self) -> usize {
        self.lubang.iter().map(|l| l.assay.len()).sum()
    }
}
