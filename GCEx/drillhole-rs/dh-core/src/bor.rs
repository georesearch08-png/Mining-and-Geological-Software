//! Data bor siap tampil: port `SA.build` dan bagian awal viewer (offset, jejak, rentang).
use crate::jejak::{self, P3, Stasiun, Survei};
use crate::{js, json};
use crate::tabel::{self as t, Tabel, angka, kode, teks};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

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

/// Data bor bentuk proyek HTML (`SA.build`): collars, surveys, elements, asCat, assays, geoCat, geoRows, benchmap.
pub fn data(nama: &str, m: &Masukan) -> Result<(Value, Buangan), String> {
    let [Some(tc), ts, ta, tg] = &m.tabel else { return Err("Data collar belum dipilih.".into()) };
    let mut b = Buangan::default();
    let n = |v: f64| js::nilai(v);
    let k = [tc.cari_atau(t::HOLE, 0), tc.cari_atau(t::EAST, 1), tc.cari_atau(t::NORTH, 2), tc.cari_atau(t::RL, 3)];
    let (kt, kd, ka) = (tc.cari(t::TD), tc.cari(t::DIP), tc.cari(t::AZI));
    let mut ada = HashSet::new();
    let mut collars = vec![];
    for i in 0..tc.r.len() {
        let id = teks(tc.sel(i, k[0]));
        if id.is_empty() {
            continue;
        }
        if ada.contains(id) {
            b.collar_ganda.push(id.into());
            continue;
        }
        let (Some(x), Some(y), Some(z)) = (angka(tc.sel(i, k[1])), angka(tc.sel(i, k[2])), angka(tc.sel(i, k[3]))) else {
            b.collar_kosong.push(id.into());
            continue;
        };
        ada.insert(id);
        collars.push(json!([id, n(x), n(y), n(z), n(angka(tc.sel(i, kt)).unwrap_or(0.0))]));
    }
    if collars.is_empty() {
        return Err("Tidak ada collar yang sah. Periksa kolom Easting, Northing, dan RL.".into());
    }
    let mut surveys = vec![];
    if let Some(ts) = ts {
        let k = [ts.cari_atau(t::HOLE, 0), ts.cari_atau(t::SDEP, 1), ts.cari_atau(t::DIP, 2), ts.cari_atau(t::AZI, 3)];
        for i in 0..ts.r.len() {
            let id = teks(ts.sel(i, k[0]));
            let v = [1, 2, 3].map(|q| angka(ts.sel(i, k[q])));
            match v {
                _ if id.is_empty() => {}
                [Some(dalam), Some(dip), Some(az)] if dalam >= 0.0 && dip.abs() <= 90.0 && (-360.0..=720.0).contains(&az) => surveys.push(json!([id, n(dalam), n(dip), n(az)])),
                _ => b.survei.push((id.into(), v)),
            }
        }
    } else if kd.is_some() && ka.is_some() {
        for i in 0..tc.r.len() {
            if let (id, Some(dip), Some(az)) = (teks(tc.sel(i, k[0])), angka(tc.sel(i, kd)), angka(tc.sel(i, ka)))
                && !id.is_empty()
            {
                surveys.push(json!([id, 0, n(dip), n(az)]));
            }
        }
    }
    type Kat = Vec<(usize, Vec<String>)>;
    let nomor = |k: &Kat| -> Vec<HashMap<String, usize>> { k.iter().map(|(_, d)| d.iter().cloned().zip(0..).collect()).collect() };
    let baris_kat = |tb: &Tabel, i: usize, k: &Kat, no: &[HashMap<String, usize>]| -> Vec<Value> { k.iter().zip(no).map(|((k, _), d)| d.get(kode(tb.sel(i, Some(*k)))).map_or(json!(-1), |x| json!(x))).collect() };
    let kamus = |tb: &Tabel, k: &Kat| -> Vec<Value> { k.iter().map(|(k, d)| json!({"n": tb.h[*k], "d": d})).collect() };
    let (mut elements, mut as_cat, mut assays) = (vec![], vec![], vec![]);
    if let Some(ta) = ta {
        let (h, d, e, s) = (ta.cari_atau(t::HOLE, 0), ta.cari_atau(t::FROM, 1), ta.cari_atau(t::TO, 2), ta.cari(t::SAMP));
        let unsur = ta.kolom_unsur(&[h, d, e, s]);
        elements = unsur.iter().map(|k| json!(ta.h[*k])).collect();
        for &k in &unsur {
            let salah: Vec<&str> = (0..ta.r.len()).map(|i| ta.sel(i, Some(k))).filter(|v| !kode(*v).is_empty() && angka(*v).is_none()).map(teks).collect();
            if !salah.is_empty() {
                b.bukan_angka.push((ta.h[k].clone(), salah.len(), salah.iter().take(3).map(|s| s.to_string()).collect()));
            }
        }
        let kecuali: Vec<_> = [h, d, e, s].into_iter().chain(unsur.iter().map(|k| Some(*k))).collect();
        let kat = ta.kolom_kategori(&kecuali);
        let no = nomor(&kat);
        for i in 0..ta.r.len() {
            let id = teks(ta.sel(i, h));
            if id.is_empty() {
                continue;
            }
            match sela(ta, i, d, e) {
                Sela::Kosong => b.assay_tanpa_sela += 1,
                Sela::Salah(x, y) => b.assay.push((id.into(), x, y)),
                Sela::Sah(dari, ke) => {
                    let mut sampel = teks(ta.sel(i, s));
                    if sampel.is_empty() {
                        b.sampel_kosong += (s.is_some() && ada.contains(id)) as usize;
                        sampel = TANPA_SAMPEL;
                    }
                    let kadar: Vec<Value> = unsur.iter().map(|k| angka(ta.sel(i, Some(*k))).map_or(Value::Null, n)).collect();
                    assays.push(json!([id, n(dari), n(ke), sampel, kadar, baris_kat(ta, i, &kat, &no)]));
                }
            }
        }
        as_cat = kamus(ta, &kat);
    }
    let (mut geo_cat, mut geo_rows) = (vec![], vec![]);
    if let Some(tg) = tg {
        let (h, d, e) = (tg.cari_atau(t::HOLE, 0), tg.cari_atau(t::FROM, 1), tg.cari_atau(t::TO, 2));
        let kat = tg.kolom_kategori(&[h, d, e]);
        let no = nomor(&kat);
        for i in 0..tg.r.len() {
            let id = teks(tg.sel(i, h));
            if id.is_empty() {
                continue;
            }
            match sela(tg, i, d, e) {
                Sela::Kosong => b.geo_tanpa_sela += 1,
                Sela::Salah(x, y) => b.geo.push((id.into(), x, y)),
                Sela::Sah(dari, ke) => geo_rows.push(json!([id, n(dari), n(ke), baris_kat(tg, i, &kat, &no)])),
            }
        }
        geo_cat = kamus(tg, &kat);
        for c in &mut geo_cat {
            c["kat"] = t::kategori_geologi(json::teks(c, "n")).into();
        }
    }
    let mut grup = Map::new();
    if let Some(kg) = tc.kolom_grup(&[k[0], k[1], k[2], k[3], kt]) {
        for i in 0..tc.r.len() {
            let id = teks(tc.sel(i, k[0]));
            if !id.is_empty() && !grup.contains_key(id) {
                grup.insert(id.into(), teks(tc.sel(i, Some(kg))).into());
            }
        }
    }
    let d = json!({"name": nama, "collars": collars, "surveys": surveys, "elements": elements, "asCat": as_cat, "assays": assays, "geoCat": geo_cat, "geoRows": geo_rows, "benchmap": grup, "topoData": [], "pitData": []});
    Ok((d, b))
}
/// tulisan HTML untuk sampel tanpa nomor
const TANPA_SAMPEL: &str = "N/A";

impl Bor {
    pub fn susun(nama: &str, m: &Masukan) -> Result<Bor, String> {
        let (d, b) = data(nama, m)?;
        Bor::dari_data(&d, b)
    }
    /// Data bor dari isi proyek. `b` = baris yang sudah dibuang saat import; proyek yang dibuka lagi tidak mencatatnya.
    pub fn dari_data(v: &Value, buangan: Buangan) -> Result<Bor, String> {
        let baris = |k: &str| v[k].as_array().into_iter().flatten().filter_map(Value::as_array);
        let f = |a: &[Value], i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let id = |a: &[Value]| a.first().map_or(String::new(), |x| x.as_str().map_or_else(|| x.to_string(), Into::into));
        let kamus = |k: &str| -> Vec<(String, Vec<String>)> { v[k].as_array().into_iter().flatten().map(|c| (json::teks(c, "n").into(), c["d"].as_array().into_iter().flatten().map(|x| x.as_str().unwrap_or("").into()).collect())).collect() };
        let mut b = Bor { nama: json::teks(v, "name").into(), buangan, unsur: v["elements"].as_array().into_iter().flatten().map(|u| u.as_str().unwrap_or("").into()).collect(), atribut: kamus("geoCat"), ..Default::default() };
        let mut letak: HashMap<String, usize> = HashMap::new();
        let mut asli: Vec<P3> = vec![];
        for c in baris("collars") {
            let id = id(c);
            let td = f(c, 4);
            let td = if td.is_nan() { 0.0 } else { td };
            letak.insert(id.clone(), b.lubang.len());
            asli.push([f(c, 1), f(c, 2), f(c, 3)]);
            b.lubang.push(Lubang { id, collar: [0.0; 3], td, dasar: td, survei: vec![], jejak: vec![], assay: vec![], geo: vec![] });
        }
        if b.lubang.is_empty() {
            return Err("Proyek ini tidak memuat data bor. Versi native tahap ini hanya membuka proyek yang punya collar.".into());
        }
        let nol = |s: usize| (asli.iter().map(|p| p[s]).fold(f64::INFINITY, f64::min) / 1000.0).floor() * 1000.0;
        b.offset = [nol(0), nol(1)];
        for s in baris("surveys") {
            match letak.get(&id(s)) {
                Some(&q) => b.lubang[q].survei.push(Survei { dalam: f(s, 1), dip: f(s, 2), az: f(s, 3) }),
                None => *b.buangan.survei_yatim.entry(id(s)).or_default() += 1,
            }
        }
        for (l, p) in b.lubang.iter_mut().zip(&asli) {
            l.collar = [p[0] - b.offset[0], p[1] - b.offset[1], p[2]];
            l.jejak = jejak::bangun(l.collar, l.survei.clone());
        }
        for a in baris("assays") {
            let Some(&q) = letak.get(&id(a)) else {
                *b.buangan.assay_yatim.entry(id(a)).or_default() += 1;
                continue;
            };
            let l = &mut b.lubang[q];
            let (dari, ke) = (f(a, 1), f(a, 2));
            l.dasar = l.dasar.max(ke);
            let kadar = a.get(4).and_then(Value::as_array).map_or(&[][..], |x| x);
            let sampel = a.get(3).and_then(Value::as_str).filter(|s| *s != TANPA_SAMPEL).unwrap_or("").into();
            l.assay.push(Assay { dari, ke, sampel, kadar: (0..b.unsur.len()).map(|i| f(kadar, i)).collect(), p: [l.titik(dari), l.titik(ke)] });
        }
        for g in baris("geoRows") {
            let Some(&q) = letak.get(&id(g)) else {
                *b.buangan.geo_yatim.entry(id(g)).or_default() += 1;
                continue;
            };
            let kode = g.get(3).and_then(Value::as_array).map_or(&[][..], |x| x);
            let kode = b.atribut.iter().enumerate().map(|(i, a)| kode.get(i).and_then(Value::as_u64).filter(|x| (*x as usize) < a.1.len()).map(|x| x as u16)).collect();
            b.lubang[q].geo.push(Geo { dari: f(g, 1), ke: f(g, 2), kode });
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
