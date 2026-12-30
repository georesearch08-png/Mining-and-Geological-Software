//! Block model acuan: baca berkasnya, pasang ke pekerjaan proyek seperti HTML, dan geometri untuk digambar.
use crate::bmcsv::{Atur, Tabel, bangun};
use crate::jejak::P3;
use crate::js;
use crate::mdl::{self, OpsiMdl};
use crate::model::{BESAR, Model};
use crate::sayatan::Rangka;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

/// `.mdl` Surpac atau CSV / TXT dengan pemetaan kolom bawaan.
pub fn baca(p: &Path) -> Result<Model, String> {
    let nama = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let galat = |e: std::io::Error| format!("{nama}: tidak terbaca ({e})");
    let mut f = std::fs::File::open(p).map_err(galat)?;
    let mut awal = [0u8; 15];
    if f.read(&mut awal).map_err(galat)? == 15 && &awal == b"### Block Model" {
        let k = mdl::baca_kepala(&mut f, &nama)?;
        let mut m = mdl::baca_mdl(&mut f, &k, &OpsiMdl::default(), &mut |_, _, _| true)?;
        let keep: Vec<&String> = k.atribut.iter().map(|a| &a.nama).collect();
        m.src = json!({"kind": "mdl", "name": k.berkas, "size": k.ukuran, "st": {"lo": null, "hi": null, "pit": false, "topo": false, "keep": keep}});
        return Ok(m);
    }
    let t = Tabel::baca(&std::fs::read(p).map_err(galat)?, &nama)?;
    bangun(&t, &Atur::bawaan(&t)).map_err(|e| format!("{nama}: {e}"))
}
/// Terlalu besar untuk ikut di dalam proyek; berkas sumbernya yang disertakan di `.prj`.
pub fn besar(m: &Model) -> bool {
    m.n > BESAR
}
/// Bagian block model di `work`; `None` = tanpa block model.
pub fn pasang(work: &mut Value, m: Option<&Model>) {
    let Some(w) = work.as_object_mut() else { return };
    for k in ["bx", "bxBig", "bxui"] {
        w.shift_remove(k);
    }
    w.insert("hasBx".into(), m.is_some().into());
    w.insert("bxName".into(), m.map_or("", |m| &m.nama).into());
    match m {
        Some(m) if besar(m) => drop(w.insert("bxBig".into(), json!({"name": m.nama, "n": m.n, "src": m.src}))),
        Some(m) => drop(w.insert("bx".into(), m.ke_json())),
        None => {}
    }
}
/// Asal block model yang terlalu besar untuk ikut di dalam proyek.
pub fn sumber_besar(work: &Value) -> Option<&Value> {
    let v = [&work["bx"], &work["bxBig"]].into_iter().find(|v| v.is_object())?;
    (work["bxBig"].is_object() || !work["bx"]["big"].is_null()).then_some(&v["src"])
}
/// Block model di proyek. `Err` bila tidak bisa dimuat; isinya tetap tersimpan.
pub fn dari_kerja(work: &Value) -> Result<Option<Model>, String> {
    let n = |v: &Value| js::ribuan(v["n"].as_u64().unwrap_or(0) as usize);
    let sebut = |v: &Value| format!("Block model besar {} ({} blok) tidak ikut di dalam proyek. Import ulang dari berkas {}.", v["name"].as_str().unwrap_or(""), n(v), v["src"]["name"].as_str().unwrap_or("aslinya"));
    let bx = &work["bx"];
    if bx.is_object() && bx["big"].is_null() {
        return Model::dari_json(bx).map(Some);
    }
    match [bx, &work["bxBig"]].into_iter().find(|v| v.is_object()) {
        Some(v) => Err(sebut(v)),
        None => Ok(None),
    }
}

/// Setengah sisi blok sebagai vektor: sepanjang x, y, dan z model.
fn setengah(m: &Model, i: usize) -> [P3; 3] {
    let (ex, ey) = m.rot.as_ref().map_or(([1.0, 0.0], [0.0, 1.0]), |r| (r.ex, r.ey));
    let [a, b, c] = [m.sx[i], m.sy[i], m.sz[i]].map(|s| s as f64 / 2.0);
    [[ex[0] * a, ex[1] * a, 0.0], [ey[0] * b, ey[1] * b, 0.0], [0.0, 0.0, c]]
}
fn lokal(m: &Model, i: usize, off: [f64; 2]) -> P3 {
    [m.x[i] - off[0], m.y[i] - off[1], m.z[i]]
}
/// Sudut blok; bit 0, 1, 2 = sisi x, y, z.
pub fn sudut(m: &Model, i: usize, off: [f64; 2]) -> [P3; 8] {
    let (c, h) = (lokal(m, i, off), setengah(m, i));
    std::array::from_fn(|k| std::array::from_fn(|q| c[q] + (0..3).map(|a| if k >> a & 1 == 1 { h[a][q] } else { -h[a][q] }).sum::<f64>()))
}
/// Blok punya koordinat dan ukuran yang sah.
pub fn sah(m: &Model, i: usize) -> bool {
    m.sx[i] > 0.0 && m.sy[i] > 0.0 && m.sz[i] > 0.0 && m.x[i].is_finite() && m.y[i].is_finite() && m.z[i].is_finite()
}
/// Blok menyentuh lapisan setebal `tebal` di sekitar bidang pada `pos`.
pub fn di_slab(m: &Model, i: usize, off: [f64; 2], r: &Rangka, pos: f64, tebal: f64) -> bool {
    let jangkau: f64 = setengah(m, i).iter().map(|h| crate::sayatan::kali(*h, r.n).abs()).sum();
    (r.sepanjang(r.n, lokal(m, i, off)) - pos).abs() < jangkau + tebal / 2.0
}
/// Perpotongan bidang dengan kotak bersudut `s` (bit 0, 1, 2 = sisi x, y, z): titik berurutan keliling.
pub fn irisan(r: &Rangka, pos: f64, s: &[P3; 8]) -> Vec<P3> {
    let mut l: Vec<P3> = vec![];
    for i in 0..8usize {
        for b in [1, 2, 4] {
            if i & b == 0 {
                let (a, c) = (s[i], s[i | b]);
                let (x, y) = (r.sepanjang(r.n, a) - pos, r.sepanjang(r.n, c) - pos);
                if (x < 0.0) != (y < 0.0) {
                    l.push([0, 1, 2].map(|k| a[k] + (c[k] - a[k]) * x / (x - y)));
                }
            }
        }
    }
    let n = l.len().max(1) as f64;
    let c = [0, 1, 2].map(|k| l.iter().map(|p| p[k]).sum::<f64>() / n);
    let sd = |p: &P3| {
        let q = [0, 1, 2].map(|k| p[k] - c[k]);
        crate::sayatan::kali(q, r.u).atan2(crate::sayatan::kali(q, r.w))
    };
    l.sort_by(|a, b| sd(a).total_cmp(&sd(b)));
    if l.len() < 3 { vec![] } else { l }
}
/// Sudut tiap sisi kotak, berurutan keliling: −x, +x, −y, +y, −z, +z.
pub const SISI: [[usize; 4]; 6] = [[0, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6], [0, 1, 3, 2], [4, 5, 7, 6]];
/// Sisi yang terlihat dari luar: (blok, sisi). Sisi yang menempel penuh ke blok lain yang juga tampak dan seukuran dilewati.
pub fn sisi_luar(m: &Model, pakai: &[usize]) -> Vec<(usize, usize)> {
    let kunci = |p: P3, s: [f32; 3]| (p.map(|v| (v * 1000.0).round() as i64), s.map(f32::to_bits));
    let ukuran = |i: usize| [m.sx[i], m.sy[i], m.sz[i]];
    let ada: HashSet<_> = pakai.iter().map(|&i| kunci(lokal(m, i, [0.0; 2]), ukuran(i))).collect();
    let mut o = vec![];
    for &i in pakai {
        let (c, h) = (lokal(m, i, [0.0; 2]), setengah(m, i));
        for s in 0..6 {
            let t = if s % 2 == 0 { -2.0 } else { 2.0 };
            let q = [0, 1, 2].map(|k| c[k] + t * h[s / 2][k]);
            if !ada.contains(&kunci(q, ukuran(i))) {
                o.push((i, s));
            }
        }
    }
    o
}

#[cfg(test)]
mod uji {
    use super::*;
    use crate::sayatan::Bidang;

    fn model(rot: Option<f64>) -> Model {
        // 3 × 2 × 1 blok 10 × 5 × 2 m
        let mut m = Model { n: 6, rot: rot.map(crate::model::Rotasi::baru), ..Default::default() };
        let (ex, ey) = m.rot.as_ref().map_or(([1.0, 0.0], [0.0, 1.0]), |r| (r.ex, r.ey));
        for i in 0..6 {
            let (a, b) = ((i % 3) as f64 * 10.0, (i / 3) as f64 * 5.0);
            m.x.push(100.0 + a * ex[0] + b * ey[0]);
            m.y.push(200.0 + a * ex[1] + b * ey[1]);
            m.z.push(50.0);
        }
        (m.sx, m.sy, m.sz) = (vec![10.0; 6], vec![5.0; 6], vec![2.0; 6]);
        m
    }
    fn luas(p: &[P3]) -> f64 {
        (1..p.len() - 1).map(|i| {
            let (u, v) = ([0, 1, 2].map(|k| p[i][k] - p[0][k]), [0, 1, 2].map(|k| p[i + 1][k] - p[0][k]));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            crate::sayatan::kali(n, n).sqrt() / 2.0
        }).sum()
    }
    #[test]
    fn sisi_dalam_dibuang_dan_irisan_seluas_blok() {
        for rot in [None, Some(35.0)] {
            let m = model(rot);
            let semua: Vec<usize> = (0..6).collect();
            // 36 sisi dikurangi 2 × 7 yang saling menempel
            assert_eq!(sisi_luar(&m, &semua).len(), 22, "{rot:?}");
            assert_eq!(sisi_luar(&m, &[0, 5]).len(), 12);
            let r = Bidang { dip: 0.0, dip_az: 0.0, pusat: [0.0; 3] }.rangka();
            assert!(di_slab(&m, 0, [0.0; 2], &r, 50.0, 0.0) && !di_slab(&m, 0, [0.0; 2], &r, 51.5, 0.0) && di_slab(&m, 0, [0.0; 2], &r, 51.5, 2.0));
            let p = irisan(&r, 50.0, &sudut(&m, 0, [0.0; 2]));
            assert!(p.len() == 4 && (luas(&p) - 50.0).abs() < 1e-9, "{p:?}");
        }
    }
}
