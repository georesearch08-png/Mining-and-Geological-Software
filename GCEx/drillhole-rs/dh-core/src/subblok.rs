//! Blok induk octree dipecah ke sub-blok minimum (`web-src/rpsub.js`): ukuran dan asalnya, lalu hitungan per kolom XY.
//!
//! Disalin dari `block-model/blockmodel-rs/bm-core/src/subblok.rs`; perbaiki keduanya bila ada kesalahan di sini.
use crate::js;
use crate::model::{Model, baca_ta};
use serde_json::Value;

/// Asal ukuran sub-blok minimum, menurut urutan dipakainya.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AsalSub {
    /// isian pemakai
    Isi,
    /// akar / 2^L di header .mdl
    Header,
    /// blok terkecil di seluruh berkas
    Berkas,
    /// blok terkecil yang dimuat
    Muat,
}
impl AsalSub {
    pub fn kunci(self) -> &'static str {
        match self {
            AsalSub::Isi => "isi",
            AsalSub::Header => "header",
            AsalSub::Berkas => "berkas",
            AsalSub::Muat => "muat",
        }
    }
    fn teks(self) -> &'static str {
        match self {
            AsalSub::Isi => "isian pemakai",
            AsalSub::Header => "header .mdl",
            AsalSub::Berkas => "blok terkecil di berkas",
            AsalSub::Muat => "blok terkecil yang dimuat",
        }
    }
}
/// Isian pemakai per sumbu (`bxui.subMin`)
pub type Isian = [Option<f64>; 3];
pub fn isian(ui: &Value) -> Isian {
    std::array::from_fn(|k| ui["subMin"][k].as_f64().filter(|v| *v > 0.0))
}
/// Simpan isian pemakai (`rpSubSet`). Tanpa `bxui`, HTML menyusun setelan tampilan sendiri; begitu ada, isinya harus lengkap (`bxDefUI`).
pub fn setel(work: &mut Value, m: &Model, i: Isian) {
    if !work["bxui"].is_object() {
        let a = m.num.keys().find(|a| a.to_lowercase().starts_with("au")).or(m.num.keys().next());
        let besar = m.n > 300_000 && a.is_some();
        work["bxui"] = serde_json::json!({"attr": a.or(m.kat.keys().next()), "cls": {}, "catCol": {}, "catOn": {}, "fAttr": a.filter(|_| besar).map_or("", |a| a), "fOp": "ge", "fVal": if besar { "0.01" } else { "" }, "disp": "cube", "op": 0.85, "max": 40000, "sg": 2.6, "sgCol": "", "grad": false, "olMode": "all", "olMin": 2, "olDesc": "ORE", "olSrc": "slab"});
    }
    work["bxui"]["subMin"] = i.iter().map(|v| v.map_or(Value::Null, js::nilai)).collect();
}
/// `rpSubMin`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubMin {
    /// ukuran yang dipakai per sumbu
    pub u: [f64; 3],
    pub asal: AsalSub,
    /// ukuran tanpa isian pemakai
    pub oto: [f64; 3],
    /// blok terkecil di berkas, bila header .mdl menyebut ukuran yang lebih kecil
    pub berkas: Option<[f64; 3]>,
}
/// Letak tiga int32 pertama di kepala: sesudah nama + 0 dan deskripsi model + 0
pub fn letak_angka(mentah: &[u8], nm_b: usize) -> usize {
    nm_b + 2 + mentah.iter().skip(nm_b + 1).take_while(|&&b| b != 0).count()
}
/// `SA.mdlLv`: banyaknya tingkat octree menurut header (int32 ketiga sesudah nama dan deskripsi; yang kedua = tingkat blok induk); 0 = tidak terbaca
pub fn tingkat_kepala(mentah: &[u8], nm_b: usize) -> usize {
    let d = letak_angka(mentah, nm_b);
    let l = mentah.get(d + 8..d + 12).map_or(0, |b| i32::from_be_bytes(b.try_into().unwrap()));
    if (1..32).contains(&l) { l as usize } else { 0 }
}
impl SubMin {
    pub fn dari(m: &Model, i: Isian) -> SubMin {
        SubMin::otomatis(m).dengan_isian(i)
    }
    /// Tanpa isian pemakai: header .mdl, lalu blok terkecil di berkas, lalu blok terkecil yang dimuat
    pub fn otomatis(m: &Model) -> SubMin {
        let d = &m.mdl;
        let tk = |k: &str| d[k].as_u64().map(|v| v as usize);
        let akar = d["root"].as_array().filter(|a| a.len() == 3).map(|a| [0, 1, 2].map(|k| a[k].as_f64().unwrap_or(f64::NAN)));
        let kepala = || Some(tingkat_kepala(&baca_ta(&d["hraw"]).ok()?.iter().map(|&b| b as u8).collect::<Vec<_>>(), tk("nmB")?));
        // berkas berotasi: tingkat minimum disebut per sumbu
        let ax = d["ax"].as_array().filter(|a| a.len() == 3).map(|a| [0, 1, 2].map(|k| a[k].as_u64().unwrap_or(0) as usize));
        let (lf, lh) = (tk("maxF"), ax.map_or_else(|| kepala().unwrap_or(0), |a| a.into_iter().max().unwrap()));
        let dari_akar = akar.and_then(|r| SubMin::dari_akar(r, ax, lh, lf, lf.or(tk("maxL")).unwrap_or(0)));
        dari_akar.unwrap_or_else(|| {
            let u = [&m.sx, &m.sy, &m.sz].map(|s| s.iter().map(|&v| v as f64).filter(|v| *v > 0.0).fold(f64::INFINITY, f64::min));
            SubMin { u, asal: if d.is_object() { AsalSub::Muat } else { AsalSub::Berkas }, oto: u, berkas: None }
        })
    }
    /// `ax` = tingkat minimum per sumbu (berkas berotasi), `lh` = tingkat menurut header, `lf` = tingkat terdalam di seluruh berkas, `ada` = tingkat terdalam yang diketahui
    pub fn dari_akar(akar: [f64; 3], ax: Option<[usize; 3]>, lh: usize, lf: Option<usize>, ada: usize) -> Option<SubMin> {
        let uk = |l: usize| [0, 1, 2].map(|k| akar[k] * 2f64.powi(-(ax.map_or(l, |a| l.min(a[k])) as i32)));
        if lh > 0 && lh >= ada {
            return Some(SubMin { u: uk(lh), asal: AsalSub::Header, oto: uk(lh), berkas: lf.filter(|&l| lh > l).map(uk) });
        }
        lf.map(|l| SubMin { u: uk(l), asal: AsalSub::Berkas, oto: uk(l), berkas: None })
    }
    pub fn dengan_isian(self, i: Isian) -> SubMin {
        if i.iter().all(Option::is_none) {
            return self;
        }
        SubMin { u: std::array::from_fn(|k| i[k].unwrap_or(self.oto[k])), asal: AsalSub::Isi, ..self }
    }
    /// `rpSubN`: banyak sub-blok per sumbu
    pub fn bagi(&self, s: [f64; 3]) -> [usize; 3] {
        std::array::from_fn(|k| {
            let r = (s[k] / self.u[k] + 0.5).floor();
            if r.is_finite() && r > 1.0 { r as usize } else { 1 }
        })
    }
    /// `rpSubJaga`: isian atau header yang keliru tidak boleh membuat aplikasi macet
    pub fn jaga(&self, kolom: usize) -> Result<(), String> {
        if kolom > 200_000_000 {
            return Err(format!("Sub-blok minimum {} m ({}) terlalu kecil untuk model ini. Isi \"Sub-blok minimum\" di panel Block Model.", ukuran(self.u), self.asal.teks()));
        }
        Ok(())
    }
    /// `rpSubTeks`
    pub fn teks(&self) -> String {
        format!("sub-blok minimum {} m ({})", ukuran(self.u), self.asal.teks())
    }
    /// `rpSubAwas`
    pub fn awas(&self) -> Option<String> {
        match (self.asal, self.berkas) {
            (AsalSub::Header, Some(b)) => Some(format!("Header .mdl menyebut sub-blok minimum {} m, sedangkan blok terkecil di berkas {} m. Yang dipakai: header .mdl.", ukuran(self.oto), ukuran(b))),
            (AsalSub::Muat, _) => Some("Ukuran sub-blok minimum di berkas tidak diketahui; dipakai blok terkecil yang dimuat. Bila model dimuat sebagian, isi ukurannya di panel Block Model.".into()),
            _ => None,
        }
    }
    /// `U.subPakai`: yang terakhir dipakai laporan, ikut tersimpan di proyek
    pub fn ke_json(&self) -> Value {
        serde_json::json!([js::nilai(self.u[0]), js::nilai(self.u[1]), js::nilai(self.u[2]), self.asal.kunci()])
    }
}
/// `rpSubUk`
pub fn ukuran(u: [f64; 3]) -> String {
    u.map(|v| {
        let t = js::ribuan_id(v, 4);
        if t.contains(',') { t.trim_end_matches('0').trim_end_matches(',').to_string() } else { t }
    })
    .join("×")
}
/// `rpSubBatas`: proporsi volume cara GC-Ex tidak bergantung pada banyaknya pecahan, jadi tetap dibatasi 65.536 per blok
pub fn batas(mut n: [usize; 3]) -> [usize; 3] {
    while n[0] * n[1] * n[2] > 65536 {
        n = n.map(|k| k.div_ceil(2));
    }
    n
}
/// Syarat letak tegak satu kolom: z >= `lo`, z > `lo_ketat`, z <= `hi`, z < `hi_ketat`
#[derive(Debug, Clone, Copy)]
pub struct Syarat {
    pub lo: f64,
    pub lo_ketat: f64,
    pub hi: f64,
    pub hi_ketat: f64,
}
pub const BEBAS: Syarat = Syarat { lo: f64::NEG_INFINITY, lo_ketat: f64::NEG_INFINITY, hi: f64::INFINITY, hi_ketat: f64::INFINITY };
impl Syarat {
    /// `rpRentang`: pusat sub-blok `z0 + c × dz` (c = 0..n) yang lolos adalah c di `[a, b)`
    pub fn rentang(&self, z0: f64, dz: f64, n: usize) -> [usize; 2] {
        let z = |c: usize| z0 + c as f64 * dz;
        let bawah = |c: usize| z(c) < self.lo || z(c) <= self.lo_ketat;
        let atas = |c: usize| z(c) > self.hi || z(c) >= self.hi_ketat;
        let (lo, hi) = (self.lo.max(self.lo_ketat), self.hi.min(self.hi_ketat));
        let (mut a, mut b) = (0, n);
        if lo > f64::NEG_INFINITY {
            // tebakan, lalu dibetulkan dengan perbandingan pusat yang sebenarnya
            a = (((lo - z0) / dz).ceil().max(0.0) as usize).min(n);
            while a > 0 && !bawah(a - 1) {
                a -= 1;
            }
            while a < n && bawah(a) {
                a += 1;
            }
        }
        if hi < f64::INFINITY {
            b = ((((hi - z0) / dz).floor() + 1.0).max(0.0) as usize).min(n);
            while b < n && !atas(b) {
                b += 1;
            }
            while b > 0 && atas(b - 1) {
                b -= 1;
            }
        }
        [a, b.max(a)]
    }
}
/// `rpRuas`: pecah `[a, b)` menjadi ruas yang kuncinya sama (bench); kunci naik atau tetap menurut c.
pub fn ruas(mut a: usize, b: usize, kunci: impl Fn(usize) -> i64, mut isi: impl FnMut(i64, usize)) {
    while a < b {
        let (k, mut e) = (kunci(a), b);
        if kunci(b - 1) != k {
            let (mut lo, mut hi) = (a, b - 1);
            while hi - lo > 1 {
                let t = (lo + hi) / 2;
                if kunci(t) == k { lo = t } else { hi = t }
            }
            e = hi;
        }
        isi(k, e - a);
        a = e;
    }
}
