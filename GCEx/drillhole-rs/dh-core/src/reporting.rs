//! Reporting block model (`rpRun` dan kawan-kawannya di `gcex_dh_base.html`): tonase × kadar per cut-off dan per bench / domain / kategori,
//! perbandingan metode tonase (`rpmetode.js`), dan laporan per desain pit atau topo-ke-topo (`rppit.js`).
//!
//! Mesinnya disalin dari `block-model/blockmodel-rs/bm-core/src/reporting.rs`; perbaiki keduanya bila ada kesalahan di sini. Yang berbeda
//! mengikuti Drill Hole: bench dari RL 0, batas dari solid domain, SG dan proporsi dari atribut mana pun, permukaan dari versi Data Spasial.
use crate::berkas::P3;
use crate::bor::Bor;
use crate::estimasi::{mandiri, padat};
use crate::domain::Gm;
use crate::js;
use crate::mesh::Mesh;
use crate::model::{KOSONG, Model};
use crate::rujukan::{self, Muka};
use crate::solid::{Dalam, Solid, Topo};
use crate::spasial::{self, Peran, rapat, segitiga_asli};
use crate::subblok::{self, BEBAS, Isian, SubMin, Syarat};
use crate::tin::{tinz, tinz_tri};
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

type P2 = [f64; 2];
/// Z permukaan di koordinat lokal; `None` = di luar jangkauannya.
pub type Fz = Arc<dyn Fn(f64, f64) -> Option<f64> + Send + Sync>;

// ---------- permukaan ----------
/// `rpSurf`: TIN yang sama dengan tampilan; IDW hanya bila TIN tidak bisa dibuat.
pub fn z_garis(g: &[Vec<P3>]) -> Option<Fz> {
    if g.iter().all(Vec::is_empty) {
        return None;
    }
    if let Some((x, y, z, t)) = segitiga_asli(g) {
        return tinz_tri(&x, &y, &z, &t).map(|t| Arc::new(move |x, y| t.z(x, y).filter(|z| z.is_finite())) as Fz);
    }
    let r = rapat(g, 2.0).concat();
    let bertambah = r.len() > g.iter().map(Vec::len).sum::<usize>();
    Some(match tinz(&r, 8.0, bertambah) {
        Some(t) => Arc::new(move |x, y| t.z(x, y).filter(|z| z.is_finite())),
        None => {
            let i = Topo::titik(r);
            Arc::new(move |x, y| i.z(x, y))
        }
    })
}
/// `rpTinFn`: segitiga wireframe / DTM apa adanya (koordinat dunia) → Z terendah dan tertinggi di (x, y).
pub struct SegitigaZ {
    m: Arc<Mesh>,
    k: [f64; 4],
    b: f64,
    sel: HashMap<(i64, i64), Vec<u32>>,
}
impl SegitigaZ {
    pub fn baru(m: Arc<Mesh>) -> SegitigaZ {
        let k = m.v.iter().fold([1e18, -1e18, 1e18, -1e18], |k: [f64; 4], p| [k[0].min(p[0]), k[1].max(p[0]), k[2].min(p[1]), k[3].max(p[1])]);
        let b = (((k[1] - k[0]) * (k[3] - k[2])).max(1.0) / (m.t.len().max(1)) as f64).sqrt() * 2.0;
        let b = b.clamp(1.0, 100.0);
        let mut sel: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        for (i, t) in m.t.iter().enumerate() {
            let q = t.map(|i| m.v[i as usize]);
            let r = |c: usize, o: f64| {
                let (a, z) = (q[0][c].min(q[1][c]).min(q[2][c]), q[0][c].max(q[1][c]).max(q[2][c]));
                ((a - o) / b).floor() as i64..=((z - o) / b).floor() as i64
            };
            for x in r(0, k[0]) {
                for y in r(1, k[2]) {
                    sel.entry((x, y)).or_default().push(i as u32);
                }
            }
        }
        SegitigaZ { m, k, b, sel }
    }
    pub fn z(&self, x: f64, y: f64) -> Option<[f64; 2]> {
        let k = &self.k;
        if x < k[0] || x > k[1] || y < k[2] || y > k[3] {
            return None;
        }
        let l = self.sel.get(&(((x - k[0]) / self.b).floor() as i64, ((y - k[2]) / self.b).floor() as i64))?;
        let mut o = [f64::INFINITY, f64::NEG_INFINITY];
        for &t in l {
            let [p, q, r] = self.m.t[t as usize].map(|i| self.m.v[i as usize]);
            let d = (q[1] - r[1]) * (p[0] - r[0]) + (r[0] - q[0]) * (p[1] - r[1]);
            if d.abs() < 1e-12 {
                continue;
            }
            let a = ((q[1] - r[1]) * (x - r[0]) + (r[0] - q[0]) * (y - r[1])) / d;
            let b = ((r[1] - p[1]) * (x - r[0]) + (p[0] - r[0]) * (y - r[1])) / d;
            let c = 1.0 - a - b;
            if a < -1e-9 || b < -1e-9 || c < -1e-9 {
                continue;
            }
            let z = a * p[2] + b * q[2] + c * r[2];
            o = [o[0].min(z), o[1].max(z)];
        }
        (o[1] > f64::NEG_INFINITY).then_some(o)
    }
}
/// Permukaan yang dipakai sebagai batas.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Asal {
    /// versi yang sedang dipakai di Data Spasial
    Aktif(Peran),
    /// versi tertentu di Data Spasial
    Versi(Peran, String),
    /// letaknya di `work.md.models`
    Muka(usize),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Poligon {
    pub id: String,
    pub label: String,
    /// nama di uraian hasil
    pub nama: String,
    /// koordinat dunia
    pub cincin: Vec<Vec<P2>>,
}
/// Domain mandiri beserta solidnya; kosong = belum dibangun.
#[derive(Clone)]
pub struct DomainSolid {
    pub id: String,
    pub nama: String,
    pub mesh: Vec<Arc<Solid>>,
}
type Memo = Arc<Mutex<HashMap<(Asal, bool), Option<Fz>>>>;
/// Data proyek yang dipakai laporan. Permukaan disusun sekali lalu dipakai ulang.
#[derive(Clone)]
pub struct Sumber {
    data: Arc<Value>,
    pub off: P2,
    pub muka: Vec<(usize, Muka)>,
    pub domain: Vec<DomainSolid>,
    pub poligon: Vec<Poligon>,
    memo: Memo,
}
impl Sumber {
    pub fn baru(data: Arc<Value>, work: &Value, b: &Bor, gm: &Gm, solid: &HashMap<String, Arc<Solid>>) -> Sumber {
        let domain = mandiri(gm).map(|d| {
            let mesh = if padat(gm, &d.id, solid).is_some() { gm.grup(&d.id).iter().filter_map(|i| solid.get(i)).cloned().collect() } else { vec![] };
            DomainSolid { id: d.id.clone(), nama: d.nama.clone(), mesh }
        });
        Sumber { off: b.offset, muka: rujukan::baca(work).0, domain: domain.collect(), poligon: poligon_tersedia(work), data, memo: Default::default() }
    }
    pub fn muka(&self, i: usize) -> Option<&Muka> {
        self.muka.iter().find(|m| m.0 == i).map(|m| &m.1)
    }
    fn versi(&self, a: &Asal) -> Option<(Peran, &Value)> {
        let (p, id) = match a {
            Asal::Aktif(p) => (*p, self.data["spAct"][p.kunci()[0]].as_str()?),
            Asal::Versi(p, id) => (*p, id.as_str()),
            Asal::Muka(_) => return None,
        };
        Some((p, self.data["spv"][p.kunci()[0]].as_array()?.iter().find(|v| v["id"] == id)?))
    }
    /// Segitiga DTM asli; `None` bila permukaannya berupa garis atau titik.
    fn mesh(&self, a: &Asal) -> Option<Arc<Mesh>> {
        match a {
            Asal::Muka(i) => self.muka(*i).map(|m| m.m.clone()),
            _ => rujukan::mesh_dari(&self.versi(a)?.1["tin"]).ok().map(Arc::new),
        }
    }
    /// Titik dan garisnya, koordinat lokal. Isi versi aktif tersimpan di luar daftar versinya.
    fn garis(&self, a: &Asal) -> spasial::Garis {
        let v = self.versi(a);
        let p = match (a, &v) {
            (Asal::Aktif(p), _) => *p,
            (_, Some((p, _))) => *p,
            _ => return vec![],
        };
        let isi = v.map(|v| &v.1["data"]).filter(|d| !d.is_null()).unwrap_or(&self.data[p.kunci()[1]]);
        let mut g = spasial::dari_json(isi);
        g.iter_mut().flatten().for_each(|p| (0..2).for_each(|i| p[i] -= self.off[i]));
        g
    }
    /// `atas` = sisi atas permukaan yang bertumpuk, selain itu sisi bawahnya
    pub fn z(&self, a: &Asal, atas: bool) -> Option<Fz> {
        if let Some(f) = self.memo.lock().unwrap().get(&(a.clone(), atas)) {
            return f.clone();
        }
        let f = match self.mesh(a) {
            Some(m) => {
                let (s, o) = (SegitigaZ::baru(m), self.off);
                Some(Arc::new(move |x: f64, y: f64| s.z(x + o[0], y + o[1]).map(|z| z[atas as usize])) as Fz)
            }
            None => z_garis(&self.garis(a)),
        };
        self.memo.lock().unwrap().insert((a.clone(), atas), f.clone());
        f
    }
    /// Nama di daftar pilihan
    pub fn label(&self, a: &Asal) -> String {
        match a {
            Asal::Muka(i) => self.muka(*i).map_or("?".into(), |w| format!("{}{}", if w.permukaan { "Permukaan DTM: " } else { "Wireframe: " }, w.m.nama)),
            _ => self.versi(a).map_or("?".into(), |(p, v)| {
                let aktif = v["id"] == self.data["spAct"][p.kunci()[0]];
                format!("{}: {}{}{}", p.nama(), v["name"].as_str().unwrap_or(""), if aktif { " (aktif)" } else { "" }, if v["tin"].is_object() { " · DTM" } else { "" })
            }),
        }
    }
    /// Nama di hasil
    pub fn nama(&self, a: &Asal) -> String {
        match a {
            Asal::Muka(i) => self.muka(*i).map_or("?".into(), |w| format!("{}{}", if w.permukaan { "Permukaan DTM " } else { "Wireframe " }, w.m.nama)),
            Asal::Aktif(p) if self.versi(a).is_none() => p.nama().into(),
            _ => self.versi(a).map_or("?".into(), |(p, v)| format!("{} {}", p.nama(), v["name"].as_str().unwrap_or(""))),
        }
    }
    /// Semua permukaan yang bisa dipilih; `dtm` = hanya yang bersegitiga, untuk batas DTM tambahan
    pub fn daftar(&self, dulu: Peran, dtm: bool) -> Vec<Asal> {
        let kedua = if dulu == Peran::Topo { Peran::Pit } else { Peran::Topo };
        let mut o: Vec<Asal> = [dulu, kedua].into_iter().flat_map(|p| spasial::versi(&self.data, p).into_iter().map(move |v| Asal::Versi(p, v.id))).collect();
        o.extend(self.muka.iter().map(|m| Asal::Muka(m.0)));
        o.retain(|a| !dtm || matches!(a, Asal::Muka(_)) || self.versi(a).is_some_and(|v| v.1["tin"].is_object()));
        o
    }
    pub fn ada(&self, p: Peran) -> bool {
        self.data[p.kunci()[1]].as_array().is_some_and(|a| !a.is_empty())
    }
    /// Permukaan aktif ini berupa garis atau titik yang disusun segitiganya sendiri, bukan DTM
    pub fn bukan_dtm(&self, p: Peran) -> bool {
        self.mesh(&Asal::Aktif(p)).is_none()
    }
    /// Permukaan aktif di uraian hasil
    fn ket(&self, p: Peran) -> String {
        let n = self.versi(&Asal::Aktif(p)).and_then(|v| v.1["name"].as_str()).filter(|n| !n.is_empty()).unwrap_or("aktif");
        format!("{n}{}", if self.bukan_dtm(p) { "" } else { " [DTM]" })
    }
}
/// `rpPolyList`: fitur tertutup di Peta dan string Surpac (`work.md.str`).
pub fn poligon_tersedia(work: &Value) -> Vec<Poligon> {
    let mut o = vec![];
    let teks = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    for f in work["map"]["F"].as_array().into_iter().flatten().filter(|f| f["closed"] == true) {
        let p: Vec<P2> = f["pts"].as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?])).collect();
        if p.len() >= 3 {
            let j = match f["kind"].as_str() { Some("alt") => "Boundary alterasi", Some("lith") => "Boundary litologi", Some("str") => "Garis struktur", Some("oth") => "Garis lain", _ => "" };
            o.push(Poligon { id: teks(&f["id"]), label: format!("Peta: {} ({j})", teks(&f["name"])), nama: teks(&f["name"]), cincin: vec![p] });
        }
    }
    for (i, s) in work["md"]["str"].as_array().into_iter().flatten().enumerate() {
        let k = |n: &str| crate::model::baca_ta(&s[n]).unwrap_or_default();
        let (x, y, sn) = (k("x"), k("y"), k("sn"));
        // segmen dipisah NaN; nomor string per segmen
        let (mut g, mut p, mut si): (Vec<(f64, Vec<P2>)>, Vec<P2>, usize) = (vec![], vec![], 0);
        for (x, y) in x.iter().zip(&y).chain([(&f64::NAN, &f64::NAN)]) {
            if x.is_nan() {
                if !p.is_empty() {
                    g.push((sn.get(si).copied().unwrap_or(0.0), std::mem::take(&mut p)));
                }
                si += 1;
            } else {
                p.push([*x, *y]);
            }
        }
        g.retain(|q| q.1.len() >= 3);
        let mut no: BTreeMap<i64, Vec<Vec<P2>>> = BTreeMap::new();
        g.iter().for_each(|q| no.entry(q.0 as i64).or_default().push(q.1.clone()));
        if g.is_empty() {
            continue;
        }
        let nama = teks(&s["name"]);
        o.push(Poligon { id: format!("st:{i}:*"), label: format!("String {nama}{} · {} segmen", if no.len() > 1 { " (semua nomor)" } else { "" }, g.len()), nama: format!("string {nama}"), cincin: g.into_iter().map(|q| q.1).collect() });
        if no.len() > 1 {
            o.extend(no.into_iter().map(|(n, c)| Poligon { id: format!("st:{i}:{n}"), label: format!("String {nama} · nomor {n} ({} segmen)", c.len()), nama: format!("string {nama} #{n}"), cincin: c }));
        }
    }
    o
}
/// Titik di dalam salah satu cincin (`rpPip`).
fn di_poligon(c: &[(Vec<P2>, [f64; 4])], x: f64, y: f64) -> bool {
    c.iter().any(|(p, b)| {
        if x < b[0] || x > b[1] || y < b[2] || y > b[3] {
            return false;
        }
        let (mut d, mut j) = (false, p.len() - 1);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[j]);
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                d = !d;
            }
            j = i;
        }
        d
    })
}

// ---------- setelan ----------
/// kolom domain hasil estimasi
pub const DOMAIN: &str = "domain_est";
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Batas {
    Tidak,
    /// di bawah topografi
    Topo,
    /// di antara desain pit dan topografi
    Pit,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Domain {
    Semua,
    /// di dalam solid domain estimasi
    Solid(String),
    Kategori(String),
    /// di dalam wireframe ke-
    Wireframe(usize),
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kelompok {
    Tanpa,
    Bench,
    Domain,
    Kategori,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Banding {
    Ge,
    Le,
    Eq,
}
/// SG blok yang atributnya 0, negatif, atau kosong (`sgKos`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SgKosong {
    /// nilai bawaan atribut di header .mdl, seperti Surpac; tanpa header = 0
    Mdl,
    Nol,
    /// SG tetap
    Tetap,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Atur {
    pub kadar: String,
    pub atribut: Vec<String>,
    pub satuan: HashMap<String, String>,
    pub sg_atribut: bool,
    pub sg: f64,
    pub sg_attr: String,
    pub sg_kos: SgKosong,
    pub domain: Domain,
    /// kategori yang dimatikan
    pub kat_mati: Vec<String>,
    pub batas: Batas,
    /// isian RL; kosong = tanpa batas
    pub z0: String,
    pub z1: String,
    /// id poligon; kosong = tanpa
    pub poligon: String,
    pub poli_luar: bool,
    pub f_attr: String,
    pub f_op: Banding,
    pub f_nilai: String,
    pub cutoff: String,
    pub grup: Kelompok,
    pub tinggi: f64,
    pub kat_attr: String,
    /// batas DTM tambahan: permukaannya, di atasnya (`true`) atau di bawahnya
    pub dtm: Vec<(Asal, bool)>,
    /// atribut proporsi penimbang volume dan tonase; kosong = blok utuh
    pub frac: String,
    /// timbang dengan proporsi volume terhadap permukaan, telapak dibagi n × n
    pub proporsi: bool,
    pub kolom: usize,
}
fn persen(a: &str) -> bool {
    ["cu", "zn", "pb", "fe", "s", "stot", "scis", "c", "mn"].contains(&a.to_lowercase().split('_').next().unwrap())
}
fn hasil_estimasi(a: &str) -> bool {
    let l = a.to_lowercase();
    l.starts_with("est_") || l.ends_with("_est") || l.ends_with("_final")
}
fn nama_sg(a: &str) -> bool {
    ["sg", "dens", "bd"].iter().any(|k| a.to_lowercase().starts_with(k))
}
fn nama_frac(a: &str) -> bool {
    let l = a.to_lowercase();
    l.contains("frac") || l.contains("prop")
}
/// bukan kadar: tidak ikut "semua atribut" di laporan topo-ke-topo
fn bukan_kadar(a: &str) -> bool {
    let l = a.to_lowercase();
    l.starts_with("est_") || ["sb_frac", "sg", "dens", "density", "bd", "x", "y", "z", "xc", "yc", "zc", "dx", "dy", "dz"].contains(&l.as_str())
}
/// `rpUnitDef`, tetapi satuan yang tertulis di nama atribut didahulukan (HTML menganggap `ZN_PPM` persen)
pub fn satuan_bawaan(a: &str) -> String {
    let l = a.to_lowercase();
    if l.contains("ppm") {
        return "ppm".into();
    }
    if persen(a) || l.contains("pct") { "%" } else { "g/t" }.into()
}
/// Atribut yang bisa menjadi SG dan proporsi
pub fn attr_sg(m: &Model) -> Option<&String> {
    m.num.keys().find(|a| nama_sg(a)).or(m.num.keys().next())
}
pub fn semua_frac(m: &Model) -> impl Iterator<Item = &String> {
    m.num.keys().filter(|a| nama_frac(a))
}
impl Atur {
    /// `rpDef`. `unsur` = unsur bor, `hasil` = atribut kadar akhir dan estimasinya, `sg` = SG hasil estimasi.
    pub fn bawaan(m: &Model, unsur: &[String], hasil: [&str; 2], sg: Option<f64>, ada_topo: bool) -> Atur {
        let kadar = hasil.into_iter().find(|a| m.num.contains_key(*a)).map(String::from).or_else(|| m.num.keys().find(|a| a.to_lowercase().starts_with("au")).cloned()).or_else(|| m.num.keys().next().cloned()).unwrap_or_default();
        let el = |n: &str| {
            let l = n.to_lowercase();
            unsur.iter().map(|e| e.to_lowercase()).filter(|e| l == *e || l.starts_with(&format!("{e}_"))).max_by_key(String::len).unwrap_or_default()
        };
        // tiap unsur sekali: hasil akhirnya dulu, lalu kadar aslinya
        let mut ada = vec![el(&kadar)];
        let mut atribut = vec![kadar.clone()];
        for a in m.num.keys().filter(|a| a.to_lowercase().ends_with("_final")).chain(m.num.keys().filter(|a| !hasil_estimasi(a))) {
            let e = el(a);
            // densitas bukan kadar, walau tercatat sebagai unsur di data bor
            if !e.is_empty() && !nama_sg(a) && !ada.contains(&e) && !atribut.contains(a) {
                ada.push(e);
                atribut.push(a.clone());
            }
        }
        Atur {
            satuan: atribut.iter().map(|a| (a.clone(), satuan_bawaan(a))).collect(),
            kadar,
            atribut,
            sg_atribut: false,
            sg: sg.filter(|s| *s > 0.0).unwrap_or(2.6),
            sg_attr: attr_sg(m).cloned().unwrap_or_default(),
            sg_kos: SgKosong::Mdl,
            domain: Domain::Semua,
            kat_mati: vec![],
            batas: if ada_topo { Batas::Topo } else { Batas::Tidak },
            z0: String::new(),
            z1: String::new(),
            poligon: String::new(),
            poli_luar: false,
            f_attr: String::new(),
            f_op: Banding::Ge,
            f_nilai: String::new(),
            cutoff: "0, 0.3, 0.5, 1, 2".into(),
            grup: Kelompok::Bench,
            tinggi: 5.0,
            kat_attr: m.kat.keys().next().cloned().unwrap_or_default(),
            dtm: vec![],
            frac: String::new(),
            proporsi: false,
            kolom: 4,
        }
    }
    pub fn satuan_dari(&self, a: &str) -> &str {
        self.satuan.get(a).filter(|s| !s.is_empty()).map_or("g/t", String::as_str)
    }
    pub fn centang(&mut self, a: &str, on: bool) {
        self.atribut.retain(|b| b != a);
        if on {
            self.atribut.push(a.into());
            self.satuan.entry(a.into()).or_insert_with(|| satuan_bawaan(a));
        }
    }
    /// `rpSGdef`: nilai bawaan atribut SG di header .mdl
    pub fn sg_mdl(&self, m: &Model) -> Option<f64> {
        m.mdl["st"].as_array()?.iter().find(|a| a["name"] == self.sg_attr.as_str())?["def"].as_f64()
    }
    /// `rpSGkos`
    pub fn sg_kosong(&self, m: &Model, sg0: f64) -> f64 {
        match self.sg_kos {
            SgKosong::Tetap => sg0,
            SgKosong::Nol => 0.0,
            SgKosong::Mdl => self.sg_mdl(m).filter(|d| *d > 0.0).unwrap_or(0.0),
        }
    }
    /// Permukaan ke-`i` dihapus dari proyek: batas yang memakainya ikut lepas, urutan sesudahnya bergeser.
    pub fn hapus_muka(&mut self, i: usize) {
        self.dtm.retain(|d| d.0 != Asal::Muka(i));
        for d in &mut self.dtm {
            if let Asal::Muka(k) = &mut d.0 {
                *k -= (*k > i) as usize;
            }
        }
        match &mut self.domain {
            Domain::Wireframe(k) if *k == i => self.domain = Domain::Semua,
            Domain::Wireframe(k) if *k > i => *k -= 1,
            _ => {}
        }
    }
}
pub fn cutoff(t: &str) -> Vec<f64> {
    let mut c: Vec<f64> = t.split([';', ',', ' ']).map(js::parse_float).filter(|v| v.is_finite()).collect();
    c.sort_by(f64::total_cmp);
    if c.is_empty() { vec![0.0] } else { c }
}
/// Ketikan pengguna menjadi teks yang dibaca sama oleh `cutoff` dan HTML. Koma di dalam satu angka = desimal (`0,5; 1`), koma lain = pemisah.
pub fn cutoff_ketikan(t: &str) -> String {
    let t = t.split([';', ' ']).map(|k| k.trim_matches(',')).map(|k| if k.matches(',').count() == 1 && !k.contains('.') { k.replace(',', ".") } else { k.into() });
    cutoff(&t.collect::<Vec<_>>().join(" ")).into_iter().map(js::angka).collect::<Vec<_>>().join(", ")
}

// ---------- hasil ----------
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Grup {
    Total,
    Bench(i64),
    Kat(String),
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Isi {
    pub n: i64,
    pub vol: f64,
    pub ton: f64,
    /// per atribut: Σ kadar × ton, dan ton yang berkadar
    pub s: Vec<[f64; 2]>,
}
impl Isi {
    pub fn kadar(&self, k: usize) -> f64 {
        let [s, w] = self.s[k];
        if w != 0.0 { s / w } else { f64::NAN }
    }
    fn tambah(&mut self, b: &Isi) {
        self.n += b.n;
        self.vol += b.vol;
        self.ton += b.ton;
        self.s.resize(b.s.len(), [0.0; 2]);
        for (a, b) in self.s.iter_mut().zip(&b.s) {
            *a = [a[0] + b[0], a[1] + b[1]];
        }
    }
}
/// `rpMetal`
pub fn logam(ton: f64, kadar: f64, satuan: &str) -> f64 {
    match satuan {
        "%" => ton * kadar / 100.0,
        _ => ton * kadar,
    }
}
/// Blok yang tidak dilaporkan, menurut alasannya.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Alasan {
    Domain,
    Permukaan,
    LuarDtm,
    Elevasi,
    Poligon,
    Saring,
    KadarKosong,
    Frac,
}
pub const ALASAN: [(&str, &str); 8] =
    [("dom", "domain"), ("surf", "permukaan"), ("ext", "di luar jangkauan DTM"), ("z", "elevasi"), ("poly", "poligon"), ("f", "filter"), ("nan", "kadar kosong"), ("fr", "proporsi 0")];

#[derive(Debug, Clone)]
pub struct Hasil {
    pub bm: String,
    pub cut: Vec<f64>,
    /// per cut-off
    pub baris: Vec<IndexMap<Grup, Isi>>,
    pub atribut: Vec<String>,
    pub satuan: Vec<String>,
    pub kadar: String,
    /// blok yang lolos, dan blok model
    pub n: [usize; 2],
    pub keluar: [usize; 8],
    pub label: String,
    pub grup: Kelompok,
    pub tinggi: f64,
    /// uraian constraint selain domain
    pub uraian: Vec<String>,
    pub sg: String,
    pub frac: String,
    /// blok sebagian karena permukaan
    pub sebagian: usize,
    pub n_induk: usize,
    /// ukuran sub-blok minimum yang dipakai; `None` = tidak ada batas yang bergantung letak
    pub sub: Option<SubMin>,
    /// blok di batas ditimbang proporsi permukaan (cara GC-Ex)
    pub proporsi: bool,
    pub topeng: Vec<bool>,
    /// permukaan yang bukan DTM
    pub bukan_dtm: Vec<&'static str>,
}
pub type Ganti = (Option<Fz>, Option<Fz>);

/// Nilai permukaan satu kolom XY [z bawah, z atas]; `None` = di luar jangkauan permukaannya
type Kolom = Rc<[Option<[f64; 2]>]>;
/// Cara satu permukaan membatasi pusat sub-blok
#[derive(Clone, Copy)]
enum Sisi {
    /// tidak di atas topografi
    Atas,
    /// tidak di bawah desain pit
    Bawah,
    /// di atas DTM tambahan
    DiAtas,
    /// di bawah DTM tambahan
    DiBawah,
}
impl Sisi {
    fn buang(self, z: f64, r: [f64; 2]) -> bool {
        match self {
            Sisi::Atas => z > r[1],
            Sisi::Bawah => z < r[0],
            Sisi::DiAtas => z <= r[0],
            Sisi::DiBawah => z >= r[1],
        }
    }
    fn sempitkan(self, s: &mut Syarat, r: [f64; 2]) {
        match self {
            Sisi::Atas => s.hi = s.hi.min(r[1]),
            Sisi::Bawah => s.lo = s.lo.max(r[0]),
            Sisi::DiAtas => s.lo_ketat = s.lo_ketat.max(r[0]),
            Sisi::DiBawah => s.hi_ketat = s.hi_ketat.min(r[1]),
        }
    }
}
enum Nasib {
    Buang(Alasan),
    Lolos(f64),
}
/// `rpRun`. `ganti` = permukaan atas dan bawah dari luar (per pit, topo-ke-topo).
pub fn hitung(m: &Model, sub: Isian, o: &Atur, src: &Sumber, ganti: Option<&Ganti>) -> Result<Hasil, String> {
    let cut = cutoff(&o.cutoff);
    let g = m.num.get(&o.kadar).ok_or("Pilih atribut kadar untuk cut-off.")?;
    let mut atribut: Vec<String> = o.atribut.iter().filter(|a| m.num.contains_key(*a)).cloned().collect();
    if !atribut.contains(&o.kadar) {
        atribut.insert(0, o.kadar.clone());
    }
    // domain
    type Uji<'a> = Box<dyn Fn(usize, f64, f64, f64) -> bool + 'a>;
    let (dalam, label): (Option<Uji>, String) = match &o.domain {
        Domain::Semua => (None, "semua blok".into()),
        Domain::Kategori(k) => match m.kat.get(k) {
            None => (None, String::new()),
            Some(c) => {
                let on: Vec<bool> = c.kamus.iter().map(|d| !o.kat_mati.contains(d)).collect();
                let l: Vec<&str> = c.kamus.iter().zip(&on).filter(|x| *x.1).map(|x| x.0.as_str()).collect();
                let l = format!("{k} = {}", l.join(", "));
                (Some(Box::new(move |i, _, _, _| c.kode[i] != KOSONG && on[c.kode[i] as usize])), l)
            }
        },
        Domain::Solid(id) => {
            let d = src.domain.iter().find(|d| d.id == *id).ok_or("Domain tidak ditemukan.")?;
            if !d.mesh.is_empty() {
                let w: Vec<Dalam> = d.mesh.iter().map(|s| Dalam::baru(&s.m, src.off)).collect();
                (Some(Box::new(move |_, x, y, z| w.iter().any(|w| w.di([x, y, z])))), format!("di dalam solid {}", d.nama))
            } else if let Some((c, k)) = m.kat.get(DOMAIN).and_then(|c| Some((c, c.kamus.iter().position(|n| *n == d.nama)?))) {
                (Some(Box::new(move |i, _, _, _| c.kode[i] as usize == k)), format!("{DOMAIN} = {}", d.nama))
            } else {
                return Err(format!("Solid {} belum dibangun. Buka Domain Estimasi.", d.nama));
            }
        }
        Domain::Wireframe(i) => {
            let w = src.muka(*i).ok_or("Wireframe tidak ditemukan.")?;
            let d = Dalam::baru(&w.m, src.off);
            (Some(Box::new(move |_, x, y, z| d.di([x, y, z]))), format!("di dalam wireframe {}", w.m.nama))
        }
    };
    // permukaan
    let (mut tz, mut pz) = (None, None);
    if o.batas != Batas::Tidak {
        tz = Some(src.z(&Asal::Aktif(Peran::Topo), true).ok_or("Topografi belum ada. Import di Data Spasial.")?);
    }
    if o.batas == Batas::Pit {
        pz = Some(src.z(&Asal::Aktif(Peran::Pit), false).ok_or("Desain pit belum ada. Import di Data Spasial.")?);
    }
    if let Some((t, p)) = ganti {
        (tz, pz) = (t.clone(), p.clone());
    }
    let sx: Vec<(SegitigaZ, bool)> = o.dtm.iter().map(|(q, a)| Some((SegitigaZ::baru(src.mesh(q)?), *a))).collect::<Option<_>>().ok_or("Batas DTM tambahan tidak ditemukan. Hapus barisnya atau import ulang.")?;
    let (z0, z1) = (js::parse_float(&o.z0), js::parse_float(&o.z1));
    let kotak = |p: &Vec<P2>| p.iter().fold([1e18, -1e18, 1e18, -1e18], |b: [f64; 4], q| [b[0].min(q[0]), b[1].max(q[0]), b[2].min(q[1]), b[3].max(q[1])]);
    let poli = if o.poligon.is_empty() { None } else { Some(src.poligon.iter().find(|p| p.id == o.poligon && !p.cincin.is_empty()).ok_or("Poligon area tidak ditemukan.")?) };
    let cincin: Option<Vec<_>> = poli.map(|p| p.cincin.iter().map(|c| (c.clone(), kotak(c))).collect());
    let fa = m.num.get(&o.f_attr);
    let fv = js::parse_float(&o.f_nilai);
    let ada_batas = tz.is_some() || pz.is_some() || !sx.is_empty();
    let sf = (o.proporsi && ada_batas).then(|| Proporsi { tz: tz.clone(), pz: pz.clone(), sx: &sx, off: src.off, n: if o.kolom == 0 { 4 } else { o.kolom.min(10) }, memo: HashMap::new() });
    let mut sf = sf;
    let tinggi = if o.tinggi == 0.0 || o.tinggi.is_nan() { 5.0 } else { o.tinggi }.max(0.5);
    let (kat, tanpa) = match o.grup {
        Kelompok::Domain => (m.kat.get(DOMAIN), "(di luar domain estimasi)"),
        Kelompok::Kategori => (m.kat.get(&o.kat_attr), "(kosong)"),
        _ => (None, ""),
    };
    let fr = m.num.get(&o.frac);
    let sg_attr = m.num.get(&o.sg_attr).filter(|_| o.sg_atribut);
    let sg0 = if o.sg == 0.0 || o.sg.is_nan() { 2.6 } else { o.sg };
    let sg_kosong = o.sg_kosong(m, sg0);

    // Nilai permukaan satu kolom XY menurut urutan `sisi`; kuncinya koordinat pusat yang sebenarnya, tidak dibulatkan
    let mut sisi: Vec<Sisi> = vec![];
    if tz.is_some() {
        sisi.push(Sisi::Atas);
        sisi.extend(pz.as_ref().map(|_| Sisi::Bawah));
    }
    sisi.extend(sx.iter().map(|q| if q.1 { Sisi::DiAtas } else { Sisi::DiBawah }));
    let mut memo: HashMap<[u64; 2], Kolom> = HashMap::new();
    let mut kolom = |[x, y]: P2, w: P2| -> Kolom {
        if memo.len() > 4_000_000 {
            memo.clear();
        }
        memo.entry([x.to_bits(), y.to_bits()])
            .or_insert_with(|| {
                let polos = |f: &Option<Fz>| f.as_ref().map(|f| f(x, y).map(|z| [z, z]));
                let a = polos(&tz);
                let b = a.and_then(|_| polos(&pz));
                a.into_iter().chain(b).chain(sx.iter().map(|q| q.0.z(w[0], w[1]))).collect()
            })
            .clone()
    };
    let saring = |i: usize| {
        fa.is_none_or(|a| {
            let v = a[i] as f64;
            let gagal = match o.f_op {
                Banding::Ge => v < fv,
                Banding::Le => v > fv,
                Banding::Eq => (v - fv).abs() > 1e-9,
            };
            v.is_finite() && !gagal
        })
    };
    let berkadar = |i: usize| (g[i] as f64).is_finite() && g[i] as f64 > -90.0;
    let mut nasib = |i: usize, [x, y, z]: P3, w: P2, s: P3, kolom: &mut dyn FnMut(P2, P2) -> Kolom| -> Nasib {
        use Nasib::*;
        if z < z0 || z > z1 {
            return Buang(Alasan::Elevasi);
        }
        if let Some(c) = &cincin
            && di_poligon(c, w[0], w[1]) == o.poli_luar
        {
            return Buang(Alasan::Poligon);
        }
        if !saring(i) {
            return Buang(Alasan::Saring);
        }
        let mut f = 1.0;
        if let Some(p) = &mut sf {
            let (b, luar) = p.hitung(x, y, z, s);
            if !(b > 0.0) {
                return Buang(if luar { Alasan::LuarDtm } else { Alasan::Permukaan });
            }
            f = b;
        } else if !sisi.is_empty() {
            for (s, r) in sisi.iter().zip(kolom([x, y], w).iter()) {
                match r {
                    None => return Buang(Alasan::LuarDtm),
                    Some(r) if s.buang(z, *r) => return Buang(Alasan::Permukaan),
                    _ => {}
                }
            }
        }
        if dalam.as_ref().is_some_and(|d| !d(i, x, y, z)) {
            return Buang(Alasan::Domain);
        }
        if berkadar(i) { Lolos(f) } else { Buang(Alasan::KadarKosong) }
    };
    // SG dan proporsi, sama untuk semua sub-blok; proporsi kosong atau negatif = 0
    let milik = |i: usize| -> Result<(f64, f64), Alasan> {
        let s = sg_attr.map_or(sg0, |a| Some(a[i] as f64).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(sg_kosong));
        let f = fr.map_or(1.0, |a| Some(a[i] as f64).filter(|f| f.is_finite() && *f >= 0.0).map_or(0.0, |f| f.min(1.0)));
        if f > 0.0 { Ok((s, f)) } else { Err(Alasan::Frac) }
    };
    let bench = |z: f64| (z / tinggi).floor() as i64;
    let kunci = |i: usize, z: f64| match o.grup {
        Kelompok::Bench => Grup::Bench(bench(z)),
        Kelompok::Kategori | Kelompok::Domain => Grup::Kat(kat.filter(|c| c.kode[i] != KOSONG).map_or(tanpa, |c| c.kamus[c.kode[i] as usize].as_str()).into()),
        Kelompok::Tanpa => Grup::Total,
    };
    let perlu = z0.is_finite() || z1.is_finite() || poli.is_some() || ada_batas || dalam.is_some() || o.grup == Kelompok::Bench;
    let sub = perlu.then(|| SubMin::dari(m, sub));
    if m.rot.is_some() && o.proporsi && ada_batas {
        return Err("Proporsi volume terhadap permukaan belum mendukung block model berotasi. Matikan pilihan proporsi: laporan memakai pusat sub-blok (cara Surpac).".into());
    }
    // solid dan wireframe bergantung letak; kategori milik blok
    let solid = match &o.domain {
        Domain::Solid(id) => src.domain.iter().any(|d| d.id == *id && !d.mesh.is_empty()),
        Domain::Wireframe(_) => true,
        _ => false,
    };
    let (per_xy, mut n_kolom) = (cincin.is_some() || !sisi.is_empty() || solid, 0);
    // bagian terlapor: (blok, grup, ton, proporsi, dihitung sebagai blok)
    let mut l: Vec<(u32, u32, f64, f64, bool)> = vec![];
    let mut grup: IndexMap<Grup, ()> = IndexMap::new();
    let mut keluar = [0usize; 8];
    let (mut topeng, mut sebagian, mut n_induk, mut nb) = (vec![false; m.n], 0, 0, 0);
    for i in 0..m.n {
        let b = [m.sx[i], m.sy[i], m.sz[i]].map(f64::from);
        let c = [m.x[i], m.y[i], m.z[i]];
        let vol = b[0] * b[1] * b[2];
        let mut n = sub.map_or([1; 3], |s| s.bagi(b));
        n_induk += (n != [1; 3]) as usize;
        if o.proporsi && ada_batas {
            n = subblok::batas(n);
        } else if !per_xy && m.rot.is_none() {
            // hanya letak tegaknya yang menentukan
            (n[0], n[1]) = (1, 1);
        }
        let nc = n[0] * n[1] * n[2];
        let d: P3 = std::array::from_fn(|k| b[k] / n[k] as f64);
        let asal: P3 = std::array::from_fn(|k| c[k] - b[k] / 2.0 + d[k] / 2.0);
        let di = |k: usize, j: usize| if n[k] > 1 { asal[k] + j as f64 * d[k] } else { c[k] };
        // bagian volume yang lolos per grup; alasan sub-blok pertama bila tidak ada yang lolos
        let mut lolos: Vec<(Grup, f64)> = vec![];
        let (mut alasan, mut punya, mut potong) = (None, None, false);
        if let Some(r) = &m.rot {
            // blok berotasi: sub-blok dibagi di sumbu blok, pusatnya diputar ke lapangan, lalu dinilai satu per satu
            if let Some(s) = &sub {
                n_kolom += nc;
                s.jaga(n_kolom)?;
            }
            for j in 0..nc {
                let t = [j / (n[1] * n[2]), j / n[2] % n[1], j % n[2]];
                let g = r.ke_lapangan(std::array::from_fn(|k| (t[k] as f64 + 0.5) * d[k] - b[k] / 2.0));
                let [xw, yw, z] = std::array::from_fn(|k| c[k] + g[k]);
                match nasib(i, [xw - src.off[0], yw - src.off[1], z], [xw, yw], d, &mut kolom) {
                    Nasib::Buang(r) => drop(alasan.get_or_insert(r)),
                    Nasib::Lolos(_) => match *punya.get_or_insert_with(|| milik(i)) {
                        Err(r) => drop(alasan.get_or_insert(r)),
                        Ok(_) => {
                            let k = kunci(i, z);
                            match lolos.iter_mut().find(|g| g.0 == k) {
                                Some(g) => g.1 += 1.0,
                                None => lolos.push((k, 1.0)),
                            }
                        }
                    },
                }
            }
        } else if !(o.proporsi && ada_batas) {
            // Per kolom XY: batas RL dan permukaan menjadi satu rentang Z, banyaknya pusat sub-blok di dalamnya dihitung langsung
            if let Some(s) = &sub {
                n_kolom += n[0] * n[1];
                s.jaga(n_kolom)?;
            }
            let w = [di(0, 0), di(1, 0)];
            let pertama = nasib(i, [w[0] - src.off[0], w[1] - src.off[1], di(2, 0)], w, d, &mut kolom);
            // syarat milik blok (filter, kadar, kategori) sama untuk semua sub-blok
            let layak = saring(i) && berkadar(i) && (solid || dalam.as_ref().is_none_or(|d| d(i, 0.0, 0.0, 0.0)));
            match pertama {
                Nasib::Buang(r) => alasan = Some(r),
                Nasib::Lolos(_) if nc == 1 => {
                    punya = Some(milik(i));
                    match punya {
                        Some(Err(r)) => alasan = Some(r),
                        _ => lolos.push((kunci(i, di(2, 0)), 1.0)),
                    }
                }
                Nasib::Lolos(_) => {}
            }
            if layak && nc > 1 {
                punya = Some(milik(i));
                if let Some(Err(r)) = punya {
                    alasan = alasan.or(Some(r));
                }
            }
            if layak && nc > 1 && punya.is_some_and(|p| p.is_ok()) {
                let zc = |c: usize| di(2, 0) + c as f64 * d[2];
                let mut tambah = |k: Grup, j: usize| match lolos.iter_mut().find(|g| g.0 == k) {
                    Some(g) => g.1 += j as f64,
                    None => lolos.push((k, j as f64)),
                };
                for a in 0..n[0] {
                    let xw = di(0, a);
                    for q in 0..n[1] {
                        let yw = di(1, q);
                        let [x, y] = [xw - src.off[0], yw - src.off[1]];
                        if cincin.as_ref().is_some_and(|c| di_poligon(c, xw, yw) == o.poli_luar) {
                            continue;
                        }
                        let mut s = BEBAS;
                        if z0.is_finite() {
                            s.lo = z0;
                        }
                        if z1.is_finite() {
                            s.hi = z1;
                        }
                        if !sisi.is_empty() {
                            let k = kolom([x, y], [xw, yw]);
                            if k.iter().any(Option::is_none) {
                                continue;
                            }
                            sisi.iter().zip(k.iter().flatten()).for_each(|(q, r)| q.sempitkan(&mut s, *r));
                        }
                        let [c0, c1] = s.rentang(di(2, 0), d[2], n[2]);
                        if solid {
                            for z in (c0..c1).map(zc).filter(|&z| dalam.as_ref().unwrap()(i, x, y, z)) {
                                tambah(kunci(i, z), 1);
                            }
                        } else if o.grup == Kelompok::Bench {
                            subblok::ruas(c0, c1, |c| bench(zc(c)), |k, j| tambah(Grup::Bench(k), j));
                        } else if c1 > c0 {
                            tambah(kunci(i, zc(c0)), c1 - c0);
                        }
                    }
                }
            }
        } else {
            for a in 0..n[0] {
                let xw = di(0, a);
                for q in 0..n[1] {
                    let yw = di(1, q);
                    for e in 0..n[2] {
                        let z = di(2, e);
                        match nasib(i, [xw - src.off[0], yw - src.off[1], z], [xw, yw], d, &mut kolom) {
                            Nasib::Buang(r) => drop(alasan.get_or_insert(r)),
                            Nasib::Lolos(f) => match *punya.get_or_insert_with(|| milik(i)) {
                                Err(r) => drop(alasan.get_or_insert(r)),
                                Ok(_) => {
                                    potong |= f < 1.0;
                                    let k = kunci(i, z);
                                    match lolos.iter_mut().find(|g| g.0 == k) {
                                        Some(g) => g.1 += f,
                                        None => lolos.push((k, f)),
                                    }
                                }
                            },
                        }
                    }
                }
            }
        }
        let Some(Ok((s, f))) = punya.filter(|_| !lolos.is_empty()) else {
            keluar[alasan.unwrap_or(Alasan::Permukaan) as usize] += 1;
            continue;
        };
        sebagian += potong as usize;
        topeng[i] = true;
        nb += 1;
        for (q, (k, a)) in lolos.into_iter().enumerate() {
            let f = if nc > 1 { f * a / nc as f64 } else { f * a };
            let e = grup.entry(k);
            let j = e.index() as u32;
            e.or_insert(());
            l.push((i as u32, j, vol * s * f, f, q == 0));
        }
    }
    let nilai: Vec<&Vec<f32>> = atribut.iter().map(|a| &m.num[a]).collect();
    let baris = cut.iter().map(|&c| {
        let mut r: Vec<Option<Isi>> = vec![None; grup.len()];
        let mut urut = vec![];
        for &(i, k, t, f, blok) in l.iter().filter(|x| g[x.0 as usize] as f64 >= c) {
            let i = i as usize;
            let e = r[k as usize].get_or_insert_with(|| {
                urut.push(k as usize);
                Isi { s: vec![[0.0; 2]; nilai.len()], ..Default::default() }
            });
            e.n += blok as i64;
            e.ton += t;
            e.vol += m.volume(i) * f;
            for (s, a) in e.s.iter_mut().zip(&nilai) {
                let v = a[i] as f64;
                if v.is_finite() && v > -90.0 {
                    *s = [s[0] + t * v, s[1] + t];
                }
            }
        }
        urut.into_iter().map(|k| (grup.get_index(k).unwrap().0.clone(), r[k].take().unwrap())).collect()
    });
    let baris: Vec<IndexMap<Grup, Isi>> = baris.collect();
    let kol = if o.kolom == 0 { 4 } else { o.kolom };
    let mut frac = vec![];
    if fr.is_some() {
        frac.push(format!("ditimbang proporsi {}", o.frac));
    }
    if o.proporsi && ada_batas {
        frac.push(format!("cara GC-Ex: proporsi volume terhadap permukaan, kolom {kol}×{kol} ({} blok sebagian)", js::ribuan(sebagian)));
    }
    if n_induk > 0 {
        let s = sub.unwrap().u.map(|v| js::ribuan_id(v, 2).trim_end_matches(",00").to_string());
        frac.push(format!("{} blok induk dipecah ke sub-blok minimum {} m", js::ribuan(n_induk), s.join("×")));
    }
    // uraian mengikuti isian; permukaan dari luar tidak disebut di sini
    let mut uraian = vec![];
    match o.batas {
        Batas::Topo => uraian.push(format!("di bawah topografi {} (sisa)", src.ket(Peran::Topo))),
        Batas::Pit => uraian.push(format!("di dalam desain pit & di bawah topografi ({} / pit {})", src.ket(Peran::Topo), src.ket(Peran::Pit))),
        Batas::Tidak => {}
    }
    if !o.dtm.is_empty() {
        uraian.push(o.dtm.iter().map(|(q, a)| format!("{}{}", if *a { "di atas " } else { "di bawah " }, src.nama(q))).collect::<Vec<_>>().join(", "));
    }
    if !o.z0.is_empty() || !o.z1.is_empty() {
        let t = |s: &String| if s.is_empty() { "…".to_string() } else { s.clone() };
        uraian.push(format!("Z {} – {}", t(&o.z0), t(&o.z1)));
    }
    if let Some(p) = poli {
        uraian.push(format!("poligon {}{}", if o.poli_luar { "di luar " } else { "di dalam " }, p.nama));
    }
    if fa.is_some() {
        uraian.push(format!("{} {} {}", o.f_attr, match o.f_op { Banding::Ge => "≥", Banding::Le => "≤", Banding::Eq => "=" }, o.f_nilai));
    }
    let mut bukan_dtm = vec![];
    if o.batas != Batas::Tidak && src.bukan_dtm(Peran::Topo) {
        bukan_dtm.push("topografi");
    }
    if o.batas == Batas::Pit && src.bukan_dtm(Peran::Pit) {
        bukan_dtm.push("desain pit");
    }
    Ok(Hasil {
        bm: m.nama.clone(),
        satuan: atribut.iter().map(|a| o.satuan_dari(a).to_string()).collect(),
        atribut,
        cut,
        baris,
        kadar: o.kadar.clone(),
        n: [nb, m.n],
        keluar,
        label,
        grup: o.grup,
        tinggi,
        uraian,
        sg: if sg_attr.is_some() { format!("atribut {}", o.sg_attr) } else { format!("SG {}", js::angka(sg0)) },
        frac: frac.join(" · "),
        sebagian,
        n_induk,
        sub,
        proporsi: o.proporsi && ada_batas,
        topeng,
        bukan_dtm,
    })
}

/// `RPSF.make`: bagian volume blok yang lolos semua batas permukaan.
struct Proporsi<'a> {
    tz: Option<Fz>,
    pz: Option<Fz>,
    sx: &'a [(SegitigaZ, bool)],
    off: [f64; 2],
    n: usize,
    memo: HashMap<(i64, i64), Option<[f64; 2]>>,
}
impl Proporsi<'_> {
    fn selang(&mut self, x: f64, y: f64) -> Option<[f64; 2]> {
        let b = |v: f64| (v * 20.0 + 0.5).floor() as i64;
        *self.memo.entry((b(x), b(y))).or_insert_with(|| {
            let mut r = [f64::NEG_INFINITY, f64::INFINITY];
            if let Some(t) = &self.tz {
                r[1] = t(x, y)?;
            }
            if let Some(p) = &self.pz {
                r[0] = p(x, y)?;
            }
            for (q, atas) in self.sx {
                let z = q.z(x + self.off[0], y + self.off[1])?;
                if *atas { r[0] = r[0].max(z[0]) } else { r[1] = r[1].min(z[1]) }
            }
            Some(r)
        })
    }
    /// proporsi 0–1, dan apakah seluruh telapaknya di luar jangkauan permukaan
    fn hitung(&mut self, x: f64, y: f64, z: f64, b: P3) -> (f64, bool) {
        let n = self.n;
        let (lo, hi) = (z - b[2] / 2.0, z + b[2] / 2.0);
        let (mut s, mut luar) = (0.0, 0);
        for a in 0..n {
            for c in 0..n {
                let t = |k: usize| (k as f64 + 0.5) / n as f64 - 0.5;
                match self.selang(x + t(a) * b[0], y + t(c) * b[1]) {
                    None => luar += 1,
                    Some(r) => {
                        let d = r[1].min(hi) - r[0].max(lo);
                        if d > 0.0 {
                            s += d.min(b[2]);
                        }
                    }
                }
            }
        }
        let f = s / ((n * n) as f64 * b[2]);
        (if f > 0.9999 { 1.0 } else if f < 1e-6 { 0.0 } else { f }, luar == n * n)
    }
}

// ---------- tabel dan berkas ----------
/// Urutan `Object.keys`: kunci bilangan bulat ≥ 0 menaik dulu, sisanya menurut kemunculannya. Menentukan urutan penjumlahan.
fn urutan_js(g: &IndexMap<Grup, Isi>) -> Vec<(&Grup, &Isi)> {
    let bulat = |k: &Grup| match k {
        Grup::Bench(b) => u32::try_from(*b).ok(),
        Grup::Kat(t) => t.parse::<u32>().ok().filter(|n| n.to_string() == *t),
        Grup::Total => None,
    };
    let mut l: Vec<_> = g.iter().map(|(k, v)| (bulat(k).map_or((1, 0), |n| (0, n)), (k, v))).collect();
    l.sort_by_key(|x| x.0);
    l.into_iter().map(|x| x.1).collect()
}
/// `rpTot`
pub fn total(g: &IndexMap<Grup, Isi>) -> Isi {
    let mut o = Isi::default();
    urutan_js(g).into_iter().for_each(|i| o.tambah(i.1));
    o
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gaya {
    Biasa,
    Jumlah,
    Samar,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabel {
    pub kepala: Vec<String>,
    pub isi: Vec<(Gaya, Vec<String>)>,
}
fn id(v: f64, d: usize) -> String {
    js::ribuan_id(v, d)
}
fn satuan_logam(u: &str) -> &'static str {
    if u == "%" { "t" } else { "g" }
}
impl Hasil {
    /// Grup satu cut-off, dari atas ke bawah atau menurut abjad.
    pub fn grup_urut(&self, ci: usize) -> Vec<(&Grup, &Isi)> {
        let mut l: Vec<_> = self.baris.get(ci).or(self.baris.first()).into_iter().flatten().collect();
        l.sort_by(|a, b| match (a.0, b.0) {
            (Grup::Bench(a), Grup::Bench(b)) => b.cmp(a),
            (Grup::Kat(a), Grup::Kat(b)) => js::banding_lokal(a, b),
            _ => std::cmp::Ordering::Equal,
        });
        l
    }
    pub fn nama_grup(&self, g: &Grup) -> String {
        match g {
            Grup::Total => "Total".into(),
            Grup::Kat(k) => k.clone(),
            Grup::Bench(k) => {
                format!("RL {} – {}", id(*k as f64 * self.tinggi, 1), id((*k as f64 + 1.0) * self.tinggi, 1))
            }
        }
    }
    /// `rpDesc`
    pub fn deskripsi(&self) -> String {
        [self.label.clone()].into_iter().chain(self.uraian.clone()).chain([self.sg.clone(), self.frac.clone()]).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
    }
    pub fn dikeluarkan(&self) -> String {
        let l: Vec<String> = ALASAN.iter().zip(self.keluar).filter(|x| x.1 > 0).map(|(a, n)| format!("{} {}", a.1, js::ribuan(n))).collect();
        if l.is_empty() { "—".into() } else { l.join(" · ") }
    }
    fn kepala(&self, awal: &[&str], logam: bool) -> Vec<String> {
        let mut k: Vec<String> = awal.iter().map(|t| t.to_string()).collect();
        for (a, u) in self.atribut.iter().zip(&self.satuan) {
            k.push(format!("{a} ({u})"));
            if logam {
                k.push(format!("Logam ({})", satuan_logam(u)));
            }
        }
        k
    }
    fn kadar_logam(&self, i: &Isi) -> Vec<String> {
        (0..self.atribut.len()).flat_map(|k| { let (g, u) = (i.s.get(k).map_or(f64::NAN, |_| i.kadar(k)), &self.satuan[k]); [id(g, 3), id(logam(i.ton, g, u), if u == "%" { 1 } else { 0 })] }).collect()
    }
    /// `rpTable`
    pub fn tabel_cutoff(&self) -> Tabel {
        let isi = self.cut.iter().zip(&self.baris).map(|(c, g)| {
            let t = total(g);
            (Gaya::Biasa, [format!("≥ {}", js::angka(*c)), id(t.n as f64, 0), id(t.vol, 0), id(t.ton, 0)].into_iter().chain(self.kadar_logam(&t)).collect())
        });
        Tabel { kepala: self.kepala(&["Cut-off", "Blok", "Volume (m³)", "Tonase (t)"], true), isi: isi.collect() }
    }
    /// `rpGroupTable`
    pub fn tabel_grup(&self, ci: usize) -> Tabel {
        let b = |t: String, i: &Isi| [t, id(i.n as f64, 0), id(i.ton, 0)].into_iter().chain(self.kadar_logam(i)).collect();
        let mut isi: Vec<_> = self.grup_urut(ci).into_iter().map(|(k, i)| (Gaya::Biasa, b(self.nama_grup(k), i))).collect();
        if let Some(g) = self.baris.get(ci).or(self.baris.first()) {
            isi.push((Gaya::Jumlah, b("Total".into(), &total(g))));
        }
        Tabel { kepala: self.kepala(&[match self.grup { Kelompok::Bench => "Bench", Kelompok::Domain => "Domain estimasi", _ => "Kategori" }, "Blok", "Tonase (t)"], true), isi }
    }
    /// Kolom kadar lalu logam satu baris CSV
    fn csv_kadar(&self, i: &Isi) -> Vec<String> {
        let g: Vec<f64> = (0..self.atribut.len()).map(|k| i.s.get(k).map_or(f64::NAN, |_| i.kadar(k))).collect();
        let t = |v: f64, d: usize| if v.is_nan() { String::new() } else { js::to_fixed(v, d) };
        g.iter().map(|&v| t(v, 4)).chain(g.iter().zip(&self.satuan).map(|(&v, u)| t(logam(i.ton, v, u), 2))).collect()
    }
    fn kepala_kadar(&self) -> impl Iterator<Item = String> + '_ {
        self.atribut.iter().zip(&self.satuan).map(|(a, u)| format!("{a}_{}", u.replacen('/', "_", 1)))
    }
    fn kepala_logam(&self) -> impl Iterator<Item = String> + '_ {
        self.atribut.iter().zip(&self.satuan).map(|(a, u)| format!("LOGAM_{a}_{}", satuan_logam(u).to_uppercase()))
    }
    /// `rpCara`: cara menilai blok di batas dan ukuran sub-blok minimum
    pub fn cara(&self) -> Option<String> {
        self.sub.map(|s| format!("Blok di batas: {} · {}", if self.proporsi { "proporsi GC-Ex" } else { "pusat sub-blok minimum" }, s.teks()))
    }
    fn baris_cara(&self, l: &mut Vec<String>, i: usize) {
        l.extend(self.cara().map(|c| format!("# {c}")));
        if self.sub.is_some() {
            l[i..].rotate_right(1);
        }
    }
    /// `rpCsv`. `jam` = waktu lokal gaya Indonesia, `tgl` = yyyy-mm-dd.
    pub fn csv(&self, jam: &str, tgl: &str) -> (String, String) {
        let mut l = vec!["# Reporting block model GC-Ex".into(), format!("# Block model: {}", self.bm), format!("# Constraint: {}", self.deskripsi()), format!("# Tanggal: {jam}")];
        self.baris_cara(&mut l, 3);
        l.push(["CUTOFF", "GRUP", "BLOK", "VOLUME_M3", "TONASE_T"].map(String::from).into_iter().chain(self.kepala_kadar()).chain(self.kepala_logam()).collect::<Vec<_>>().join(","));
        for (c, g) in self.cut.iter().zip(&self.baris) {
            let mut b = |n: String, i: &Isi| l.push([js::angka(*c), n, i.n.to_string(), js::to_fixed(i.vol, 1), js::to_fixed(i.ton, 1)].into_iter().chain(self.csv_kadar(i)).collect::<Vec<_>>().join(","));
            urutan_js(g).into_iter().for_each(|(k, i)| {
                let n = match k {
                    Grup::Bench(k) => format!("RL {}-{}", js::angka(*k as f64 * self.tinggi), js::angka((*k as f64 + 1.0) * self.tinggi)),
                    _ => self.nama_grup(k),
                };
                b(format!("\"{n}\""), i);
            });
            let t = total(g);
            b("TOTAL".into(), &Isi { s: if t.s.is_empty() { vec![[0.0; 2]; self.atribut.len()] } else { t.s.clone() }, ..t });
        }
        (format!("Reporting_BM_{}_{tgl}.csv", nama_berkas(&self.bm)), l.join("\r\n") + "\r\n")
    }
}
/// `replace(/[^A-Za-z0-9_-]+/g, '_')`
pub fn nama_berkas(t: &str) -> String {
    let mut o = String::new();
    for c in t.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            o.push(c);
        } else if !o.ends_with('\u{1}') {
            o.push('\u{1}');
        }
    }
    o.replace('\u{1}', "_")
}

// ---------- metode tonase ----------
/// Sebaran `sb_frac` di seluruh model: di luar solid, di perbatasan, di dalam, tanpa nilai.
#[derive(Debug, Clone, PartialEq)]
pub struct Rinci {
    pub attr: String,
    pub nol: usize,
    pub tepi: usize,
    pub penuh: usize,
    pub lain: usize,
    pub n: usize,
}
pub struct Metode {
    pub surpac: Hasil,
    pub gcex: Option<Hasil>,
    pub ada_batas: bool,
    pub kolom: usize,
    pub rinci: Option<Rinci>,
}
/// `fracAttr`
pub fn attr_frac(m: &Model) -> Option<&String> {
    m.num.keys().find(|a| *a == "sb_frac").or_else(|| semua_frac(m).next())
}
/// `RPM.run`: laporan yang sama dihitung dengan cara Surpac dan cara GC-Ex.
pub fn metode(m: &Model, sub: Isian, o: &Atur, src: &Sumber) -> Result<Metode, String> {
    let ada_batas = o.batas != Batas::Tidak || !o.dtm.is_empty();
    let a = attr_frac(m);
    let jalan = |on: bool| hitung(m, sub, &Atur { frac: a.filter(|_| on).cloned().unwrap_or_default(), proporsi: on, ..o.clone() }, src, None);
    let rinci = a.map(|a| {
        let mut r = Rinci { attr: a.clone(), nol: 0, tepi: 0, penuh: 0, lain: 0, n: m.n };
        for v in m.num[a].iter().map(|&v| v as f64) {
            *(if !v.is_finite() || v < 0.0 { &mut r.lain } else if v == 0.0 { &mut r.nol } else if v >= 0.999 { &mut r.penuh } else { &mut r.tepi }) += 1;
        }
        r
    });
    Ok(Metode { surpac: jalan(false)?, gcex: if a.is_some() || ada_batas { Some(jalan(true)?) } else { None }, ada_batas, kolom: if o.kolom == 0 { 4 } else { o.kolom }, rinci })
}
impl Metode {
    pub fn cara_gcex(&self) -> String {
        let mut l = vec![];
        if let Some(r) = &self.rinci {
            l.push(format!("timbang {}", r.attr));
        }
        if self.ada_batas {
            l.push(format!("proporsi permukaan {0}×{0}", self.kolom));
        }
        l.join(" + ")
    }
    pub fn tabel(&self) -> Tabel {
        let s = &self.surpac;
        let mut isi = vec![];
        for (i, c) in s.cut.iter().enumerate() {
            let a = total(&s.baris[i]);
            let kadar = |t: &Isi, k: usize| t.s.get(k).map_or(f64::NAN, |_| t.kadar(k));
            let b = |c: String, n: String, t: &Isi| [c, n, id(t.n as f64, 0), id(t.vol, 0), id(t.ton, 0)].into_iter().chain((0..s.atribut.len()).map(|k| id(kadar(t, k), 3))).collect::<Vec<_>>();
            isi.push((Gaya::Biasa, b(format!("≥ {}", js::angka(*c)), "Cara Surpac (blok utuh, bawaan)".into(), &a)));
            if let Some(p) = &self.gcex {
                let t = total(&p.baris[i]);
                isi.push((Gaya::Biasa, b(String::new(), format!("Cara GC-Ex ({})", self.cara_gcex()), &t)));
                let pr = |d: f64, a: f64| format!("{} ({}%)", id(d, 0), if a != 0.0 { js::to_fixed(d / a * 100.0, 1) } else { "0".into() });
                let beda = (0..s.atribut.len()).map(|k| id(kadar(&t, k) - kadar(&a, k), 3));
                isi.push((Gaya::Jumlah, [String::new(), "Selisih".into(), (t.n - a.n).to_string(), pr(t.vol - a.vol, a.vol), pr(t.ton - a.ton, a.ton)].into_iter().chain(beda).collect()));
            }
        }
        Tabel { kepala: s.kepala(&["Cut-off", "Metode", "Blok", "Volume (m³)", "Tonase (t)"], false), isi }
    }
    pub fn csv(&self, jam: &str) -> (String, String) {
        let s = &self.surpac;
        let ket = [s.label.clone(), s.sg.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        let mut l = vec![
            "# Reporting BM - perbandingan metode tonase (Surpac vs presisi GC-Ex)".to_string(),
            format!("# Block model: {}", s.bm),
            format!("# Constraint: {ket}"),
            format!("# Tanggal: {jam}"),
            "# Cara Surpac (bawaan, audit) = blok dihitung utuh menurut titik pusatnya".into(),
            format!("# Cara GC-Ex = blok perbatasan ditimbang proporsi volume: {}", self.cara_gcex()),
        ];
        s.baris_cara(&mut l, 3);
        if self.gcex.is_none() {
            l.push("# CATATAN: tidak ada sb_frac maupun batas permukaan, jadi kedua metode identik.".into());
        }
        l.push(["CUTOFF", "METODE", "BLOK", "VOLUME_M3", "TONASE_T"].map(String::from).into_iter().chain(s.kepala_kadar()).collect::<Vec<_>>().join(","));
        let n = s.atribut.len();
        for (i, c) in s.cut.iter().enumerate() {
            let c = js::angka(*c);
            let b = |n2: &str, t: &Isi| [c.clone(), format!("\"{n2}\""), t.n.to_string(), js::to_fixed(t.vol, 1), js::to_fixed(t.ton, 1)].into_iter().chain((0..n).map(|k| t.s.get(k).map(|_| t.kadar(k)).filter(|g| g.is_finite()).map_or(String::new(), |g| js::to_fixed(g, 4)))).collect::<Vec<_>>().join(",");
            let a = total(&s.baris[i]);
            l.push(b("Cara Surpac", &a));
            if let Some(p) = &self.gcex {
                let t = total(&p.baris[i]);
                l.push(b("Cara GC-Ex", &t));
                l.push(format!("{c},\"Selisih (GC-Ex - Surpac)\",{},{},{}{}", t.n - a.n, js::to_fixed(t.vol - a.vol, 1), js::to_fixed(t.ton - a.ton, 1), ",".repeat(n)));
            }
        }
        (format!("Reporting_BM_metode_tonase_{}.csv", nama_berkas(&s.bm)), l.join("\r\n") + "\r\n")
    }
}

// ---------- per desain pit, topo-ke-topo ----------
#[derive(Debug, Clone, PartialEq)]
pub enum Progres {
    /// topografi yang sama untuk beberapa desain pit
    Pit { topo: Option<Asal>, pit: Vec<Asal> },
    /// survei lebih awal (atas) dan lebih baru (bawah); laporkan semua atribut kadar
    Topo { atas: Option<Asal>, bawah: Option<Asal>, semua: bool },
}
pub struct HasilPit {
    /// `None` = topo-ke-topo
    pub topo: Option<String>,
    pub antara: [String; 2],
    pub baris: Vec<(String, Hasil)>,
}
/// `RPX.run`
pub fn progres(m: &Model, sub: Isian, o: &Atur, src: &Sumber, p: &Progres) -> Result<HasilPit, String> {
    let sekali = |o: &Atur, t: &Fz, b: &Fz| hitung(m, sub, o, src, Some(&(Some(t.clone()), Some(b.clone()))));
    let polos = Atur { batas: Batas::Tidak, ..o.clone() };
    match p {
        Progres::Pit { topo, pit } => {
            let (a, t) = topo.as_ref().and_then(|a| Some((a, src.z(a, true)?))).ok_or("Pilih topografi dulu (permukaan atas untuk semua pit).")?;
            if pit.is_empty() {
                return Err("Centang minimal satu desain pit.".into());
            }
            let baris = pit.iter().map(|k| Ok((src.label(k), sekali(&polos, &t, &src.z(k, false).ok_or_else(|| format!("Desain pit tidak terbaca: {}", src.label(k)))?)?))).collect::<Result<_, String>>()?;
            Ok(HasilPit { topo: Some(src.nama(a)), antara: Default::default(), baris })
        }
        Progres::Topo { atas, bawah, semua } => {
            let ((a, t), (b, w)) = atas.as_ref().and_then(|a| Some((a, src.z(a, true)?))).zip(bawah.as_ref().and_then(|b| Some((b, src.z(b, false)?)))).ok_or("Pilih topografi atas (lama) dan bawah (baru).")?;
            if a == b {
                return Err("Topografi atas dan bawah sama: tidak ada material di antaranya.".into());
            }
            let mut q = polos;
            if *semua {
                q.atribut = m.num.keys().filter(|n| !bukan_kadar(n)).take(14).cloned().collect();
            }
            let r = sekali(&q, &t, &w)?;
            Ok(HasilPit { topo: None, antara: [src.nama(a), src.nama(b)], baris: vec![(format!("{} → {}", src.label(a), src.label(b)), r)] })
        }
    }
}
impl HasilPit {
    fn r0(&self) -> &Hasil {
        &self.baris[0].1
    }
    pub fn total(&self, r: &Hasil, ci: usize) -> Isi {
        let mut t = r.baris.get(ci).or(r.baris.first()).map(total).unwrap_or_default();
        t.s.resize(r.atribut.len(), [0.0; 2]);
        t
    }
    pub fn keterangan(&self) -> String {
        match &self.topo {
            Some(t) => format!("Topografi: {t}"),
            None => format!("Atas: {} · bawah: {}", self.antara[0], self.antara[1]),
        }
    }
    /// Satu baris per pit, disusul tambahannya terhadap pit sebelumnya.
    pub fn tabel(&self, ci: usize) -> Tabel {
        let r = self.r0();
        let mut isi = vec![];
        let mut lalu: Option<Isi> = None;
        for (n, h) in &self.baris {
            let t = self.total(h, ci);
            isi.push((Gaya::Biasa, [n.clone(), id(t.n as f64, 0), id(t.vol, 0), id(t.ton, 0)].into_iter().chain(h.kadar_logam(&t)).collect()));
            if let Some(p) = lalu {
                let dt = t.ton - p.ton;
                let k = (0..r.atribut.len()).flat_map(|k| {
                    let u = r.satuan[k].as_str();
                    let d = logam(t.ton, t.kadar(k), u) - logam(p.ton, p.kadar(k), u);
                    let g = if dt > 0.0 { match u { "%" => d * 100.0 / dt, _ => d / dt } } else { f64::NAN };
                    [id(g, 3), id(d, if u == "%" { 1 } else { 0 })]
                });
                isi.push((Gaya::Samar, ["↳ tambahan".to_string(), id((t.n - p.n) as f64, 0), id(t.vol - p.vol, 0), id(dt, 0)].into_iter().chain(k).collect()));
            }
            lalu = Some(t);
        }
        Tabel { kepala: r.kepala(&[if self.topo.is_some() { "Desain pit" } else { "Periode" }, "Blok", "Volume (m³)", "Tonase (t)"], true), isi }
    }
    /// Rincian per RL / kategori; hanya untuk topo-ke-topo
    pub fn tabel_grup(&self, ci: usize) -> Option<Tabel> {
        let r = self.r0();
        let l = r.grup_urut(ci);
        if self.topo.is_some() || r.grup == Kelompok::Tanpa || l.is_empty() {
            return None;
        }
        let isi = l.into_iter().map(|(k, i)| (Gaya::Biasa, [r.nama_grup(k), id(i.n as f64, 0), id(i.ton, 0)].into_iter().chain((0..r.atribut.len()).map(|k| id(i.kadar(k), 3))).collect())).collect();
        Some(Tabel { kepala: r.kepala(&[if r.grup == Kelompok::Bench { "RL" } else { "Kategori" }, "Blok", "Tonase (t)"], false), isi })
    }
    pub fn csv(&self, ci: usize, jam: &str, tgl: &str) -> (String, String) {
        let r = self.r0();
        let judul = match &self.topo {
            Some(t) => format!("per desain pit (topografi sama: {t})"),
            None => format!("progres topo-ke-topo ({} → {})", self.antara[0], self.antara[1]),
        };
        let mut l = vec![
            format!("# Reporting {judul}"),
            format!("# Block model: {}", r.bm),
            format!("# Cut-off: >= {}", js::angka(r.cut[ci.min(r.cut.len() - 1)])),
            format!("# Batasan lain: {} · {}", if r.label.is_empty() { "-" } else { &r.label }, r.sg),
            format!("# Tanggal: {jam}"),
        ];
        r.baris_cara(&mut l, 4);
        l.push(["TARGET", "BLOK", "VOLUME_M3", "TONASE_T"].map(String::from).into_iter().chain(r.kepala_kadar()).chain(r.kepala_logam()).collect::<Vec<_>>().join(","));
        for (n, h) in &self.baris {
            let t = self.total(h, ci);
            l.push([format!("\"{n}\""), t.n.to_string(), js::to_fixed(t.vol, 1), js::to_fixed(t.ton, 1)].into_iter().chain(h.csv_kadar(&t)).collect::<Vec<_>>().join(","));
        }
        if self.topo.is_none() {
            l.extend([String::new(), format!("# Rincian per {}", match r.grup { Kelompok::Bench => "RL", Kelompok::Kategori => "kategori", _ => "grup" })]);
            l.push(["GRUP", "BLOK", "TONASE_T"].map(String::from).into_iter().chain(r.atribut.clone()).collect::<Vec<_>>().join(","));
            for (k, i) in r.grup_urut(ci) {
                let n = match k {
                    Grup::Bench(b) => format!("RL {} - {}", js::to_fixed((*b as f64 + 1.0) * r.tinggi, 1), js::to_fixed(*b as f64 * r.tinggi, 1)),
                    _ => r.nama_grup(k),
                };
                l.push([format!("\"{n}\""), i.n.to_string(), js::to_fixed(i.ton, 1)].into_iter().chain((0..r.atribut.len()).map(|k| Some(i.kadar(k)).filter(|g| g.is_finite()).map_or(String::new(), |g| js::to_fixed(g, 4)))).collect::<Vec<_>>().join(","));
            }
        }
        (format!("{}{tgl}.csv", if self.topo.is_some() { "Reporting_per_pit_" } else { "Reporting_progres_topo_" }), l.join("\r\n") + "\r\n")
    }
}

#[cfg(test)]
mod uji {
    #[test]
    fn batas_cutoff() {
        for (t, h) in [("0; 0,5; 1", "0, 0.5, 1"), ("0, 0.3, 1", "0, 0.3, 1"), ("2;0.5", "0.5, 2"), ("0,5", "0.5"), ("0,1,2", "0, 1, 2"), ("", "0")] {
            assert_eq!(super::cutoff_ketikan(t), h);
        }
    }
}
