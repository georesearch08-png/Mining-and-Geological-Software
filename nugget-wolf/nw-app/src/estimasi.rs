//! Banyak unsur dalam satu model, kerangka blok (AOI, ukuran, sub-blok, topografi), density per blok, dan kelas.
use crate::app::{App, Kerja, Simpul, Sumber, Tab};
use nw_core::data::{Blok, Catatan, Komposit};
use nw_core::hitung::{self, Cara, Hasil, Lingkup, Par, SumberZ, Tanda};
use nw_core::kelas::Kelas;
use nw_core::kerangka::{self, Kerangka};
use nw_core::kriging::{Duga, Kriging, Mutu, Sembunyi, Silang, Tipe};
use nw_core::lapor;
use nw_core::simulasi::HasilSim;

/// Margin AOI bawaan di sekeliling data bor: mendatar, ke bawah, ke atas (m).
const MARGIN: [f64; 3] = [50.0, 20.0, 10.0];

/// Data dan hasil satu unsur yang sedang tidak dikerjakan. Yang sedang dikerjakan ada langsung di `App`.
#[derive(Default)]
pub struct Lembar {
    pub unsur: String,
    pub persen: bool,
    pub k: Vec<Komposit>,
    pub catatan: Catatan,
    /// kadar dan pass per blok; kosong = belum ditaksir
    pub nilai: Vec<(Option<f64>, String)>,
    pub tanda: Tanda,
    pub hasil: Option<Hasil>,
    pub basi: bool,
    pub sim: Option<HasilSim>,
    pub luc: Option<nw_core::luc::HasilLuc>,
    pub krig: Option<Par>,
    pub krig_basi: bool,
    pub krig_setel: bool,
    pub mutu: Vec<Option<Mutu>>,
    pub silang: Option<(Sembunyi, Vec<Duga>)>,
}
/// Satu unsur yang baru dibaca: nama, satuan persen, komposit, catatan.
pub type UnsurBaru = (String, bool, Vec<Komposit>, Catatan);

/// Kelas, jumlah blok, tonase, lalu tonase dan metal tiap unsur.
pub type TonaseKelas = (Option<Kelas>, usize, f64, Vec<nw_core::hitung::Titik>);

/// Kriging beberapa unsur berurutan.
pub struct Antrean {
    pub sisa: Vec<String>,
    /// unsur yang dibuka lagi sesudah selesai
    pub kembali: String,
    pub setel: bool,
    pub pesan: Vec<String>,
}

impl App {
    /// Semua unsur, yang sedang dikerjakan lebih dulu.
    pub fn daftar_unsur(&self) -> Vec<String> {
        std::iter::once(self.par.unsur.clone()).chain(self.lembar.iter().map(|l| l.unsur.clone())).collect()
    }
    /// Menukar data dan hasil unsur yang dikerjakan dengan lembar ke-`i`; parameternya tidak disentuh.
    fn tukar(&mut self, i: usize, unsur: String, persen: bool) {
        let l = &mut self.lembar[i];
        (l.unsur, l.persen) = (unsur, persen);
        std::mem::swap(&mut self.k.isi, &mut l.k);
        std::mem::swap(&mut self.k.catatan, &mut l.catatan);
        std::mem::swap(&mut self.tanda, &mut l.tanda);
        std::mem::swap(&mut self.hasil, &mut l.hasil);
        std::mem::swap(&mut self.basi, &mut l.basi);
        std::mem::swap(&mut self.sim, &mut l.sim);
        std::mem::swap(&mut self.luc, &mut l.luc);
        std::mem::swap(&mut self.krig, &mut l.krig);
        std::mem::swap(&mut self.krig_basi, &mut l.krig_basi);
        std::mem::swap(&mut self.krig_setel, &mut l.krig_setel);
        std::mem::swap(&mut self.mutu, &mut l.mutu);
        std::mem::swap(&mut self.silang, &mut l.silang);
        l.nilai.resize_with(self.b.isi.len(), || (None, String::new()));
        for (b, n) in self.b.isi.iter_mut().zip(&mut l.nilai) {
            std::mem::swap(&mut b.kadar, &mut n.0);
            std::mem::swap(&mut b.pas, &mut n.1);
        }
        self.b.catatan.tanpa_kadar = self.b.isi.iter().filter(|b| b.kadar.is_none()).count();
        (self.ve.hasil, self.ve.pas, self.tc.domain, self.gt, self.tonase, self.swath, self.beda) = (None, None, None, None, None, None, None);
        self.domain = self.domain.min(self.tanda.nama.len().saturating_sub(1));
        self.setel_kelas();
        for n in &self.tanda.nama {
            self.par.domain.entry(n.clone()).or_default();
        }
    }
    fn pindah(&mut self, unsur: &str) {
        let Some(i) = self.lembar.iter().position(|l| l.unsur == unsur) else { return };
        let lama = (self.par.unsur.clone(), self.par.persen);
        self.par.ganti_unsur(unsur, self.lembar[i].persen);
        self.tukar(i, lama.0, lama.1);
        self.kotor = true;
    }
    /// Mengerjakan unsur lain; hasil unsur sekarang disimpan.
    pub fn ganti_unsur(&mut self, unsur: &str) {
        self.pindah(unsur);
        // SMU, density, dan toleransi milik semua unsur: hasil yang tertinggal dihitung ulang
        if self.basi && self.krig.is_some() && self.siap() {
            self.hitung();
        }
    }
    /// Parameter dari berkas; unsur yang dikerjakan mengikuti berkas bila datanya ada.
    pub fn pakai_par(&mut self, mut p: Par) {
        // model yang dibuka dan lingkup estimasinya tidak diganti oleh berkas parameter
        if self.buka.is_some() {
            (p.cara, p.lingkup, p.putar) = (self.par.cara, self.par.lingkup, self.par.putar);
        } else {
            p.cara = Cara::Nol;
            if p.lingkup == Lingkup::Kosong || p.poligon.is_empty() {
                p.lingkup = Lingkup::Aoi;
            }
        }
        if p.poligon.is_empty() && self.par.lingkup == Lingkup::Boundary {
            (p.poligon, p.lingkup, p.z.poligon) = (self.par.poligon.clone(), Lingkup::Boundary, self.par.z.poligon);
        }
        if p.unsur != self.par.unsur {
            if let Some(i) = self.lembar.iter().position(|l| l.unsur == p.unsur) {
                self.tukar(i, self.par.unsur.clone(), self.par.persen);
            } else if p.lain.iter().any(|l| l.unsur == self.par.unsur) {
                p.ganti_unsur(&self.par.unsur.clone(), self.par.persen);
            }
        }
        self.par_lama = p.versi.is_empty();
        p.versi = env!("CARGO_PKG_VERSION").into();
        self.par = p;
        self.data_berubah();
    }
    /// Komposit baru untuk semua unsur sekaligus. Unsur yang sedang dikerjakan tetap bila ada di data baru; selain itu yang pertama.
    pub fn pasang_komposit(&mut self, nama: String, mut l: Vec<UnsurBaru>) {
        let a = l.iter().position(|x| x.0 == self.par.unsur).unwrap_or(0);
        let (unsur, persen, isi, catatan) = l.remove(a);
        if self.lembar.iter().any(|x| x.unsur == unsur) {
            self.pindah(&unsur);
        } else if self.par.lain.iter().any(|x| x.unsur == unsur) {
            self.par.ganti_unsur(&unsur, persen);
        }
        (self.par.unsur, self.par.persen) = (unsur, persen);
        self.k = Sumber { nama, isi, catatan };
        self.lembar.iter_mut().for_each(|x| x.k.clear());
        for (unsur, persen, k, catatan) in l {
            let x = self.lembar_unsur(&unsur, persen);
            (x.k, x.catatan) = (k, catatan);
        }
        self.lembar.retain(|x| !x.k.is_empty() || x.nilai.iter().any(|n| n.0.is_some()));
        self.blok_awal();
        self.data_berubah();
    }
    pub(crate) fn lembar_unsur(&mut self, unsur: &str, persen: bool) -> &mut Lembar {
        let i = self.lembar.iter().position(|x| x.unsur == unsur).unwrap_or_else(|| {
            self.lembar.push(Lembar { unsur: unsur.into(), persen, basi: true, ..Default::default() });
            self.lembar.len() - 1
        });
        self.lembar[i].persen = persen;
        &mut self.lembar[i]
    }

    // ------------------------------------------------------------ kerangka blok

    /// Jarak antar lubang bor: dari collar, atau dari titik tengah mendatar tiap lubang di komposit.
    pub fn spasi_bor(&self) -> Option<f64> {
        self.bor.spasi().or_else(|| {
            let mut m: std::collections::BTreeMap<&str, ([f64; 3], f64)> = Default::default();
            for k in self.k.isi.iter().filter(|k| !k.lubang.is_empty()) {
                let e = m.entry(&k.lubang).or_default();
                (0..2).for_each(|d| e.0[d] += k.p[d]);
                e.1 += 1.0;
            }
            let collar = m.into_iter().map(|(id, (p, n))| nw_core::bor::Collar { id: id.into(), p: [p[0] / n, p[1] / n, 0.0] }).collect();
            nw_core::bor::DataBor { collar, ..Default::default() }.spasi()
        })
    }
    /// Lebar seperdelapan spasi bor (dibulatkan ke 0,5 m); tinggi sama dengan lebar untuk vein dan setinggi komposit untuk laterit.
    pub fn blok_bawaan(&self, t: Tipe) -> [f64; 3] {
        let xy = self.spasi_bor().map_or(self.par.blok()[0], |s| ((s / 4.0).round() / 2.0).max(0.5));
        let z = match t {
            Tipe::Vein => xy,
            Tipe::Laterit if self.cat_bor.is_some() => self.opsi_kom.panjang,
            Tipe::Laterit => 1.0,
        };
        [xy, xy, z]
    }
    /// Ukuran blok induk; SMU ikut selama nilainya masih sama dengan ukuran blok.
    pub fn setel_blok(&mut self, uk: [f64; 3]) {
        if self.par.smu == self.par.blok() {
            self.par.smu = uk;
        }
        self.par.blok = Some(uk);
    }
    /// Mengisi ukuran blok yang belum pernah ditentukan.
    fn blok_awal(&mut self) {
        if self.b.isi.is_empty() && self.par.blok.is_none() && self.par.smu == Par::default().smu && self.spasi_bor().is_some() {
            self.setel_blok(self.blok_bawaan(Tipe::Vein));
        }
    }
    /// Sebaran data bor (collar dan komposit) ditambah margin; bila ada block model yang dibuka, seluruh model itu juga masuk.
    pub fn aoi_bawaan(&self) -> Option<[f64; 6]> {
        let mut g = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
        for p in self.k.isi.iter().chain(self.lembar.iter().flat_map(|l| &l.k)).map(|k| k.p).chain(self.bor.collar.iter().map(|c| c.p)) {
            for d in 0..3 {
                g[2 * d] = g[2 * d].min(p[d]);
                g[2 * d + 1] = g[2 * d + 1].max(p[d]);
            }
        }
        let mut a = [g[0] - MARGIN[0], g[1] + MARGIN[0], g[2] - MARGIN[0], g[3] + MARGIN[0], g[4] - MARGIN[1], g[5] + MARGIN[2]].map(f64::round);
        if let Some(d) = &self.buka {
            (0..6).for_each(|k| a[k] = if k % 2 == 0 { a[k].min(d.kotak[k].floor()) } else { a[k].max(d.kotak[k].ceil()) });
        }
        a[0].is_finite().then_some(a)
    }
    pub fn aoi(&self) -> Option<[f64; 6]> {
        let bor = self.aoi_bawaan();
        let mut a = self.par.aoi.or(bor)?;
        let z = if self.par.sumber_z() == SumberZ::Bor { bor.map(|b| [b[4], b[5]]) } else { self.par.rl_poligon() };
        if let Some(z) = z {
            [a[4], a[5]] = z;
        }
        Some(a)
    }
    /// Blok dibuat dari wireframe di dalam AOI. Kerangka yang sama tidak menghapus hasil unsur lain.
    pub fn buat_kerangka(&mut self) -> Result<(), String> {
        let o = Kerangka { asal: self.par.asal, blok: self.par.blok(), sub: self.par.sub, aoi: self.aoi(), batas: self.par.batas(), lapangan: None };
        let (isi, c) = kerangka::bangun(&self.padat, self.topo.as_ref().map(|t| &t.1), &o)?;
        let sama = self.b_buatan && isi.len() == self.b.isi.len() && isi.iter().zip(&self.b.isi).all(|(a, b)| a.p == b.p && a.uk == b.uk && a.domain == b.domain);
        self.cat_kerangka = Some(c);
        if !sama {
            self.b = Sumber { nama: "dibuat dari wireframe".into(), catatan: Catatan { baris: isi.len(), tanpa_kadar: isi.len(), ..Default::default() }, isi };
            (self.b_buatan, self.b_density, self.krig) = (true, false, None);
            self.lapis[0] = false;
            self.lembar.iter_mut().for_each(|l| (l.nilai, l.krig) = (vec![], None));
            self.data_berubah();
        }
        Ok(())
    }
    /// Kalimat tentang wireframe yang tidak dibuatkan blok; `None` bila semuanya terisi. Pada model yang dibuka, bagian itu bisa saja
    /// sudah punya blok lama, jadi tidak disebut.
    pub fn teks_terpotong(&self) -> Option<String> {
        let c = self.cat_kerangka.as_ref().filter(|_| self.b_buatan)?;
        let l: Vec<String> = [(c.luar_aoi, "di luar AOI"), (c.atas_topo, "di atas topografi"), (c.luar_topo, "di luar jangkauan topografi")].into_iter().filter(|x| x.0 > 0.0).map(|(v, t)| format!("{} m³ {t}", crate::grafik::ribuan(v, 0))).collect();
        (!l.is_empty()).then(|| format!("Bagian wireframe tanpa blok: {}.", l.join(", ")))
    }

    // ------------------------------------------------------------ density dan kelas

    /// Density blok dari pengukuran; blok di luar jangkauannya memakai angka domain. Kolom density di CSV blok tidak disentuh.
    pub fn isi_density(&mut self) {
        if self.b_density && self.buka.is_none() {
            return;
        }
        let d = if self.par.tanpa_density_data || self.density.is_empty() { vec![None; self.b.isi.len()] } else { nw_core::density::per_blok(&self.density, &self.b.isi, &self.tanda, &self.padat, &self.par) };
        self.b.isi.iter_mut().zip(d).for_each(|(b, d)| b.density = d);
        // density di berkas menang; pengukuran hanya mengisi yang kosong
        if let Some(l) = &self.buka {
            self.b.isi.iter_mut().zip(&l.density).filter(|x| x.1.is_some()).for_each(|(b, d)| b.density = *d);
        }
    }
    /// Density yang dipakai menghitung tonase tiap blok.
    pub fn rapat(&self) -> Vec<f64> {
        let d: Vec<f64> = self.tanda.nama.iter().map(|n| self.par.domain.get(n).map_or(f64::NAN, |p| p.density)).collect();
        self.b.isi.iter().zip(&self.tanda.blok).map(|(b, t)| b.density.or_else(|| t.map(|t| d[t as usize])).unwrap_or(f64::NAN)).collect()
    }
    /// Unsur penentu kelas: pilihan pemakai, atau unsur yang sedang dikerjakan.
    pub fn unsur_kelas(&self) -> &str {
        if self.par.unsur_kelas.is_empty() { &self.par.unsur } else { &self.par.unsur_kelas }
    }
    /// Kelas tiap blok dari mutu kriging unsur penentu.
    pub fn isi_kelas(&mut self) {
        let a = self.par.ambang;
        let nilai = |m: &Option<Mutu>| Some(a.nilai(m.as_ref()?));
        self.golongan = if self.unsur_kelas() == self.par.unsur {
            self.mutu.iter().map(nilai).collect()
        } else {
            self.lembar.iter().find(|l| l.unsur == self.par.unsur_kelas).map_or(vec![], |l| l.mutu.iter().map(nilai).collect())
        };
        self.golongan.resize(self.b.isi.len(), None);
        self.kelas_lama();
        (self.tonase, self.beda) = (None, None);
        self.kotor = true;
    }

    /// Domain yang maksimum kompositnya (pass 1) di bawah syarat Indicated, sehingga blok pass itu tidak mungkin lebih dari Inferred.
    pub fn kelas_mentok(&self) -> Option<(String, usize)> {
        let u = self.unsur_kelas();
        let p = if u == self.par.unsur { self.krig.as_ref() } else { self.lembar.iter().find(|l| l.unsur == u).and_then(|l| l.krig.as_ref()) }?;
        p.domain.iter().filter(|(n, _)| self.tanda.nama.contains(n)).filter_map(|(n, d)| Some((n.clone(), d.pas.first()?.maks))).find(|x| x.1 < self.par.ambang.indicated.komposit)
    }

    // ------------------------------------------------------------ kriging semua unsur

    /// Variogram semua domain yang punya komposit sudah terisi untuk paling sedikit satu domain.
    fn bisa_kriging(p: &std::collections::BTreeMap<String, hitung::ParDomain>, t: &Tanda) -> bool {
        t.nama.iter().any(|n| p.get(n).is_some_and(|p| p.vario.periksa().is_ok()))
    }
    /// Unsur lain yang belum bisa ikut kriging karena variogramnya kosong.
    pub fn unsur_belum(&self) -> Vec<&str> {
        self.lembar.iter().filter(|l| !l.k.is_empty() && !self.par.lain.iter().any(|p| p.unsur == l.unsur && Self::bisa_kriging(&p.domain, &l.tanda))).map(|l| l.unsur.as_str()).collect()
    }
    /// Block model yang dibuka dipakai apa adanya; tanpa block model, kerangka blok dibuat dari wireframe.
    /// `semua` = unsur lain yang variogramnya sudah terisi ikut dikriging sesudahnya.
    pub fn mulai_kriging(&mut self, setel: bool, semua: bool) {
        let siap = if self.par.lingkup == Lingkup::Boundary && self.par.poligon.is_empty() {
            Err("Belum ada boundary. Gambar poligonnya di tab AOI, atau buka .str / .dxf berisi garis.".into())
        } else if self.memperbarui() {
            self.siapkan_pembaruan()
        } else {
            self.lepas_model();
            self.buat_kerangka()
        };
        if let Err(e) = siap {
            return self.gagal(e);
        }
        self.isi_density();
        if self.par.unsur_kelas.is_empty() && !self.lembar.is_empty() {
            self.par.unsur_kelas = self.par.unsur.clone();
        }
        let belum: Vec<String> = self.unsur_belum().into_iter().map(String::from).collect();
        let sisa = if semua { self.lembar.iter().filter(|l| !l.k.is_empty() && !belum.contains(&l.unsur)).map(|l| l.unsur.clone()).rev().collect() } else { vec![] };
        let pesan = if semua { belum.iter().map(|u| format!("{u} dilewati: variogram belum diisi")).collect() } else { vec![] };
        self.antrean = Some(Antrean { sisa, kembali: self.par.unsur.clone(), setel, pesan });
        if let Err(e) = self.kriging_unsur() {
            self.antrean = None;
            self.gagal(e);
        }
    }
    fn kriging_unsur(&mut self) -> Result<(), String> {
        let setel = self.antrean.as_ref().is_some_and(|a| a.setel);
        let induk = self.b_buatan.then(|| (self.par.asal, self.par.blok())).or_else(|| self.buka.as_ref()?.induk());
        let k = Kriging::siapkan_induk(&self.k.isi, &self.b.isi, &*self.tanda_kriging()?, &self.par, setel, induk)?;
        (self.kerja, self.pesan, self.krig_setel) = (Some(Kerja::Kriging(Box::new(k))), None, setel);
        self.langkah_awal(64);
        Ok(())
    }
    /// Kriging satu unsur selesai: hasil disimpan, lalu unsur berikutnya atau kembali ke unsur semula.
    pub(crate) fn kriging_selesai(&mut self, k: Kriging, lewat: String) {
        let (n, kosong) = self.tulis_kriging(&k);
        // kerangka dan pengaturan bersama tetap yang di layar; kriging hanya mengubah pencarian domain
        self.par = k.par().clone();
        (self.krig, self.krig_basi, self.silang) = (Some(self.par.clone()), false, None);
        self.hitung();
        let r = nw_core::js::ribuan;
        let t = if kosong > 0 { format!(", {} tidak terjangkau", r(kosong)) } else { String::new() };
        let mut a = self.antrean.take().unwrap_or(Antrean { sisa: vec![], kembali: self.par.unsur.clone(), setel: false, pesan: vec![] });
        let galat = self.pesan.take().filter(|p| !p.0).map_or(String::new(), |p| format!("; {}", p.1));
        a.pesan.insert(a.pesan.len(), format!("{}: {} blok terisi{t}{lewat}{galat}", self.par.unsur, r(n - kosong)));
        while let Some(u) = a.sisa.pop() {
            self.pindah(&u);
            self.antrean = Some(a);
            match self.kriging_unsur() {
                Ok(()) => return,
                Err(e) => {
                    a = self.antrean.take().unwrap();
                    a.pesan.push(format!("{u} dilewati: {e}"));
                }
            }
        }
        self.ganti_unsur(&a.kembali);
        self.isi_kelas();
        a.pesan.extend(self.catatan_pembaruan());
        let ada = self.hasil.is_some();
        self.pesan = Some((ada, format!("Kriging selesai. {}{}", a.pesan.join("; "), self.teks_terpotong().map_or(String::new(), |t| format!(". {t}")))));
        if ada {
            self.tab = Tab::Kalibrasi;
        }
    }

    // ------------------------------------------------------------ validasi dan ekspor

    pub fn mulai_silang(&mut self, cara: Sembunyi) {
        match Silang::siapkan(&self.k.isi, &self.tanda, &self.par, cara) {
            Ok(s) => {
                (self.kerja, self.pesan) = (Some(Kerja::Silang(cara, Box::new(s))), None);
                self.langkah_awal(64);
            }
            Err(e) => self.gagal(e),
        }
    }
    /// Menjalankan `f` dengan lembar semua unsur (yang dikerjakan lebih dulu), density, dan kelas.
    pub fn dengan_lembar<R>(&mut self, f: impl FnOnce(&App, &[lapor::Lembar], &[f64]) -> R) -> R {
        // hasil unsur lain yang basi dihitung ulang dulu
        let aktif = self.par.unsur.clone();
        let pesan = self.pesan.clone();
        for u in self.lembar.iter().filter(|l| l.basi && l.krig.is_some()).map(|l| l.unsur.clone()).collect::<Vec<_>>() {
            self.ganti_unsur(&u);
        }
        self.ganti_unsur(&aktif);
        self.pesan = pesan;
        let a: &App = self;
        let mut l = vec![lapor::Lembar {
            unsur: &a.par.unsur,
            persen: a.par.persen,
            kadar: a.b.isi.iter().map(|b| b.kadar).collect(),
            pas: a.b.isi.iter().map(|b| b.pas.as_str()).collect(),
            nn: a.hasil.as_ref().map_or(&[], |h| &h.nn),
            mutu: &a.mutu,
            sim: a.sim.as_ref(),
            luc: a.luc.as_ref(),
        }];
        l.extend(a.lembar.iter().filter(|l| l.nilai.iter().any(|n| n.0.is_some())).map(|l| lapor::Lembar {
            unsur: &l.unsur,
            persen: l.persen,
            kadar: l.nilai.iter().map(|n| n.0).collect(),
            pas: l.nilai.iter().map(|n| n.1.as_str()).collect(),
            nn: l.hasil.as_ref().map_or(&[], |h| &h.nn),
            mutu: &l.mutu,
            sim: l.sim.as_ref(),
            luc: l.luc.as_ref(),
        }));
        f(a, &l, &a.rapat())
    }
    pub fn csv_blok(&mut self) -> String {
        self.dengan_lembar(|a, l, d| {
            let mut x = lapor::atribut(&a.b.isi, &a.tanda, l, d, &a.golongan);
            a.isi_mutu_lama(&mut x);
            lapor::blok(&a.b.isi, &x)
        })
    }
    pub fn mdl_blok(&mut self, nama: &str) -> Result<Vec<u8>, String> {
        if self.buka.as_ref().is_some_and(|b| b.berkas.is_some()) {
            return self.mdl_pembaruan(nama);
        }
        self.dengan_lembar(|a, l, d| nw_core::mdl::tulis(nama, &a.b.isi, &lapor::atribut(&a.b.isi, &a.tanda, l, d, &a.golongan)))
    }
    pub fn csv_sumber_daya(&mut self) -> String {
        self.dengan_lembar(|a, l, d| lapor::sumber_daya(&a.b.isi, &a.tanda, l, d, &a.golongan, 0, &a.par.cutoff, &a.par.ambang))
    }
    /// Lebar irisan swath: tiga blok induk, dibatasi supaya paling banyak 60 irisan.
    pub fn lebar_swath(&self) -> [f64; 3] {
        let uk = if let Some(i) = self.buka.as_ref().and_then(|b| b.induk()) { i.1 } else if self.b_buatan { self.par.blok() } else { self.b.isi.first().map_or(self.par.smu, |b| b.uk) };
        let g = self.b.isi.iter().fold([[f64::INFINITY, f64::NEG_INFINITY]; 3], |g, b| [0, 1, 2].map(|d| [g[d][0].min(b.p[d]), g[d][1].max(b.p[d])]));
        [0, 1, 2].map(|d| uk[d] * ((g[d][1] - g[d][0]) / uk[d] / 60.0).ceil().max(3.0))
    }
    pub fn csv_validasi(&self) -> Option<String> {
        let s = self.silang.as_ref().map(|s| s.1.as_slice());
        Some(lapor::validasi(&self.k.isi, &self.b.isi, &self.tanda, self.hasil.as_ref()?, &self.par, &self.padat, self.lebar_swath(), s))
    }
    /// Volume, tonase, dan kadar per kelas pada satu cut-off; dipakai panel klasifikasi.
    pub fn tonase_kelas(&mut self, cutoff: f64) -> Vec<TonaseKelas> {
        self.dengan_lembar(|a, l, d| {
            let mut o: Vec<TonaseKelas> = vec![];
            for r in lapor::tonase(&a.b.isi, &a.tanda, l, d, &a.golongan, 0, cutoff) {
                let i = o.iter().position(|x| x.0 == r.kelas).unwrap_or_else(|| {
                    o.push((r.kelas, 0, 0.0, vec![Default::default(); r.unsur.len()]));
                    o.len() - 1
                });
                (o[i].1, o[i].2) = (o[i].1 + r.blok, o[i].2 + r.ton);
                o[i].3.iter_mut().zip(&r.unsur).for_each(|(a, b)| (a.ton, a.metal) = (a.ton + b.ton, a.metal + b.metal));
            }
            o.sort_by_key(|x| x.0.map_or(9, |k| k as u8));
            o
        })
    }

    // ------------------------------------------------------------ topografi

    /// Wireframe ke-`i` menjadi topografi; topografi lama (bila ada) kembali menjadi wireframe.
    pub fn jadikan_topo(&mut self, i: usize) {
        let baru = (self.mesh.remove(i), self.padat.remove(i));
        self.lepas_topo();
        self.topo = Some(baru);
        self.par.dari_wireframe &= !self.mesh.is_empty();
        self.data_berubah();
    }
    pub fn lepas_topo(&mut self) {
        if let Some((m, p)) = self.topo.take() {
            self.mesh.push(m);
            self.padat.push(p);
        }
    }
}

/// Permukaan terbuka yang namanya menyebut topografi.
pub fn mirip_topo(nama: &str, tepi_terbuka: usize) -> bool {
    let n = nama.to_lowercase();
    tepi_terbuka > 0 && ["topo", "surface", "permukaan"].iter().any(|k| n.contains(k))
}
pub fn volume(b: &[Blok]) -> f64 {
    b.iter().map(|b| b.uk[0] * b.uk[1] * b.uk[2]).sum()
}
impl App {
    pub(crate) fn ke(&mut self, s: Simpul, t: Tab) {
        (self.simpul, self.tab) = (s, t);
    }
}
