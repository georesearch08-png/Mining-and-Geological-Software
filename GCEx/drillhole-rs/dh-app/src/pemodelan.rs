//! Keadaan Domain Estimasi dan Ore Geometry: perubahan yang bisa diurungkan, hitungan di latar, dan yang digambar.
use crate::bahasa::tr;
use crate::kamera::{P3, Pandang2};
use crate::pandang::f3;
use crate::render3d::{Ruas, Titik};
use crate::simpanan::Asal;
use crate::{App, Kerja, tema};
use dh_core::bor::Bor;
use dh_core::domain::{Domain, Gm, Isi, Kode, Kolom, Usul};
use dh_core::mesh::Mesh;
use dh_core::oregeo::{self, Aturan, AturanLs, AturanShell, Hasil, Long, Shell, Sumbu};
use dh_core::rujukan::{Muka, rgb};
use dh_core::sayatan::Slab;
use dh_core::spasial::Peran;
use dh_core::solid::{self, Dalam, Ringkasan, Solid, Topo};
use dh_core::{ekspor, js, waktu};
use eframe::egui;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

type HasilSolid = Result<Arc<Solid>, String>;
enum Kabar {
    Solid(String, u64, HasilSolid),
    /// domain induk: jumlah volume, tumpang tindih, gabungan
    Gabung(String, [f64; 3]),
    SolidSelesai,
    Ore(Option<(Arc<Hasil>, Option<Arc<Long>>)>),
    Shell(Result<(Vec<Shell>, f64), String>),
}
/// Sumbu shoot seperti di `work.og.axes`.
pub struct Shoot {
    pub nama: String,
    pub usulan: bool,
    /// dip dan dip azimuth bidang vein saat sumbu dibuat
    pub vein: [f64; 2],
    pub s: Sumbu,
}
impl Shoot {
    fn baca(v: &Value) -> Option<Shoot> {
        let f = |v: &Value| v.as_f64();
        let p = |v: &Value| Some([f(&v[0])?, f(&v[1])?, f(&v[2])?]);
        let s = Sumbu { plunge: f(&v["pl"])?, trend: f(&v["tr"])?, pitch: f(&v["pitch"])?, p: [p(&v["p1"])?, p(&v["p2"])?] };
        Some(Shoot { nama: v["name"].as_str()?.into(), usulan: v["auto"] == true, vein: [f(&v["vein"]["dip"])?, f(&v["vein"]["ddir"])?], s })
    }
}
/// `OG.p`
fn og_bawaan() -> Value {
    json!({"el": "", "cut": 1, "minL": 1, "dil": 2, "zTol": 10, "plane": "auto", "pdip": 70, "pddir": 135, "ls": "v", "lsAz": "", "lsDip": 70, "lsR1": 0, "lsR2": 0, "lsAng": 0, "lsAlpha": 3, "lsNug": 0, "lsRes": 0, "lsTr": "log", "lsCls": "", "show3d": true,
        "gs": {"mode": "ind", "el": "", "cuts": "0.5, 1, 2", "pth": 0.5, "tr": "log", "rows": 100000, "comp": 2, "ori": "plane", "dip": 70, "ddir": 135, "pitch": 0, "r1": 50, "r2": 30, "r3": 8, "alpha": 3, "nug": 0.1, "k": 16, "res": 0, "show": true}})
}
/// Angka yang di HTML bisa tersimpan sebagai teks.
pub fn num(v: &Value, bawaan: f64) -> f64 {
    v.as_f64().or_else(|| v.as_str().map(|s| js::parse_float(&s.replace(',', ".")))).filter(|v| v.is_finite()).unwrap_or(bawaan)
}
fn gabungkan(a: &mut Value, b: &Value) {
    match (a.as_object_mut(), b.as_object()) {
        (Some(a), Some(b)) => b.iter().for_each(|(k, v)| gabungkan(a.entry(k).or_insert(Value::Null), v)),
        _ => *a = b.clone(),
    }
}

/// Isian formulir yang tidak ikut proyek.
pub struct Isian {
    pub kolom: Option<usize>,
    pub peta: Vec<Kode>,
    pub sela: f64,
    pub nama: String,
    /// flag manual: dari, ke
    pub rentang: [f64; 2],
    /// sudah ada domain di frame sebelumnya
    pub ada: bool,
}
pub struct Pemodelan {
    pub gm: Gm,
    /// naik setiap domain, flag, atau string berubah
    pub versi: u64,
    urungan: Vec<Gm>,
    /// perubahan bergeser terakhir: angka yang sedang diseret menjadi satu langkah urung
    seret: Option<Instant>,
    pub solid: HashMap<String, (u64, HasilSolid)>,
    pub gabung: HashMap<String, [f64; 3]>,
    pub tampil_solid: bool,
    pub og: Value,
    pub og_tampil: bool,
    pub sumbu: Vec<Value>,
    pub ore: Option<(Arc<Hasil>, Option<Arc<Long>>)>,
    pub shell: Vec<(Shell, Muka)>,
    pub res_shell: f64,
    pub galat_shell: Option<String>,
    pub topo: Arc<OnceLock<Option<Topo>>>,
    versi_topo: u64,
    tx: Sender<Kabar>,
    rx: Receiver<Kabar>,
    /// solid, ore, grade shell
    pub sibuk: [bool; 3],
    /// waktu hitungan solid dan ore dimulai lagi
    jadwal: [Option<Instant>; 2],
    pub isian: Isian,
    isi: Option<(u64, usize, Arc<Vec<Isi>>)>,
    pub p2: Pandang2,
    pub paskan: bool,
    /// menggambar sumbu shoot: menunggu klik, titik pertama bila sudah ada
    pub gambar: Option<Option<[f64; 2]>>,
    pub gt: Option<(usize, Vec<f64>, egui::TextureHandle)>,
}
impl Pemodelan {
    pub fn baru(work: &Value) -> Pemodelan {
        let (tx, rx) = channel();
        let mut og = og_bawaan();
        if work["og"]["p"].is_object() {
            gabungkan(&mut og, &work["og"]["p"]);
        }
        let mut gm = Gm::baca(&work["gm"]);
        if gm.aktif.as_ref().is_none_or(|a| gm.cari(a).is_none()) {
            gm.aktif = gm.dom.first().map(|d| d.id.clone());
        }
        Pemodelan {
            gm,
            versi: 1,
            urungan: vec![],
            seret: None,
            solid: HashMap::new(),
            gabung: HashMap::new(),
            tampil_solid: true,
            og,
            og_tampil: work["og"]["on"] != false,
            sumbu: work["og"]["axes"].as_array().cloned().unwrap_or_default(),
            ore: None,
            shell: vec![],
            res_shell: 0.0,
            galat_shell: None,
            topo: Default::default(),
            versi_topo: 0,
            tx,
            rx,
            sibuk: [false; 3],
            jadwal: [Some(Instant::now()), None],
            isian: Isian { kolom: None, peta: vec![], sela: 0.0, nama: String::new(), rentang: [0.0, 1.0], ada: false },
            isi: None,
            p2: Pandang2::default(),
            paskan: true,
            gambar: None,
            gt: None,
        }
    }
    pub fn n_urung(&self) -> usize {
        self.urungan.len()
    }
    pub fn shoot(&self) -> Vec<Shoot> {
        self.sumbu.iter().filter_map(Shoot::baca).collect()
    }
    /// Topografi, wireframe, atau domain berganti.
    pub fn jadwalkan(&mut self) {
        self.jadwal[0] = Some(Instant::now() + Duration::from_millis(250));
    }
    pub fn topo_baru(&mut self) {
        self.topo = Default::default();
        self.versi_topo += 1;
        self.jadwalkan();
    }
    /// Sidik semua masukan solid satu domain.
    fn sidik(&self, d: &Domain) -> u64 {
        let mut h = DefaultHasher::new();
        let induk = self.gm.induk(d).map(|p| p.id.as_str());
        let punya = |id: &str| id == d.id || Some(id) == induk;
        (Value::from(d.par()).to_string(), &d.wfx, induk, self.versi_topo).hash(&mut h);
        for (l, f) in &self.gm.flag {
            f.iter().filter(|f| punya(&f.2)).for_each(|f| (l, f.0.to_bits(), f.1.to_bits(), f.2 == d.id).hash(&mut h));
        }
        for s in self.gm.untai.iter().filter(|s| s.tampak && punya(&s.dom)) {
            (s.hw, s.dom == d.id).hash(&mut h);
            s.titik.iter().flatten().for_each(|v| v.to_bits().hash(&mut h));
        }
        h.finish()
    }
    pub fn unsur_ore(&self, b: &Bor) -> usize {
        let e = self.og["el"].as_str().unwrap_or("");
        b.unsur.iter().position(|u| u == e).unwrap_or(b.unsur_awal())
    }
    pub fn kelas_gt(&self) -> Vec<f64> {
        let k = oregeo::daftar_angka(self.og["lsCls"].as_str().unwrap_or(""));
        if !k.is_empty() {
            return k;
        }
        oregeo::kelas_gt(self.ore.as_ref().map_or(1.0, |o| o.0.h.iter().map(|h| h.gt).fold(1.0, f64::max)))
    }
    /// Domain yang solidnya siap: urut seperti daftar domain.
    pub fn jadi(&self) -> impl Iterator<Item = (&Domain, &Arc<Solid>)> {
        self.gm.dom.iter().filter(|d| d.solid()).filter_map(|d| Some((d, self.solid.get(&d.id)?.1.as_ref().ok()?)))
    }
    /// Solid domain dan grade shell yang tampil: mesh, warna, opasitas.
    pub fn muka(&self) -> Vec<(&Mesh, [u8; 3], f64)> {
        let op = self.gm.opsi("imOp").as_f64().unwrap_or(0.55);
        let s = self.jadi().filter(|(d, _)| self.tampil_solid && d.tampak).map(|(d, s)| (&s.m, rgb(&d.warna), op));
        let g = self.shell.iter().map(|s| &s.1).filter(|m| self.og_tampil && self.og["gs"]["show"] != false && m.tampak);
        s.chain(g.map(|m| (&*m.m, m.warna, m.op))).collect()
    }
    /// Permukaan GT di bidang vein untuk 3D.
    pub fn isi_gt(&self) -> Vec<Titik> {
        let Some((h, Some(l))) = self.ore.as_ref().filter(|_| self.og_tampil && self.og["show3d"] != false) else { return vec![] };
        let b = self.kelas_gt();
        let [nx, ny] = l.n;
        let titik = |i: usize, j: usize| {
            let v = l.z[i + j * nx];
            (!v.is_nan()).then(|| {
                let [r, g, b] = oregeo::warna_gt(oregeo::indeks_gt(v, &b) / (b.len() as f64 + 1.0));
                Titik { pos: f3(l.b.di_vein([l.asal[0] + i as f64 * l.res, l.asal[1] + j as f64 * l.res], &h.v)), warna: [r, g, b, 200] }
            })
        };
        let mut o = vec![];
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                if let (Some(a), Some(b), Some(c), Some(d)) = (titik(i, j), titik(i + 1, j), titik(i + 1, j + 1), titik(i, j + 1)) {
                    o.extend([a, b, c, a, c, d]);
                }
            }
        }
        o
    }
    /// Pita warna domain di sepanjang lubang; digambar di bawah assay.
    pub fn pita(&self, b: &Bor, slab: Option<&Slab>) -> Vec<Ruas> {
        let mut o = vec![];
        for l in &b.lubang {
            for f in self.gm.flag.get(&l.id).into_iter().flatten() {
                let Some(d) = self.gm.cari(&f.2).filter(|d| d.tampak) else { continue };
                let [r, g, w] = rgb(&d.warna);
                let (a, z) = (f.0, f.1.min(l.dasar));
                // jejak lubang melengkung diikuti per 5 m
                let n = ((z - a) / 5.0).ceil().max(0.0) as usize;
                for i in 0..n {
                    let p = |i: usize| l.titik(a + (z - a) * i as f64 / n as f64);
                    let q = [p(i), p(i + 1)];
                    if let Some([a, c]) = slab.map_or(Some(q), |s| s.potong(q[0], q[1])) {
                        o.push(Ruas { a: f3(a), b: f3(c), warna: [r, g, w, 255], tebal: 9.0 });
                    }
                }
            }
        }
        o
    }
    /// String kontrol, titik intercept, dan sumbu shoot.
    pub fn garis(&self, slab: Option<&Slab>) -> Vec<Ruas> {
        let mut o = vec![];
        let mut ruas = |a: P3, b: P3, w: [u8; 3], tebal: f32| {
            if let Some([a, b]) = slab.map_or(Some([a, b]), |s| s.potong(a, b)) {
                o.push(Ruas { a: f3(a), b: f3(b), warna: [w[0], w[1], w[2], 255], tebal });
            }
        };
        for s in self.gm.untai.iter().filter(|s| s.tampak) {
            let Some(d) = self.gm.cari(&s.dom).filter(|d| d.tampak) else { continue };
            // HW garis penuh, FW putus-putus
            for q in s.titik.windows(2) {
                if s.hw {
                    ruas(q[0], q[1], rgb(&d.warna), 2.6);
                    continue;
                }
                let e = [0, 1, 2].map(|i| q[1][i] - q[0][i]);
                let n = (e.iter().map(|v| v * v).sum::<f64>().sqrt() / 1.5).ceil().max(1.0);
                for i in (0..n as usize).step_by(2) {
                    let p = |t: f64| [0, 1, 2].map(|k| q[0][k] + e[k] * (t / n).min(1.0));
                    ruas(p(i as f64), p(i as f64 + 1.0), rgb(&d.warna), 2.6);
                }
            }
        }
        if self.og_tampil {
            if let Some((h, _)) = self.ore.as_ref().filter(|_| self.og["show3d"] != false) {
                h.h.iter().filter(|h| !h.ic.is_empty()).for_each(|h| ruas(h.p, h.p, [0xff, 0xff, 0xff], 5.0));
            }
            self.shoot().iter().for_each(|s| ruas(s.s.p[0], s.s.p[1], WARNA_SHOOT, 6.0));
        }
        o
    }
}
pub const WARNA_SHOOT: [u8; 3] = [0x4d, 0xb8, 0xff];
const WARNA_SHELL: [u32; 6] = [0xFAB005, 0xFD7E14, 0xE8590C, 0xC92A2A, 0x862E9C, 0x5F3DC4];

/// Satu solid; galat di dalam hitungan menjadi pesan, bukan menghentikan aplikasi.
fn satu(b: &Bor, gm: &Gm, d: &Domain, wf: Option<&Mesh>, topo: Option<&Topo>) -> HasilSolid {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match (&d.wfx, wf) {
        (Some(_), Some(m)) => {
            let w = Dalam::baru(m, b.offset);
            let mut r = Ringkasan { volume: solid::volume(m).abs(), terbuka: w.terbuka, ..Default::default() };
            r.periksa(b, gm, d, &w, topo);
            Ok(Solid { m: m.clone(), bagian: [m.t.len(); 2], r, muka: None })
        }
        (Some(n), None) => Err(format!("Wireframe {n} tidak ada lagi di proyek.")),
        _ => solid::bangun(b, gm, d, topo),
    }));
    r.unwrap_or(Err("Solid tidak bisa dihitung karena galat di aplikasi.".into())).map(Arc::new)
}

impl Kerja {
    /// Ubah domain, flag, atau string; `seret` = angka yang masih bergeser, disatukan dalam satu langkah urung.
    pub fn ubah_gm<T>(&mut self, seret: bool, f: impl FnOnce(&mut Gm) -> T) -> T {
        let m = &mut self.model;
        let lanjut = seret && m.seret.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        if !lanjut {
            m.urungan.push(m.gm.clone());
            if m.urungan.len() > 40 {
                m.urungan.remove(0);
            }
        }
        m.seret = seret.then(Instant::now);
        let r = f(&mut m.gm);
        self.gm_berganti();
        r
    }
    pub fn urungkan(&mut self) -> bool {
        let Some(g) = self.model.urungan.pop() else { return false };
        self.model.gm = g;
        self.model.seret = None;
        self.gm_berganti();
        true
    }
    fn gm_berganti(&mut self) {
        self.model.versi += 1;
        self.model.jadwalkan();
        Arc::make_mut(&mut self.proyek.work)["gm"] = self.model.gm.tulis();
        self.versi_muka += 1;
        self.ubah += 1;
    }
    /// Tulis parameter dan sumbu Ore Geometry ke proyek; `hitung` = intercept dan long section ikut dihitung lagi bila sudah pernah.
    pub fn og_berganti(&mut self, hitung: bool) {
        let m = &mut self.model;
        if hitung && (m.ore.is_some() || m.sibuk[1]) {
            m.jadwal[1] = Some(Instant::now() + Duration::from_millis(250));
        }
        Arc::make_mut(&mut self.proyek.work)["og"] = json!({"p": m.og, "axes": m.sumbu, "on": m.og_tampil});
        self.versi_muka += 1;
        self.ubah += 1;
    }
    pub fn hitung_ore(&mut self) {
        self.model.jadwal[1] = Some(Instant::now());
        self.model.paskan = true;
    }
    pub fn isi_domain(&mut self) -> Arc<Vec<Isi>> {
        let (v, u) = (self.model.versi, self.unsur);
        if self.model.isi.as_ref().is_none_or(|i| (i.0, i.1) != (v, u)) {
            self.model.isi = Some((v, u, Arc::new(self.model.gm.isi(&self.bor, u))));
        }
        self.model.isi.as_ref().unwrap().2.clone()
    }
    pub fn kolom_kode(&mut self) -> Vec<Kolom> {
        let k = Kolom::semua(&self.proyek.data);
        if self.model.isian.kolom.is_none() && !k.is_empty() {
            self.pilih_kolom(Kolom::bawaan(&k), &k);
        }
        k
    }
    pub fn pilih_kolom(&mut self, i: usize, k: &[Kolom]) {
        self.model.isian.peta = dh_core::domain::kode(&self.proyek.data, &self.bor, &k[i]);
        self.model.isian.kolom = Some(i);
    }
    pub fn usul(&self) -> Usul {
        let (g, b) = (&self.model.gm, &self.bor);
        let e = g.opsi("el").as_str().unwrap_or("");
        Usul { unsur: b.unsur.iter().position(|u| u == e).unwrap_or(self.unsur), cut: num(g.opsi("cut"), 0.5), min: num(g.opsi("minL"), 1.0), dilusi: num(g.opsi("dil"), 1.0), jaga: *g.opsi("keep") != false }
    }
    pub fn domain_dari_wireframe(&mut self, i: usize) {
        let m = self.muka[i].muka.m.clone();
        let b = self.bor.clone();
        let w = Dalam::baru(&m, b.offset);
        self.ubah_gm(false, |g| g.dari_wireframe(&b, &m.nama, &w));
        self.pilih = "dom";
    }

    /// Terima hasil hitungan dan mulai yang sudah waktunya. Hasil: catatan untuk log sesi.
    pub fn detak_model(&mut self, ctx: &egui::Context) -> Vec<String> {
        let mut catat = vec![];
        while let Ok(k) = self.model.rx.try_recv() {
            let m = &mut self.model;
            match k {
                Kabar::Solid(id, kunci, r) => {
                    m.solid.insert(id, (kunci, r));
                }
                Kabar::Gabung(id, v) => {
                    m.gabung.insert(id, v);
                }
                Kabar::SolidSelesai => {
                    m.sibuk[0] = false;
                    let n = m.jadi().count();
                    if n > 0 {
                        catat.push(format!("{n} solid domain siap, volume {} m³", tema::angka(m.jadi().map(|s| s.1.r.volume).sum(), 0)));
                    }
                }
                Kabar::Ore(r) => {
                    m.sibuk[1] = false;
                    if let Some((h, _)) = &r {
                        catat.push(format!("Intercept: {} di {} lubang, {} lubang GT 0", h.h.iter().map(|h| h.ic.len()).sum::<usize>(), h.kena(), h.h.len() - h.kena()));
                    }
                    m.ore = r;
                }
                Kabar::Shell(r) => {
                    m.sibuk[2] = false;
                    m.shell.clear();
                    m.galat_shell = None;
                    match r {
                        Ok((l, res)) => {
                            m.res_shell = res;
                            catat.push(format!("Grade shell selesai: {} cut-off, grid {} m", l.len(), tema::angka(res, 1)));
                            m.shell = l.into_iter().enumerate().map(|(q, mut s)| {
                                let w = WARNA_SHELL[q % 6];
                                let muka = Muka { m: Arc::new(std::mem::take(&mut s.m)), warna: [(w >> 16) as u8, (w >> 8) as u8, w as u8], op: (0.5 - 0.1 * q as f64).max(0.18), tampak: true, permukaan: false };
                                (s, muka)
                            }).collect();
                        }
                        Err(e) => m.galat_shell = Some(e),
                    }
                }
            }
            self.versi_muka += 1;
        }
        let siap = |t: Option<Instant>| t.is_some_and(|t| t <= Instant::now());
        if siap(self.model.jadwal[0]) && !self.model.sibuk[0] {
            self.model.jadwal[0] = None;
            self.mulai_solid(ctx);
        }
        if siap(self.model.jadwal[1]) && !self.model.sibuk[1] {
            self.model.jadwal[1] = None;
            self.mulai_ore(ctx);
        }
        if self.model.sibuk.contains(&true) || self.model.jadwal.iter().any(Option::is_some) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        catat
    }
    pub fn model_sibuk(&self) -> bool {
        self.model.sibuk.contains(&true) || self.model.jadwal.iter().any(Option::is_some) || self.taksir.sibuk() || self.lapor.sibuk()
    }
    fn mulai_solid(&mut self, ctx: &egui::Context) {
        let m = &mut self.model;
        m.solid.retain(|id, _| m.gm.cari(id).is_some_and(Domain::solid));
        let model = |n: &str| self.muka.iter().find(|t| matches!(t.asal, Asal::Model(_)) && t.muka.m.nama == n).map(|t| t.muka.m.clone());
        // wireframe yang dipakai ikut menentukan sidik: hilang atau ada lagi = dihitung ulang
        let perlu: Vec<(Domain, u64, Option<Arc<Mesh>>)> = m.gm.dom.iter().filter(|d| d.solid() && !d.halo).filter_map(|d| {
            let wf = d.wfx.as_ref().and_then(|n| model(n));
            let k = m.sidik(d) ^ wf.as_ref().map_or(0, |w| Arc::as_ptr(w) as u64);
            m.solid.get(&d.id).is_none_or(|s| s.0 != k).then(|| (d.clone(), k, wf))
        }).collect();
        if perlu.is_empty() {
            return;
        }
        m.sibuk[0] = true;
        let (b, gm, topo, tx, data, ctx) = (self.bor.clone(), m.gm.clone(), m.topo.clone(), m.tx.clone(), self.proyek.data.clone(), ctx.clone());
        let mut semua: HashMap<String, Arc<Solid>> = m.solid.iter().filter_map(|(k, v)| Some((k.clone(), v.1.as_ref().ok()?.clone()))).collect();
        std::thread::spawn(move || {
            let topo = topo.get_or_init(|| Topo::dari(&data, b.offset)).as_ref();
            let ke = std::sync::atomic::AtomicUsize::new(0);
            let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(perlu.len());
            let jadi: Vec<(String, HasilSolid)> = std::thread::scope(|s| {
                let l: Vec<_> = (0..n).map(|_| s.spawn(|| {
                    let mut o = vec![];
                    while let Some((d, k, wf)) = perlu.get(ke.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let r = satu(&b, &gm, d, wf.as_deref(), topo);
                        let _ = tx.send(Kabar::Solid(d.id.clone(), *k, r.clone()));
                        ctx.request_repaint();
                        o.push((d.id.clone(), r));
                    }
                    o
                })).collect();
                l.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
            });
            for (id, r) in jadi {
                match r {
                    Ok(s) => drop(semua.insert(id, s)),
                    Err(_) => drop(semua.remove(&id)),
                }
            }
            for d in gm.dom.iter().filter(|d| !gm.cabang(&d.id).is_empty()) {
                let l: Vec<&Arc<Solid>> = gm.grup(&d.id).iter().filter_map(|i| semua.get(i)).collect();
                if l.len() > 1 {
                    let _ = tx.send(Kabar::Gabung(d.id.clone(), solid::gabungan(&l.iter().map(|s| (&s.m, s.r.volume)).collect::<Vec<_>>(), b.offset)));
                }
            }
            let _ = tx.send(Kabar::SolidSelesai);
            ctx.request_repaint();
        });
    }
    fn mulai_ore(&mut self, ctx: &egui::Context) {
        let m = &mut self.model;
        let p = &m.og;
        let a = Aturan {
            unsur: m.unsur_ore(&self.bor),
            cut: num(&p["cut"], 1.0),
            min: num(&p["minL"], 1.0).max(0.0),
            dilusi: num(&p["dil"], 2.0).max(0.0),
            toleransi: num(&p["zTol"], 10.0).max(0.0),
            bidang: (p["plane"] == "man").then(|| [num(&p["pdip"], 70.0), num(&p["pddir"], 135.0)]),
        };
        let (cara, az, dip) = (p["ls"].as_str().unwrap_or("v").to_string(), num(&p["lsAz"], f64::NAN), num(&p["lsDip"], 70.0));
        let (r, sudut, nugget) = ([num(&p["lsR1"], 0.0), num(&p["lsR2"], 0.0)], num(&p["lsAng"], 0.0), num(&p["lsNug"], 0.0));
        m.sibuk[1] = true;
        let (b, tx, ctx) = (self.bor.clone(), m.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| oregeo::intercept(&b, &a).map(|h| {
                let strike = if az.is_nan() { h.v.strike() } else { az };
                let (az, dip) = match cara.as_str() {
                    "vein" => (h.v.strike(), h.v.dip),
                    "man" => (strike, dip.clamp(1.0, 90.0)),
                    _ => (strike, 90.0),
                };
                let l = oregeo::long(&h, &AturanLs { az, dip, r, sudut, nugget });
                (Arc::new(h), l.map(Arc::new))
            }));
            let _ = tx.send(Kabar::Ore(r.unwrap_or(None)));
            ctx.request_repaint();
        });
    }
    pub fn hitung_shell(&mut self, ctx: &egui::Context) {
        let m = &mut self.model;
        let g = &m.og["gs"];
        let cut = oregeo::daftar_angka(g["cuts"].as_str().unwrap_or(""));
        if cut.is_empty() {
            m.galat_shell = Some("Isi paling sedikit satu cut-off.".into());
            return;
        }
        let e = g["el"].as_str().unwrap_or("");
        let f = |k: &str, d: f64| num(&g[k], d);
        let arah = match &m.ore {
            Some((h, _)) if g["ori"] != "man" => [h.v.dip, h.v.ddir],
            _ => [f("dip", 70.0), f("ddir", 135.0)],
        };
        let a = AturanShell {
            unsur: self.bor.unsur.iter().position(|u| u == e).unwrap_or(m.unsur_ore(&self.bor)),
            cut,
            indikator: g["mode"] != "num",
            ambang: f("pth", 0.5),
            komposit: f("comp", 2.0).max(0.0),
            arah: [arah[0], arah[1], f("pitch", 0.0)],
            r: [f("r1", 50.0), f("r2", 30.0), f("r3", 8.0)],
            nugget: f("nug", 0.1),
            res: f("res", 0.0),
        };
        m.sibuk[2] = true;
        let (b, tx, ctx) = (self.bor.clone(), m.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| oregeo::shell(&b, &a));
            let _ = tx.send(Kabar::Shell(r.unwrap_or(Err("Grade shell tidak bisa dihitung karena galat di aplikasi.".into()))));
            ctx.request_repaint();
        });
    }
    pub fn tambah_sumbu(&mut self, s: Sumbu, usulan: bool, rasio: Option<f64>) -> String {
        let Some((h, _)) = &self.model.ore else { return String::new() };
        let v = h.v;
        let m = &mut self.model;
        if usulan {
            m.sumbu.retain(|a| a["auto"] != true);
        }
        let nama = if usulan { "Usulan otomatis".to_string() } else { format!("Shoot {}", m.sumbu.iter().filter(|a| a["auto"] != true).count() + 1) };
        let t = format!("Sumbu {nama}: plunge {}° ke {}°, pitch {}°", tema::angka(s.plunge, 0), tema::angka(s.trend, 0), tema::angka(s.pitch, 0));
        let mut o = json!({"id": format!("ax{}{}", waktu::sekarang(), m.sumbu.len()), "name": nama, "pl": js::nilai(s.plunge), "tr": js::nilai(s.trend), "pitch": js::nilai(s.pitch), "p1": js::larik(&s.p[0]), "p2": js::larik(&s.p[1]), "len": js::nilai(s.panjang()), "auto": usulan, "ls": {"az": 1}, "vein": {"dip": js::nilai(v.dip), "ddir": js::nilai(v.ddir)}});
        if let Some(r) = rasio {
            o["el"] = js::nilai(r);
        }
        m.sumbu.push(o);
        self.og_berganti(false);
        t
    }

    pub fn slug(&self) -> String {
        ekspor::slug(&self.proyek.nama)
    }
    /// Berkas solid yang tampil: nama dan isinya. `jenis`: obj, dxf, atau str.
    pub fn berkas_solid(&self, jenis: &str) -> Vec<(String, String)> {
        let tgl = waktu::surpac(waktu::sekarang());
        let m = &self.model;
        let mut o = vec![];
        for (d, s) in m.jadi().filter(|x| x.0.tampak) {
            let n = ekspor::slug(&d.nama);
            let mut l = vec![(format!("{n}_solid"), s.m.clone(), true)];
            if *m.gm.opsi("imSurf") == true && d.wfx.is_none() {
                let [a, z] = s.bagian;
                l.extend([(format!("{n}_HW"), ekspor::bagian(&s.m, 0..a), false), (format!("{n}_FW"), ekspor::bagian(&s.m, a..z), false)]);
            }
            for (n, m, tutup) in l {
                tulis(&mut o, jenis, &n, &n, &m, tutup, "GC-Ex Drill Hole, solid domain", &tgl);
            }
        }
        o
    }
    pub fn berkas_shell(&self, jenis: &str) -> Vec<(String, String)> {
        let (m, mut o) = (&self.model, vec![]);
        let e = m.shell.first().map_or(String::new(), |s| s.1.m.nama.replace("Grade shell ", ""));
        for (s, k) in m.shell.iter().filter(|s| s.1.tampak && !s.1.m.t.is_empty()) {
            let c = js::angka(s.cut).replace('.', "p");
            let n = format!("GradeShell_{}_{c}_{}", ekspor::slug(e.split(' ').next().unwrap_or("")), self.slug());
            tulis(&mut o, jenis, &n, &format!("GS_{c}"), &k.m, true, &format!("GC-Ex Ore Geometry, {}", k.m.nama), &waktu::surpac(waktu::sekarang()));
        }
        o
    }
}
#[allow(clippy::too_many_arguments)]
fn tulis(o: &mut Vec<(String, String)>, jenis: &str, n: &str, lapisan: &str, m: &Mesh, tutup: bool, ket: &str, tgl: &str) {
    match jenis {
        "obj" => o.push((format!("{n}.obj"), ekspor::obj(n, m, ket))),
        "dxf" => o.push((format!("{n}.dxf"), ekspor::dxf(lapisan, m))),
        _ => {
            let n = n.to_lowercase();
            let [s, d] = ekspor::surpac(&n, m, tutup, tgl);
            o.extend([(format!("{n}.str"), s), (format!("{n}.dtm"), d)]);
        }
    }
}

/// Pekerjaan berkas yang diminta panel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MintaModel {
    ImporFlag,
    EksporFlag,
    Solid(&'static str),
    Shell(&'static str),
    CsvIntercept,
    CsvSumbu,
    GsTeks,
    GsKomposit,
    GsVariogram,
    GsSayatan,
    UjiBlok,
    MeBlok,
    MeRun,
    Mdl,
    /// 0 = grade × tonase, 1 = metode tonase, 2 = per pit / progres
    Lapor(u8),
    ImporLapangan(Peran),
    ImporTali,
}
impl App {
    pub fn layani(&mut self, m: MintaModel, ctx: &egui::Context) {
        let Some(k) = &self.kerja else { return };
        let nama = k.slug();
        let teks = match m {
            MintaModel::Mdl => vec![],
            MintaModel::ImporFlag => {
                if let Some(p) = rfd::FileDialog::new().add_filter(tr("CSV"), &["csv", "txt"]).pick_file() {
                    self.impor_flag(&p);
                }
                return;
            }
            MintaModel::ImporLapangan(p) => return self.pilih_lapangan(p, ctx),
            MintaModel::ImporTali => return self.pilih_tali(ctx),
            MintaModel::Lapor(j) => k.berkas_lapor(j),
            MintaModel::EksporFlag => vec![(format!("DomainFlag_{nama}.csv"), k.model.gm.csv())],
            MintaModel::Solid(j) => k.berkas_solid(j),
            MintaModel::Shell(j) => k.berkas_shell(j),
            MintaModel::CsvIntercept => k.model.ore.iter().map(|(h, _)| (format!("OreGeometry_Intercept_{}.csv", ekspor::slug(&k.bor.unsur[h.a.unsur])), oregeo::csv(&k.bor, h))).collect(),
            MintaModel::CsvSumbu => vec![(format!("OreGeometry_SumbuShoot_{nama}.csv"), oregeo::csv_sumbu(&k.bor, &k.model.shoot().into_iter().map(|s| (s.nama, s.vein, s.s)).collect::<Vec<_>>()))],
            _ => k.berkas_taksir(m),
        };
        let mut berkas: Vec<(String, Vec<u8>)> = teks.into_iter().map(|(n, t)| (n, t.into_bytes())).collect();
        if let MintaModel::Mdl = m {
            match k.berkas_mdl() {
                Ok(t) => {
                    if t.janggal > 0 {
                        self.catat(false, format!("{} blok berukuran tidak standar di berkas .mdl", t.janggal));
                    }
                    if !t.tambahan.is_empty() {
                        self.catat(false, format!("Atribut baru di .mdl: {}", t.tambahan.join(", ")));
                    }
                    berkas.push((t.nama, t.isi));
                }
                Err(e) => return self.gagal(e),
            }
        }
        let r = match &berkas[..] {
            [] => return self.catat(false, "Belum ada yang bisa diekspor."),
            [(n, isi)] => rfd::FileDialog::new().set_file_name(n).save_file().map(|p| std::fs::write(&p, isi).map(|_| p)),
            l => rfd::FileDialog::new().set_title(tr("Pilih folder tujuan")).pick_folder().map(|p| l.iter().try_for_each(|(n, isi)| std::fs::write(p.join(n), isi)).map(|_| p)),
        };
        match r {
            Some(Ok(p)) => self.catat(false, format!("{} berkas ditulis: {}", berkas.len(), p.display())),
            Some(Err(e)) => self.gagal(format!("Berkas tidak bisa ditulis: {e}")),
            None => {}
        }
    }
    pub fn impor_flag(&mut self, p: &std::path::Path) {
        let Some(k) = &mut self.kerja else { return };
        let r = std::fs::read(p).map_err(|e| e.to_string()).and_then(|u| {
            let mut g = k.model.gm.clone();
            let n = g.impor_csv(&String::from_utf8_lossy(&u))?;
            k.ubah_gm(false, |x| *x = g);
            Ok(n)
        });
        match r {
            Ok((n, h)) => self.catat(false, format!("Flag domain diimpor: {n} interval di {h} lubang")),
            Err(e) => self.gagal(format!("Flag tidak bisa diimpor: {e}")),
        }
    }
}
