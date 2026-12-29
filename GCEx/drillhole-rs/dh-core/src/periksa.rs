//! Pemeriksaan data bor: port `SA.validate`. DIBUANG = baris tidak ikut tampil; PERINGATAN = ikut, perlu dicek; INFO = catatan.
use crate::bor::{Bor, Lubang};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tingkat {
    Dibuang,
    Peringatan,
    Info,
}
impl Tingkat {
    pub fn nama(self) -> &'static str {
        ["DIBUANG", "PERINGATAN", "INFO"][self as usize]
    }
}
#[derive(Debug, Clone)]
pub struct Temuan {
    pub tingkat: Tingkat,
    pub jenis: String,
    pub lubang: String,
    pub ket: String,
}

fn rentang(jenis: &str, l: &Lubang, mut s: Vec<[f64; 2]>, o: &mut Vec<Temuan>) {
    if s.is_empty() {
        return;
    }
    s.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (mut tumpang, mut celah) = ((0, 0.0), (0, 0.0));
    if s[0][0] > 0.01 && jenis == "Assay" {
        celah = (1, s[0][0]);
    }
    for w in s.windows(2) {
        let d = w[1][0] - w[0][1];
        if d < -1e-6 {
            tumpang = (tumpang.0 + 1, tumpang.1 + (-d).min(w[1][1] - w[1][0]));
        } else if d > 1e-6 {
            celah = (celah.0 + 1, celah.1 + d);
        }
    }
    let lewat = s.iter().filter(|a| l.td > 0.0 && a[1] > l.td + 0.05).count();
    let mut catat = |tingkat, j: &str, ket| o.push(Temuan { tingkat, jenis: format!("{jenis} {j}"), lubang: l.id.clone(), ket });
    if tumpang.0 > 0 {
        catat(Tingkat::Peringatan, "tumpang tindih", format!("{} kali, {:.2} m (panjangnya terhitung dua kali)", tumpang.0, tumpang.1));
    }
    if celah.0 > 0 {
        catat(Tingkat::Info, "interval kosong (gap)", format!("{} celah, {:.2} m (tidak diisi nilai)", celah.0, celah.1));
    }
    if lewat > 0 {
        catat(Tingkat::Peringatan, "melewati total depth", format!("{lewat} interval > TD {} m (dasar lubang = To terdalam)", l.td));
    }
}

pub fn periksa(b: &Bor) -> Vec<Temuan> {
    let mut o = vec![];
    let mut catat = |tingkat, jenis: &str, lubang: &str, ket: String| o.push(Temuan { tingkat, jenis: jenis.into(), lubang: lubang.into(), ket });
    let g = &b.buangan;
    let a = |v: Option<f64>| v.map_or("kosong".to_string(), |v| v.to_string());
    use Tingkat::*;
    for h in &g.collar_kosong {
        catat(Dibuang, "Collar tanpa koordinat", h, "Easting, Northing, atau RL kosong atau bukan angka; lubang ini tidak tampil".into());
    }
    for h in &g.collar_ganda {
        catat(Dibuang, "Collar ganda", h, "Hanya baris pertama yang dipakai".into());
    }
    for (h, v) in &g.survei {
        catat(Dibuang, "Survey tidak valid", h, format!("kedalaman {}, dip {}, azimuth {}", a(v[0]), a(v[1]), a(v[2])));
    }
    for (jenis, n, salah, yatim) in [("Assay", g.assay_tanpa_sela, &g.assay, &g.assay_yatim), ("Geologi", g.geo_tanpa_sela, &g.geo, &g.geo_yatim)] {
        if n > 0 {
            catat(Dibuang, &format!("{jenis} tanpa From / To"), "-", format!("{n} baris"));
        }
        for (h, x, y) in salah {
            catat(Dibuang, &format!("{jenis} From >= To / negatif"), h, format!("{x} - {y}"));
        }
        let mut y: Vec<_> = yatim.iter().collect();
        y.sort();
        for (h, n) in y {
            catat(Dibuang, &format!("{jenis} tanpa collar"), h, format!("{n} interval tidak tampil"));
        }
    }
    let mut y: Vec<_> = g.survei_yatim.keys().collect();
    y.sort();
    for h in y {
        catat(Info, "Survey tanpa collar", h, "diabaikan".into());
    }
    let mut sampel: HashMap<&str, (&str, f64)> = HashMap::new();
    for l in &b.lubang {
        let mut d: Vec<f64> = l.survei.iter().map(|s| s.dalam).collect();
        d.sort_by(f64::total_cmp);
        if let Some(w) = d.windows(2).find(|w| w[0] == w[1]) {
            catat(Peringatan, "Survey kedalaman ganda", &l.id, format!("kedalaman {}", w[0]));
        }
        if let Some(x) = d.last().filter(|x| l.td > 0.0 && **x > l.td + 0.5) {
            catat(Peringatan, "Survey lebih dalam dari total depth", &l.id, format!("{x} > {}", l.td));
        }
        for s in l.assay.iter().filter(|s| !matches!(s.sampel.as_str(), "" | "N/A")) {
            match sampel.get(s.sampel.as_str()) {
                Some(p) if *p != (l.id.as_str(), s.dari) => catat(Peringatan, "Sample ID ganda", &l.id, format!("{} juga di {} @ {}", s.sampel, p.0, p.1)),
                _ => drop(sampel.insert(&s.sampel, (&l.id, s.dari))),
            }
        }
    }
    if b.n_assay() + g.assay_yatim.len() > 0 {
        for l in b.lubang.iter().filter(|l| l.assay.is_empty()) {
            catat(Info, "Collar tanpa assay", &l.id, "tampil sebagai garis jejak".into());
        }
    }
    let au = b.unsur.iter().position(|u| ["au", "gold", "emas"].iter().any(|a| u.to_lowercase().starts_with(a)));
    for (k, u) in b.unsur.iter().enumerate() {
        let n: Vec<f64> = b.lubang.iter().flat_map(|l| &l.assay).map(|a| a.kadar[k]).filter(|v| *v < 0.0).collect();
        if !n.is_empty() {
            catat(Peringatan, &format!("Nilai negatif {u}"), "-", format!("{} sampel (min {}): kode di bawah batas deteksi? Dipakai apa adanya", n.len(), n.iter().fold(0.0, |a: f64, b| a.min(*b))));
        }
        if Some(k) == au {
            for l in &b.lubang {
                let n = l.assay.iter().filter(|a| a.kadar[k] > 500.0).count();
                if n > 0 {
                    catat(Peringatan, &format!("{u} > 500"), &l.id, format!("{n} sampel: cek satuan (ppb atau ppm) atau salah ketik"));
                }
            }
        }
    }
    let kecil: HashMap<String, &str> = b.lubang.iter().map(|l| (l.id.to_lowercase(), l.id.as_str())).collect();
    for (tabel, y) in [("Survey", &g.survei_yatim), ("Assay", &g.assay_yatim), ("Geologi", &g.geo_yatim)] {
        let mut y: Vec<_> = y.keys().collect();
        y.sort();
        for h in y {
            if let Some(o) = kecil.get(&h.to_lowercase()) {
                catat(Peringatan, "Hole ID beda huruf besar/kecil", h, format!("{tabel} \"{h}\", Collar \"{o}\": dianggap lubang lain"));
            }
        }
    }
    if b.lubang.len() >= 8 {
        for (k, nama, longgar) in [(0, "Easting", 150.0), (1, "Northing", 150.0), (2, "RL", 40.0)] {
            let tengah = |mut v: Vec<f64>| {
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            let nol = [b.offset[0], b.offset[1], 0.0][k];
            let m = tengah(b.lubang.iter().map(|l| l.collar[k]).collect());
            let batas = 8.0 * 1.4826 * tengah(b.lubang.iter().map(|l| (l.collar[k] - m).abs()).collect()) + longgar;
            for l in b.lubang.iter().filter(|l| (l.collar[k] - m).abs() > batas) {
                catat(Peringatan, "Koordinat jauh dari lubang lain", &l.id, format!("{nama} {} (median {:.0}): salah ketik?", l.collar[k] + nol, m + nol));
            }
        }
    }
    let n = b.lubang.iter().flat_map(|l| &l.survei).filter(|s| !(0.0..=360.0).contains(&s.az)).count();
    if n > 0 {
        catat(Peringatan, "Azimuth di luar 0–360", "-", format!("{n} baris survey (dipakai apa adanya)"));
    }
    for (u, n, c) in &g.bukan_angka {
        catat(Peringatan, &format!("Nilai bukan angka {u}"), "-", format!("{n} sampel (mis. {}) dianggap kosong", c.join(", ")));
    }
    if g.sampel_kosong > 0 {
        catat(Peringatan, "Sample ID kosong", "-", format!("{} interval assay", g.sampel_kosong));
    }
    for l in &b.lubang {
        rentang("Assay", l, l.assay.iter().map(|a| [a.dari, a.ke]).collect(), &mut o);
        rentang("Geologi", l, l.geo.iter().map(|a| [a.dari, a.ke]).collect(), &mut o);
    }
    o.sort_by_key(|t| t.tingkat);
    o
}
