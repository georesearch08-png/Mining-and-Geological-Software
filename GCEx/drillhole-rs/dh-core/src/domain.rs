//! Domain Estimasi: port `GM` di Geomodeller Vein HTML (domain, cabang, flag interval bor, kontak HW/FW, string kontrol).
//! Tersimpan di `work.gm` seperti HTML; kolom yang tidak dikenal di sini tetap terbawa.
use crate::bor::{Bor, Lubang};
use crate::jejak::P3;
use crate::js;
use crate::sayatan::{Bidang, Rangka, Slab, kali};
use crate::solid::Dalam;
use indexmap::IndexMap;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const PALET: [&str; 10] = ["#e8590c", "#1971c2", "#2f9e44", "#c2255c", "#7048e8", "#0c8599", "#f08c00", "#5c940d", "#862e9c", "#d6336c"];

/// `IMDEF`: parameter solid tiap domain.
pub fn im_bawaan() -> Map<String, Value> {
    let v = json!({"on": false, "minT": 1, "pinD": 15, "aoi": 15, "res": 2, "smo": 1, "rob": true, "src": "both", "topo": true, "ori": "auto", "dip": 60, "ddir": 0, "aS": 50, "aD": 50, "pitch": 0, "vo": "lin", "voR": 40, "pinE": true, "pinR": 0, "adp": false, "adpK": 4});
    v.as_object().unwrap().clone()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Domain {
    pub id: String,
    pub nama: String,
    pub warna: String,
    pub tampak: bool,
    /// domain induk bila ini cabang
    pub induk: Option<String>,
    /// nama wireframe yang dipakai sebagai batas eksak
    pub wfx: Option<String>,
    /// selubung mineralisasi (halo): ikut tersimpan, belum dihitung di sini
    pub halo: bool,
    /// parameter solid yang tersimpan; kosong = belum pernah diatur
    pub im: Map<String, Value>,
    lain: Map<String, Value>,
}
impl Domain {
    fn dari(v: &Value) -> Domain {
        let mut lain = v.as_object().cloned().unwrap_or_default();
        let t = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        let im = lain.get("im").and_then(Value::as_object).cloned().unwrap_or_default();
        for k in ["id", "name", "col", "vis", "par", "wfx", "im"] {
            lain.shift_remove(k);
        }
        Domain { id: t("id").unwrap_or_default(), nama: t("name").unwrap_or_default(), warna: t("col").unwrap_or(PALET[0].into()), tampak: v["vis"] != false, induk: t("par"), wfx: t("wfx"), halo: t("env").is_some(), im, lain }
    }
    fn ke(&self) -> Value {
        let mut o = json!({"id": self.id, "name": self.nama, "col": self.warna, "vis": self.tampak});
        for (k, v) in [("par", &self.induk), ("wfx", &self.wfx)] {
            if let Some(v) = v {
                o[k] = v.as_str().into();
            }
        }
        if !self.im.is_empty() {
            o["im"] = self.im.clone().into();
        }
        self.lain.iter().for_each(|(k, v)| o[k] = v.clone());
        o
    }
    /// `imPar`
    pub fn par(&self) -> Map<String, Value> {
        let mut p = im_bawaan();
        p.extend(self.im.clone());
        // proyek lama tidak punya pinch-out di bor kosong: solidnya tidak boleh berubah diam-diam
        if !self.im.is_empty() && !self.im.contains_key("pinE") {
            p["pinE"] = false.into();
        }
        if p.get("top").is_none_or(Value::is_null) {
            p.insert("top".into(), if p["topo"] == false { "pinch" } else { "topo" }.into());
        }
        p
    }
    pub fn atur(&mut self, k: &str, v: impl Into<Value>) {
        self.im = self.par();
        self.im.insert(k.into(), v.into());
    }
    /// Isian selain solid: parameter estimasi `est`, skenario `sk`, `skA`, `skCo`.
    pub fn lain(&self, k: &str) -> &Value {
        self.lain.get(k).unwrap_or(&Value::Null)
    }
    /// `Null` = hapus.
    pub fn atur_lain(&mut self, k: &str, v: Value) {
        if v.is_null() {
            self.lain.shift_remove(k);
        } else {
            self.lain.insert(k.into(), v);
        }
    }
    pub fn solid(&self) -> bool {
        self.im.get("on").is_some_and(|v| v == true)
    }
}

/// Potongan interval bor milik satu domain: dari, ke, id domain.
pub type Flag = (f64, f64, String);

#[derive(Debug, Clone, PartialEq)]
pub struct Untai {
    pub dom: String,
    pub nama: String,
    pub hw: bool,
    pub titik: Vec<P3>,
    pub tampak: bool,
    /// ditarik otomatis; boleh ditimpa tarikan berikutnya
    pub auto: bool,
    asli: Value,
}
impl Untai {
    fn dari(v: &Value) -> Untai {
        let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let titik = v["pts"].as_array().into_iter().flatten().map(|p| [0, 1, 2].map(|i| p[i].as_f64().unwrap_or(f64::NAN))).collect();
        Untai { dom: t("dom"), nama: t("name"), hw: v["role"] != "FW", titik, tampak: v["vis"] == true, auto: v["auto"] == true, asli: v.clone() }
    }
    fn ke(&self) -> Value {
        let mut o = self.asli.clone();
        o["name"] = self.nama.as_str().into();
        o["vis"] = self.tampak.into();
        o["pts"] = self.titik.iter().map(|p| Value::from(js::larik(p))).collect();
        o
    }
    pub fn bidang(&self) -> &Value {
        &self.asli["pl"]
    }
    pub fn no(&self) -> i64 {
        self.asli["no"].as_i64().unwrap_or(1)
    }
}

/// Satu tembusan vein: kedalaman dan titik kontak hanging wall / footwall.
#[derive(Debug, Clone)]
pub struct Kontak {
    pub lubang: usize,
    pub dalam: [f64; 2],
    pub hw: P3,
    pub fw: P3,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Isi {
    pub lubang: usize,
    pub n: usize,
    pub panjang: f64,
    /// Σ kadar × panjang dan panjang yang berkadar
    pub metal: f64,
    pub berkadar: f64,
}

/// `GM.opt`: aturan usulan dari kadar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Usul {
    pub unsur: usize,
    pub cut: f64,
    pub min: f64,
    pub dilusi: f64,
    /// jangan timpa flag yang sudah ada
    pub jaga: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Gm {
    pub dom: Vec<Domain>,
    pub flag: IndexMap<String, Vec<Flag>>,
    pub untai: Vec<Untai>,
    pub aktif: Option<String>,
    lain: Map<String, Value>,
}

fn r4(v: f64) -> f64 {
    (v * 10000.0 + 0.5).floor() / 10000.0
}
fn r3(v: f64) -> f64 {
    (v * 1000.0 + 0.5).floor() / 1000.0
}
/// `[\s,;]+` menjadi `_`
pub fn rapikan(s: &str) -> String {
    let mut o = String::new();
    for c in s.trim().chars() {
        if c.is_whitespace() || c == ',' || c == ';' {
            if !o.ends_with('\u{1}') {
                o.push('\u{1}');
            }
        } else {
            o.push(c);
        }
    }
    o.replace('\u{1}', "_")
}
fn kosong(k: &str) -> bool {
    k.chars().all(|c| c == '-') || ["0", "NA", "N/A", "NULL", "NONE", "NIL", "."].contains(&k.to_uppercase().as_str())
}
fn id_baru() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!("d{:x}n{}", crate::waktu::sekarang(), N.fetch_add(1, Ordering::Relaxed))
}
/// `gmEig3` (Jacobi): nilai dan vektor eigen matriks simetris.
pub fn eigen(mut a: [[f64; 3]; 3]) -> ([f64; 3], [P3; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..50 {
        let (mut p, mut q, mut mx) = (0, 1, a[0][1].abs());
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > mx {
                (p, q, mx) = (i, j, a[i][j].abs());
            }
        }
        if mx < 1e-12 {
            break;
        }
        let th = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = (if th >= 0.0 { 1.0 } else { -1.0 }) / (th.abs() + (th * th + 1.0).sqrt());
        let c = 1.0 / (t * t + 1.0).sqrt();
        let s = t * c;
        for r in &mut a {
            (r[p], r[q]) = (c * r[p] - s * r[q], s * r[p] + c * r[q]);
        }
        for k in 0..3 {
            (a[p][k], a[q][k]) = (c * a[p][k] - s * a[q][k], s * a[p][k] + c * a[q][k]);
        }
        for r in &mut v {
            (r[p], r[q]) = (c * r[p] - s * r[q], s * r[p] + c * r[q]);
        }
    }
    ([a[0][0], a[1][1], a[2][2]], [0, 1, 2].map(|j| [v[0][j], v[1][j], v[2][j]]))
}
/// Pusat dan matriks sebaran (tanpa dibagi jumlah) titik berbobot.
pub fn sebaran(p: impl Iterator<Item = (P3, f64)> + Clone) -> (P3, [[f64; 3]; 3]) {
    let (mut c, mut w) = ([0.0; 3], 0.0);
    for (q, b) in p.clone() {
        (0..3).for_each(|i| c[i] += b * q[i]);
        w += b;
    }
    let c = c.map(|v| v / w);
    let mut m = [[0.0; 3]; 3];
    for (q, b) in p {
        let e = [0, 1, 2].map(|i| q[i] - c[i]);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += b * e[i] * e[j];
            }
        }
    }
    (c, m)
}
/// `gmIv`: interval assay; bila tidak ada, geologi; bila tidak ada, tiap 1 m.
pub fn interval(l: &Lubang) -> Vec<[f64; 2]> {
    if !l.assay.is_empty() {
        let mut o: Vec<_> = l.assay.iter().map(|a| [a.dari, a.ke]).collect();
        o.sort_by(|a, b| a[0].total_cmp(&b[0]));
        return o;
    }
    if !l.geo.is_empty() {
        return l.geo.iter().map(|g| [g.dari, g.ke]).collect();
    }
    (0..l.dasar.ceil() as usize).map(|d| [d as f64, (d as f64 + 1.0).min(l.dasar)]).collect()
}

/// `gmAutoRuns`
pub fn usulan(l: &Lubang, o: &Usul) -> Vec<[f64; 2]> {
    let mut a: Vec<(f64, f64, f64)> = l.assay.iter().map(|a| (a.dari, a.ke, a.kadar.get(o.unsur).copied().filter(|v| !v.is_nan()).unwrap_or(0.0))).collect();
    a.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut r: Vec<[f64; 3]> = vec![];
    for &(f, t, v) in a.iter().filter(|a| a.2 >= o.cut) {
        match r.last_mut() {
            Some(p) if f - p[1] < 0.01 => {
                p[1] = t;
                p[2] += v * (t - f);
            }
            _ => r.push([f, t, v * (t - f)]),
        }
    }
    let sela = |f: f64, t: f64| a.iter().filter(|a| a.0 >= f - 1e-6 && a.1 <= t + 1e-6).map(|a| a.2 * (a.1 - a.0)).sum::<f64>();
    let mut m: Vec<[f64; 3]> = vec![];
    for r in r {
        if let Some(p) = m.last_mut()
            && r[0] - p[1] <= o.dilusi + 1e-6
        {
            let g = p[2] + sela(p[1], r[0]) + r[2];
            if g / (r[1] - p[0]) >= o.cut {
                (p[1], p[2]) = (r[1], g);
                continue;
            }
        }
        m.push(r);
    }
    m.into_iter().filter(|r| r[1] - r[0] >= o.min - 1e-6 || r[2] >= o.min * o.cut).map(|r| [r[0], r[1]]).collect()
}

/// Kolom kode di data proyek: `g:0` = atribut geologi pertama, `a:0` = kategori assay pertama.
#[derive(Debug, Clone, PartialEq)]
pub struct Kolom {
    pub geo: bool,
    pub k: usize,
    pub nama: String,
}
impl Kolom {
    pub fn semua(d: &Value) -> Vec<Kolom> {
        let l = |s: &str, geo: bool| -> Vec<Kolom> { d[s].as_array().into_iter().flatten().enumerate().map(|(k, c)| Kolom { geo, k, nama: c["n"].as_str().unwrap_or("").into() }).collect() };
        [l("geoCat", true), l("asCat", false)].concat()
    }
    /// `VS.kolomDef`
    pub fn bawaan(l: &[Kolom]) -> usize {
        ["orebody", "vein", "domain", "ore_domain", "lode"].iter().find_map(|n| l.iter().position(|c| c.nama.to_lowercase() == *n)).unwrap_or(0)
    }
    fn baris<'a>(&self, d: &'a Value, b: &Bor) -> Vec<(&'a str, f64, f64, &'a str)> {
        let ada: HashSet<&str> = b.lubang.iter().map(|l| l.id.as_str()).collect();
        let (cat, r, i) = if self.geo { ("geoCat", "geoRows", 3) } else { ("asCat", "assays", 5) };
        let kode = &d[cat][self.k]["d"];
        d[r].as_array().into_iter().flatten().filter_map(|r| {
            let k = r[i][self.k].as_u64()?;
            let h = r[0].as_str().filter(|h| ada.contains(h))?;
            Some((h, r[1].as_f64()?, r[2].as_f64()?, kode[k as usize].as_str()?.trim()))
        }).collect()
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Kode {
    pub kode: String,
    pub n: usize,
    pub lubang: usize,
    pub panjang: f64,
    pub pakai: bool,
    /// nama domain tujuan
    pub ke: String,
}
/// `VS.scan`: kode di satu kolom, terpanjang dulu.
pub fn kode(d: &Value, b: &Bor, k: &Kolom) -> Vec<Kode> {
    let mut o: IndexMap<&str, (usize, HashSet<&str>, f64)> = IndexMap::new();
    for (h, f, t, c) in k.baris(d, b) {
        let s = o.entry(c).or_default();
        s.0 += 1;
        s.1.insert(h);
        s.2 += (t - f).max(0.0);
    }
    let mut o: Vec<Kode> = o.into_iter().map(|(k, s)| Kode { kode: k.into(), n: s.0, lubang: s.1.len(), panjang: s.2, pakai: !kosong(k), ke: rapikan(k) }).collect();
    o.sort_by(|a, b| b.panjang.total_cmp(&a.panjang));
    o
}

impl Gm {
    pub fn baca(v: &Value) -> Gm {
        let mut lain = v.as_object().cloned().unwrap_or_default();
        for k in ["doms", "flags", "str", "act"] {
            lain.shift_remove(k);
        }
        let flag = v["flags"].as_object().into_iter().flatten().map(|(h, l)| (h.clone(), l.as_array().into_iter().flatten().filter_map(|f| Some((f[0].as_f64()?, f[1].as_f64()?, f[2].as_str()?.into()))).collect())).collect();
        let larik = |k: &str| v[k].as_array().into_iter().flatten();
        Gm { dom: larik("doms").map(Domain::dari).collect(), flag, untai: larik("str").map(Untai::dari).collect(), aktif: v["act"].as_str().map(Into::into), lain }
    }
    pub fn tulis(&self) -> Value {
        let mut o = json!({"v": 1});
        self.lain.iter().for_each(|(k, v)| o[k] = v.clone());
        o["doms"] = self.dom.iter().map(Domain::ke).collect();
        o["flags"] = Value::Object(self.flag.iter().map(|(h, l)| (h.clone(), l.iter().map(|f| json!([js::nilai(f.0), js::nilai(f.1), f.2])).collect())).collect());
        o["str"] = self.untai.iter().map(Untai::ke).collect();
        o["act"] = self.aktif.clone().into();
        o
    }
    /// Pilihan panel (`GM.opt` di HTML).
    pub fn opsi(&self, k: &str) -> &Value {
        self.lain.get("opt").map_or(&Value::Null, |o| &o[k])
    }
    pub fn atur_opsi(&mut self, k: &str, v: impl Into<Value>) {
        let o = self.lain.entry("opt").or_insert_with(|| json!({}));
        o[k] = v.into();
    }
    pub fn cari(&self, id: &str) -> Option<&Domain> {
        self.dom.iter().find(|d| d.id == id)
    }
    pub fn cari_mut(&mut self, id: &str) -> Option<&mut Domain> {
        self.dom.iter_mut().find(|d| d.id == id)
    }
    pub fn urut(&self, id: &str) -> Option<usize> {
        self.dom.iter().position(|d| d.id == id)
    }
    fn bernama(&self, n: &str) -> Option<&Domain> {
        self.dom.iter().find(|d| d.nama.to_lowercase() == n.to_lowercase())
    }
    /// Induk yang sah dari satu cabang (satu tingkat saja).
    pub fn induk(&self, d: &Domain) -> Option<&Domain> {
        d.induk.as_ref().filter(|p| **p != d.id).and_then(|p| self.cari(p)).filter(|p| p.induk.is_none())
    }
    pub fn cabang(&self, id: &str) -> Vec<&Domain> {
        self.dom.iter().filter(|d| self.induk(d).is_some_and(|p| p.id == id)).collect()
    }
    /// Domain ini, induknya, dan semua cabangnya.
    pub fn grup(&self, id: &str) -> Vec<String> {
        let t = self.cari(id).and_then(|d| self.induk(d)).map_or(id, |p| &p.id);
        std::iter::once(t.to_string()).chain(self.cabang(t).iter().map(|d| d.id.clone())).collect()
    }
    /// Satu tingkat: induk harus domain mandiri, dan yang sudah punya cabang tidak bisa menjadi cabang.
    pub fn atur_induk(&mut self, id: &str, p: Option<String>) {
        let sah = match &p {
            None => true,
            Some(p) => p != id && self.cari(p).is_some_and(|x| self.induk(x).is_none()) && self.cabang(id).is_empty(),
        };
        if let Some(d) = self.cari_mut(id).filter(|_| sah) {
            d.induk = p;
        }
    }
    /// `gmAddDom`; menjadi domain aktif.
    pub fn tambah(&mut self, nama: &str) -> String {
        let mut n = nama.trim().to_string();
        if n.is_empty() {
            n = format!("QV_Domain{}", self.dom.len() + 1);
        }
        while self.bernama(&n).is_some() {
            n += "_2";
        }
        let id = self.buat(n);
        self.aktif = Some(id.clone());
        id
    }
    fn buat(&mut self, nama: String) -> String {
        let id = id_baru();
        let warna = PALET[self.dom.len() % 10].into();
        self.dom.push(Domain { id: id.clone(), nama, warna, tampak: true, induk: None, wfx: None, halo: false, im: Map::new(), lain: Map::new() });
        id
    }
    /// `gmRename`; string kontrolnya ikut berganti nama. `Err` = nama sudah dipakai.
    pub fn ganti_nama(&mut self, id: &str, n: &str) -> Result<(), String> {
        let n = rapikan(n);
        if n.is_empty() {
            return Ok(());
        }
        if self.bernama(&n).is_some_and(|d| d.id != id) {
            return Err(format!("Nama domain \"{n}\" sudah dipakai."));
        }
        let Some(d) = self.cari_mut(id) else { return Ok(()) };
        let lama = std::mem::replace(&mut d.nama, n.clone());
        for s in self.untai.iter_mut().filter(|s| s.dom == id) {
            if let Some(sisa) = s.nama.strip_prefix(&format!("{lama}_")) {
                s.nama = format!("{n}_{sisa}");
            }
        }
        Ok(())
    }
    fn lepas_flag(&mut self, id: &str) {
        self.flag.values_mut().for_each(|l| l.retain(|f| f.2 != id));
        self.flag.retain(|_, l| !l.is_empty());
    }
    pub fn hapus(&mut self, id: &str) {
        self.lepas_flag(id);
        self.untai.retain(|s| s.dom != id);
        self.dom.retain(|d| d.id != id);
        self.dom.iter_mut().filter(|d| d.induk.as_deref() == Some(id)).for_each(|d| d.induk = None);
        if self.aktif.as_deref() == Some(id) {
            self.aktif = self.dom.first().map(|d| d.id.clone());
        }
    }

    /// `gmSetRange`; `None` = hapus flag di rentang itu.
    pub fn setel(&mut self, lubang: &str, f: f64, t: f64, dom: Option<&str>) {
        let (f, t) = (r4(f), r4(t));
        if t <= f {
            return;
        }
        let mut o: Vec<Flag> = vec![];
        for x in self.flag.get(lubang).into_iter().flatten() {
            if x.1 <= f || x.0 >= t {
                o.push(x.clone());
                continue;
            }
            if x.0 < f {
                o.push((x.0, f, x.2.clone()));
            }
            if x.1 > t {
                o.push((t, x.1, x.2.clone()));
            }
        }
        o.extend(dom.map(|d| (f, t, d.to_string())));
        o.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut m: Vec<Flag> = vec![];
        for x in o {
            match m.last_mut() {
                Some(p) if p.2 == x.2 && (p.1 - x.0).abs() < 1e-6 => p.1 = x.1,
                _ => m.push(x),
            }
        }
        if m.is_empty() {
            self.flag.shift_remove(lubang);
        } else {
            self.flag.insert(lubang.into(), m);
        }
    }
    /// Domain pada satu kedalaman.
    pub fn di(&self, lubang: &str, d: f64) -> Option<usize> {
        self.flag.get(lubang)?.iter().find(|f| f.0 <= d && d < f.1).and_then(|f| self.urut(&f.2))
    }

    /// `gmAuto`: flag usulan dari kadar untuk domain `id`. Hasil: jumlah interval, lubang, dan panjangnya.
    pub fn dari_kadar(&mut self, b: &Bor, id: &str, o: &Usul, slab: Option<&Slab>) -> (usize, usize, f64) {
        let (mut n, mut h, mut p) = (0, HashSet::new(), 0.0);
        for l in &b.lubang {
            if slab.is_some_and(|s| !l.garis().windows(2).any(|g| s.potong(g[0], g[1]).is_some())) {
                continue;
            }
            for r in usulan(l, o) {
                let mut q = vec![r];
                for f in self.flag.get(&l.id).filter(|_| o.jaga).into_iter().flatten() {
                    q = q.into_iter().flat_map(|p| {
                        if f.1 <= p[0] || f.0 >= p[1] {
                            return vec![p];
                        }
                        let mut o = vec![];
                        if f.0 > p[0] {
                            o.push([p[0], f.0]);
                        }
                        if f.1 < p[1] {
                            o.push([f.1, p[1]]);
                        }
                        o
                    }).collect();
                }
                for x in q.into_iter().filter(|x| x[1] - x[0] >= 1e-6) {
                    self.setel(&l.id, x[0], x[1], Some(id));
                    n += 1;
                    h.insert(&l.id);
                    p += x[1] - x[0];
                }
            }
        }
        (n, h.len(), p)
    }
    /// `VS.terapkan`: tiap kode terpilih menjadi satu domain. Flag lama domain tujuan diganti. Hasil: jumlah run dan domain.
    pub fn dari_kolom(&mut self, d: &Value, b: &Bor, k: &Kolom, peta: &[Kode], sela: f64) -> (usize, usize) {
        type Tuju<'a> = (String, IndexMap<&'a str, Vec<[f64; 2]>>);
        let peta: HashMap<&str, &str> = peta.iter().filter(|m| m.pakai && !m.ke.is_empty()).map(|m| (m.kode.as_str(), m.ke.as_str())).collect();
        let mut r: IndexMap<String, Tuju> = IndexMap::new();
        for (h, f, t, c) in k.baris(d, b) {
            if let Some(ke) = peta.get(c) {
                r.entry(ke.to_lowercase()).or_insert_with(|| (ke.to_string(), IndexMap::new())).1.entry(h).or_default().push([f, t]);
            }
        }
        let im = self.aktif.as_ref().and_then(|a| self.cari(a)).map_or_else(im_bawaan, Domain::par);
        let (mut n, mut ids) = (0, vec![]);
        for (nama, h) in r.values_mut() {
            let id = match self.bernama(nama) {
                Some(d) => d.id.clone(),
                None => {
                    let id = self.buat(nama.clone());
                    let d = self.dom.last_mut().unwrap();
                    d.im = im.clone();
                    d.im.insert("on".into(), true.into());
                    id
                }
            };
            self.lepas_flag(&id);
            for (h, l) in h {
                l.sort_by(|a, b| a[0].total_cmp(&b[0]));
                let mut m: Vec<[f64; 2]> = vec![];
                for x in l {
                    match m.last_mut() {
                        Some(p) if x[0] - p[1] <= sela + 1e-6 => p[1] = p[1].max(x[1]),
                        _ => m.push(*x),
                    }
                }
                n += m.len();
                m.iter().for_each(|x| self.setel(h, x[0], x[1], Some(&id)));
            }
            ids.push(id);
        }
        if !self.aktif.as_ref().is_some_and(|a| ids.contains(a)) && !ids.is_empty() {
            self.aktif = Some(ids[0].clone());
        }
        (n, ids.len())
    }
    /// `JLR.wfDomain`: domain berbatas eksak wireframe, beserta flag interval yang titik tengahnya di dalamnya. Hasil: jumlah interval.
    pub fn dari_wireframe(&mut self, b: &Bor, nama: &str, w: &Dalam) -> usize {
        let pangkal = nama.rsplit_once('.').map_or(nama, |x| x.0);
        let mut n = String::new();
        for c in pangkal.chars() {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' { n.push(c) } else if !n.ends_with('\u{1}') { n.push('\u{1}') }
        }
        let n: String = n.replace('\u{1}', "_").chars().take(30).collect();
        let id = self.tambah(if n.is_empty() { "Domain" } else { &n });
        let d = self.dom.last_mut().unwrap();
        d.atur("on", true);
        d.wfx = Some(nama.into());
        d.lain.insert("wfxAuto".into(), 1.into());
        let mut n = 0;
        for l in &b.lubang {
            for [f, t] in interval(l) {
                let u = t.min(l.dasar);
                if u > f && w.di(l.titik((f + u) / 2.0)) && self.di(&l.id, (f + t) / 2.0).is_none() {
                    self.setel(&l.id, f, t, Some(&id));
                    n += 1;
                }
            }
        }
        n
    }

    /// `gmFlagCsv`
    pub fn csv(&self) -> String {
        let mut h: Vec<&String> = self.flag.keys().collect();
        h.sort();
        let mut o = vec!["HoleID,From,To,Domain".to_string()];
        for h in h {
            o.extend(self.flag[h].iter().filter_map(|f| Some(format!("{h},{},{},{}", js::angka(f.0), js::angka(f.1), self.cari(&f.2)?.nama))));
        }
        o.join("\r\n") + "\r\n"
    }
    /// `gmFlagImport`: flag lubang yang ada di berkas diganti isinya, lubang lain tidak disentuh. Hasil: jumlah interval dan lubang.
    pub fn impor_csv(&mut self, t: &str) -> Result<(usize, usize), String> {
        let pisah = |x: &str| -> Vec<String> { x.trim_start_matches('\u{feff}').split([',', ';', '\t']).map(|v| v.trim().trim_matches('"').to_string()).collect() };
        let mut l = t.lines().filter(|x| !x.trim().is_empty());
        let kepala: Vec<String> = pisah(l.next().ok_or("Berkas kosong.")?).iter().map(|v| v.to_uppercase().chars().filter(|c| !c.is_whitespace() && !"_()-".contains(*c)).collect()).collect();
        let cari = |a: &[&str]| kepala.iter().position(|h| a.contains(&h.as_str())).ok_or("Kolom HoleID, From, To, dan Domain tidak dikenali.");
        let (kh, kf, kt, kd) = (cari(&["HOLEID", "HOLE", "BHID", "DHID"])?, cari(&["FROM", "DEPTHFROM", "FROMM", "MFROM"])?, cari(&["TO", "DEPTHTO", "TOM", "MTO"])?, cari(&["DOMAIN", "OREDOMAIN", "VEIN", "DOM"])?);
        let r: Vec<(String, f64, f64, String)> = l.map(pisah).filter_map(|r| {
            let (f, t) = (js::number(r.get(kf)?), js::number(r.get(kt)?));
            let (h, d) = (r.get(kh)?.clone(), r.get(kd)?.clone());
            (!h.is_empty() && !d.is_empty() && f.is_finite() && t.is_finite()).then_some((h, f, t, d))
        }).collect();
        if r.is_empty() {
            return Err("Tidak ada interval yang terbaca di berkas ini.".into());
        }
        let h: HashSet<&String> = r.iter().map(|r| &r.0).collect();
        self.flag.retain(|k, _| !h.contains(k));
        for (h, f, t, d) in &r {
            let id = self.bernama(d).or_else(|| self.bernama(&rapikan(d))).map(|d| d.id.clone()).unwrap_or_else(|| self.buat(rapikan(d)));
            self.setel(h, *f, *t, Some(&id));
        }
        if self.aktif.is_none() {
            self.aktif = self.dom.first().map(|d| d.id.clone());
        }
        Ok((r.len(), h.len()))
    }

    /// `gmContacts`: tembusan domain per lubang (sela sampai 3 m disatukan) dan sisi hanging wall-nya.
    pub fn kontak(&self, b: &Bor, id: &str) -> Vec<Kontak> {
        let mut r: Vec<(usize, f64, f64)> = vec![];
        for (i, l) in b.lubang.iter().enumerate() {
            r.extend(self.flag.get(&l.id).into_iter().flatten().filter(|f| f.2 == id).map(|f| (i, f.0, f.1.min(l.dasar))).filter(|r| r.2 > r.1));
        }
        r.sort_by(|a, c| b.lubang[a.0].id.cmp(&b.lubang[c.0].id).then(a.1.total_cmp(&c.1)));
        let mut j: Vec<(usize, f64, f64)> = vec![];
        for r in r {
            match j.last_mut() {
                Some(l) if l.0 == r.0 && r.1 - l.2 <= 3.0 => l.2 = l.2.max(r.2),
                _ => j.push(r),
            }
        }
        let p: Vec<_> = j.iter().map(|r| (r, b.lubang[r.0].titik(r.1), b.lubang[r.0].titik(r.2))).collect();
        let mut n = [0.0, 0.0, 1.0];
        if p.len() >= 3 {
            let (_, c) = sebaran(p.iter().map(|q| ([0, 1, 2].map(|i| (q.1[i] + q.2[i]) / 2.0), 1.0)));
            let (v, e) = eigen(c);
            let k = terkecil(&v);
            let mut s = v;
            s.sort_by(f64::total_cmp);
            if s[1] > 1e-6 && s[0] / s[1] < 0.6 {
                n = if e[k][2] < 0.0 { e[k].map(|x| -x) } else { e[k] };
            }
        }
        p.into_iter().map(|(r, a, c)| {
            let atas = kali(n, a) >= kali(n, c);
            let (hw, fw, dalam) = if atas { (a, c, [r.1, r.2]) } else { (c, a, [r.2, r.1]) };
            Kontak { lubang: r.0, dalam, hw, fw }
        }).collect()
    }
    /// `gmStats`, urut seperti `dom`.
    pub fn isi(&self, b: &Bor, unsur: usize) -> Vec<Isi> {
        let mut o = vec![Isi::default(); self.dom.len()];
        for (h, l) in &self.flag {
            let mut ada = HashSet::new();
            for f in l {
                if let Some(i) = self.urut(&f.2) {
                    o[i].lubang += ada.insert(i) as usize;
                    o[i].n += 1;
                    o[i].panjang += f.1 - f.0;
                }
            }
            let Some(q) = b.lubang.iter().find(|q| q.id == *h) else { continue };
            for a in &q.assay {
                let v = a.kadar.get(unsur).copied().unwrap_or(f64::NAN);
                if let Some(i) = self.di(h, (a.dari + a.ke) / 2.0).filter(|_| !v.is_nan()) {
                    o[i].metal += v * (a.ke - a.dari);
                    o[i].berkadar += a.ke - a.dari;
                }
            }
        }
        o
    }

    /// `gmDraft`: string HW dan FW dari kontak di tiap posisi `pos`. Hasil: baru, diperbarui, dilewati karena sudah diedit.
    pub fn tarik(&mut self, b: &Bor, id: &str, bid: &Bidang, pos: &[f64], tebal: f64) -> [usize; 3] {
        let (k, g, mut n) = (self.kontak(b, id), bid.rangka(), [0; 3]);
        let Some(no) = self.urut(id) else { return n };
        for &pos in pos {
            let s = Slab::baru(bid, pos, tebal);
            let di = |p: P3| (s.bawah..=s.atas).contains(&g.sepanjang(g.n, p));
            let k: Vec<&Kontak> = k.iter().filter(|k| s.potong(k.hw, k.fw).is_some() || di(k.hw) || di(k.fw)).collect();
            if k.len() < 2 {
                continue;
            }
            let ke = |p: P3| if g.datar { [p[0], p[1]] } else { [g.sepanjang(g.u, p), p[2]] };
            let semua: Vec<[f64; 2]> = k.iter().map(|k| ke(k.hw)).chain(k.iter().map(|k| ke(k.fw))).collect();
            let m = [0, 1].map(|i| semua.iter().map(|q| q[i]).sum::<f64>() / semua.len() as f64);
            let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
            for q in &semua {
                let (x, y) = (q[0] - m[0], q[1] - m[1]);
                (xx, yy, xy) = (xx + x * x, yy + y * y, xy + x * y);
            }
            let a = 0.5 * (2.0 * xy).atan2(xx - yy);
            let urut = |q: &[f64; 2]| (q[0] - m[0]) * a.cos() + (q[1] - m[1]) * a.sin();
            let pl = bidang_json(&g, bid, pos, tebal, b.offset);
            for (hw, mut q) in [(true, semua[..k.len()].to_vec()), (false, semua[k.len()..].to_vec())] {
                q.sort_by(|x, y| urut(x).total_cmp(&urut(y)));
                let titik: Vec<P3> = satukan(q, urut).iter().map(|q| dari_gambar(&g, pos, *q).map(r3)).collect();
                match self.untai.iter_mut().find(|s| s.dom == id && s.hw == hw && sebidang(s.bidang(), &pl)) {
                    Some(s) if s.auto => {
                        s.titik = titik;
                        n[1] += 1;
                    }
                    Some(_) => n[2] += 1,
                    None => {
                        let peran = if hw { "HW" } else { "FW" };
                        let awal = format!("{}_{peran}_", self.dom[no].nama);
                        let ke = self.untai.iter().filter_map(|s| s.nama.strip_prefix(&awal)?.parse::<usize>().ok()).max().unwrap_or(0) + 1;
                        let nama = format!("{awal}{:02}", ke % 100);
                        let asli = json!({"id": id_baru(), "dom": id, "role": peran, "no": (no + 1) * 10 + if hw { 1 } else { 2 }, "name": nama, "pts": [], "pl": pl, "vis": true, "auto": true});
                        self.untai.push(Untai { dom: id.into(), nama, hw, titik, tampak: true, auto: true, asli });
                        n[0] += 1;
                    }
                }
            }
        }
        n
    }
}
pub fn terkecil(v: &[f64; 3]) -> usize {
    (1..3).fold(0, |k, i| if v[i] < v[k] { i } else { k })
}
/// `gmMergeKey`: kontak yang berjarak kurang dari 2 m sepanjang string dirata-rata.
fn satukan(p: Vec<[f64; 2]>, urut: impl Fn(&[f64; 2]) -> f64) -> Vec<[f64; 2]> {
    if p.len() < 3 {
        return p;
    }
    let mut g: Vec<Vec<[f64; 2]>> = vec![vec![p[0]]];
    for q in &p[1..] {
        if urut(q) - urut(&g.last().unwrap()[0]) < 2.0 { g.last_mut().unwrap().push(*q) } else { g.push(vec![*q]) }
    }
    let o: Vec<[f64; 2]> = g.iter().map(|g| [0, 1].map(|i| g.iter().map(|q| q[i]).sum::<f64>() / g.len() as f64)).collect();
    if o.len() >= 2 { o } else { p }
}
/// `dg3`: jarak sepanjang strike dan elevasi (denah: E, N) menjadi titik di bidang.
fn dari_gambar(g: &Rangka, pos: f64, q: [f64; 2]) -> P3 {
    if g.datar {
        return [q[0], q[1], pos];
    }
    let t = if g.w[2].abs() > 1e-6 { (q[1] - g.c[2] - pos * g.n[2] - q[0] * g.u[2]) / g.w[2] } else { 0.0 };
    [0, 1, 2].map(|i| g.c[i] + q[0] * g.u[i] + t * g.w[i] + pos * g.n[i])
}
/// Bidang string dalam bentuk HTML (`dgPlane`); `p` = dua titik di garis bidang, dipakai HTML untuk kembali ke penampang ini.
fn bidang_json(g: &Rangka, b: &Bidang, pos: f64, tebal: f64, off: [f64; 2]) -> Value {
    if g.datar {
        return json!({"m": "H", "pos": js::nilai(pos), "c": [0, 0, 0], "u": [0, 1, 0], "w": [1, 0, 0], "n": [0, 0, 1], "az": 0, "dip": 0, "thick": js::nilai(tebal), "p": ["", "", "", ""]});
    }
    let t = |s: f64| [0, 1].map(|i| js::to_fixed(g.c[i] + off[i] + s * g.u[i], 3));
    let [a, c] = [t(0.0), t(100.0)];
    json!({"m": "S", "pos": js::nilai(pos), "c": g.c, "u": g.u, "w": g.w, "n": g.n, "az": js::nilai(b.dip_az.rem_euclid(360.0) - 90.0), "dip": js::nilai(b.dip), "thick": js::nilai(tebal), "p": [a[0], a[1], c[0], c[1]]})
}
/// `gmSamePl`
fn sebidang(a: &Value, b: &Value) -> bool {
    let beda = |x: &Value, y: &Value| (x.as_f64().unwrap_or(f64::NAN) - y.as_f64().unwrap_or(f64::NAN)).abs();
    a["m"] == b["m"] && beda(&a["pos"], &b["pos"]) <= 1e-3 && (["H", "X", "Y"].contains(&a["m"].as_str().unwrap_or("")) || (beda(&a["az"], &b["az"]) < 1e-6 && beda(&a["dip"], &b["dip"]) < 1e-6 && (0..2).all(|i| beda(&a["c"][i], &b["c"][i]) < 1e-3)))
}
/// Semua penampang sejajar mulai dari `pos` dengan jarak `tebal`.
pub fn sejajar(b: &Bidang, batas: &[f64; 6], pos: f64, tebal: f64) -> Vec<f64> {
    let [lo, hi] = b.rentang(batas);
    let (a, z) = (((lo - pos) / tebal - 1e-9).ceil() as i64, ((hi - pos) / tebal + 1e-9).floor() as i64);
    (a..=z).map(|k| r3(pos + k as f64 * tebal)).collect()
}
