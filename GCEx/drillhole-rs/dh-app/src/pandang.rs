//! Area gambar: 3D, Level plan, Penampang, Log, dan kotak di atasnya (legenda, kompas, skala, bilah sayatan).
use crate::bahasa::tr;
use crate::kamera::{Kamera, P3, Pandang2, Proyeksi};
use crate::render3d::{Gambar, Ruas, Titik};
use crate::{App, Kerja, Tab, tema};
use dh_core::bor::Bor;
use dh_core::mesh::Mesh;
use dh_core::blok::irisan;
use dh_core::sayatan::{Bidang, Slab};
use dh_core::spasial::{iris, terang};
use dh_core::statistik::{Kelas, Statistik, WARNA};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
use eframe::egui_wgpu;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

type KunciSlab = [u64; 7];
/// model, atribut, kelas terendah, tampak
type KunciBlok = (usize, String, usize, bool);
#[derive(PartialEq, Clone)]
struct Kunci {
    bor: usize,
    unsur: usize,
    batas: Vec<f64>,
    slab: Option<KunciSlab>,
    pilih: Option<usize>,
    tampil: bool,
    muka: u64,
    blok: Option<KunciBlok>,
    /// mode terang menggelapkan ruas yang berwarna terang
    gelap: bool,
}
#[derive(Default)]
struct Simpan<T> {
    kunci: Option<Kunci>,
    isi: Arc<T>,
}
/// Kamera dan hasil hitungan yang disimpan antar-frame.
pub struct Gambaran {
    pub kam: Kamera,
    /// Level plan, Penampang
    pub p2: [Pandang2; 2],
    /// 3D, Level plan, Penampang
    pub paskan: [bool; 3],
    /// titik lokal di bawah kursor
    pub kursor: Option<P3>,
    pub px_per_m: f32,
    ruas: [Simpan<Vec<Ruas>>; 2],
    versi_ruas: [u64; 2],
    /// nomor perubahan yang sudah digambar, nomor unggahan, segitiganya
    muka: (u64, u64, Arc<Vec<Titik>>),
    pub blok: crate::blok::Gambaran,
    versi_padat: [u64; 2],
    padat: [Simpan<Vec<Titik>>; 2],
    stat: [Simpan<Option<Statistik>>; 2],
}
impl Default for Gambaran {
    fn default() -> Self {
        Gambaran { kam: Kamera::default(), p2: Default::default(), paskan: [true; 3], kursor: None, px_per_m: 0.0, ruas: Default::default(), versi_ruas: [0; 2], muka: Default::default(), blok: Default::default(), versi_padat: [0; 2], padat: Default::default(), stat: Default::default() }
    }
}

/// Nomor isi buffer kartu grafis; unik selama aplikasi terbuka, karena buffernya dipakai bergantian oleh semua proyek.
pub fn nomor_baru() -> u64 {
    static N: AtomicU64 = AtomicU64::new(1);
    N.fetch_add(1, Ordering::Relaxed)
}
pub fn langkah(kasar: f64) -> f64 {
    let p = 10f64.powf(kasar.max(1e-6).log10().floor());
    [1.0, 2.0, 5.0].into_iter().map(|k| k * p).find(|v| *v >= kasar).unwrap_or(10.0 * p)
}
pub fn tanda(lo: f64, hi: f64, l: f64) -> impl Iterator<Item = f64> {
    ((lo / l).ceil() as i64..=(hi / l).floor() as i64).take(200).map(move |k| k as f64 * l)
}
pub fn warna_kelas(i: usize) -> Color32 {
    let [r, g, b] = WARNA[i.min(WARNA.len() - 1)];
    Color32::from_rgb(r, g, b)
}
/// Warna kode litologi menurut urutannya; tetap sama selama berkasnya sama.
pub fn warna_kode(i: usize) -> Color32 {
    const W: [u32; 12] = [0xB08D6A, 0x6F9BC8, 0x8DB07A, 0xC9A35B, 0xA583B8, 0x66AFA8, 0xC77F78, 0x8A8FA3, 0xB7B06C, 0x7F8FCB, 0xCB8FAE, 0x7E9C8C];
    let x = W[i % W.len()];
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
pub fn f3(p: P3) -> [f32; 3] {
    p.map(|v| v as f32)
}

/// Garis tiap lubang dan interval assay-nya; kelas tinggi digambar terakhir.
pub fn susun_ruas(b: &Bor, unsur: usize, kelas: &Kelas, slab: Option<&Slab>, pilih: Option<usize>) -> Vec<Ruas> {
    let potong = |a: P3, c: P3| slab.map_or(Some([a, c]), |s| s.potong(a, c));
    let mut r = vec![];
    for (i, l) in b.lubang.iter().enumerate() {
        let on = pilih == Some(i);
        let (w, t) = if on { ([255, 255, 255, 255], 9.0) } else { ([0x8c, 0x90, 0x9a, 255], 1.2) };
        for s in l.garis().windows(2) {
            if let Some([a, c]) = potong(s[0], s[1]) {
                r.push(Ruas { a: f3(a), b: f3(c), warna: w, tebal: t });
            }
        }
        if potong(l.collar, l.collar).is_some() {
            r.push(Ruas { a: f3(l.collar), b: f3(l.collar), warna: [0xe6, 0xe7, 0xea, 255], tebal: if on { 9.0 } else { 4.0 } });
        }
    }
    let mut assay: Vec<(usize, Ruas)> = vec![];
    for (i, l) in b.lubang.iter().enumerate() {
        for a in &l.assay {
            let v = a.kadar.get(unsur).copied().unwrap_or(f64::NAN);
            if !v.is_nan()
                && let Some([p, q]) = potong(a.p[0], a.p[1])
            {
                let k = kelas.dari(v);
                let [x, y, z] = WARNA[k.min(WARNA.len() - 1)];
                assay.push((k, Ruas { a: f3(p), b: f3(q), warna: [x, y, z, 255], tebal: if k > 0 || pilih == Some(i) { 4.5 } else { 2.0 } }));
            }
        }
    }
    assay.sort_by_key(|a| a.0);
    r.extend(assay.into_iter().map(|a| a.1));
    r
}

/// Ruas berwarna terang supaya terbaca di atas kertas dan di mode terang.
pub fn gelapkan(r: &mut Ruas) {
    if r.warna[..3].iter().all(|c| *c > 200) {
        r.warna = [0x33, 0x36, 0x3e, 255];
    }
}

/// Perpotongan bidang sayatan dengan kotak data: sudut berurutan.
fn segi(s: &Bidang, pos: f64, g: &[f64; 6]) -> Vec<P3> {
    irisan(&s.rangka(), pos, &std::array::from_fn(|i| [g[i & 1], g[2 + (i >> 1 & 1)], g[4 + (i >> 2 & 1)]]))
}

pub struct Kena {
    pub lubang: usize,
    pub dalam: f64,
    pub p: P3,
}
/// Lubang terdekat dari kursor, paling jauh 9 poin.
pub fn cari(b: &Bor, slab: Option<&Slab>, k: Pos2, ke: impl Fn(P3) -> Option<Pos2>) -> Option<Kena> {
    let mut hasil: Option<(f32, Kena)> = None;
    for (i, l) in b.lubang.iter().enumerate() {
        let g = l.garis();
        let mut d0 = 0.0;
        for s in g.windows(2) {
            let pj = jarak(s[0], s[1]);
            if let Some([a, c]) = slab.map_or(Some([s[0], s[1]]), |x| x.potong(s[0], s[1]))
                && let (Some(p), Some(q)) = (ke(a), ke(c))
            {
                let v = q - p;
                let t = if v.length_sq() > 1e-6 { ((k - p).dot(v) / v.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
                let d = (p + v * t - k).length();
                if d < 9.0 && hasil.as_ref().is_none_or(|h| d < h.0) {
                    let x = [0, 1, 2].map(|j| a[j] + (c[j] - a[j]) * t as f64);
                    hasil = Some((d, Kena { lubang: i, dalam: d0 + jarak(s[0], x), p: x }));
                }
            }
            d0 += pj;
        }
    }
    hasil.map(|h| h.1)
}
fn jarak(a: P3, b: P3) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

impl Kerja {
    /// Bidang dan posisi yang dipakai gambar 2D pada tab ini.
    pub fn sayatan(&self) -> (Bidang, f64) {
        if self.tab == Tab::Denah { (Bidang { dip: 0.0, ..self.bidang }, self.elevasi) } else { (self.bidang, if self.bidang.datar() { self.elevasi } else { self.pos }) }
    }
    pub fn slab(&self) -> Slab {
        let (b, p) = self.sayatan();
        Slab::baru(&b, p, self.tebal)
    }
    fn kunci(&self, slab: bool, pilih: bool) -> Kunci {
        let (b, p) = self.sayatan();
        let s = [b.dip, b.dip_az, b.pusat[0], b.pusat[1], b.pusat[2], p, self.tebal].map(f64::to_bits);
        Kunci { bor: Arc::as_ptr(&self.bor) as usize, unsur: self.unsur, batas: self.kelas.batas.clone(), slab: slab.then_some(s), pilih: self.lubang.filter(|_| pilih), tampil: self.tampil_bor, gelap: tema::gelap(), muka: self.versi_muka, blok: self.bm_lihat().map(|b| (Arc::as_ptr(&b.m) as usize, b.atribut.clone(), b.mulai, b.tampak)) }
    }
    /// `None` bila project tidak punya unsur.
    pub fn statistik(&mut self, slab: bool) -> Arc<Option<Statistik>> {
        let k = Some(Kunci { tampil: true, muka: 0, blok: None, ..self.kunci(slab, false) });
        if self.g.stat[slab as usize].kunci != k {
            let s = self.slab();
            let h = (self.unsur < self.bor.unsur.len()).then(|| Statistik::hitung(&self.bor, self.unsur, &self.kelas, slab.then_some(&s)));
            self.g.stat[slab as usize] = Simpan { kunci: k, isi: Arc::new(h) };
        }
        self.g.stat[slab as usize].isi.clone()
    }
    fn ruas(&mut self, area: usize, slab: bool) -> (u64, Arc<Vec<Ruas>>) {
        let k = Some(self.kunci(slab, true));
        if self.g.ruas[area].kunci != k {
            let s = self.slab();
            // di 2D tepi blok paling bawah, lalu garis topografi dan wireframe, lalu lubang bor
            let mut isi = if area == 1 { self.iris_blok().1 } else { vec![] };
            if slab {
                isi.extend(self.garis_muka(&s));
            }
            let s = slab.then_some(&s);
            if self.tampil_bor {
                isi.extend(self.model.pita(&self.bor, s));
                isi.extend(susun_ruas(&self.bor, self.unsur, &self.kelas, s, self.lubang));
            }
            isi.extend(self.model.garis(s));
            if !tema::gelap() {
                isi.iter_mut().for_each(gelapkan);
            }
            self.g.versi_ruas[area] = nomor_baru();
            self.g.ruas[area] = Simpan { kunci: k, isi: Arc::new(isi) };
        }
        (self.g.versi_ruas[area], self.g.ruas[area].isi.clone())
    }
    /// Block model untuk satu area gambar: sisi blok di 3D, penampang blok di 2D.
    fn padat(&mut self, area: usize) -> (u64, Arc<Vec<Titik>>) {
        let k = Some(self.kunci(area == 1 || self.potong, false));
        if self.g.padat[area].kunci != k {
            let isi = if area == 0 { self.sisi_blok() } else { Arc::new(self.iris_blok().0) };
            self.g.versi_padat[area] = nomor_baru();
            self.g.padat[area] = Simpan { kunci: k, isi };
        }
        (self.g.versi_padat[area], self.g.padat[area].isi.clone())
    }
    /// Garis potong topografi dan wireframe dengan bidang tengah sayatan.
    pub fn garis_muka(&self, s: &Slab) -> Vec<Ruas> {
        self.permukaan().into_iter().flat_map(|(m, [r, g, b], _)| iris(m, self.bor.offset, s).into_iter().map(move |[a, c]| Ruas { a: f3(a), b: f3(c), warna: [r, g, b, 255], tebal: 1.8 })).collect()
    }
    /// Semua permukaan yang tampak: topografi, pit, wireframe, solid domain, grade shell.
    fn permukaan(&self) -> Vec<(&Mesh, [u8; 3], f64)> {
        self.muka.iter().filter(|t| t.muka.tampak).map(|t| (&*t.muka.m, t.muka.warna, t.muka.op)).chain(self.model.muka()).collect()
    }
    /// Segitiga semua permukaan untuk 3D.
    pub fn isi_muka(&mut self) -> (u64, Arc<Vec<Titik>>) {
        if self.g.muka.0 != self.versi_muka {
            let o = self.bor.offset;
            let mut isi: Vec<Titik> = self.permukaan().into_iter().flat_map(|(m, warna, op)| {
                m.t.iter().zip(terang(m)).flat_map(move |(s, k)| {
                    let w = warna.map(|c| (c as f64 * k) as u8);
                    s.map(|i| {
                        let p = m.v[i as usize];
                        Titik { pos: f3([p[0] - o[0], p[1] - o[1], p[2]]), warna: [w[0], w[1], w[2], (op * 255.0) as u8] }
                    })
                })
            }).collect();
            isi.extend(self.model.isi_gt());
            self.g.muka = (self.versi_muka, nomor_baru(), Arc::new(isi));
        }
        (self.g.muka.1, self.g.muka.2.clone())
    }
    pub fn gambar_3d(&mut self, pr: &Proyeksi, l: Rect) -> Gambar {
        let (versi, ruas) = self.ruas(0, self.potong);
        let padat = self.padat(0);
        // Slicer: permukaan tampak sebagai garis potongnya
        let muka = if self.potong { Default::default() } else { self.isi_muka() };
        Gambar { area: 0, mvp: pr.mvp.as_mat4(), layar: l.size().into(), versi, ruas, segitiga: vec![], muka, padat, dua_d: false }
    }
    pub fn gambar_2d(&mut self, v: &Pandang2, l: Rect) -> Gambar {
        let (b, pos) = self.sayatan();
        let g = b.rangka();
        let (versi, ruas) = self.ruas(1, true);
        let padat = self.padat(1);
        let (sumbu, pusat) = if g.datar { ([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], g.n], [0.0, 0.0, pos]) } else { ([g.u, g.w.map(|x| -x), g.n], [0, 1, 2].map(|i| g.c[i] + g.n[i] * pos)) };
        let mvp = v.mvp(l, 1.0, sumbu, pusat, [0.0; 2], self.tebal.max(1.0)).as_mat4();
        Gambar { area: 1, mvp, layar: l.size().into(), versi, ruas, segitiga: vec![], muka: Default::default(), padat, dua_d: true }
    }
    /// Batas semua data di bidang sayatan.
    pub fn rentang_2d(&self) -> [f64; 4] {
        let (g, b) = (self.sayatan().0.rangka(), &self.bor.batas);
        (0..8usize).map(|i| g.datar2([b[i & 1], b[2 + (i >> 1 & 1)], b[4 + (i >> 2)]])).fold([f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY], |m, q| [m[0].min(q[0]), m[1].max(q[0]), m[2].min(q[1]), m[3].max(q[1])])
    }
    /// Sumbu mendatar dan tegak: nama, tanda, dan nilai di titik nolnya.
    pub fn sumbu_2d(&self) -> [(&'static str, f64, f64); 2] {
        let (b, pos) = self.sayatan();
        let (g, off) = (b.rangka(), self.bor.offset);
        // sumbu mendatar: E atau N bila searah, selain itu jarak dari pusat
        let x = if g.datar || g.u[0].abs() > 0.9999 {
            ("E", if g.datar { 1.0 } else { g.u[0].signum() }, off[0] + g.c[0])
        } else if g.u[1].abs() > 0.9999 {
            ("N", g.u[1].signum(), off[1] + g.c[1])
        } else {
            ("Jarak", 1.0, 0.0)
        };
        // sumbu tegak: N di denah, RL di penampang
        [x, if g.datar { ("N", 1.0, off[1]) } else { ("RL", -g.w[2], g.c[2] + g.n[2] * pos) }]
    }
    /// Arah di ujung kiri dan kanan penampang.
    pub fn ujung_2d(&self) -> [&'static str; 2] {
        let g = self.sayatan().0.rangka();
        let az = g.u[0].atan2(g.u[1]).to_degrees().rem_euclid(360.0);
        [mata_angin(az + 180.0), mata_angin(az)]
    }
    /// Geser sayatan sejauh `k` kali tebalnya.
    pub fn geser_sayatan(&mut self, k: f64) {
        let (b, p) = self.sayatan();
        let [lo, hi] = b.rentang(&self.bor.batas);
        self.setel_pos((p + k * self.tebal).clamp(lo, hi));
    }
    pub fn setel_pos(&mut self, p: f64) {
        if self.sayatan().0.datar() { self.elevasi = p } else { self.pos = p }
    }
    pub fn setel_arah(&mut self, dip: f64, az: f64) {
        self.bidang = Bidang { dip, dip_az: az, ..self.bidang };
        let [lo, hi] = self.bidang.rentang(&self.bor.batas);
        self.pos = self.pos.clamp(lo.min(0.0), hi.max(0.0));
        self.g.paskan[2] = true;
    }
}

pub fn kotak(ui: &egui::Ui, id: &str, di: Pos2, a: Align2, isi: impl FnOnce(&mut egui::Ui)) -> Rect {
    egui::Area::new(egui::Id::unique(id)).fixed_pos(di).pivot(a).constrain(false).show(ui.ctx(), |ui| {
        egui::Frame::new().fill(tema::atas().gamma_multiply(0.94)).stroke(Stroke::new(1.0, tema::garis())).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, isi);
    }).response.rect
}
/// Skala dan kompas (permintaan pemilik): tanpa latar dan border, bisa digeser ke mana saja di area gambar; klik ganda mengembalikannya.
fn melayang(ui: &egui::Ui, id: &str, di: Pos2, a: Align2, batas: Rect, geser: &mut egui::Vec2, isi: impl FnOnce(&mut egui::Ui)) {
    let r = egui::Area::new(egui::Id::unique(id)).fixed_pos(di + *geser).pivot(a).constrain_to(batas).sense(Sense::click_and_drag()).show(ui.ctx(), isi).response;
    if r.double_clicked() {
        *geser = egui::Vec2::ZERO;
    } else if r.dragged() {
        // dihitung dari letak yang tampak, jadi tidak ada geseran tersembunyi di luar tepi
        *geser = a.pos_in_rect(&r.rect) - di + r.drag_delta();
    }
    r.on_hover_cursor(egui::CursorIcon::Grab);
}
/// Tulisan berbayang gelap supaya terbaca di atas gambar tanpa latar.
fn tulis_bayang(ui: &mut egui::Ui, t: &str, f: FontId, w: Color32) {
    let g = ui.painter().layout_no_wrap(tr(t), f, w);
    let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
    bayang(ui.painter(), r.min, g);
}
pub fn bayang(p: &egui::Painter, di: Pos2, g: Arc<egui::Galley>) {
    for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
        p.add(egui::epaint::TextShape::new(di + d, g.clone(), tema::dasar()).with_override_text_color(tema::dasar()));
    }
    p.galley(di, g, tema::tx());
}
fn kecilkan(ui: &mut egui::Ui, t: &str, h: &str) -> bool {
    ui.spacing_mut().interact_size.y = 16.0;
    ui.add(egui::Button::new(tr(t)).small().fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).on_hover_text(tr(h)).clicked()
}
/// Kepala kotak dengan tombol kecilkan; `false` = tinggal tombolnya.
pub fn kepala(ui: &mut egui::Ui, judul: &str, buka: &mut bool) -> bool {
    let tombol = |ui: &mut egui::Ui, t: &str, h: String| ui.add(egui::Button::new(tr(t)).small().fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).on_hover_text(tr(h)).clicked();
    ui.spacing_mut().interact_size.y = 16.0;
    ui.horizontal(|ui| {
        if *buka {
            ui.label(tema::tebal(judul).size(12.5));
            ui.add_space(6.0);
            if tombol(ui, "−", format!("Kecilkan {}", judul.to_lowercase())) {
                *buka = false;
            }
        } else if tombol(ui, &format!("{judul} +"), format!("Tampilkan {}", judul.to_lowercase())) {
            *buka = true;
        }
    });
    *buka
}

impl App {
    pub fn semua(&mut self) {
        if let Some(k) = &mut self.kerja {
            k.g.paskan = [true; 3];
        }
    }
    pub fn arah(&mut self, v: P3) {
        let Some(k) = &mut self.kerja else { return };
        k.g.kam.arah(v);
        if !matches!(k.tab, Tab::TigaD | Tab::Split | Tab::Studio) {
            k.tab = Tab::TigaD;
        }
    }

    pub fn ui_pandang(&mut self, ui: &mut egui::Ui) {
        let l = ui.available_rect_before_wrap();
        self.layar = l;
        let Some(k) = &mut self.kerja else { return };
        if l.width() < 40.0 || l.height() < 40.0 {
            return;
        }
        k.g.kursor = None;
        if k.tab == Tab::Log {
            return self.ui_strip(ui);
        }
        if k.tab == Tab::Long {
            return self.ui_long(ui);
        }
        if k.tab == Tab::Geostat {
            return self.ui_geostat_tab(ui, l);
        }
        if k.tab == Tab::Lapor {
            return self.ui_lapor_tab(ui, l);
        }
        if k.tab == Tab::Lembar {
            return self.ui_lembar_tab(ui, l);
        }
        // Studio: bilah tahap dan status di atas, lalu gambar atau tabel tahapnya
        let studio = k.tab == Tab::Studio;
        let l = if studio {
            let Some(l) = self.ui_studio(ui, l) else { return };
            self.layar = l;
            l
        } else {
            l
        };
        let Some(k) = &mut self.kerja else { return };
        let tab = if studio { Tab::TigaD } else { k.tab };
        // lembar Layout mulai dari gambar yang terakhir dilihat
        if matches!(tab, Tab::Denah | Tab::Penampang | Tab::TigaD) {
            (k.lembar.isi, k.lembar.layar) = (tab, l.size());
        }
        let bilah = tab != Tab::TigaD || k.potong;
        match tab {
            Tab::Split => {
                let x = l.center().x;
                self.ui_3d(ui, Rect::from_min_max(l.min, pos2(x - 0.5, l.bottom())));
                self.ui_2d(ui, Rect::from_min_max(pos2(x + 0.5, l.top()), l.max));
                ui.painter().vline(x, l.y_range(), Stroke::new(1.0, tema::garis()));
            }
            Tab::TigaD => self.ui_3d(ui, l),
            _ => self.ui_2d(ui, l),
        }
        self.ui_legenda(ui, l.right_top() + vec2(-12.0, 12.0));
        let y = l.bottom() - if bilah && self.kotak.bilah { self.tinggi_bilah + 20.0 } else { 12.0 };
        // di gambar 2D angka koordinat berada di tepi kiri
        let x = if matches!(tab, Tab::Denah | Tab::Penampang) { 84.0 } else { 12.0 };
        self.ui_skala(ui, pos2(l.left() + x, y));
        self.ui_kompas(ui, pos2(l.right() - 12.0, y));
        if bilah {
            self.ui_bilah(ui, l);
        }
        let ketik = ui.ctx().egui_wants_keyboard_input();
        if let (Some(k), false) = (&mut self.kerja, ketik) {
            let d = ui.input(|i| i.key_pressed(egui::Key::PageUp) as i32 - i.key_pressed(egui::Key::PageDown) as i32);
            if d != 0 {
                k.geser_sayatan(d as f64);
            }
        }
    }

    fn ui_3d(&mut self, ui: &mut egui::Ui, l: Rect) {
        let Some(k) = &mut self.kerja else { return };
        let r = ui.interact(l, ui.scope_id().with("3d"), Sense::click_and_drag());
        if std::mem::take(&mut k.g.paskan[0]) {
            k.g.kam.muat(k.bor.batas, l, 1.0);
        }
        let kiri = r.dragged_by(egui::PointerButton::Primary);
        let shift = ui.input(|i| i.modifiers.shift);
        if r.dragged_by(egui::PointerButton::Secondary) || r.dragged_by(egui::PointerButton::Middle) || (kiri && shift) {
            k.g.kam.geser(r.drag_delta(), l, 1.0);
        } else if kiri {
            k.g.kam.putar(r.drag_delta());
        }
        if let Some(f) = gulir(ui, &r) {
            k.g.kam.dekat(f, r.hover_pos(), l, 1.0);
        }
        if r.double_clicked() {
            k.g.paskan[0] = true;
        }
        let p = ui.painter_at(l);
        let mut m = egui::Mesh::default();
        for (q, w) in [(l.left_top(), tema::langit()), (l.right_top(), tema::langit()), (l.right_bottom(), tema::dasar()), (l.left_bottom(), tema::dasar())] {
            m.colored_vertex(q, w);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        p.add(m);
        let pr = k.g.kam.proyeksi(l, 1.0);
        // bidang sayatan tampak bila sayatannya sedang dipakai
        let mut segitiga = vec![];
        if k.potong || k.tab == Tab::Split {
            let (b, pos) = k.sayatan();
            let s = segi(&b, pos, &k.bor.batas);
            let titik = |q: P3| Titik { pos: f3(q), warna: [0xf0, 0xa0, 0x30, 0x20] };
            segitiga = (1..s.len().saturating_sub(1)).flat_map(|i| [s[0], s[i], s[i + 1]]).map(titik).collect();
            for i in 0..s.len() {
                if let (Some(a), Some(c)) = (pr.titik(s[i]), pr.titik(s[(i + 1) % s.len()])) {
                    p.line_segment([a, c], Stroke::new(1.0, tema::kuning().gamma_multiply(0.7)));
                }
            }
        }
        p.add(egui_wgpu::Callback::new_paint_callback(l, Gambar { segitiga, ..k.gambar_3d(&pr, l) }));
        if k.model.og_tampil && !k.potong {
            for x in k.model.shoot() {
                if let Some(q) = pr.titik(x.s.p[1]) {
                    bayang(&p, q + vec2(6.0, -7.0), p.layout_no_wrap(tr(format!("{} {}", x.nama, tunjam(&x.s))), FontId::proportional(11.5), tema::tx()));
                }
            }
        }
        let s = k.potong.then(|| k.slab());
        self.sentuh(ui, &r, s.as_ref(), |q| titik_layar(&pr, q));
    }

    fn ui_2d(&mut self, ui: &mut egui::Ui, l: Rect) {
        let Some(k) = &mut self.kerja else { return };
        let (bid, pos) = k.sayatan();
        let g = bid.rangka();
        let slab = k.slab();
        let iv = if bid.datar() { 0 } else { 1 };
        let r = ui.interact(l, ui.scope_id().with("2d"), Sense::click_and_drag());
        if std::mem::take(&mut k.g.paskan[iv + 1]) || r.double_clicked() {
            k.g.p2[iv].muat(k.rentang_2d(), l, 1.0);
        }
        if r.dragged() {
            k.g.p2[iv].geser(r.drag_delta(), 1.0);
        }
        if let (Some(f), Some(c)) = (gulir(ui, &r), r.hover_pos()) {
            k.g.p2[iv].dekat(f, c, l, 1.0);
        }
        let v = k.g.p2[iv].clone();
        let p = ui.painter_at(l);
        p.rect_filled(l, 0.0, tema::dasar());
        // kisi koordinat
        let [a, c] = [v.dari_layar(l.left_bottom(), l, 1.0), v.dari_layar(l.right_top(), l, 1.0)];
        let lk = langkah(v.mpp * 90.0);
        let kisi = Stroke::new(1.0, tema::kisi());
        let tulis = |q: Pos2, al: Align2, t: String| { p.text(q, al, tr(t), FontId::proportional(11.0), tema::abu()); };
        let [(nama, s, o), tegak] = k.sumbu_2d();
        let (x0, x1) = (o + s * a[0], o + s * c[0]);
        for t in tanda(x0.min(x1), x0.max(x1), lk) {
            let x = v.ke_layar([(t - o) * s, 0.0], l, 1.0).x;
            p.vline(x, l.y_range(), kisi);
            tulis(pos2(x + 3.0, l.top() + 4.0), Align2::LEFT_TOP, format!("{nama} {}", tema::angka(t, 0)));
        }
        let (nama, s, o) = tegak;
        for t in tanda(o + s * a[1], o + s * c[1], if g.datar { lk } else { langkah(v.mpp * 60.0 * s) }) {
            let y = v.ke_layar([0.0, (t - o) / s], l, 1.0).y;
            p.hline(l.x_range(), y, kisi);
            if y > l.top() + 32.0 {
                tulis(pos2(l.left() + 4.0, y - 1.0), Align2::LEFT_BOTTOM, format!("{nama} {}", tema::angka(t, 0)));
            }
        }
        let gambar = k.gambar_2d(&v, l);
        let kosong = gambar.ruas.is_empty();
        let pusat = if g.datar { [0.0, 0.0, pos] } else { [0, 1, 2].map(|i| g.c[i] + g.n[i] * pos) };
        p.add(egui_wgpu::Callback::new_paint_callback(l, gambar));
        if !g.datar {
            // arah kedua ujung penampang
            let [kiri, kanan] = k.ujung_2d();
            for (x, al, t) in [(l.left() + 10.0, Align2::LEFT_CENTER, kiri), (l.right() - 10.0, Align2::RIGHT_CENTER, kanan)] {
                p.text(pos2(x, l.center().y), al, tr(t), tema::huruf_tebal(15.0), tema::kuning());
            }
        }
        if kosong {
            p.text(l.center(), Align2::CENTER_CENTER, tr("Tidak ada data bor di sayatan ini. Geser posisinya atau tambah tebalnya."), FontId::proportional(13.0), tema::abu());
        }
        if let Some(c) = r.hover_pos() {
            let q = v.dari_layar(c, l, 1.0);
            k.g.kursor = Some(if g.datar { [q[0], q[1], pos] } else { [0, 1, 2].map(|i| pusat[i] + g.u[i] * q[0] - g.w[i] * q[1]) });
        }
        let titik = k.g.kursor;
        if self.sentuh(ui, &r, Some(&slab), |q| Some(v.ke_layar(g.datar2(q), l, 1.0))) || r.dragged() {
            return;
        }
        // tidak ada lubang di bawah kursor: keterangan bloknya
        if let Some(k) = &mut self.kerja
            && let Some(i) = titik.and_then(|p| k.blok_di(p))
            && let Some(m) = k.bm_lihat().map(|b| b.m.clone())
        {
            r.on_hover_ui_at_pointer(|ui| crate::blok::keterangan(ui, &m, i));
        }
    }

    /// Keterangan di bawah kursor dan pilihan lubang dengan klik; `true` = ada lubang di sana.
    fn sentuh(&mut self, ui: &egui::Ui, r: &egui::Response, slab: Option<&Slab>, ke: impl Fn(P3) -> Option<Pos2>) -> bool {
        let Some(k) = &mut self.kerja else { return false };
        let Some(c) = r.hover_pos().filter(|_| k.tampil_bor && !r.dragged()) else { return false };
        let kena = cari(&k.bor, slab, c, &ke);
        if r.clicked() {
            k.lubang = kena.as_ref().map(|h| h.lubang);
            if let Some(h) = &kena {
                if k.tab != Tab::Studio {
                    k.pilih = "db";
                }
                let t = format!("Lubang {} dipilih", k.bor.lubang[h.lubang].id);
                self.panel_data = false;
                self.catat(true, t);
                return true;
            }
            return false;
        }
        let Some(h) = kena else { return false };
        k.g.kursor = Some(h.p);
        if let Some(q) = ke(h.p) {
            ui.painter_at(r.rect).circle_stroke(q, 6.0, Stroke::new(1.5, Color32::WHITE));
        }
        let b = k.bor.clone();
        let (u, kelas) = (k.unsur, k.kelas.clone());
        let dom = k.model.gm.di(&b.lubang[h.lubang].id, h.dalam).map(|i| k.model.gm.dom[i].nama.clone());
        r.clone().on_hover_ui_at_pointer(|ui| {
            keterangan(ui, &b, &h, u, &kelas);
            if let Some(d) = dom {
                ui.label(tr(format!("Domain: {d}")));
            }
        });
        true
    }

    fn ui_legenda(&mut self, ui: &egui::Ui, di: Pos2) {
        let Some(k) = &mut self.kerja else { return };
        let st = k.statistik(!matches!(k.tab, Tab::TigaD | Tab::Split | Tab::Studio) || k.potong);
        let buka = &mut self.kotak.legenda;
        kotak(ui, "legenda", di, Align2::RIGHT_TOP, |ui| {
            if !kepala(ui, "Legenda", buka) {
                return;
            }
            k.legenda_blok(ui);
            k.legenda_model(ui);
            let Some(s) = &*st else { return drop(ui.label(tema::redup("Tidak ada data assay"))) };
            ui.spacing_mut().interact_size.y = 16.0;
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(tema::redup(format!("Data bor, {}", k.bor.unsur[k.unsur])).size(12.0));
            for (i, j) in s.kelas.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(14.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(14.0, 4.0)), 1.0, warna_kelas(i));
                    ui.label(tr(k.kelas.nama(i).replace('.', ",")));
                    ui.label(tema::redup(tema::angka(j.n as f64, 0)).size(11.0));
                });
            }
        });
    }
    fn ui_skala(&mut self, ui: &egui::Ui, di: Pos2) {
        let Some(k) = &self.kerja else { return };
        let tiga = matches!(k.tab, Tab::TigaD | Tab::Split);
        let l = ui.max_rect();
        let mpp = if tiga { k.g.kam.mpp(l) } else { k.g.p2[(!k.sayatan().0.datar()) as usize].mpp };
        let (buka, batas) = (&mut self.kotak.skala, self.layar.shrink(6.0));
        melayang(ui, "skala", di, Align2::LEFT_BOTTOM, batas, &mut self.geser[0], |ui| {
            if !*buka {
                *buka = kecilkan(ui, "Skala +", "Tampilkan skala");
                return;
            }
            ui.spacing_mut().item_spacing.y = 3.0;
            // 1 poin = 1/96 inci
            let n = mpp * 96.0 / 0.0254;
            let b = 10f64.powf((n.log10() - 1.0).floor());
            ui.horizontal(|ui| {
                tulis_bayang(ui, &format!("Skala ≈ 1 : {}", tema::angka((n / b).round() * b, 0)), tema::huruf_tebal(12.5), tema::tx());
                *buka = !kecilkan(ui, "−", "Kecilkan skala");
            });
            let m = langkah(mpp * 80.0);
            let w = (m / mpp) as f32;
            let (r, _) = ui.allocate_exact_size(vec2(w, 6.0), Sense::hover());
            for i in 0..4 {
                let q = Rect::from_min_size(r.min + vec2(w / 4.0 * i as f32, 0.0), vec2(w / 4.0, 6.0));
                ui.painter().rect(q, 0.0, if i % 2 == 0 { tema::tx() } else { tema::atas() }, Stroke::new(1.0, tema::tx()), egui::StrokeKind::Inside);
            }
            let t = format!("{} m{}", tema::angka(m, if m < 1.0 { 1 } else { 0 }), if tiga && !k.g.kam.orto { " di pusat pandangan" } else { "" });
            tulis_bayang(ui, &tr(t), FontId::proportional(11.0), tema::tx());
        });
    }
    fn ui_kompas(&mut self, ui: &egui::Ui, di: Pos2) {
        let Some(k) = &self.kerja else { return };
        let utara = match k.tab {
            Tab::TigaD | Tab::Split => {
                let [r, u, _] = k.g.kam.basis();
                vec2(r.y as f32, -u.y as f32)
            }
            _ if k.sayatan().0.datar() => vec2(0.0, -1.0),
            _ => return, // penampang: arah ditulis di kedua ujungnya
        };
        let (buka, batas) = (&mut self.kotak.kompas, self.layar.shrink(6.0));
        melayang(ui, "kompas", di, Align2::RIGHT_BOTTOM, batas, &mut self.geser[1], |ui| {
            if !*buka {
                *buka = kecilkan(ui, "Kompas +", "Tampilkan kompas");
                return;
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                let (c, p) = (r.center(), ui.painter());
                let s = utara.rot90() * 5.0 / utara.length().max(0.2);
                for (t, w) in [(1.0, Color32::from_rgb(0xE0, 0x48, 0x3C)), (-1.0, Color32::from_rgb(0xC9, 0xCC, 0xD3))] {
                    p.add(egui::Shape::convex_polygon(vec![c + utara * 22.0 * t, c + s, c - s], w, Stroke::new(1.0, tema::dasar())));
                }
                let g = p.layout_no_wrap(crate::pandang::mata_angin(0.0).into(), tema::huruf_tebal(12.0), tema::tx());
                bayang(p, c + utara * 29.0 - g.size() / 2.0, g);
                *buka = !kecilkan(ui, "−", "Kecilkan kompas");
            });
        });
    }
    fn ui_bilah(&mut self, ui: &egui::Ui, l: Rect) {
        let Some(k) = &mut self.kerja else { return };
        let buka = &mut self.kotak.bilah;
        let r = kotak(ui, "bilah", l.center_bottom() + vec2(0.0, -10.0), Align2::CENTER_BOTTOM, |ui| {
            ui.set_max_width(l.width() - 44.0);
            ui.horizontal_wrapped(|ui| {
                if !*buka {
                    kepala(ui, "Sayatan", buka);
                    return;
                }
                let (b, mut p) = k.sayatan();
                if k.tab != Tab::Denah {
                    for (t, d, a, h) in [("B–T", 90.0, 180.0, "Penampang barat ke timur, dilihat ke utara"), ("U–S", 90.0, 90.0, "Penampang utara ke selatan, dilihat ke barat")] {
                        if ui.add(tema::sakelar(t, b.dip == d && b.dip_az == a)).on_hover_text(tr(h)).clicked() {
                            k.setel_arah(d, a);
                        }
                    }
                    let (mut d, mut a) = (b.dip, b.dip_az);
                    let x = angka(ui, &mut d, 0.0..=90.0, 0, "Dip ", "°", "Kemiringan bidang sayatan; 0 = mendatar");
                    let y = angka(ui, &mut a, 0.0..=360.0, 0, "ke ", "°", "Arah kemiringan (dip direction)");
                    if x || y {
                        k.setel_arah(d, a);
                    }
                }
                if ui.button("◀").on_hover_text(tr("Mundur sejauh tebal sayatan (PageDown)")).clicked() {
                    k.geser_sayatan(-1.0);
                }
                let [lo, hi] = b.rentang(&k.bor.batas);
                ui.spacing_mut().slider_width = 130.0;
                if ui.add(egui::Slider::new(&mut p, lo..=hi).show_value(false)).changed() {
                    k.setel_pos(p);
                }
                if ui.button("▶").on_hover_text(tr("Maju sejauh tebal sayatan (PageUp)")).clicked() {
                    k.geser_sayatan(1.0);
                }
                let (nama, ket) = if b.datar() { ("RL ", "Elevasi sayatan") } else { ("Geser ", "Jarak dari pusat data, tegak lurus bidang") };
                p = k.sayatan().1;
                if angka(ui, &mut p, lo..=hi, 1, nama, " m", ket) {
                    k.setel_pos(p);
                }
                angka(ui, &mut k.tebal, 0.1..=10000.0, 1, "Tebal ", " m", "Tebal sayatan");
                if ui.add(egui::Button::new("−").small().fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).on_hover_text(tr("Kecilkan bilah sayatan")).clicked() {
                    *buka = false;
                }
            });
        });
        self.tinggi_bilah = r.height();
    }

    /// Tab Log: kedalaman, kode geologi, dan kadar satu lubang.
    fn ui_strip(&mut self, ui: &mut egui::Ui) {
        let Some(k) = &mut self.kerja else { return };
        let i = k.lubang.unwrap_or(0).min(k.bor.lubang.len() - 1);
        let (b, u) = (k.bor.clone(), k.unsur);
        let h = &b.lubang[i];
        let n = b.lubang.len();
        egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("◀").on_hover_text(tr("Lubang sebelumnya")).clicked() {
                    k.lubang = Some((i + n - 1) % n);
                }
                if ui.button("▶").on_hover_text(tr("Lubang berikutnya")).clicked() {
                    k.lubang = Some((i + 1) % n);
                }
                ui.label(tema::tebal(&h.id).size(16.0));
                ui.label(tema::redup(format!("kedalaman {} m, {} interval assay", tema::angka(h.dasar, 1), h.assay.len())));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (t, f, x) in [("+", 1.4, "Perbesar"), ("−", 1.0 / 1.4, "Perkecil")] {
                        if ui.button(tr(t)).on_hover_text(tr(x)).clicked() {
                            k.g.px_per_m = (k.g.px_per_m * f).clamp(0.5, 200.0);
                        }
                    }
                });
            });
            if k.g.px_per_m == 0.0 {
                k.g.px_per_m = ((ui.available_height() - 60.0) / h.dasar.max(1.0) as f32).max(4.0);
            }
            let (pm, kelas) = (k.g.px_per_m, k.kelas.clone());
            let atr = b.atribut.iter().take(3).enumerate().collect::<Vec<_>>();
            let kol = |j: usize| 60.0 + 120.0 * j as f32;
            let xb = kol(atr.len());
            let (kepala, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
            let judul = |x: f32, t: &str| { ui.painter().text(kepala.left_center() + vec2(x, 0.0), Align2::LEFT_CENTER, tr(t), tema::huruf_tebal(12.0), tema::abu()); };
            judul(0.0, "Dalam (m)");
            for (j, a) in &atr {
                judul(kol(*j) + 4.0, &a.0);
            }
            judul(xb + 4.0, b.unsur.get(u).map_or("Tanpa assay", |s| s));
            let maks = h.assay.iter().filter_map(|a| a.kadar.get(u)).filter(|v| !v.is_nan()).fold(0.0, |m: f64, v| m.max(*v));
            egui::ScrollArea::vertical().auto_shrink(false).show_viewport(ui, |ui, vp| {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h.dasar as f32 * pm + 16.0), Sense::hover());
                let p = ui.painter();
                let o = r.min + vec2(0.0, 8.0);
                let y = |d: f64| o.y + d as f32 * pm;
                let tampak = |a: f64, c: f64| y(c) >= r.top() + vp.top() && y(a) <= r.top() + vp.bottom();
                let f = FontId::proportional(11.0);
                for d in tanda(0.0, h.dasar, langkah(28.0 / pm as f64)) {
                    p.hline(o.x..=r.right(), y(d), Stroke::new(1.0, tema::panel2()));
                    p.text(pos2(o.x + 44.0, y(d)), Align2::RIGHT_CENTER, tema::angka(d, 0), f.clone(), tema::abu());
                }
                for (j, a) in &atr {
                    // interval berurutan dengan kode yang sama digambar sebagai satu kotak
                    let sama = |x: &dh_core::bor::Geo, y: &dh_core::bor::Geo| x.kode[*j] == y.kode[*j] && (x.ke - y.dari).abs() < 0.01;
                    for g in h.geo.chunk_by(sama) {
                        let (d0, d1) = (g[0].dari, g[g.len() - 1].ke);
                        if let (Some(c), true) = (g[0].kode[*j], tampak(d0, d1)) {
                            let q = Rect::from_min_max(pos2(o.x + kol(*j), y(d0)), pos2(o.x + kol(*j) + 112.0, y(d1)));
                            p.rect_filled(q, 0.0, warna_kode(c as usize));
                            let q = q.intersect(ui.clip_rect());
                            if q.height() >= 11.0 {
                                p.with_clip_rect(q).text(q.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, tr(&a.1[c as usize]), tema::huruf_tebal(12.0), tema::atas());
                            }
                        }
                    }
                }
                let lebar = (r.right() - o.x - xb - 90.0).max(40.0);
                p.vline(o.x + xb, y(0.0)..=y(h.dasar), Stroke::new(1.0, tema::garis()));
                for a in h.assay.iter().filter(|a| tampak(a.dari, a.ke)) {
                    let v = a.kadar.get(u).copied().unwrap_or(f64::NAN);
                    if v.is_nan() {
                        continue;
                    }
                    let w = if maks > 0.0 { (v.max(0.0) / maks) as f32 * lebar } else { 0.0 }.max(1.5);
                    let c = kelas.dari(v);
                    p.rect_filled(Rect::from_min_max(pos2(o.x + xb, y(a.dari)), pos2(o.x + xb + w, y(a.ke) - if pm > 4.0 { 1.0 } else { 0.0 })), 0.0, warna_kelas(c));
                    if (a.ke - a.dari) as f32 * pm >= 11.0 {
                        p.text(pos2(o.x + xb + w + 5.0, y((a.dari + a.ke) / 2.0)), Align2::LEFT_CENTER, tema::angka(v, 3), f.clone(), if c == 0 { tema::abu() } else { tema::tx() });
                    }
                }
            });
        });
    }
}

/// "35° → 120°"
pub fn tunjam(s: &dh_core::oregeo::Sumbu) -> String {
    format!("{}° → {:03}°", tema::angka(s.plunge, 0), s.trend.round() as i64 % 360)
}
pub fn titik_layar(p: &Proyeksi, q: P3) -> Option<Pos2> {
    p.titik(q)
}
pub fn gulir(ui: &egui::Ui, r: &egui::Response) -> Option<f64> {
    if !r.hovered() {
        return None;
    }
    let (s, z) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
    let f = (-s as f64 * 0.0025).exp() / z as f64;
    (f != 1.0).then_some(f)
}
pub fn angka(ui: &mut egui::Ui, v: &mut f64, r: std::ops::RangeInclusive<f64>, desimal: usize, awal: &str, akhir: &str, ket: &str) -> bool {
    let d = egui::DragValue::new(v).range(r).speed(if desimal == 0 { 1.0 } else { 0.5 }).prefix(tr(awal)).suffix(tr(akhir)).update_while_editing(false).custom_formatter(move |x, _| tema::angka(x, desimal)).custom_parser(baca_angka);
    ui.add(d).on_hover_text(tr(ket)).changed()
}
/// Angka ketikan: `1.234,5`, `1234,5`, atau `1234.5`.
fn baca_angka(s: &str) -> Option<f64> {
    let s = s.trim().replace('−', "-");
    if s.contains(',') { s.replace('.', "").replace(',', ".").parse().ok() } else { s.parse().ok() }
}
pub fn mata_angin(az: f64) -> &'static str {
    [["U", "TL", "T", "TG", "S", "BD", "B", "BL"], ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]][crate::bahasa::kini()][((az.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8]
}
fn keterangan(ui: &mut egui::Ui, b: &Bor, h: &Kena, unsur: usize, kelas: &Kelas) {
    let l = &b.lubang[h.lubang];
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(tema::tebal(&l.id));
    ui.label(tema::redup(format!("Dalam {} m, RL {} m", tema::angka(h.dalam, 1), tema::angka(h.p[2], 1))));
    if let Some(a) = l.assay.iter().find(|a| (a.dari..=a.ke).contains(&h.dalam)) {
        ui.label(tr(format!("Interval {}–{} m{}", tema::angka(a.dari, 2), tema::angka(a.ke, 2), if a.sampel.is_empty() { String::new() } else { format!(", {}", a.sampel) })));
        for (i, u) in b.unsur.iter().enumerate().filter(|(i, _)| !a.kadar[*i].is_nan()) {
            let t = format!("{u}: {}", tema::angka(a.kadar[i], 3));
            ui.label(tr(if i == unsur { tema::tebal(t).color(warna_kelas(kelas.dari(a.kadar[i]))) } else { tema::redup(t) }));
        }
    }
    if let Some(g) = l.geo.iter().find(|g| (g.dari..=g.ke).contains(&h.dalam)) {
        for (i, (n, k)) in b.atribut.iter().enumerate() {
            if let Some(c) = g.kode[i] {
                ui.label(tema::redup(format!("{n}: {}", k[c as usize])));
            }
        }
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn angka_ketikan() {
        assert_eq!(["1.234,5", "1234.5", "−3", "x"].map(baca_angka), [Some(1234.5), Some(1234.5), Some(-3.0), None]);
    }
    #[test]
    fn arah_ujung_penampang() {
        assert_eq!([0.0, 45.0, 90.0, 135.0, 180.0, 270.0, 359.0].map(mata_angin), ["U", "TL", "T", "TG", "S", "B", "U"]);
    }
    #[test]
    fn bidang_di_kotak_data() {
        let b = Bidang { dip: 90.0, dip_az: 180.0, pusat: [5.0, 5.0, 5.0] };
        let s = segi(&b, 0.0, &[0.0, 10.0, 0.0, 10.0, 0.0, 10.0]);
        assert!(s.len() == 4 && s.iter().all(|p| (p[1] - 5.0).abs() < 1e-9), "{s:?}");
        assert!(segi(&b, 50.0, &[0.0, 10.0, 0.0, 10.0, 0.0, 10.0]).is_empty());
    }
}
