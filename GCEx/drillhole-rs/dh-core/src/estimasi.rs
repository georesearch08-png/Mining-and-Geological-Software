//! Model Estimation: kadar block model per domain di dalam solidnya, validasi, dan skenario parameter.
//! Port bagian `ME`, `SUMBER`, dan `SK` versi HTML. Block model asli tidak pernah diubah; hasilnya disimpan di `work.md.me` seperti HTML.
use crate::bor::Bor;
use crate::domain::{Domain, Gm};
use crate::geostat::{Analisis, bulat, fx, satuan, silang};
use crate::jejak::P3;
use crate::js::{self, angka, r_fixed, to_fixed};
use crate::json;
use crate::krige::{Elips, Hasil, Maju, PASS_BAWAAN, Pass, Sampel, diskret, kov_blok, krige, paralel, selisih};
use crate::model::{KOSONG, Kategori, Kisi, Model, Rotasi, baca_ta, ta};
use crate::sayatan::kali;
use crate::solid::{Dalam, Kerangka, Muka, Solid, Topo, kerangka_mesh};
use crate::waktu;
use indexmap::IndexMap;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// FNV-1a 32 bit per satuan UTF-16 (`imHash`).
pub fn hash(s: &str) -> String {
    let (h, n) = s.encode_utf16().fold((2166136261u32, 0), |(h, n), c| ((h ^ c as u32).wrapping_mul(16777619), n + 1));
    format!("{h:x}_{n}")
}
/// Angka JSON, atau teks berisi angka seperti di HTML.
fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().map(js::number)).unwrap_or(f64::NAN)
}
fn positif(v: f64) -> Option<f64> {
    Some(v).filter(|v| *v > 0.0)
}
type Kunci = [i64; 3];
fn kunci(p: P3) -> Kunci {
    p.map(|v| bulat(v * 100.0) as i64)
}
pub fn kini(jam: i64) -> String {
    waktu::iso(jam)[..16].replace('T', " ")
}

/// Parameter estimasi satu domain (`d.est`), siap dihitung. Yang tersimpan tetap JSON-nya.
#[derive(Debug, Clone)]
pub struct Par {
    pub el: String,
    /// panjang komposit; 0 = sampel asli
    pub l: f64,
    /// top-cut; 0 = tanpa
    pub tc: f64,
    pub nd: [usize; 3],
    pub m: Elips,
    pub pass: Vec<Pass>,
    /// hanya sampel domain sendiri; bawaannya semua sampel seperti Surpac
    pub hard: bool,
    /// sumbu elipsoid mengikuti bidang vein setempat
    pub ikut_vein: bool,
    /// jarak pengaruh terjauh, dan awalan Hole ID yang dibatasi (kosong = semua)
    pub batas: Option<(f64, Vec<String>)>,
}
impl Par {
    pub fn dari(e: &Value) -> Option<Par> {
        let m = &e["m"];
        let l = |v: &Value| -> Vec<f64> { v.as_array().into_iter().flatten().map(num).collect() };
        let v = |k: &str| <P3>::try_from(l(&m[k])).ok();
        let (cs, a, b, c) = (l(&m["cs"]), l(&m["A"]), l(&m["B"]), l(&m["Cn"]));
        if cs.is_empty() || [&a, &b, &c].iter().any(|x| x.len() != cs.len()) {
            return None;
        }
        let mut el = Elips::baru([v("vM")?, v("vS")?, v("vN")?], num(&m["c0"]), cs, a, b, c);
        if let Ok(r) = <P3>::try_from(l(&e["sr"]))
            && r.iter().all(|r| *r > 0.0)
        {
            el.r = r;
        }
        let bil = |v: &Value| num(v).max(0.0) as usize;
        let pass: Vec<Pass> = e["P"].as_array().into_iter().flatten().map(|p| Pass { faktor: num(&p["mult"]), min: bil(&p["min"]), maks: bil(&p["max"]), mph: bil(&p["mph"]) }).collect();
        let awalan = e["lim"]["pre"].as_str().unwrap_or("").split([',', ';', ' ', '\t', '\n']).map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).collect();
        (!pass.is_empty()).then(|| Par {
            el: e["el"].as_str().unwrap_or("").into(), l: num(&e["L"]).max(0.0), tc: num(&e["tc"]).max(0.0),
            nd: <[f64; 3]>::try_from(l(&e["nd"])).map_or([3, 3, 2], |n| n.map(|n| n.max(1.0) as usize)), m: el, pass, hard: e["hard"] == true, ikut_vein: e["va"] == "vein",
            batas: positif(num(&e["lim"]["d"])).map(|d| (d, awalan)),
        })
    }
    /// `meParOf`
    pub fn domain(d: &Domain) -> Option<Par> {
        Par::dari(d.lain("est"))
    }
}
/// `meFromGs`: variogram, pencarian, top-cut, dan panjang komposit dari Geostatistik menjadi parameter domain.
pub fn dari_analisis(a: &Analisis, pass: &[Pass], nd: [usize; 3], lama: &Value, jam: i64) -> Option<Value> {
    let (m, i) = (a.elips()?, a.isi.as_ref()?);
    let l = js::larik;
    let pass = if pass.is_empty() { &PASS_BAWAAN[..] } else { pass };
    let p: Vec<Value> = pass.iter().map(|p| json!({"mult": js::nilai(p.faktor), "min": p.min, "max": p.maks, "mph": p.mph})).collect();
    let mut o = json!({
        "el": a.el, "L": js::nilai(a.l), "tc": js::nilai(a.tc.unwrap_or(0.0)), "nd": nd,
        "m": {"vM": l(&m.v[0]), "vS": l(&m.v[1]), "vN": l(&m.v[2]), "c0": js::nilai(m.c0), "cs": l(&m.cs), "A": l(&m.a), "B": l(&m.b), "Cn": l(&m.c)},
        "P": p, "tr": i.p.trans.kode(), "src": a.label, "date": kini(jam), "n": i.st.n,
    });
    if !lama["va"].is_null() {
        o["va"] = lama["va"].clone();
    }
    Some(o)
}
/// Satu isian parameter diubah dari panel; `jalur` gaya JSON pointer. `Null` = hapus.
pub fn ubah(d: &mut Domain, jalur: &str, v: Value) {
    let mut e = d.lain("est").clone();
    if !e.is_object() {
        return;
    }
    let (induk, k) = jalur.rsplit_once('/').unwrap_or(("", jalur));
    let Some(t) = e.pointer_mut(induk) else { return };
    match (t, k.parse::<usize>()) {
        (Value::Array(a), Ok(i)) if i < a.len() => a[i] = v,
        (Value::Object(o), _) if v.is_null() => drop(o.shift_remove(k)),
        (Value::Object(o), _) => drop(o.insert(k.into(), v)),
        _ => return,
    }
    let s = e["src"].as_str().unwrap_or("").to_string();
    if !s.ends_with("(diedit)") {
        e["src"] = format!("{s} (diedit)").into();
    }
    d.atur_lain("est", e);
}
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Salin {
    pub variogram: bool,
    pub orientasi: bool,
    pub pencarian: bool,
    pub topcut: bool,
    pub batas: bool,
}
/// `JLR.salinPar`: sebagian parameter domain lain. Hasil: bagian yang disalin.
pub fn salin(gm: &mut Gm, ke: &str, dari: &str, o: Salin, jam: i64) -> Option<String> {
    let s = gm.cari(dari).filter(|_| ke != dari)?;
    let (sp, nama) = (s.lain("est").clone(), s.nama.clone());
    Par::dari(&sp)?;
    let t = gm.cari_mut(ke)?;
    let mut e = t.lain("est").clone();
    let mut isi = vec![];
    if Par::dari(&e).is_none() {
        e = sp.clone();
        isi.push("semua");
    } else {
        let mut set = |on: bool, nama: &'static str, model: &[&str], lain: &[&str]| {
            if !on {
                return;
            }
            model.iter().for_each(|k| e["m"][*k] = sp["m"][*k].clone());
            for k in lain {
                match sp.get(*k) {
                    Some(v) => e[*k] = v.clone(),
                    None => drop(e.as_object_mut().unwrap().shift_remove(*k)),
                }
            }
            isi.push(nama);
        };
        set(o.variogram, "variogram", &["c0", "cs", "A", "B", "Cn"], &["tr"]);
        set(o.orientasi, "orientasi", &["vM", "vS", "vN"], &[]);
        set(o.pencarian, "pencarian", &[], &["P", "nd", "sr", "lim"]);
        set(o.topcut, "top-cut", &[], &["tc", "exTc"]);
        set(o.batas, "batas sampel", &[], &["hard"]);
    }
    if isi.is_empty() {
        return None;
    }
    e["src"] = format!("{} (disalin dari {nama})", tanpa(sp["src"].as_str().unwrap_or(""), " (disalin dari ")).into();
    e["date"] = kini(jam).into();
    t.atur_lain("est", e);
    Some(isi.join(", "))
}
/// Buang semua potongan ` (awalan …)` dari teks sumber.
fn tanpa(s: &str, awal: &str) -> String {
    let mut o = s.to_string();
    while let Some(i) = o.find(awal) {
        let Some(j) = o[i..].find(')') else { break };
        o.replace_range(i..=i + j, "");
    }
    o
}

/// Hasil satu blok (`MEF`).
#[derive(Debug, Clone, PartialEq)]
pub struct Baris {
    pub p: P3,
    pub s: P3,
    pub dom: String,
    pub est: f64,
    /// 0 = tanpa sampel cukup
    pub pass: i32,
    pub sor: f64,
    pub ke: f64,
    pub kv: f64,
    pub ns: i32,
    pub nh: i32,
    pub dmin: f64,
    pub spasi: f64,
    /// 1 = blok yang sudah ada, 2 = blok tambahan
    pub jenis: i32,
    pub tanggal: i32,
    pub run: i32,
    pub idw: f64,
    /// unsur tambahan, urut `Toko::ex_b`
    pub ex: Vec<f64>,
}
/// Komposit terakhir satu lubang: hash isinya dan letaknya.
type Jejak = (String, Vec<P3>);
/// Hasil estimasi yang tersimpan di proyek (`ME.store`).
#[derive(Debug, Clone)]
pub struct Toko {
    pub ver: i64,
    pub el: String,
    /// atribut kadar asli di block model
    pub gc: String,
    pub sg: f64,
    pub run: Vec<Value>,
    pub sig: IndexMap<String, IndexMap<String, Jejak>>,
    pub par: IndexMap<String, String>,
    pub dn: IndexMap<String, String>,
    pub b: Vec<Baris>,
    pub ex_b: Vec<String>,
    /// unsur tambahan dan top-cut globalnya
    pub ex: IndexMap<String, f64>,
    pub ex_kunci: String,
    lain: Map<String, Value>,
}
impl Default for Toko {
    fn default() -> Toko {
        Toko { ver: waktu::sekarang(), el: String::new(), gc: String::new(), sg: 2.6, run: vec![], sig: Default::default(), par: Default::default(), dn: Default::default(), b: vec![], ex_b: vec![], ex: Default::default(), ex_kunci: "[]".into(), lain: Map::new() }
    }
}
macro_rules! larik_ta {
    ($nama:literal, $t:ty, $i:expr) => {
        ta($nama, &$i.flat_map(|v| (v as $t).to_le_bytes()).collect::<Vec<u8>>())
    };
}
impl Toko {
    /// `meLoad`; `None` = belum pernah diestimasi.
    pub fn baca(v: &Value) -> Result<Option<Toko>, String> {
        let b = &v["B"];
        if !b.is_object() {
            return Ok(None);
        }
        let dom: Vec<&str> = b["dom"].as_array().into_iter().flatten().map(|d| d.as_str().unwrap_or("")).collect();
        let n = dom.len();
        let kol = |v: &Value, k: &str, bawaan: f64| -> Result<Vec<f64>, String> {
            if v.is_null() {
                return Ok(vec![bawaan; n]);
            }
            baca_ta(v).ok().filter(|l| l.len() == n).ok_or(format!("Hasil estimasi di proyek tidak lengkap (kolom {k})."))
        };
        let k = |n: &str| kol(&b[n], n, if ["idw", "dmin", "spasi"].contains(&n) { -99.0 } else { 0.0 });
        let [x, y, z, sx, sy, sz, est, pass, sor, ke, kv, ns, nh, dmin, spasi, jenis, tanggal, run, idw] =
            [k("x")?, k("y")?, k("z")?, k("sx")?, k("sy")?, k("sz")?, k("est")?, k("pass")?, k("sor")?, k("ke")?, k("kv")?, k("ns")?, k("nh")?, k("dmin")?, k("spasi")?, k("type")?, k("date")?, k("run")?, k("idw")?];
        let ex: Vec<(String, Vec<f64>)> = b["ex"].as_object().into_iter().flatten().map(|(e, v)| Ok((e.clone(), kol(v, e, -99.0)?))).collect::<Result<_, String>>()?;
        let baris = (0..n).map(|i| Baris {
            p: [x[i], y[i], z[i]], s: [sx[i], sy[i], sz[i]], dom: dom[i].into(), est: est[i], pass: pass[i] as i32, sor: sor[i], ke: ke[i], kv: kv[i], ns: ns[i] as i32, nh: nh[i] as i32,
            dmin: dmin[i], spasi: spasi[i], jenis: jenis[i] as i32, tanggal: tanggal[i] as i32, run: run[i] as i32, idw: idw[i], ex: ex.iter().map(|e| e.1[i]).collect(),
        }).collect();
        let teks = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let peta = |k: &str| v[k].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect();
        let sig = v["sig"].as_object().into_iter().flatten().map(|(d, s)| {
            let l = s.as_object().into_iter().flatten().map(|(h, j)| (h.clone(), (j["h"].as_str().unwrap_or("").to_string(), j["p"].as_array().into_iter().flatten().map(|p| [0, 1, 2].map(|i| num(&p[i]))).collect())));
            (d.clone(), l.collect())
        }).collect();
        let mut lain = v.as_object().unwrap().clone();
        for k in ["v", "ver", "el", "gc", "sg", "runs", "sig", "par", "dn", "B", "ex", "exKey"] {
            lain.shift_remove(k);
        }
        Ok(Some(Toko {
            ver: num(&v["ver"]) as i64, el: teks("el"), gc: teks("gc"), sg: positif(num(&v["sg"])).unwrap_or(2.6), run: v["runs"].as_array().cloned().unwrap_or_default(), sig, par: peta("par"), dn: peta("dn"), b: baris,
            ex_b: ex.into_iter().map(|e| e.0).collect(), ex: v["ex"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), positif(num(v)).unwrap_or(0.0))).collect(), ex_kunci: v["exKey"].as_str().unwrap_or("[]").into(), lain,
        }))
    }
    /// `mePack`
    pub fn tulis(&self) -> Value {
        let b = &self.b;
        let mut o = json!({
            "v": 1, "ver": self.ver, "el": self.el, "gc": self.gc, "sg": js::nilai(self.sg), "runs": self.run,
            "sig": self.sig.iter().map(|(d, s)| (d.clone(), s.iter().map(|(h, j)| (h.clone(), json!({"h": j.0, "p": j.1.iter().map(|p| js::larik(p)).collect::<Vec<_>>()}))).collect::<Map<_, _>>().into())).collect::<Map<String, Value>>(),
            "par": self.par, "dn": self.dn,
            "B": {
                "x": larik_ta!("Float64Array", f64, b.iter().map(|b| b.p[0])), "y": larik_ta!("Float64Array", f64, b.iter().map(|b| b.p[1])), "z": larik_ta!("Float64Array", f64, b.iter().map(|b| b.p[2])),
                "sx": larik_ta!("Float32Array", f32, b.iter().map(|b| b.s[0])), "sy": larik_ta!("Float32Array", f32, b.iter().map(|b| b.s[1])), "sz": larik_ta!("Float32Array", f32, b.iter().map(|b| b.s[2])),
                "dom": b.iter().map(|b| b.dom.as_str()).collect::<Vec<_>>(), "est": larik_ta!("Float64Array", f64, b.iter().map(|b| b.est)), "pass": larik_ta!("Int32Array", i32, b.iter().map(|b| b.pass)),
                "sor": larik_ta!("Float32Array", f32, b.iter().map(|b| b.sor)), "ke": larik_ta!("Float32Array", f32, b.iter().map(|b| b.ke)), "kv": larik_ta!("Float32Array", f32, b.iter().map(|b| b.kv)),
                "ns": larik_ta!("Int32Array", i32, b.iter().map(|b| b.ns)), "nh": larik_ta!("Int32Array", i32, b.iter().map(|b| b.nh)), "dmin": larik_ta!("Float32Array", f32, b.iter().map(|b| b.dmin)),
                "spasi": larik_ta!("Float32Array", f32, b.iter().map(|b| b.spasi)), "type": larik_ta!("Int32Array", i32, b.iter().map(|b| b.jenis)), "date": larik_ta!("Int32Array", i32, b.iter().map(|b| b.tanggal)),
                "run": larik_ta!("Int32Array", i32, b.iter().map(|b| b.run)), "idw": larik_ta!("Float64Array", f64, b.iter().map(|b| b.idw)),
                "ex": self.ex_b.iter().enumerate().map(|(i, e)| (e.clone(), larik_ta!("Float64Array", f64, b.iter().map(|b| b.ex[i])))).collect::<Map<String, Value>>(),
            },
            "ex": self.ex.iter().map(|(e, t)| (e.clone(), js::nilai(*t))).collect::<Map<String, Value>>(), "exKey": self.ex_kunci,
        });
        self.lain.iter().for_each(|(k, v)| o[k] = v.clone());
        o
    }
    fn nama_atribut(&self) -> (String, [&'static str; 12]) {
        let e = if self.el.is_empty() { "au".into() } else { self.el.to_lowercase() };
        (e, ["domain_est", "est_pass", "est_sor", "est_ke", "est_kv", "est_nsamp", "est_nhole", "est_dmin", "est_spasi", "est_type", "est_date", "est_run"])
    }
    /// Atribut kadar akhir: estimasi bila ada, selain itu kadar asli.
    pub fn final_(&self) -> String {
        format!("{}_final", self.nama_atribut().0)
    }
    pub fn est(&self) -> String {
        format!("{}_est", self.nama_atribut().0)
    }
    /// `meReset`: hapus semua hasil satu domain.
    pub fn hapus(&mut self, dom: &str) {
        self.b.retain(|b| b.dom != dom);
        self.sig.shift_remove(dom);
        self.par.shift_remove(dom);
        self.ver = waktu::sekarang();
    }
    /// Run terakhir satu domain.
    pub fn terakhir(&self, dom: &str) -> Option<&Value> {
        self.run.iter().rev().find(|r| r["domId"] == dom)
    }
}

/// `meGcAttr`: atribut kadar asli untuk unsur utama.
pub fn atribut_asal(m: &Model, t: Option<&Toko>) -> Option<String> {
    let (gc, el) = t.map_or(("", "au".into()), |t| (t.gc.as_str(), if t.el.is_empty() { "au".into() } else { t.el.to_lowercase() }));
    if m.num.contains_key(gc) {
        return Some(gc.into());
    }
    let (milik, awal) = ([format!("{el}_est"), format!("{el}_final")], el.chars().take(2).collect::<String>());
    m.num.keys().find(|k| !milik.contains(k) && k.to_lowercase().starts_with(&awal)).cloned()
}
/// `meGcFor`: kolom kadar asli untuk unsur tambahan.
pub fn atribut_unsur(m: &Model, e: &str) -> Option<String> {
    let l = e.to_lowercase();
    m.num.keys().find(|k| {
        let k = k.to_lowercase();
        !k.starts_with("est_") && !k.ends_with("_est") && !k.ends_with("_final") && k.strip_prefix(&l).is_some_and(|s| !s.starts_with(|c: char| c.is_ascii_lowercase()))
    }).cloned()
}
/// Block model dengan hasil estimasi terpasang.
#[derive(Debug, Clone)]
pub struct Terpasang {
    pub m: Arc<Model>,
    /// jumlah blok asli; sesudahnya blok tambahan
    pub n_dasar: usize,
    /// atribut kadar asli, bila ada
    pub asal: Option<String>,
    /// nomor blok tiap baris hasil; `None` = blok itu tidak ada di block model ini
    pub letak: Vec<Option<usize>>,
}
/// `meApply`
pub fn pasang(dasar: &Model, t: &Toko, gm: &Gm) -> Terpasang {
    let asal = atribut_asal(dasar, Some(t));
    let mut m = dasar.clone();
    let tambah: Vec<&Baris> = t.b.iter().filter(|b| b.jenis == 2).collect();
    let (n0, n) = (dasar.n, dasar.n + tambah.len());
    m.n = n;
    for b in &tambah {
        m.x.push(b.p[0]);
        m.y.push(b.p[1]);
        m.z.push(b.p[2]);
        m.sx.push(b.s[0] as f32);
        m.sy.push(b.s[1] as f32);
        m.sz.push(b.s[2] as f32);
        (0..3).for_each(|k| { m.ext[2 * k] = m.ext[2 * k].min(b.p[k]); m.ext[2 * k + 1] = m.ext[2 * k + 1].max(b.p[k]); });
    }
    if !tambah.is_empty() {
        for (k, v) in &mut m.num {
            let st = dasar.mdl["st"].as_array().into_iter().flatten().find(|a| a["name"] == k.as_str());
            v.resize(n, st.map_or(f64::NAN, |a| num(&a["def"])) as f32);
        }
        m.kat.values_mut().for_each(|k| k.kode.resize(n, KOSONG));
        m.ukuran += &format!(" + {} blok tambahan", tambah.len());
    }
    if t.b.is_empty() {
        return Terpasang { m: Arc::new(m), n_dasar: n0, asal, letak: vec![] };
    }
    let peta: HashMap<Kunci, usize> = (0..n0).map(|i| (kunci([dasar.x[i], dasar.y[i], dasar.z[i]]), i)).collect();
    let mut ke = n0;
    let letak: Vec<Option<usize>> = t.b.iter().map(|b| if b.jenis == 2 { ke += 1; Some(ke - 1) } else { peta.get(&kunci(b.p)).copied() }).collect();
    let isi: Vec<(usize, &Baris)> = letak.iter().zip(&t.b).filter_map(|(i, b)| Some((((*i)?), b))).collect();
    let (el, [dom, pass, sor, kef, kv, ns, nh, dmin, spasi, jenis, tgl, run]) = t.nama_atribut();
    let kolom = |awal: Vec<f32>, semua: bool, f: &dyn Fn(&Baris) -> f64| {
        let mut v = awal;
        isi.iter().filter(|x| semua || x.1.pass > 0).for_each(|(i, b)| v[*i] = f(b) as f32);
        v
    };
    let kosong = || vec![-99f32; n];
    let akhir = |a: Option<String>| a.and_then(|a| m.num.get(&a).cloned()).unwrap_or_else(kosong);
    let mut o: Vec<(String, Vec<f32>)> = vec![
        (format!("{el}_est"), kolom(kosong(), false, &|b| b.est)), (format!("{el}_id2"), kolom(kosong(), false, &|b| b.idw)), (format!("{el}_final"), kolom(akhir(asal.clone()), false, &|b| b.est)),
        (pass.into(), kolom(vec![0.0; n], true, &|b| b.pass as f64)), (sor.into(), kolom(kosong(), false, &|b| b.sor)), (kef.into(), kolom(kosong(), false, &|b| b.ke)), (kv.into(), kolom(kosong(), false, &|b| b.kv)),
        (ns.into(), kolom(vec![0.0; n], true, &|b| b.ns as f64)), (nh.into(), kolom(vec![0.0; n], true, &|b| b.nh as f64)), (dmin.into(), kolom(kosong(), true, &|b| b.dmin)), (spasi.into(), kolom(kosong(), true, &|b| b.spasi)),
        (jenis.into(), kolom(vec![0.0; n], true, &|b| b.jenis as f64)), (tgl.into(), kolom(vec![0.0; n], true, &|b| b.tanggal as f64)), (run.into(), kolom(vec![0.0; n], true, &|b| b.run as f64)),
    ];
    for (i, e) in t.ex_b.iter().enumerate().filter(|(_, e)| **e != t.el && t.ex.contains_key(*e)) {
        let ada = |v: f64, lain: f64| if v > -90.0 { v } else { lain };
        let asal = akhir(atribut_unsur(dasar, e));
        let mut f = asal.clone();
        isi.iter().filter(|x| x.1.pass > 0).for_each(|(q, b)| f[*q] = ada(b.ex[i], asal[*q] as f64) as f32);
        o.push((format!("{}_est", e.to_lowercase()), kolom(kosong(), false, &|b| b.ex[i])));
        o.push((format!("{}_final", e.to_lowercase()), f));
    }
    m.num.extend(o);
    let mut k = Kategori { kode: vec![KOSONG; n], kamus: vec![], jumlah: vec![] };
    for (i, b) in &isi {
        let nama = t.dn.get(&b.dom).cloned().or_else(|| gm.cari(&b.dom).map(|d| d.nama.clone())).unwrap_or_else(|| b.dom.clone());
        let q = k.kamus.iter().position(|x| *x == nama).unwrap_or_else(|| { k.kamus.push(nama); k.kamus.len() - 1 });
        k.kode[*i] = q as u16;
    }
    k.jumlah = (0..k.kamus.len()).map(|q| k.kode.iter().filter(|c| **c as usize == q).count()).collect();
    m.kat.insert(dom.into(), k);
    Terpasang { m: Arc::new(m), n_dasar: n0, asal, letak }
}
/// Kebalikan `pasang` untuk block model dari proyek HTML, yang tersimpan beserta hasilnya.
pub fn lepas(m: &mut Model, t: &Toko) {
    let (el, milik) = t.nama_atribut();
    if let Some(j) = m.num.get("est_type") {
        let n = j.iter().position(|j| *j == 2.0).unwrap_or(m.n);
        if j[n..].iter().all(|j| *j == 2.0) && n < m.n {
            m.n = n;
            [&mut m.x, &mut m.y, &mut m.z].into_iter().for_each(|v| v.truncate(n));
            [&mut m.sx, &mut m.sy, &mut m.sz].into_iter().for_each(|v| v.truncate(n));
            m.num.values_mut().for_each(|v| v.truncate(n));
            m.kat.values_mut().for_each(|k| k.kode.truncate(n));
            m.hitung_batas();
        }
    }
    let ex: Vec<String> = t.ex_b.iter().map(|e| e.to_lowercase()).chain([el]).flat_map(|e| ["est", "id2", "final"].map(|a| format!("{e}_{a}"))).collect();
    m.num.retain(|k, _| !milik.contains(&k.as_str()) && !ex.contains(k));
    m.kat.retain(|k, _| k != milik[0]);
    if let Some((a, _)) = m.ukuran.split_once(" + ").filter(|(_, b)| b.ends_with("blok tambahan")) {
        m.ukuran = a.into();
    }
}

#[derive(Debug, Clone)]
pub struct Komp {
    pub lubang: usize,
    pub dari: f64,
    pub ke: f64,
    pub p: P3,
    pub v: f64,
    /// setelah top-cut
    pub vc: f64,
    pub ex: Vec<f64>,
    ex_teks: String,
    dibatasi: bool,
}
/// Unsur tambahan untuk satu domain: nomor unsur, nama, top-cut (`meExList`).
fn unsur_lain(b: &Bor, el: &str, global: &IndexMap<String, f64>, est: &Value) -> Vec<(usize, String, f64)> {
    let mut l: Vec<(usize, String, f64)> = global.iter().filter(|(e, _)| *e != el).filter_map(|(e, t)| {
        let sendiri = &est["exTc"][e];
        let t = if sendiri.is_null() || sendiri == "" { *t } else { num(sendiri) };
        Some((b.unsur.iter().position(|u| u == e)?, e.clone(), if t.is_nan() { 0.0 } else { t }))
    }).collect();
    l.sort_by(|a, b| a.1.encode_utf16().cmp(b.1.encode_utf16()));
    l
}
fn kunci_ex(b: &Bor, el: &str, global: &IndexMap<String, f64>) -> String {
    json::tulis(&unsur_lain(b, el, global, &Value::Null).iter().map(|(_, e, t)| json!({"e": e, "tc": js::nilai(*t)})).collect())
}
/// `meRuns`: rentang domain per lubang; domain mandiri membawa cabangnya.
fn rentang(b: &Bor, gm: &Gm, d: &Domain) -> Vec<(usize, Vec<[f64; 2]>)> {
    let g = if gm.induk(d).is_some() { vec![d.id.clone()] } else { gm.grup(&d.id) };
    let no: HashMap<&str, usize> = b.lubang.iter().enumerate().map(|(i, l)| (l.id.as_str(), i)).collect();
    gm.flag.iter().filter_map(|(h, l)| {
        let i = *no.get(h.as_str())?;
        let mut r: Vec<[f64; 2]> = l.iter().filter(|f| g.contains(&f.2)).map(|f| [f.0, f.1.min(b.lubang[i].dasar)]).filter(|r| r[1] > r[0]).collect();
        r.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut m: Vec<[f64; 2]> = vec![];
        for r in r {
            match m.last_mut() {
                Some(l) if r[0] <= l[1] + 1e-6 => l[1] = l[1].max(r[1]),
                _ => m.push(r),
            }
        }
        (!m.is_empty()).then_some((i, m))
    }).collect()
}
/// `meComps`; `semua` = seluruh panjang tiap lubang (soft boundary).
pub fn komposit(b: &Bor, gm: &Gm, d: &Domain, p: &Par, semua: bool, ex: &[(usize, String, f64)]) -> Result<Vec<Komp>, String> {
    let ei = b.unsur.iter().position(|u| *u == p.el).ok_or(format!("Unsur {} tidak ada di data bor.", p.el))?;
    let r = if semua { b.lubang.iter().enumerate().filter(|(_, l)| l.dasar > 0.0).map(|(i, l)| (i, vec![[0.0, l.dasar]])).collect() } else { rentang(b, gm, d) };
    let mut o = vec![];
    for (i, r) in r {
        let l = &b.lubang[i];
        let ambil = |e: usize| { let mut a: Vec<[f64; 3]> = l.assay.iter().filter(|a| !a.kadar[e].is_nan() && a.ke > a.dari).map(|a| [a.dari, a.ke, a.kadar[e]]).collect(); a.sort_by(|a, b| a[0].total_cmp(&b[0])); a };
        let a = ambil(ei);
        let lain: Vec<Vec<[f64; 3]>> = ex.iter().map(|e| ambil(e.0)).collect();
        let rata = |a: &[[f64; 3]], f: f64, t: f64| {
            let (mut sl, mut sv) = (0.0, 0.0);
            for a in a.iter().take_while(|a| a[0] < t) {
                let o = t.min(a[1]) - f.max(a[0]);
                if o > 0.0 {
                    sl += o;
                    sv += o * a[2];
                }
            }
            (sl, sv)
        };
        for [f0, t0] in r {
            let mut potong: Vec<[f64; 2]> = vec![];
            if p.l > 0.0 {
                let n = bulat((t0 - f0) / p.l).max(1.0);
                potong.extend((0..n as usize).map(|k| [f0 + (t0 - f0) * k as f64 / n, f0 + (t0 - f0) * (k + 1) as f64 / n]));
            } else {
                potong.extend(a.iter().map(|a| [a[0].max(f0), a[1].min(t0)]).filter(|r| r[1] > r[0]));
            }
            for [f, t] in potong {
                let (sl, sv) = rata(&a, f, t);
                if sl < 0.5 * (t - f) - 1e-9 {
                    continue;
                }
                let v = sv / sl;
                let mut k = Komp { lubang: i, dari: f, ke: t, p: l.titik((f + t) / 2.0), v, vc: if p.tc > 0.0 { v.min(p.tc) } else { v }, ex: vec![], ex_teks: String::new(), dibatasi: false };
                for (q, a) in ex.iter().zip(&lain) {
                    let (sl, sv) = rata(a, f, t);
                    let v = if sl >= 0.5 * (t - f) - 1e-9 { sv / sl } else { f64::NAN };
                    k.ex.push(if q.2 > 0.0 && !v.is_nan() { v.min(q.2) } else { v });
                    k.ex_teks += &format!("{}{};", q.1, if v.is_nan() { "x".into() } else { to_fixed(v, 4) });
                }
                if let Some((_, awalan)) = &p.batas {
                    let id = l.id.to_uppercase();
                    k.dibatasi = awalan.is_empty() || awalan.iter().any(|a| id.starts_with(a));
                }
                o.push(k);
            }
        }
    }
    Ok(o)
}
/// `meSigs`
fn jejak(b: &Bor, c: &[Komp]) -> IndexMap<String, Jejak> {
    let mut o: IndexMap<String, Jejak> = IndexMap::new();
    for c in c {
        let e = o.entry(b.lubang[c.lubang].id.clone()).or_default();
        let p = c.p.map(|v| to_fixed(v, 2));
        e.0 += &format!("{},{},{},{},{},{};{}", to_fixed(c.dari, 3), to_fixed(c.ke, 3), to_fixed(c.v, 4), p[0], p[1], p[2], c.ex_teks);
        e.1.push(p.map(|p| p.parse().unwrap_or(f64::NAN)));
    }
    o.values_mut().for_each(|j| j.0 = hash(&j.0));
    o
}
/// `meChanged`: lubang yang berubah sejak run terakhir, dan letak komposit lama serta barunya.
fn berubah(lama: Option<&IndexMap<String, Jejak>>, kini: &IndexMap<String, Jejak>) -> (Vec<String>, Vec<P3>) {
    let Some(lama) = lama else { return (kini.keys().cloned().collect(), vec![]) };
    let (mut l, mut q) = (vec![], vec![]);
    for (h, j) in kini {
        let s = lama.get(h);
        if s.is_none_or(|s| s.0 != j.0) {
            l.push(h.clone());
            q.extend(&j.1);
            q.extend(s.into_iter().flat_map(|s| &s.1));
        }
    }
    for (h, j) in lama.iter().filter(|(h, _)| !kini.contains_key(*h)) {
        l.push(h.clone());
        q.extend(&j.1);
    }
    (l, q)
}

/// Solid induk beserta cabangnya sebagai satu batas blok.
struct Batas {
    dalam: Vec<Dalam>,
    k: [[f64; 2]; 3],
    muka: Vec<Arc<Muka>>,
}
impl Batas {
    fn baru(l: &[&Solid], off: [f64; 2]) -> Batas {
        let mut k = [[1e18f64, -1e18]; 3];
        for p in l.iter().flat_map(|s| &s.m.v) {
            for (i, k) in k.iter_mut().enumerate() {
                let v = p[i] - if i < 2 { off[i] } else { 0.0 };
                *k = [k[0].min(v), k[1].max(v)];
            }
        }
        Batas { dalam: l.iter().map(|s| Dalam::baru(&s.m, off)).collect(), k, muka: l.iter().filter_map(|s| s.muka.clone()).collect() }
    }
    fn di(&self, p: P3) -> bool {
        self.dalam.iter().any(|d| d.di(p))
    }
    /// `meInSolid`
    fn blok(&self, m: &Model, off: [f64; 2]) -> Vec<usize> {
        (0..m.n).filter(|&i| { let p = lokal(m, i, off); (0..3).all(|k| p[k] >= self.k[k][0] && p[k] <= self.k[k][1]) && self.di(p) }).collect()
    }
}
fn lokal(m: &Model, i: usize, off: [f64; 2]) -> P3 {
    [m.x[i] - off[0], m.y[i] - off[1], m.z[i]]
}
fn ukuran(m: &Model, i: usize) -> P3 {
    [m.sx[i], m.sy[i], m.sz[i]].map(|v| v as f64)
}
/// Solid domain mandiri beserta cabangnya; induknya harus sudah jadi.
pub fn padat<'a>(gm: &Gm, id: &str, solid: &'a HashMap<String, Arc<Solid>>) -> Option<Vec<&'a Solid>> {
    solid.get(id)?;
    Some(gm.grup(id).iter().filter_map(|i| solid.get(i)).map(|s| &**s).collect())
}
/// Ukuran blok yang paling banyak muncul.
fn terbanyak(m: &Model, l: impl Iterator<Item = usize>) -> Option<P3> {
    let mut n: IndexMap<[u32; 3], usize> = IndexMap::new();
    l.for_each(|i| *n.entry([m.sx[i], m.sy[i], m.sz[i]].map(f32::to_bits)).or_default() += 1);
    n.iter().fold(None, |p: Option<(&[u32; 3], &usize)>, q| if p.is_none_or(|p| q.1 > p.1) { Some(q) } else { p }).map(|x| x.0.map(|b| f32::from_bits(b) as f64))
}
/// `meAddCands`: sel di dalam solid yang belum terisi blok, seukuran blok terbanyak. Juga jumlah sel di luar batas block model.
fn calon(m: &Model, w: &Batas, dalam: &[usize], off: [f64; 2]) -> (Vec<(P3, P3)>, usize) {
    let langkah = |n: usize| (n / 50_000).max(1);
    let Some(s) = (if dalam.is_empty() { terbanyak(m, (0..m.n).step_by(langkah(m.n))) } else { terbanyak(m, dalam.iter().copied().step_by(langkah(dalam.len()))) }).filter(|s| s.iter().all(|s| *s > 0.0)) else { return (vec![], 0) };
    let tiga = |v: &Value| (v.as_array()?.len() >= 3).then(|| [0, 1, 2].map(|i| num(&v[i])));
    let o = tiga(&m.mdl["origin"]).unwrap_or([m.x[0], m.y[0], m.z[0]].iter().zip(ukuran(m, 0)).map(|(a, s)| a - s / 2.0).collect::<Vec<_>>().try_into().unwrap());
    let ext = tiga(&m.mdl["extent"]);
    let k = [0, 1, 2].map(|i| w.k[i].map(|v| v + if i < 2 { off[i] } else { 0.0 }));
    // berotasi: kisi dan kotak pembatas di sumbu model
    let kisi = m.kisi();
    let (o, k) = kisi.as_ref().map_or((o, k), |g| ([0.0; 3], g.kotak(k)));
    let r = [0, 1, 2].map(|i| k[i].map(|v| ((v - o[i]) / s[i]).floor() as i64));
    if r.iter().map(|r| (r[1] - r[0] + 1) as f64).product::<f64>() > 4e6 {
        return (vec![], 0);
    }
    let mut isi: HashSet<Kunci> = HashSet::new();
    for q in 0..m.n {
        let (p, u) = ([m.x[q], m.y[q], m.z[q]], ukuran(m, q));
        let p = kisi.as_ref().map_or(p, |g| g.dari(p));
        let t = [0, 1, 2].map(|i| [p[i] - u[i] / 2.0, p[i] + u[i] / 2.0]);
        if (0..3).any(|i| t[i][1] < k[i][0] - s[i] || t[i][0] > k[i][1] + s[i]) {
            continue;
        }
        let c = [0, 1, 2].map(|i| (((t[i][0] - o[i]) / s[i] + 1e-6).floor() as i64, ((t[i][1] - o[i]) / s[i] - 1e-6).ceil() as i64 - 1));
        for a in c[0].0..=c[0].1 {
            for b in c[1].0..=c[1].1 {
                isi.extend((c[2].0..=c[2].1).map(|z| [a, b, z]));
            }
        }
    }
    let (mut l, mut luar) = (vec![], 0);
    for a in r[0][0]..=r[0][1] {
        for b in r[1][0]..=r[1][1] {
            for c in r[2][0]..=r[2][1] {
                let i = [a, b, c];
                let p = [0, 1, 2].map(|k| o[k] + (i[k] as f64 + 0.5) * s[k]);
                let p = kisi.as_ref().map_or(p, |g| g.ke(p));
                if isi.contains(&i) || !w.di([p[0] - off[0], p[1] - off[1], p[2]]) {
                    continue;
                }
                if ext.is_some_and(|e| (0..3).any(|k| i[k] < 0 || (i[k] + 1) as f64 * s[k] > e[k] + 1e-6)) {
                    luar += 1;
                } else {
                    l.push((p, s));
                }
            }
        }
    }
    (l, luar)
}

/// Sampel, model, dan pencarian satu domain, siap mengestimasi titik mana pun.
struct Mesin {
    p: Par,
    c: Vec<Komp>,
    s: Sampel,
    muka: Vec<Arc<Muka>>,
}
impl Mesin {
    fn baru(p: Par, c: Vec<Komp>, muka: Vec<Arc<Muka>>) -> Mesin {
        let s = Sampel::baru(c.iter().map(|c| c.p).collect(), c.iter().map(|c| c.lubang).collect(), c.iter().map(|c| c.vc).collect(), (p.m.r[0] * p.pass[0].faktor / 2.0).max(5.0));
        Mesin { muka: if p.ikut_vein { muka } else { vec![] }, p, c, s }
    }
    /// `meVA`: sumbu elipsoid diputar mengikuti bidang tengah vein di titik `x`.
    fn sumbu(&self, x: P3) -> Option<Elips> {
        let (m, q) = self.muka.iter().map(|m| (m, m.fr.lokal(x))).fold(None, |p: Option<(&Arc<Muka>, P3, f64)>, (m, q)| { let e = (q[2] - m.tengah(q[0], q[1])).abs(); if p.as_ref().is_none_or(|p| e < p.2) { Some((m, q, e)) } else { p } }).map(|p| (p.0, p.1))?;
        let (f, h) = (&m.fr, m.res.max(1.0));
        let ms = (m.tengah(q[0] + h, q[1]) - m.tengah(q[0] - h, q[1])) / (2.0 * h);
        let md = (m.tengah(q[0], q[1] + h) - m.tengah(q[0], q[1] - h)) / (2.0 * h);
        if !ms.is_finite() || !md.is_finite() {
            return None;
        }
        let u = satuan([0, 1, 2].map(|i| f.u[i] + ms * f.n[i]));
        let mut n = satuan(silang(u, [0, 1, 2].map(|i| f.v[i] + md * f.n[i])));
        if kali(n, f.n) < 0.0 {
            n = n.map(|x| -x);
        }
        let v = silang(n, u);
        let putar = |a: P3| { let l = [kali(f.u, a), kali(f.v, a), kali(f.n, a)]; satuan([0, 1, 2].map(|i| u[i] * l[0] + v[i] * l[1] + n[i] * l[2])) };
        Some(Elips { v: self.p.m.v.map(putar), ..self.p.m.clone() })
    }
    fn dekat(&self, s: Vec<usize>, x: P3) -> Vec<usize> {
        let Some((d, _)) = &self.p.batas else { return s };
        s.into_iter().filter(|&i| !self.c[i].dibatasi || { let e = selisih(self.c[i].p, x); kali(e, e) <= d * d }).collect()
    }
    /// Pass pertama yang sampelnya cukup: nomor pass, sampel, dan hasil kriging. `buang` = komposit yang tidak boleh dipakai.
    fn duga(&self, m: &Elips, x: P3, d: &[P3], cbb: f64, buang: Option<usize>) -> Option<(usize, Vec<usize>, Hasil)> {
        self.p.pass.iter().enumerate().find_map(|(k, p)| {
            let mut s = self.s.cari(m, x, p.faktor, p.maks + buang.is_some() as usize, p.mph);
            if let Some(b) = buang {
                s.retain(|i| *i != b);
                s.truncate(p.maks);
            }
            let s = self.dekat(s, x);
            if s.len() < p.min {
                return None;
            }
            let h = krige(m, &self.s, &s, x, d, cbb)?;
            Some((k, s, h))
        })
    }
    /// Pembanding inverse distance kuadrat dari sampel yang sama.
    fn id2(&self, m: &Elips, s: &[usize], x: P3) -> f64 {
        let (mut a, mut w) = (0.0, 0.0);
        for &i in s {
            let h = (m.jarak2(selisih(self.s.p[i], x), 1.0).sqrt() * m.r[0]).max(0.5);
            a += self.s.z[i] / h / h;
            w += 1.0 / h / h;
        }
        if w > 0.0 { a / w } else { -99.0 }
    }
    /// `meSpasi`: jumlah lubang, jarak sampel terdekat, dan spasi bor setempat.
    fn spasi(&self, s: &[usize], x: P3) -> (i32, f64, f64) {
        let mut wakil: IndexMap<usize, (f64, P3)> = IndexMap::new();
        let mut dekat = 1e18f64;
        for &i in s {
            let c = &self.c[i];
            let e = selisih(c.p, x);
            let d = kali(e, e);
            dekat = dekat.min(d);
            let w = wakil.entry(c.lubang).or_insert((d, c.p));
            if d < w.0 {
                *w = (d, c.p);
            }
        }
        let l: Vec<P3> = wakil.values().map(|w| w.1).collect();
        let jarak = |i: usize| (0..l.len()).filter(|j| *j != i).map(|j| (l[i][0] - l[j][0]).powi(2) + (l[i][1] - l[j][1]).powi(2)).fold(1e18, f64::min).sqrt();
        (l.len() as i32, if l.is_empty() { -99.0 } else { dekat.sqrt() }, if l.len() < 2 { -99.0 } else { (0..l.len()).map(jarak).sum::<f64>() / l.len() as f64 })
    }
    /// Kriging-nya memakai komposit lubang yang berubah, atau dulu bisa memakai komposit lama di `lama`.
    fn terpengaruh(&self, x: P3, ubah: &HashSet<usize>, lama: Option<&Sampel>) -> bool {
        let m = &self.p.m;
        let ada = |f: f64| lama.is_some_and(|l| !l.cari(m, x, f, 1, 0).is_empty());
        for p in &self.p.pass {
            let s = self.s.cari(m, x, p.faktor, p.maks, p.mph);
            if s.len() < p.min {
                continue;
            }
            return s.iter().any(|i| ubah.contains(&self.c[*i].lubang)) || {
                let jauh = s.iter().map(|i| m.jarak2(selisih(self.c[*i].p, x), p.faktor)).fold(0.0, f64::max);
                ada(p.faktor * jauh.sqrt() + 1e-6)
            };
        }
        ada(self.p.pass.iter().map(|p| p.faktor).fold(f64::MIN, f64::max))
    }
}
/// Titik diskretisasi (mengikuti sumbu blok) dan kovarians dalam blok, satu kali per ukuran blok.
struct Ukuran(HashMap<[u64; 3], (Vec<P3>, f64)>);
impl Ukuran {
    fn baru(l: impl Iterator<Item = P3>, p: &Par, rot: Option<&Rotasi>) -> Ukuran {
        let mut o = HashMap::new();
        for s in l {
            o.entry(s.map(f64::to_bits)).or_insert_with(|| { let mut d = diskret(s, p.nd); if let Some(r) = rot { d.iter_mut().for_each(|q| *q = r.ke_lapangan(*q)); } let c = kov_blok(&p.m, &d); (d, c) });
        }
        Ukuran(o)
    }
    fn di(&self, s: P3) -> (&[P3], f64) {
        let q = &self.0[&s.map(f64::to_bits)];
        (&q.0, q.1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Opsi {
    /// estimasi ulang semua blok di dalam solid
    pub paksa: bool,
    /// blok baru di bagian solid yang belum ada bloknya
    pub tambah: bool,
    /// unsur tambahan dan top-cut globalnya
    pub ex: IndexMap<String, f64>,
}
impl Default for Opsi {
    fn default() -> Opsi {
        Opsi { paksa: false, tambah: true, ex: Default::default() }
    }
}
pub struct Bahan<'a> {
    pub b: &'a Bor,
    pub gm: &'a Gm,
    pub solid: &'a HashMap<String, Arc<Solid>>,
}
/// Domain mandiri, urut daftar; yang di atas menang bila solidnya bertumpuk.
pub fn mandiri(gm: &Gm) -> impl Iterator<Item = &Domain> {
    gm.dom.iter().filter(|d| gm.induk(d).is_none())
}
pub fn siap(gm: &Gm, solid: &HashMap<String, Arc<Solid>>, d: &Domain) -> bool {
    solid.contains_key(&d.id) && gm.induk(d).is_none() && Par::domain(d).is_some()
}
/// Keadaan domain terhadap run terakhir, untuk ditulis di panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Keadaan {
    pub pertama: bool,
    pub lubang: Vec<String>,
    pub parameter: bool,
}
pub fn keadaan(a: &Bahan, d: &Domain, t: Option<&Toko>, o: &Opsi) -> Result<Keadaan, String> {
    let (est, p) = (d.lain("est"), Par::domain(d).ok_or("Belum ada parameter.")?);
    let c = komposit(a.b, a.gm, d, &p, !p.hard, &unsur_lain(a.b, &p.el, &o.ex, est))?;
    let lama = t.and_then(|t| t.sig.get(&d.id));
    let ph = hash(&(json::tulis(est) + &kunci_ex(a.b, &p.el, &o.ex)));
    Ok(Keadaan { pertama: lama.is_none(), lubang: berubah(lama, &jejak(a.b, &c)).0, parameter: t.and_then(|t| t.par.get(&d.id)).is_some_and(|x| *x != ph) })
}

/// `meRun` sampai `meCommit`: estimasi ulang blok yang terpengaruh di semua domain `ikut`. Hasilnya simpanan baru; yang lama tidak diubah.
/// Kesalahan per domain tidak menghentikan domain lain. `Ok(None)` = dibatalkan.
#[allow(clippy::type_complexity)]
pub fn jalankan(a: &Bahan, dasar: &Model, toko: Option<&Toko>, ikut: &[String], o: &Opsi, maju: &Maju) -> Result<Option<(Toko, Vec<(String, String)>)>, String> {
    let kosong = Toko::default();
    let t = pasang(dasar, toko.unwrap_or(&kosong), a.gm);
    let (jam, off, m) = (waktu::sekarang(), a.b.offset, &t.m);
    let dom: Vec<&Domain> = mandiri(a.gm).filter(|d| ikut.contains(&d.id) && siap(a.gm, a.solid, d)).collect();
    let Some(pertama) = dom.first() else { return Err("Belum ada domain yang siap: perlu solid dan parameter estimasi.".into()) };
    let el = Par::domain(pertama).unwrap().el;
    if let Some(d) = dom.iter().find(|d| Par::domain(d).unwrap().el != el) {
        return Err(format!("Semua domain dalam satu run harus memakai unsur yang sama ({el}). Periksa parameter {}.", d.nama));
    }
    let mut s = toko.filter(|t| t.el == el).cloned().unwrap_or_else(|| Toko { el: el.clone(), sg: toko.map_or(2.6, |t| t.sg), ..Default::default() });
    if s.gc.is_empty() {
        s.gc = atribut_asal(dasar, Some(&s)).unwrap_or_default();
    }
    let run = s.run.last().map_or(0, |r| num(&r["id"]) as i32) + 1;
    let ex_kunci = kunci_ex(a.b, &el, &o.ex);
    let mut baris: HashMap<Kunci, usize> = s.b.iter().enumerate().map(|(i, b)| (kunci(b.p), i)).collect();
    let urut: HashMap<&str, usize> = mandiri(a.gm).enumerate().map(|(i, d)| (d.id.as_str(), i)).collect();
    let mut diambil: HashSet<Kunci> = HashSet::new();
    struct Blok {
        p: P3,
        s: P3,
        jenis: i32,
    }
    struct Kerja<'a> {
        d: &'a Domain,
        ex: Vec<(usize, String, f64)>,
        blok: Vec<Blok>,
        kembali: Vec<usize>,
        jejak: IndexMap<String, Jejak>,
        ph: String,
        cat: Value,
        hasil: Vec<Option<Baris>>,
    }
    let (mut kerja, mut galat): (Vec<Kerja>, Vec<(String, String)>) = (vec![], vec![]);
    for d in dom {
        let (est, p) = (d.lain("est"), Par::domain(d).unwrap());
        let ex = unsur_lain(a.b, &el, &o.ex, est);
        let c = match komposit(a.b, a.gm, d, &p, !p.hard, &ex) {
            Ok(c) if c.len() < 3 => { galat.push((d.nama.clone(), format!("komposit kurang ({})", c.len()))); continue }
            Ok(c) => c,
            Err(e) => { galat.push((d.nama.clone(), e)); continue }
        };
        let w = Batas::baru(&padat(a.gm, &d.id, a.solid).unwrap(), off);
        let mut milik_atas = |i: usize| {
            let k = kunci([m.x[i], m.y[i], m.z[i]]);
            let atas = baris.get(&k).map(|r| &s.b[*r].dom).is_some_and(|x| *x != d.id && urut.get(x.as_str()).is_some_and(|x| *x < urut[d.id.as_str()]));
            !atas && diambil.insert(k)
        };
        let dalam: Vec<usize> = w.blok(m, off).into_iter().filter(|i| milik_atas(*i)).collect();
        let sidik = jejak(a.b, &c);
        let lama = s.sig.get(&d.id);
        let (ubah, letak) = berubah(lama, &sidik);
        let ph = hash(&(json::tulis(est) + &ex_kunci));
        let ganti = s.par.get(&d.id).is_some_and(|x| *x != ph);
        let paksa = o.paksa || lama.is_none() || ganti || ex_kunci != s.ex_kunci;
        let nomor: HashSet<usize> = a.b.lubang.iter().enumerate().filter(|(_, l)| ubah.contains(&l.id)).map(|x| x.0).collect();
        let n_letak = letak.len();
        let letak = (n_letak > 0).then(|| Sampel::baru(letak, vec![0; n_letak], vec![], (p.m.r[0] / 2.0).max(5.0)));
        let mesin = Mesin::baru(p, c, w.muka.clone());
        let milik = |i: usize| baris.get(&kunci([m.x[i], m.y[i], m.z[i]])).map(|r| &s.b[*r]).filter(|b| b.dom == d.id);
        let Some(pilih) = paralel(dalam.len(), &Maju::default(), |q| {
            let i = dalam[q];
            paksa || milik(i).is_none() || (!ubah.is_empty() && mesin.terpengaruh(lokal(m, i, off), &nomor, letak.as_ref()))
        }) else { return Ok(None) };
        let mut blok: Vec<Blok> = dalam.iter().zip(pilih).filter(|x| x.1).map(|(&i, _)| Blok { p: [m.x[i], m.y[i], m.z[i]], s: ukuran(m, i), jenis: if milik(i).is_some_and(|b| b.jenis == 2) || i >= t.n_dasar { 2 } else { 1 } }).collect();
        let n_aff = blok.len();
        let di: HashSet<Kunci> = dalam.iter().map(|&i| kunci([m.x[i], m.y[i], m.z[i]])).collect();
        let kembali: Vec<usize> = s.b.iter().enumerate().filter(|(_, b)| b.dom == d.id && !di.contains(&kunci(b.p))).map(|x| x.0).collect();
        let (baru, luar) = if o.tambah { calon(m, &w, &dalam, off) } else { (vec![], 0) };
        let n_baru = baru.len();
        blok.extend(baru.into_iter().filter(|b| diambil.insert(kunci(b.0))).map(|(p, s)| Blok { p, s, jenis: 2 }));
        let uk = Ukuran::baru(blok.iter().map(|b| b.s), &mesin.p, m.rot.as_ref());
        maju.jadi.store(0, std::sync::atomic::Ordering::Relaxed);
        let tanggal = waktu::tanggal(jam).replace('-', "").parse().unwrap_or(0);
        let Some(hasil) = paralel(blok.len(), maju, |i| {
            let b = &blok[i];
            let x = [b.p[0] - off[0], b.p[1] - off[1], b.p[2]];
            let (ds, mut cbb) = uk.di(b.s);
            let sendiri = if mesin.muka.is_empty() { None } else { mesin.sumbu(x) };
            if let Some(e) = &sendiri {
                cbb = kov_blok(e, ds);
            }
            let e = sendiri.as_ref().unwrap_or(&mesin.p.m);
            let (k, s, h) = mesin.duga(e, x, ds, cbb, None)?;
            let (nh, dmin, spasi) = mesin.spasi(&s, x);
            let lain = (0..ex.len()).map(|q| {
                let (z, w) = s.iter().zip(&h.w).map(|(i, w)| (mesin.c[*i].ex[q], w)).filter(|x| x.0.is_finite()).fold((0.0, 0.0), |a, (v, w)| (a.0 + w * v, a.1 + w));
                if w > 0.3 { z / w } else { -99.0 }
            }).collect();
            Some(Baris { p: b.p, s: b.s, dom: d.id.clone(), est: h.est, pass: k as i32 + 1, sor: h.sor, ke: h.ke, kv: h.kv, ns: s.len() as i32, nh, dmin, spasi, jenis: b.jenis, tanggal, run, idw: mesin.id2(e, &s, x), ex: lain })
        }) else { return Ok(None) };
        let mut cnt = vec![0; mesin.p.pass.len()];
        hasil.iter().flatten().for_each(|h| cnt[h.pass as usize - 1] += 1);
        let n_est: usize = cnt.iter().sum();
        let bm = m.src["name"].as_str().unwrap_or(&m.nama);
        let mut cat = json!({
            "id": run, "date": kini(jam), "user": "", "dom": d.nama, "domId": d.id, "el": std::iter::once(el.as_str()).chain(ex.iter().map(|e| e.1.as_str())).collect::<Vec<_>>().join("+"), "par": est["src"].as_str().unwrap_or(""),
            "first": lama.is_none(), "force": paksa, "parChg": ganti, "holes": ubah.iter().take(40).collect::<Vec<_>>(), "nHole": ubah.len(), "nComp": mesin.c.len(), "bm": bm, "bmN": m.nama,
        });
        for (k, v) in [("nIn", dalam.len()), ("nAff", n_aff), ("nEst", n_est), ("nFail", blok.len() - n_est), ("nAddC", n_baru), ("addOut", luar), ("nRev", kembali.len())] {
            cat[k] = v.into();
        }
        cat["cnt"] = json!(cnt);
        kerja.push(Kerja { d, ex, blok, kembali, jejak: sidik, ph, cat, hasil });
    }
    if kerja.is_empty() {
        return Err(galat.iter().map(|(d, e)| format!("{d}: {e}")).collect::<Vec<_>>().join(". ") + ".");
    }
    // unsur tambahan yang disimpan mengikuti pilihan sekarang
    let ex_b: Vec<String> = s.ex_b.iter().filter(|e| o.ex.contains_key(*e)).cloned().chain(o.ex.keys().filter(|e| **e != el && !s.ex_b.contains(*e)).cloned()).collect();
    let pindah: Vec<Option<usize>> = ex_b.iter().map(|e| s.ex_b.iter().position(|x| x == e)).collect();
    s.b.iter_mut().for_each(|b| b.ex = pindah.iter().map(|p| p.map_or(-99.0, |p| b.ex[p])).collect());
    (s.ex_b, s.ex, s.ex_kunci) = (ex_b, o.ex.clone(), ex_kunci);
    let mut hapus: HashSet<usize> = kerja.iter().flat_map(|k| k.kembali.iter().copied()).collect();
    let ms = waktu::sekarang() - jam;
    let mut catatan = vec![];
    for k in kerja {
        let letak_ex: Vec<Option<usize>> = s.ex_b.iter().map(|e| k.ex.iter().position(|x| x.1 == *e)).collect();
        for (b, h) in k.blok.into_iter().zip(k.hasil) {
            let r = baris.get(&kunci(b.p)).copied();
            if b.jenis == 2 && h.is_none() {
                hapus.extend(r);
                continue;
            }
            let mut h = h.unwrap_or_else(|| Baris { p: b.p, s: b.s, dom: k.d.id.clone(), est: -99.0, pass: 0, sor: -99.0, ke: -99.0, kv: -99.0, ns: 0, nh: 0, dmin: -99.0, spasi: -99.0, jenis: b.jenis, tanggal: waktu::tanggal(jam).replace('-', "").parse().unwrap_or(0), run, idw: -99.0, ex: vec![] });
            h.ex = letak_ex.iter().map(|p| p.and_then(|p| h.ex.get(p).copied()).unwrap_or(-99.0)).collect();
            match r {
                Some(r) => {
                    hapus.remove(&r);
                    s.b[r] = h;
                }
                None => {
                    baris.insert(kunci(b.p), s.b.len());
                    s.b.push(h);
                }
            }
        }
        s.sig.insert(k.d.id.clone(), k.jejak);
        s.par.insert(k.d.id.clone(), k.ph);
        s.dn.insert(k.d.id.clone(), k.d.nama.clone());
        let mut cat = k.cat;
        cat["ms"] = ms.into();
        catatan.push((k.d, cat));
    }
    let mut i = 0;
    s.b.retain(|_| { i += 1; !hapus.contains(&(i - 1)) });
    s.ver = waktu::sekarang();
    let baru = pasang(dasar, &s, a.gm);
    for (d, mut cat) in catatan {
        cat["v"] = validasi(a, d, &baru, &s).map_or(Value::Null, |v| v.json());
        s.run.push(cat);
    }
    Ok(Some((s, galat)))
}
/// Satu bin 10 m sepanjang strike: tengah bin, lalu rata-rata komposit, estimasi, dan kadar asli.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swath {
    pub s: f64,
    pub komposit: Option<f64>,
    pub estimasi: Option<f64>,
    pub asal: Option<f64>,
    pub n: usize,
}
/// `meValid`: blok satu domain dibandingkan dengan komposit di dalamnya.
#[derive(Debug, Clone, PartialEq)]
pub struct Validasi {
    pub n: usize,
    pub terestimasi: usize,
    pub tambahan: usize,
    pub mean: f64,
    pub asal: Option<f64>,
    pub komposit: f64,
    pub n_komposit: usize,
    pub volume: f64,
    pub ton: f64,
    pub logam: f64,
    pub logam_asal: f64,
    /// tanpa estimasi, pass 1, 2, 3
    pub pass: [usize; 4],
    pub swath: Vec<Swath>,
    pub atribut: String,
}
pub fn validasi(a: &Bahan, d: &Domain, t: &Terpasang, s: &Toko) -> Option<Validasi> {
    let p = Par::domain(d)?;
    let off = a.b.offset;
    let fr: Option<Kerangka> = a.solid.get(&d.id).map(|s| s.muka.as_ref().map_or_else(|| kerangka_mesh(&s.m, off), |m| m.fr));
    let c = komposit(a.b, a.gm, d, &p, false, &[]).ok()?;
    let mut isi: Vec<(usize, &Baris)> = t.letak.iter().zip(&s.b).filter(|(_, b)| b.dom == d.id).filter_map(|(i, b)| Some(((*i)?, b))).collect();
    if isi.is_empty() {
        return None;
    }
    isi.sort_by_key(|x| x.0);
    let atribut = t.asal.clone().unwrap_or_default();
    let asal = t.m.num.get(&atribut);
    let mut v = Validasi { n: isi.len(), terestimasi: 0, tambahan: 0, mean: 0.0, asal: None, komposit: 0.0, n_komposit: c.len(), volume: 0.0, ton: 0.0, logam: 0.0, logam_asal: 0.0, pass: [0; 4], swath: vec![], atribut };
    let bin = |p: P3| fr.map_or(0, |f| (f.lokal(p)[0] / 10.0).floor() as i64);
    let mut sw: std::collections::BTreeMap<i64, [(f64, usize); 3]> = Default::default();
    let mut masuk = |k: i64, j: usize, v: f64| { let e = &mut sw.entry(k).or_default()[j]; *e = (e.0 + v, e.1 + 1); };
    let (mut se, mut sg, mut ng, mut ve) = (0.0, 0.0, 0, 0.0);
    for (i, b) in &isi {
        let (vol, k) = (b.s[0] * b.s[1] * b.s[2], bin([b.p[0] - off[0], b.p[1] - off[1], b.p[2]]));
        v.volume += vol;
        v.tambahan += (b.jenis == 2) as usize;
        v.pass[b.pass.clamp(0, 3) as usize] += 1;
        if b.pass > 0 {
            v.terestimasi += 1;
            se += b.est;
            ve += vol;
            v.logam += vol * s.sg * b.est;
            masuk(k, 1, b.est);
        }
        if let Some(g) = asal.map(|a| a[*i] as f64).filter(|g| b.jenis == 1 && g.is_finite() && *g > -90.0) {
            ng += 1;
            sg += g;
            v.logam_asal += vol * s.sg * g;
            masuk(k, 2, g);
        }
    }
    let (mut sc, mut sl) = (0.0, 0.0);
    for c in &c {
        sc += c.vc * (c.ke - c.dari);
        sl += c.ke - c.dari;
        masuk(bin(c.p), 0, c.vc);
    }
    v.ton = ve * s.sg;
    v.mean = if v.terestimasi > 0 { se / v.terestimasi as f64 } else { 0.0 };
    v.asal = (ng > 0).then(|| sg / ng as f64);
    v.komposit = if sl > 0.0 { sc / sl } else { 0.0 };
    let r = |x: (f64, usize)| (x.1 > 0).then(|| x.0 / x.1 as f64);
    v.swath = sw.into_iter().map(|(k, w)| Swath { s: (k as f64 + 0.5) * 10.0, komposit: r(w[0]), estimasi: r(w[1]), asal: r(w[2]), n: w[0].1 }).collect();
    Some(v)
}
impl Validasi {
    pub fn json(&self) -> Value {
        let n = |v: Option<f64>| v.map_or(Value::Null, js::nilai);
        let sw: Vec<Value> = self.swath.iter().map(|w| json!([js::nilai(w.s), n(w.komposit), n(w.estimasi), n(w.asal), w.n])).collect();
        json!({
            "n": self.n, "ne": self.terestimasi, "add": self.tambahan, "mean": js::nilai(self.mean), "gc": n(self.asal), "comp": js::nilai(self.komposit), "nComp": self.n_komposit, "vol": js::nilai(self.volume), "ton": js::nilai(self.ton),
            "metal": js::nilai(self.logam), "metalGc": js::nilai(self.logam_asal), "cnt": self.pass, "sw": sw, "gcAttr": self.atribut,
        })
    }
}
fn kutip(s: &str) -> String {
    if s.contains([',', '"', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() }
}
/// `meCsv`: semua blok domain.
pub fn csv_blok(t: &Terpasang, s: &Toko) -> String {
    let (el, _) = s.nama_atribut();
    let gc = t.asal.clone();
    let mut o = vec![format!("X,Y,Z,XINC,YINC,ZINC,DOMAIN,{},{el}_est,{el}_final,PASS,SOR,KE,KV,NSAMP,TYPE,DATE,RUN", gc.as_deref().unwrap_or("GC"))];
    let g = gc.and_then(|g| t.m.num.get(&g));
    let k = &t.m.kat["domain_est"];
    let mut isi: Vec<(usize, &Baris)> = t.letak.iter().zip(&s.b).filter_map(|(i, b)| Some(((*i)?, b))).collect();
    isi.sort_by_key(|x| x.0);
    for (i, b) in isi {
        let asal = g.map(|g| g[i] as f64);
        let akhir = if b.pass > 0 { b.est } else { asal.unwrap_or(-99.0) };
        let [p, f] = [|v: f64| to_fixed(v, 3), |v: f64| to_fixed(v, 4)];
        o.push(format!("{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}", p(b.p[0]), p(b.p[1]), p(b.p[2]), angka(b.s[0]), angka(b.s[1]), angka(b.s[2]), kutip(k.teks(i).unwrap_or("")), asal.map_or(String::new(), f), f(b.est), f(akhir), b.pass, p(b.sor), p(b.ke), f(b.kv), b.ns, b.jenis, b.tanggal, b.run));
    }
    o.join("\r\n") + "\r\n"
}
/// `meRunCsv`: riwayat run.
pub fn csv_run(s: &Toko) -> String {
    let mut o = vec!["RUN,TANGGAL,PENGGUNA,DOMAIN,UNSUR,SUMBER_PARAMETER,RUN_PERTAMA,SEMUA_BLOK,PARAM_BERUBAH,HOLE_BERUBAH,DAFTAR_HOLE,KOMPOSIT,BLOK_DI_SOLID,BLOK_DIESTIMASI,TERESTIMASI,GAGAL,BLOK_TAMBAHAN,KEMBALI_KE_GC,PASS1,PASS2,PASS3,MEAN_KOMPOSIT,MEAN_ESTIMASI,MEAN_GC_LAMA,VOLUME_M3,TONASE,DETIK".to_string()];
    for q in &s.run {
        let t = |k: &str| q[k].as_str().unwrap_or("").to_string();
        let n = |k: &str| q[k].as_u64().unwrap_or(0).to_string();
        let y = |k: &str| (q[k] == true).to_string().replace("true", "1").replace("false", "0");
        let v = |k: &str, d: usize| q["v"][k].as_f64().map_or(String::new(), |v| if d == 0 { angka(bulat(v)) } else { to_fixed(v, d) });
        let lubang: Vec<&str> = q["holes"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let c = |i: usize| q["cnt"][i].as_u64().unwrap_or(0).to_string();
        o.push([n("id"), t("date"), kutip(&t("user")), kutip(&t("dom")), t("el"), kutip(&t("par")), y("first"), y("force"), y("parChg"), n("nHole"), kutip(&lubang.join(" ")), n("nComp"), n("nIn"), n("nAff"), n("nEst"), n("nFail"), n("nAddC"), n("nRev"), c(0), c(1), c(2), v("comp", 3), v("mean", 3), v("gc", 3), v("vol", 0), v("ton", 0), fx(num(&q["ms"]) / 1000.0, 1)].join(","));
    }
    o.join("\r\n") + "\r\n"
}

const MAKS: usize = 4_000_000;
/// Kerangka blok baru tanpa block model acuan (`AOI`).
#[derive(Debug, Clone, PartialEq)]
pub struct Aoi {
    /// x0 x1 y0 y1 z0 z1, koordinat asli
    pub batas: [f64; 6],
    pub blok: [f64; 3],
    pub origin: [f64; 3],
    pub snap: bool,
    pub topo: bool,
    /// pertahankan block model yang ada, isi kekosongannya saja
    pub isi: bool,
    pub nama: String,
}
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HitungAoi {
    pub n: usize,
    pub grid: [usize; 3],
    /// di atas topografi, dan sudah tercakup block model lama
    pub topo: usize,
    pub tercakup: usize,
}
impl Aoi {
    /// `aoiDef`
    pub fn bawaan(b: &Bor, m: Option<&Model>, topo: bool) -> Aoi {
        let q = &b.batas;
        let mut k = [q[0] - 50.0 + b.offset[0], q[1] + 50.0 + b.offset[0], q[2] - 50.0 + b.offset[1], q[3] + 50.0 + b.offset[1], q[4] - 20.0, q[5] + 10.0];
        let (mut origin, mut blok) = ([0.0; 3], [5.0, 5.0, 2.5]);
        if let Some(m) = m {
            if m.rot.is_some() {
                blok = terbanyak(m, (0..m.n).step_by((m.n / 50_000).max(1)).filter(|i| m.sx[*i] > 0.0)).unwrap_or(blok);
            }
            (0..3).for_each(|i| { k[2 * i] = k[2 * i].min(m.ext[2 * i]); k[2 * i + 1] = k[2 * i + 1].max(m.ext[2 * i + 1]); });
            if m.mdl["origin"].is_array() {
                origin = [0, 1, 2].map(|i| num(&m.mdl["origin"][i]));
            }
        }
        Aoi { batas: k.map(bulat), blok, origin, snap: true, topo, isi: m.is_some(), nama: String::new() }
    }
    fn json(&self) -> Value {
        let (n, k) = (js::nilai, &self.batas);
        json!({
            "x0": n(k[0]), "x1": n(k[1]), "y0": n(k[2]), "y1": n(k[3]), "zb": n(k[4]), "zt": n(k[5]), "bx": n(self.blok[0]), "by": n(self.blok[1]), "bz": n(self.blok[2]), "snap": self.snap, "topo": self.topo as u8, "pit": 0, "poly": "",
            "mode": if self.isi { "isi" } else { "penuh" }, "name": self.nama, "ox": n(self.origin[0]), "oy": n(self.origin[1]), "oz": n(self.origin[2]),
        })
    }
    /// Kerangka dari `src` block model. `None` bila butuh yang lain: block model dasar, desain pit, atau poligon.
    pub fn dari_src(src: &Value) -> Option<Aoi> {
        let c = &src["cfg"];
        if src["kind"] != "aoi" || src["base"].is_object() || num(&c["pit"]) > 0.0 || c["poly"].as_str().is_some_and(|p| !p.is_empty()) {
            return None;
        }
        let ya = |k: &str| c[k] == true || num(&c[k]) > 0.0;
        let o = Aoi {
            batas: ["x0", "x1", "y0", "y1", "zb", "zt"].map(|k| num(&c[k])), blok: ["bx", "by", "bz"].map(|k| num(&c[k])), origin: ["ox", "oy", "oz"].map(|k| num(&c[k])).map(|v| if v.is_finite() { v } else { 0.0 }),
            snap: ya("snap"), topo: ya("topo"), isi: false, nama: src["name"].as_str().or(c["name"].as_str()).unwrap_or("").into(),
        };
        (o.batas.iter().chain(&o.blok).all(|v| v.is_finite())).then_some(o)
    }
    fn rapi(&self, dasar: Option<&Model>) -> Result<Aoi, String> {
        let mut o = self.clone();
        let putar = self.isi && dasar.is_some_and(|m| m.rot.is_some());
        for i in 0..3 {
            let (s, g) = (o.blok[i], o.origin[i]);
            if s <= 0.0 || s.is_nan() {
                return Err("Ukuran blok harus lebih besar dari nol.".into());
            }
            let [a, z] = [2 * i, 2 * i + 1];
            if o.batas[z] <= o.batas[a] {
                return Err("Batas area tidak valid: maksimum harus lebih besar dari minimum.".into());
            }
            if putar {
                continue; // blok baru mengikuti kisi model (`telusuri_putar`)
            }
            if o.snap {
                o.batas[a] = g + ((o.batas[a] - g) / s + 1e-9).floor() * s;
            }
            o.batas[z] = o.batas[a] + ((o.batas[z] - o.batas[a]) / s).ceil() * s;
        }
        Ok(o)
    }
    /// Hitung bloknya; `buat` = simpan pusat bloknya juga.
    fn telusuri(&self, off: [f64; 2], dasar: Option<&Model>, topo: Option<&Topo>, mut buat: impl FnMut(P3)) -> Result<HitungAoi, String> {
        let n = [0, 1, 2].map(|i| ((self.batas[2 * i + 1] - self.batas[2 * i]) / self.blok[i]).floor().max(0.0) as usize);
        let semua = n.iter().map(|n| *n as f64).product::<f64>();
        if semua == 0.0 {
            return Err("Batas area atau ukuran blok tidak valid.".into());
        }
        let putar = dasar.filter(|_| self.isi).and_then(|m| Some((m, m.kisi()?)));
        if putar.is_none() && semua > 4.0 * MAKS as f64 {
            return Err(format!("Grid {} sel terlalu besar. Perbesar ukuran blok atau perkecil area.", js::ribuan(semua as usize)));
        }
        if self.topo && topo.is_none() {
            return Err("Topografi belum ada: matikan potong topografi atau impor topografi dulu.".into());
        }
        let topo = topo.filter(|_| self.topo);
        if let Some((m, g)) = putar {
            return self.telusuri_putar(off, m, &g, topo, buat);
        }
        let mut isi: HashSet<Kunci> = HashSet::new();
        if let Some(m) = dasar.filter(|_| self.isi) {
            let k = |i: usize, v: f64| ((v - self.batas[2 * i]) / self.blok[i]).floor() as i64;
            for q in (0..m.n).filter(|q| m.sx[*q] > 0.0) {
                let (p, s) = ([m.x[q], m.y[q], m.z[q]], ukuran(m, q));
                let r = [0, 1, 2].map(|i| k(i, p[i] - s[i] / 2.0).max(0)..=k(i, p[i] + s[i] / 2.0 - 1e-6).min(n[i] as i64 - 1));
                for a in r[0].clone() {
                    for b in r[1].clone() {
                        isi.extend(r[2].clone().map(|c| [a, b, c]));
                    }
                }
            }
        }
        let mut h = HitungAoi { grid: n, ..Default::default() };
        let di = |i: usize, k: usize| self.batas[2 * i] + (k as f64 + 0.5) * self.blok[i];
        for i in 0..n[0] {
            for j in 0..n[1] {
                let (x, y) = (di(0, i), di(1, j));
                let atas = topo.map(|t| t.di_segitiga(x - off[0], y - off[1]));
                if atas == Some(None) {
                    h.topo += n[2];
                    continue;
                }
                for k in 0..n[2] {
                    let z = di(2, k);
                    if atas.flatten().is_some_and(|a| z > a) {
                        h.topo += 1;
                    } else if isi.contains(&[i as i64, j as i64, k as i64]) {
                        h.tercakup += 1;
                    } else {
                        h.n += 1;
                        if h.n > MAKS {
                            return Err("Lebih dari 4 juta blok baru. Perbesar ukuran blok atau perkecil area.".into());
                        }
                        buat([x, y, z]);
                    }
                }
            }
        }
        Ok(h)
    }
    /// `aoiScanRot`: blok baru di kisi dan sumbu model berotasi; area dan topografi tetap di lapangan.
    fn telusuri_putar(&self, off: [f64; 2], m: &Model, g: &Kisi, topo: Option<&Topo>, mut buat: impl FnMut(P3)) -> Result<HitungAoi, String> {
        let (a, s) = (&self.batas, self.blok);
        let b = g.kotak([[a[0], a[1]], [a[2], a[3]], [a[4], a[5]]]);
        let r = [0, 1, 2].map(|k| ((b[k][0] / s[k] + 1e-9).floor() as i64, (b[k][1] / s[k] - 1e-9).ceil() as i64));
        let mut h = HitungAoi { grid: r.map(|r| (r.1 - r.0).max(0) as usize), ..Default::default() };
        let semua = h.grid.iter().map(|n| *n as f64).product::<f64>();
        if semua > 4.0 * MAKS as f64 {
            return Err(format!("Grid {} sel terlalu besar. Perbesar ukuran blok atau perkecil area.", js::ribuan(semua as usize)));
        }
        let mut isi: HashSet<Kunci> = HashSet::new();
        for q in (0..m.n).filter(|q| m.sx[*q] > 0.0) {
            let (p, u) = (g.dari([m.x[q], m.y[q], m.z[q]]), ukuran(m, q));
            let c = [0, 1, 2].map(|i| ((p[i] - u[i] / 2.0 + 1e-4) / s[i]).floor() as i64..=((p[i] + u[i] / 2.0 - 1e-4) / s[i]).floor() as i64);
            for i in c[0].clone() {
                for j in c[1].clone() {
                    isi.extend(c[2].clone().map(|k| [i, j, k]));
                }
            }
        }
        for i in r[0].0..r[0].1 {
            for j in r[1].0..r[1].1 {
                for k in r[2].0..r[2].1 {
                    let p = g.ke([(i as f64 + 0.5) * s[0], (j as f64 + 0.5) * s[1], (k as f64 + 0.5) * s[2]]);
                    if (0..3).any(|k| p[k] < a[2 * k] || p[k] > a[2 * k + 1]) {
                        continue;
                    }
                    if topo.is_some_and(|t| t.di_segitiga(p[0] - off[0], p[1] - off[1]).is_none_or(|z| p[2] > z)) {
                        h.topo += 1;
                    } else if isi.contains(&[i, j, k]) {
                        h.tercakup += 1;
                    } else {
                        h.n += 1;
                        if h.n > MAKS {
                            return Err("Lebih dari 4 juta blok baru. Perbesar ukuran blok atau perkecil area.".into());
                        }
                        buat(p);
                    }
                }
            }
        }
        Ok(h)
    }
    pub fn hitung(&self, b: &Bor, dasar: Option<&Model>, topo: Option<&Topo>) -> Result<HitungAoi, String> {
        self.rapi(dasar)?.telusuri(b.offset, dasar, topo, |_| {})
    }
    /// `aoiModel`
    pub fn bangun(&self, b: &Bor, dasar: Option<&Model>, topo: Option<&Topo>) -> Result<(Model, HitungAoi), String> {
        let o = self.rapi(dasar)?;
        let mut p = vec![];
        let h = o.telusuri(b.offset, dasar, topo, |q| p.push(q))?;
        let lama = dasar.filter(|_| o.isi);
        if h.n == 0 && lama.is_none() {
            return Err("Tidak ada blok yang terbentuk: periksa batas area, elevasi, dan topografi.".into());
        }
        let nb = lama.map_or(0, |m| m.n);
        let mut m = lama.map_or_else(Model::default, |m| Model { mdl: Value::Null, awas: None, ..m.clone() });
        m.nama = if o.nama.is_empty() { format!("Kerangka AOI {} m", o.blok.map(angka).join("x")) } else { o.nama.clone() };
        m.n = nb + p.len();
        for q in &p {
            m.x.push(q[0]);
            m.y.push(q[1]);
            m.z.push(q[2]);
        }
        m.sx.resize(m.n, o.blok[0] as f32);
        m.sy.resize(m.n, o.blok[1] as f32);
        m.sz.resize(m.n, o.blok[2] as f32);
        m.num.values_mut().for_each(|v| v.resize(nb + p.len(), f32::NAN));
        m.kat.values_mut().for_each(|k| k.kode.resize(nb + p.len(), KOSONG));
        m.kat.insert("AOI_ASAL".into(), Kategori { kode: (0..m.n).map(|i| (i >= nb) as u16).collect(), kamus: vec!["impor".into(), "kerangka".into()], jumlah: vec![nb, p.len()] });
        if m.num.is_empty() {
            m.num.insert("AOI_BLOK".into(), vec![1.0; m.n]);
        }
        m.hitung_batas();
        let mut uk: IndexMap<String, usize> = IndexMap::new();
        (0..m.n).filter(|i| m.sx[*i] > 0.0).for_each(|i| *uk.entry(ukuran(&m, i).map(angka).join("x")).or_default() += 1);
        uk.sort_by(|_, a, _, b| b.cmp(a));
        m.ukuran = format!("{} m{}", uk.keys().take(3).cloned().collect::<Vec<_>>().join(", "), if uk.len() > 1 { " (sub-blok)" } else { "" });
        m.src = json!({"kind": "aoi", "name": m.nama, "cfg": o.json(), "base": lama.map_or(Value::Null, |l| l.src.clone())});
        Ok((m, h))
    }
}

/// Skenario parameter satu domain (`d.sk`): salinan bernama yang bisa diuji tanpa mengubah block model.
#[derive(Debug, Clone, PartialEq)]
pub struct Skenario {
    pub nama: String,
    pub est: Value,
    pub cv: Option<Silang>,
    /// cut-off, jumlah blok, volume, ton, kadar
    pub gt: Vec<[f64; 5]>,
    asli: Value,
}
/// Validasi silang: tiap komposit domain diduga dari tetangganya.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Silang {
    pub n: usize,
    /// persen komposit yang bisa diduga
    pub persen: f64,
    pub mean: f64,
    pub duga: f64,
    /// persen terhadap mean sebenarnya
    pub selisih: f64,
    /// kemiringan regresi; mendekati 1 paling baik
    pub regresi: f64,
}
pub fn skenario(d: &Domain) -> Vec<Skenario> {
    d.lain("sk").as_array().into_iter().flatten().map(|s| Skenario {
        nama: s["n"].as_str().unwrap_or("").into(), est: s["est"].clone(),
        cv: s["cv"].is_object().then(|| { let c = &s["cv"]; Silang { n: num(&c["nEst"]) as usize, persen: num(&c["pct"]), mean: num(&c["mAct"]), duga: num(&c["mEst"]), selisih: num(&c["dMean"]), regresi: num(&c["slope"]) } }),
        gt: s["gt"].as_array().into_iter().flatten().map(|g| ["co", "nb", "vol", "t", "g"].map(|k| num(&g[k]))).collect(), asli: s.clone(),
    }).collect()
}
fn simpan_sk(d: &mut Domain, l: Vec<Value>) {
    d.atur_lain("sk", if l.is_empty() { Value::Null } else { l.into() });
}
/// `SK.simpan`; nama yang sudah ada ditimpa dan hasil ujinya dihapus.
pub fn simpan_skenario(d: &mut Domain, nama: &str, jam: i64) {
    let mut l: Vec<Value> = skenario(d).into_iter().map(|s| s.asli).collect();
    let baru = json!({"n": nama, "est": d.lain("est"), "t": kini(jam)});
    match l.iter().position(|s| s["n"] == nama) {
        Some(i) => l[i] = baru,
        None => l.push(baru),
    }
    simpan_sk(d, l);
    d.atur_lain("skA", nama.into());
}
/// `SK.pakai`
pub fn pakai_skenario(d: &mut Domain, nama: &str, jam: i64) {
    let Some(s) = skenario(d).into_iter().find(|s| s.nama == nama) else { return };
    let mut e = s.est;
    e["src"] = format!("{} (Skenario: {nama})", tanpa(e["src"].as_str().unwrap_or(""), " (Skenario: ")).into();
    e["date"] = kini(jam).into();
    d.atur_lain("est", e);
    d.atur_lain("skA", nama.into());
}
pub fn hapus_skenario(d: &mut Domain, nama: &str) {
    let l: Vec<Value> = skenario(d).into_iter().filter(|s| s.nama != nama).map(|s| s.asli).collect();
    if d.lain("skA") == nama {
        d.atur_lain("skA", Value::Null);
    }
    if l.is_empty() {
        d.atur_lain("skCo", Value::Null);
    }
    simpan_sk(d, l);
}
/// Hasil uji satu skenario; dipasang ke domain dengan `terima_uji`.
#[derive(Debug, Clone)]
pub struct HasilUji {
    pub nama: String,
    cutoff: Vec<f64>,
    isi: Map<String, Value>,
}
/// `SK.uji`: validasi silang dan grade terhadap tonase. Block model tidak berubah. `None` = dibatalkan.
pub fn uji_skenario(a: &Bahan, d: &Domain, s: &Skenario, cutoff: Option<&[f64]>, m: &Model, sg: f64, maju: &Maju) -> Result<Option<HasilUji>, String> {
    let p = Par::dari(&s.est).ok_or("Parameter skenario tidak lengkap.")?;
    let sasaran = komposit(a.b, a.gm, d, &p, false, &[])?;
    let c = if p.hard { sasaran.clone() } else { komposit(a.b, a.gm, d, &p, true, &[])? };
    let l = padat(a.gm, &d.id, a.solid).ok_or("Solid domain belum jadi.")?;
    if sasaran.len() < 3 {
        return Err(format!("Komposit domain kurang ({}).", sasaran.len()));
    }
    let w = Batas::baru(&l, a.b.offset);
    // seperti HTML, uji skenario memakai satu arah elipsoid untuk seluruh domain
    let x = Mesin::baru(p, c, vec![]);
    let id = |c: &Komp| (c.lubang, c.dari.to_bits(), c.ke.to_bits());
    let letak: HashMap<_, usize> = x.c.iter().enumerate().map(|(i, c)| (id(c), i)).collect();
    let tg: Vec<&Komp> = sasaran.iter().step_by(sasaran.len().div_ceil(3000).max(1)).collect();
    let Some(r) = paralel(tg.len(), maju, |i| x.duga(&x.p.m, tg[i].p, &[[0.0; 3]], 1.0, letak.get(&id(tg[i])).copied()).map(|h| h.2.est).filter(|e| e.is_finite())) else { return Ok(None) };
    let (mut n, mut sa, mut se, mut see, mut sae) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (c, e) in tg.iter().zip(&r).filter_map(|(c, e)| Some((c.vc, (*e)?))) {
        (n, sa, se, see, sae) = (n + 1.0, sa + c, se + e, see + e * e, sae + c * e);
    }
    let b = |v: f64| if n > 0.0 { v / n } else { 0.0 };
    let (ma, me) = (b(sa), b(se));
    let ve = b(see) - me * me;
    let cv = json!({"n": tg.len(), "nEst": n as usize, "pct": js::nilai(r_fixed(100.0 * n / tg.len() as f64, 1)), "mAct": js::nilai(ma), "mEst": js::nilai(me), "dMean": js::nilai(if ma != 0.0 { (me - ma) / ma * 100.0 } else { 0.0 }), "slope": js::nilai(if ve > 1e-12 { (b(sae) - ma * me) / ve } else { 0.0 })});
    let cutoff = cutoff.map_or_else(|| {
        let mut v: Vec<f64> = sasaran.iter().map(|c| c.vc).collect();
        v.sort_by(f64::total_cmp);
        let mut o = vec![0.0];
        for f in [0.25, 0.5, 0.75, 0.9] {
            let v = v[((f * v.len() as f64) as usize).min(v.len() - 1)];
            let v = if v > 0.0 { let p = 10f64.powf(1.0 - v.log10().floor()); bulat(v * p) / p } else { 0.0 };
            if v > o[o.len() - 1] {
                o.push(v);
            }
        }
        o
    }, <[f64]>::to_vec);
    let blok = w.blok(m, a.b.offset);
    let uk = Ukuran::baru(blok.iter().map(|&i| ukuran(m, i)), &x.p, m.rot.as_ref());
    let Some(e) = paralel(blok.len(), maju, |k| { let i = blok[k]; let (d, cbb) = uk.di(ukuran(m, i)); x.duga(&x.p.m, lokal(m, i, a.b.offset), d, cbb, None).map(|h| h.2.est).filter(|e| e.is_finite()) }) else { return Ok(None) };
    let gt: Vec<Value> = cutoff.iter().map(|&co| {
        let (mut nb, mut vol, mut t, mut g) = (0, 0.0, 0.0, 0.0);
        for (&i, e) in blok.iter().zip(&e).filter_map(|(i, e)| Some((i, (*e)?))).filter(|x| x.1 >= co) {
            let v = m.volume(i);
            (nb, vol, t, g) = (nb + 1, vol + v, t + v * sg, g + v * sg * e);
        }
        json!({"co": js::nilai(co), "nb": nb, "vol": js::nilai(vol), "t": js::nilai(t), "g": js::nilai(if t > 0.0 { g / t } else { 0.0 })})
    }).collect();
    let isi = json!({"cv": cv, "gt": gt, "nIn": blok.len(), "tUji": kini(waktu::sekarang())});
    Ok(Some(HasilUji { nama: s.nama.clone(), cutoff, isi: isi.as_object().unwrap().clone() }))
}
pub fn terima_uji(d: &mut Domain, h: HasilUji) {
    let mut l: Vec<Value> = skenario(d).into_iter().map(|s| s.asli).collect();
    let Some(s) = l.iter_mut().find(|s| s["n"] == h.nama.as_str()) else { return };
    h.isi.into_iter().for_each(|(k, v)| s[k] = v);
    simpan_sk(d, l);
    d.atur_lain("skCo", js::larik(&h.cutoff).into());
}
/// `SK.opini`: skenario dengan validasi silang terbaik, dan alasannya.
pub fn opini(d: &Domain) -> Option<(String, String)> {
    let l: Vec<(String, Silang)> = skenario(d).into_iter().filter_map(|s| Some((s.nama, s.cv.filter(|c| c.n > 0)?))).collect();
    if l.len() < 2 {
        return None;
    }
    let ukur: [fn(&Silang) -> f64; 3] = [|c| c.selisih.abs(), |c| (c.regresi - 1.0).abs(), |c| -c.persen];
    let sk: Vec<usize> = l.iter().map(|a| ukur.iter().map(|f| l.iter().filter(|b| f(&b.1) < f(&a.1) - 1e-9).count()).sum()).collect();
    let b = (0..l.len()).min_by_key(|i| sk[*i])?;
    let u = (0..l.len()).filter(|i| *i != b).min_by_key(|i| sk[*i])?;
    let ((nb, b), (nu, u)) = (&l[b], &l[u]);
    let dekat = (b.selisih.abs() - u.selisih.abs()).abs() < 1.0 && (b.regresi - u.regresi).abs() < 0.05 && (b.persen - u.persen).abs() < 2.0;
    let f = to_fixed;
    let t = format!(
        "{nb} lebih baik dipakai: selisih mean {}%, kemiringan regresi {}, {}% komposit terestimasi (pembanding terdekat {nu}: {}%, {}, {}%).{} Opini ini hanya dari angka validasi silang.",
        f(b.selisih, 1), f(b.regresi, 2), f(b.persen, 0), f(u.selisih, 1), f(u.regresi, 2), f(u.persen, 0), if dekat { " Selisih antar skenario kecil; putuskan dengan pertimbangan geologi." } else { "" }
    );
    Some((nb.clone(), t))
}
