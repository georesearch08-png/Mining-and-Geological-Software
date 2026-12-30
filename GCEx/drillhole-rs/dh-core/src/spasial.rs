//! Topografi, desain pit, dan permukaan segitiga untuk tampilan. Disalin dari `block-model/blockmodel-rs/bm-core/src/spasial.rs`
//! dan `permukaan.rs` (`segitiga_asli`): bagian impor garis, `TIN.build`, dan arsiran. `iris` memakai bidang sayatan Drill Hole.
use crate::berkas::{P3, Ruas, baca_garis, ekstensi};
use crate::{rujukan, waktu};
use crate::js;
use crate::mesh::{self, Mesh};
use crate::proyek::koord_ok;
use crate::sayatan::Slab;
use crate::tin::{delaunay, js_hypot};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub type Garis = Vec<Vec<P3>>;

/// `dpKeep`: Douglas-Peucker; jarak ke garis dengan parameter dari bidang datar.
pub fn sederhana(p: &[P3], tol: f64) -> Vec<bool> {
    let n = p.len();
    if n <= 2 || !(tol > 0.0) {
        return vec![true; n];
    }
    let mut k = vec![false; n];
    (k[0], k[n - 1]) = (true, true);
    let mut st = vec![(0, n - 1)];
    while let Some((a, b)) = st.pop() {
        let v: P3 = std::array::from_fn(|i| p[b][i] - p[a][i]);
        let l2 = v[0] * v[0] + v[1] * v[1];
        let (mut dm, mut im) = (-1.0, 0);
        for i in a + 1..b {
            let q: P3 = std::array::from_fn(|c| p[i][c] - p[a][c]);
            let t = if l2 > 0.0 { ((q[0] * v[0] + q[1] * v[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let d: P3 = std::array::from_fn(|c| q[c] - t * v[c]);
            let d = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if d > dm {
                (dm, im) = (d, i);
            }
        }
        if dm > tol {
            k[im] = true;
            st.extend([(a, im), (im, b)]);
        }
    }
    k
}
fn segitiga_tertutup(p: &[P3]) -> bool {
    matches!(p.len(), 4 | 5) && p[0] == p[p.len() - 1]
}

#[derive(Debug, Default)]
pub struct Masuk {
    pub garis: Garis,
    /// titik terbaca, titik disimpan
    pub n: [usize; 2],
    /// titik berkoordinat rusak yang dibuang
    pub buang: usize,
    pub kotak: [f64; 6],
}
pub const KOTAK_KOSONG: [f64; 6] = [1e18, -1e18, 1e18, -1e18, 1e18, -1e18];
pub fn perluas(k: &mut [f64; 6], p: P3) {
    for i in 0..3 {
        if p[i].is_finite() {
            k[2 * i] = k[2 * i].min(p[i]);
            k[2 * i + 1] = k[2 * i + 1].max(p[i]);
        }
    }
}

/// `SA.readLinesInto`
pub fn masukkan(r: Vec<Ruas>, tol: f64) -> Result<Masuk, String> {
    let mut o = Masuk { kotak: KOTAK_KOSONG, ..Default::default() };
    let mut total = 0;
    for r in r {
        total += r.p.len();
        let mut p: Vec<P3> = r.p.into_iter().filter(|p| koord_ok(p[0], p[1], p[2])).collect();
        o.n[0] += p.len();
        p.iter().for_each(|q| perluas(&mut o.kotak, *q));
        if !segitiga_tertutup(&p) {
            let mut k = sederhana(&p, tol).into_iter();
            p.retain(|_| k.next().unwrap());
        }
        o.n[1] += p.len();
        if !p.is_empty() {
            o.garis.push(p);
        }
    }
    o.buang = total - o.n[0];
    if o.buang * 2 > total {
        return Err(format!("{} dari {} titik berkoordinat tidak masuk akal, jadi file ini tidak terbaca benar. Bila ini STR biner Surpac, simpan ulang sebagai STR teks (ASCII) atau DXF lalu import lagi.", js::ribuan(o.buang), js::ribuan(total)));
    }
    if o.n[0] == 0 {
        return Err("tidak ada titik terbaca".into());
    }
    Ok(o)
}
/// Bentuk `topoData` / `pitData`: titik, dipisah null. Z yang tidak terbaca ditulis null.
pub fn ke_json(g: &[Vec<P3>]) -> Vec<Value> {
    g.iter().flat_map(|p| p.iter().map(|q| json!(js::larik(q))).chain([Value::Null])).collect()
}

/// Garis dari `topoData` / `pitData`: titik, dipisah null.
pub fn dari_json(v: &Value) -> Garis {
    let mut o = vec![vec![]];
    for p in v.as_array().into_iter().flatten() {
        match p.as_array() {
            Some(a) => o.last_mut().unwrap().push([0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN))),
            None => o.push(vec![]),
        }
    }
    o.retain(|p| !p.is_empty());
    o
}

/// `TIN.soup`: DXF 3DFACE = segitiga DTM asli, dipakai apa adanya.
pub type Segitiga = (Vec<f64>, Vec<f64>, Vec<f64>, Vec<u32>);
pub(crate) fn segitiga_asli(segs: &[Vec<P3>]) -> Option<Segitiga> {
    if segs.iter().map(|p| p.len() + 1).sum::<usize>() < 80 {
        return None;
    }
    let mut f: Vec<P3> = vec![];
    let mut nf = 0usize;
    for p in segs.iter().filter(|p| (p.len() == 4 || p.len() == 5) && p[0] == p[p.len() - 1]) {
        nf += 1;
        f.extend([p[0], p[1], p[2]]);
        if p.len() == 5 {
            f.extend([p[0], p[2], p[3]]);
        }
    }
    if nf < 20 || (nf as f64) < 0.8 * segs.len() as f64 {
        return None;
    }
    let bulat = |v: f64| (v * 1000.0 + 0.5).floor() as i64;
    let mut no: HashMap<[i64; 3], u32> = HashMap::new();
    let (mut x, mut y, mut z, mut t) = (vec![], vec![], vec![], vec![]);
    for s in f.as_chunks::<3>().0 {
        let id = s.map(|p| {
            *no.entry(p.map(bulat)).or_insert_with(|| {
                x.push(p[0]);
                y.push(p[1]);
                z.push(p[2]);
                x.len() as u32 - 1
            })
        });
        if id[0] != id[1] && id[1] != id[2] && id[0] != id[2] {
            t.extend(id);
        }
    }
    (t.len() >= 60).then_some((x, y, z, t))
}
/// `TIN.rapat`: string desain dirapatkan tiap `jarak` m supaya jenjangnya tidak bergerigi. Segitiga DTM asli tidak diubah.
pub fn rapat(g: &[Vec<P3>], jarak: f64) -> Garis {
    if segitiga_asli(g).is_some() {
        return g.to_vec();
    }
    g.iter()
        .map(|p| {
            let mut o: Vec<P3> = vec![];
            let mut akhir: Option<P3> = None;
            for q in p.iter().filter(|q| q.iter().all(|v| v.is_finite())) {
                if let Some(a) = akhir {
                    let m = (js_hypot(q[0] - a[0], q[1] - a[1]) / jarak).ceil() as usize;
                    o.extend((1..m).map(|k| std::array::from_fn(|c| a[c] + (q[c] - a[c]) * (k as f64 / m as f64))));
                }
                o.push(*q);
                akhir = Some(*q);
            }
            o
        })
        .collect()
}

/// `TIN.build`: semua titik (dibatasi 400.000) ditriangulasi; segitiga panjang dikupas dari tepi luar saja.
pub fn tin_tampil(g: &[Vec<P3>]) -> Option<Mesh> {
    const BATAS: usize = 400_000;
    let mesh = |v: Vec<P3>, t: &[u32], buang: usize| Mesh { nama: String::new(), v, t: t.as_chunks().0.to_vec(), buang };
    if let Some((x, y, z, t)) = segitiga_asli(g) {
        return Some(mesh((0..x.len()).map(|i| [x[i], y[i], z[i]]).collect(), &t, 0));
    }
    let titik = || g.iter().flatten().filter(|p| p.iter().all(|v| v.is_finite()));
    let nn = titik().count();
    let mut k = KOTAK_KOSONG;
    titik().for_each(|p| perluas(&mut k, *p));
    let sel = if nn > BATAS { (((k[1] - k[0]) * (k[3] - k[2])).max(1.0) / BATAS as f64).sqrt() } else { 0.0 };
    let bulat = |v: f64| (v * 1000.0 + 0.5).floor() as i64;
    let (mut ada, mut terisi) = (HashSet::new(), HashSet::new());
    let v: Vec<P3> = titik()
        .filter(|p| ada.insert((bulat(p[0]), bulat(p[1]))) && (sel == 0.0 || terisi.insert((((p[0] - k[0]) / sel).floor() as i64, ((p[1] - k[2]) / sel).floor() as i64))))
        .copied()
        .collect();
    if v.len() < 3 {
        return None;
    }
    let d = delaunay(&v.iter().flat_map(|p| [p[0], p[1]]).collect::<Vec<_>>())?;
    let t = &d.triangles;
    let nt = t.len() / 3;
    if nt == 0 {
        return None;
    }
    let sisi = |a: u32, b: u32| {
        let (p, q) = (v[a as usize], v[b as usize]);
        let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
        dx * dx + dy * dy
    };
    let l: Vec<f64> = t.as_chunks::<3>().0.iter().map(|s| sisi(s[0], s[1]).max(sisi(s[1], s[2])).max(sisi(s[2], s[0]))).collect();
    let mut u = l.clone();
    u.sort_by(f64::total_cmp);
    let batas = u[nt / 2] * 64.0;
    let mut buang = vec![false; nt];
    if batas > 0.0 {
        let h = &d.halfedges;
        let mut antre: Vec<usize> = (0..nt).filter(|&q| l[q] > batas && (0..3).any(|e| h[3 * q + e] < 0)).collect();
        antre.iter().for_each(|&q| buang[q] = true);
        while let Some(q) = antre.pop() {
            for e in 0..3 {
                let o = h[3 * q + e];
                if o >= 0 && !buang[o as usize / 3] && l[o as usize / 3] > batas {
                    buang[o as usize / 3] = true;
                    antre.push(o as usize / 3);
                }
            }
        }
    }
    let pakai: Vec<u32> = t.as_chunks::<3>().0.iter().zip(&buang).filter(|x| !x.1).flat_map(|x| *x.0).collect();
    let n = nt - pakai.len() / 3;
    Some(mesh(v, &pakai, n))
}

/// Permukaan lapangan yang disimpan berversi di data proyek (`D.spv`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Peran {
    Topo,
    Pit,
}
impl Peran {
    pub fn nama(self) -> &'static str {
        if self == Peran::Topo { "Topografi" } else { "Desain pit" }
    }
    /// kunci versi dan kunci isi aktif
    pub(crate) fn kunci(self) -> [&'static str; 2] {
        if self == Peran::Topo { ["topo", "topoData"] } else { ["pit", "pitData"] }
    }
}
pub struct Lembar {
    pub data: Vec<Value>,
    /// ada bila berkasnya memuat segitiga (DTM, 3DFACE)
    pub tin: Option<Mesh>,
    pub sumber: String,
    pub info: String,
    pub kotak: [f64; 6],
}
/// `SA.spRead`. Garis dan titik disederhanakan 0,25 m seperti bawaan HTML; XYZ tidak.
pub fn baca(f: &[mesh::Berkas]) -> Result<Lembar, String> {
    let dari = |x: &[&str]| f.iter().filter(|b| x.contains(&ekstensi(&b.0).as_str())).cloned().collect::<Vec<_>>();
    let nama = |f: &[mesh::Berkas]| f.iter().map(|b| b.0.as_str()).collect::<Vec<_>>().join(", ");
    let semua_dxf = !f.is_empty() && dari(&["dxf"]).len() == f.len();
    let ms = if semua_dxf { mesh::baca(f, true).ok().map(|m| m.0).filter(|m| m.iter().any(|m| !m.t.is_empty())) } else { None };
    let ms = match ms {
        None if !dari(&["dtm"]).is_empty() => Some(mesh::baca(&dari(&["dtm", "str"]), true)?.0),
        x => x,
    };
    let mut kotak = KOTAK_KOSONG;
    if let Some(ms) = ms {
        let mut m = Mesh::default();
        for x in ms {
            let n = m.v.len() as u32;
            m.v.extend(x.v);
            m.t.extend(x.t.iter().map(|t| t.map(|i| i + n)));
        }
        m.v.iter().for_each(|p| perluas(&mut kotak, *p));
        let langkah = m.v.len().div_ceil(200_000).max(1);
        let data = m.v.iter().step_by(langkah).flat_map(|p| [json!(js::larik(p)), Value::Null]).collect();
        let info = format!("DTM {} segitiga, {} titik", js::ribuan(m.t.len()), js::ribuan(m.v.len()));
        return Ok(Lembar { data, tin: Some(m), sumber: nama(&dari(if semua_dxf { &["dxf"] } else { &["dtm"] })), info, kotak });
    }
    let (mut data, mut n) = (vec![], [0, 0]);
    for (nama, isi) in f {
        let xyz = !["str", "dxf"].contains(&ekstensi(nama).as_str());
        let m = baca_garis(isi, nama, true).and_then(|r| masukkan(r, if xyz { 0.0 } else { 0.25 })).map_err(|e| format!("{nama}: {e}"))?;
        (0..2).for_each(|i| n[i] += m.n[i]);
        for k in 0..3 {
            kotak[2 * k] = kotak[2 * k].min(m.kotak[2 * k]);
            kotak[2 * k + 1] = kotak[2 * k + 1].max(m.kotak[2 * k + 1]);
        }
        data.extend(ke_json(&m.garis));
    }
    Ok(Lembar { data, tin: None, sumber: nama(f), info: if n[1] < n[0] { format!("{} titik → {}", n[0], n[1]) } else { format!("{} titik", n[0]) }, kotak })
}
/// Jadikan versi aktif; versi yang tadinya aktif tetap tersimpan (`SA.spMerge`, `spAdd`).
pub fn pasang(d: &mut Value, peran: Peran, l: Lembar, jam: i64) {
    let [k, isi] = peran.kunci();
    for (s, awal) in [("spv", json!({"topo": [], "pit": [], "ortho": []})), ("spAct", json!({}))] {
        if !d[s].is_object() {
            d[s] = awal;
        }
    }
    let lama = d[isi].take();
    if !d["spv"][k].is_array() {
        d["spv"][k] = json!([]);
    }
    let aktif = d["spAct"][k].clone();
    let tanggal = d["date"].clone();
    let v = d["spv"][k].as_array_mut().unwrap();
    if lama.as_array().is_some_and(|a| !a.is_empty()) {
        match v.iter_mut().find(|v| v["id"] == aktif) {
            Some(v) => v["data"] = lama,
            None => v.push(json!({"id": format!("{k}_awal"), "name": "Versi awal", "src": "", "info": "", "date": tanggal, "user": "", "note": "", "data": lama})),
        }
    }
    let id = (0..).map(|i| format!("{k}_{:x}{i}", jam)).find(|i| v.iter().all(|v| v["id"] != i.as_str())).unwrap();
    let nama = l.sumber.split(", ").map(crate::berkas::pangkal).collect::<Vec<_>>().join(", ");
    let mut baru = json!({"id": id, "name": nama, "src": l.sumber, "info": l.info, "date": waktu::iso(jam), "user": "", "note": "", "data": null});
    if let Some(m) = &l.tin {
        let [v, t] = rujukan::mesh_ke(m);
        baru["tin"] = json!({"v": v, "t": t});
    }
    v.push(baru);
    d["spAct"][k] = id.into();
    d[isi] = l.data.into();
    d["date"] = waktu::iso(jam).into();
}
pub struct Versi {
    pub id: String,
    pub nama: String,
    pub info: String,
    pub aktif: bool,
}
pub fn versi(d: &Value, peran: Peran) -> Vec<Versi> {
    let [k, _] = peran.kunci();
    let t = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    d["spv"][k].as_array().into_iter().flatten().map(|v| Versi { id: t(v, "id"), nama: t(v, "name"), info: t(v, "info"), aktif: v["id"] == d["spAct"][k] }).collect()
}
/// `spActivate`
pub fn aktifkan(d: &mut Value, peran: Peran, id: &str, jam: i64) {
    let [k, isi] = peran.kunci();
    let kini = d["spAct"][k].clone();
    if kini == id || !versi(d, peran).iter().any(|v| v.id == id) {
        return;
    }
    let mut lama = d[isi].take();
    let mut baru = Value::Null;
    for v in d["spv"][k].as_array_mut().into_iter().flatten() {
        if v["id"] == kini {
            v["data"] = lama.take();
        } else if v["id"] == id {
            baru = v["data"].take();
        }
    }
    d[isi] = if baru.is_null() { json!([]) } else { baru };
    d["spAct"][k] = id.into();
    d["date"] = waktu::iso(jam).into();
}
/// Permukaan versi aktif untuk digambar: segitiga asli bila ada, selain itu triangulasi titiknya. Namanya nama versi.
pub fn permukaan(d: &Value, peran: Peran) -> Option<Mesh> {
    let [k, isi] = peran.kunci();
    let v = d["spv"][k].as_array().into_iter().flatten().find(|v| v["id"].is_string() && v["id"] == d["spAct"][k]);
    let ada = d[isi].as_array().is_some_and(|a| !a.is_empty());
    let mut m = v.filter(|_| ada).and_then(|v| rujukan::mesh_dari(&v["tin"]).ok()).or_else(|| tin_tampil(&dari_json(&d[isi])))?;
    m.nama = v.and_then(|v| v["name"].as_str()).unwrap_or(peran.nama()).into();
    Some(m)
}
/// Potongan permukaan dengan bidang tengah `s`: ruas dalam koordinat lokal.
pub fn iris(m: &Mesh, off: [f64; 2], s: &Slab) -> Vec<[P3; 2]> {
    let pos = (s.bawah + s.atas) / 2.0;
    let v: Vec<P3> = m.v.iter().map(|p| [p[0] - off[0], p[1] - off[1], p[2]]).collect();
    let d: Vec<f64> = v.iter().map(|p| s.r.sepanjang(s.r.n, *p) - pos).collect();
    let silang = |a: usize, b: usize| ((d[a] < 0.0) != (d[b] < 0.0)).then(|| [0, 1, 2].map(|k| v[a][k] + (v[b][k] - v[a][k]) * d[a] / (d[a] - d[b])));
    m.t.iter()
        .filter_map(|t| {
            let i = t.map(|x| x as usize);
            let mut p = [(0, 1), (1, 2), (2, 0)].into_iter().filter_map(|(a, b)| silang(i[a], i[b]));
            Some([p.next()?, p.next()?])
        })
        .collect()
}
/// Terang tiap segitiga 0 sampai 1: `TIN.hillshade` lembut, cahaya dari barat laut setinggi 45°.
pub fn terang(m: &Mesh) -> Vec<f64> {
    let s = 45f64.to_radians().sin();
    let l = [-s * s, s * s, s];
    m.t.iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| m.v[i as usize]);
            let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let p = crate::sayatan::kali(n, n).sqrt().max(f64::MIN_POSITIVE) * if n[2] < 0.0 { -1.0 } else { 1.0 };
            0.55 + 0.45 * (crate::sayatan::kali(n, l) / p).max(0.0)
        })
        .collect()
}
