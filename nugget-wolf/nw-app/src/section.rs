//! Tab Section: cross dan long section, horizontal section, peta kadar dan tebal, beserta gambar dan laporan PDF-nya.
use crate::app::{App, Palet, Tab, WARNA_TOPO, Warna, kelas_ke, tanpa};
use crate::cetak::{self, A4, METER_PER_POIN, Pdf};
use crate::grafik::{self, Garis, Seri, Tanda, angka, ribuan};
use crate::panel::{baris, catatan, isian, persen, utama};
use crate::panel_blok::siluet;
use crate::tema::{self, tebal};
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Mesh, Painter, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};
use nw_core::mesh;
use nw_core::section::{Bidang, iris_blok, iris_mesh, jari, proyeksi};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Jenis {
    Cross,
    Long,
    Horizontal,
    Peta,
}
impl Jenis {
    const SEMUA: [(Jenis, &str); 4] = [(Jenis::Cross, "Cross section"), (Jenis::Long, "Long section"), (Jenis::Horizontal, "Horizontal"), (Jenis::Peta, "Peta tebal")];
    fn potongan(self) -> bool {
        matches!(self, Jenis::Cross | Jenis::Horizontal)
    }
    /// 0 = section tegak, 1 = mendatar
    fn arah(self) -> usize {
        matches!(self, Jenis::Horizontal | Jenis::Peta) as usize
    }
}
type Kunci = (Jenis, u64, [f64; 5], Option<usize>, bool, bool, Palet);
pub struct Section {
    pub jenis: Jenis,
    /// azimut cross section; `None` = tegak lurus strike wireframe. Long section selalu tegak lurus cross section
    pub az: Option<f64>,
    /// letak, lebar koridor bor, dan jarak antar section di laporan: tegak, mendatar. `None` = bawaan
    pub posisi: [Option<f64>; 2],
    pub koridor: [Option<f64>; 2],
    pub jarak: [Option<f64>; 2],
    /// vertical exaggeration; `None` = 1, atau lebih untuk lapisan tipis
    pub ve: Option<f64>,
    pub domain: Option<usize>,
    pub nama: bool,
    /// bagian laporan: cross, long, horizontal, peta, swath, grade-tonase
    pub bagian: [bool; 6],
    /// titik tengah dan meter per poin; `None` = muat semua
    pandang: Option<([f64; 2], f64)>,
    simpanan: Option<(Kunci, Rc<Vec<Panel>>)>,
}
impl Default for Section {
    fn default() -> Self {
        Section { jenis: Jenis::Cross, az: None, posisi: [None; 2], koridor: [None; 2], jarak: [None; 2], ve: None, domain: None, nama: true, bagian: [true; 6], pandang: None, simpanan: None }
    }
}

enum Legenda {
    Kelas(String, Vec<(Color32, String)>),
    /// tebal maksimum (m)
    Tebal(f64),
}
/// Isi satu gambar section dalam koordinat bidangnya (m).
struct Panel {
    judul: String,
    sumbu: [String; 2],
    blok: Vec<(Vec<[f64; 2]>, Color32)>,
    garis: Vec<([[f64; 2]; 2], Color32)>,
    jejak: Vec<[[f64; 2]; 2]>,
    /// komposit; `None` = titik hitam
    titik: Vec<([f64; 2], Option<Color32>)>,
    nama: Vec<([f64; 2], String)>,
    /// garis section di denah
    potong: Vec<([[f64; 2]; 2], String)>,
    batas: [[f64; 2]; 2],
    ve: f64,
    legenda: Legenda,
}

fn warna_tebal(t: f64) -> Color32 {
    const R: [[f64; 3]; 3] = [[220.0, 231.0, 250.0], [76.0, 135.0, 230.0], [20.0, 41.0, 90.0]];
    let x = t.clamp(0.0, 1.0) * 2.0;
    let i = (x as usize).min(1);
    let c = [0, 1, 2].map(|k| (R[i][k] + (R[i + 1][k] - R[i][k]) * (x - i as f64)) as u8);
    Color32::from_rgb(c[0], c[1], c[2])
}
/// A, B, ..., Z, AA, AB, ...
fn huruf(i: usize) -> String {
    let h = (b'A' + (i % 26) as u8) as char;
    if i < 26 { h.into() } else { format!("{}{h}", huruf(i / 26 - 1)) }
}
fn derajat(a: f64) -> String {
    format!("{}°", ribuan(a.rem_euclid(360.0), 0))
}
/// Skala bulat terdekat yang masih memuat gambarnya: 1:500, 1:1.000, 1:1.250, ...
fn skala_bulat(mpp: f64) -> f64 {
    let n = mpp / METER_PER_POIN;
    let p = 10f64.powf(n.log10().floor());
    [1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.5, 10.0].into_iter().map(|k| k * p).find(|s| *s >= n * (1.0 - 1e-9)).unwrap_or(n)
}

// ------------------------------------------------------------ menggambar

/// Ruang untuk judul, angka sumbu, dan nama sumbu di sekeliling bingkai.
const TEPI: [f32; 4] = [74.0, 24.0, 12.0, 38.0];
fn bingkai(r: Rect) -> Rect {
    Rect::from_min_max(r.min + vec2(TEPI[0], TEPI[1]), r.max - vec2(TEPI[2], TEPI[3]))
}
/// Meter per poin supaya `l` muat di bingkai berukuran `u`.
fn muat(l: &Panel, u: Vec2) -> f64 {
    ((l.batas[0][1] - l.batas[0][0]) / u.x.max(10.0) as f64).max((l.batas[1][1] - l.batas[1][0]) * l.ve / u.y.max(10.0) as f64)
}
/// Menggambar satu panel. `pas` = bingkai mengikuti isi (cetak); selain itu bingkai memenuhi `r`.
fn gambar(p: &Painter, r: Rect, l: &Panel, tengah: [f64; 2], mpp: f64, pas: bool) -> Rect {
    let mut f = bingkai(r);
    if pas {
        let u = vec2(((l.batas[0][1] - l.batas[0][0]) / mpp) as f32, ((l.batas[1][1] - l.batas[1][0]) * l.ve / mpp) as f32).min(f.size());
        f = Rect::from_min_size(pos2(f.center().x - u.x / 2.0, f.top()), u);
    }
    let s = |q: [f64; 2]| pos2(f.center().x + ((q[0] - tengah[0]) / mpp) as f32, f.center().y - ((q[1] - tengah[1]) * l.ve / mpp) as f32);
    let kecil = FontId::proportional(10.5);
    p.text(pos2(f.left(), f.top() - 6.0), Align2::LEFT_BOTTOM, &l.judul, FontId::new(11.5, FontFamily::Name(tema::TEBAL.into())), tema::tx());
    let q = p.with_clip_rect(p.clip_rect().intersect(f));
    // sumbu dan kisi
    let u = [f.width() as f64 * mpp, f.height() as f64 * mpp / l.ve];
    let poin = [f.width(), f.height()];
    for d in 0..2 {
        let lk = grafik::langkah(u[d], (poin[d] / [62.0, 34.0][d]).max(2.0) as f64);
        let (a, z) = (tengah[d] - u[d] / 2.0, tengah[d] + u[d] / 2.0);
        for i in (a / lk).ceil() as i64..=(z / lk).floor() as i64 {
            let v = i as f64 * lk;
            let t = ribuan(v, (-lk.log10().floor()).max(0.0) as usize);
            if d == 0 {
                let x = s([v, tengah[1]]).x;
                q.vline(x, f.y_range(), Stroke::new(1.0, tema::bd()));
                p.vline(x, egui::Rangef::new(f.bottom(), f.bottom() + 3.0), Stroke::new(1.0, tema::garis()));
                p.text(pos2(x, f.bottom() + 5.0), Align2::CENTER_TOP, t, kecil.clone(), tema::redup());
            } else {
                let y = s([tengah[0], v]).y;
                q.hline(f.x_range(), y, Stroke::new(1.0, tema::bd()));
                p.hline(egui::Rangef::new(f.left() - 3.0, f.left()), y, Stroke::new(1.0, tema::garis()));
                p.text(pos2(f.left() - 5.0, y), Align2::RIGHT_CENTER, t, kecil.clone(), tema::redup());
            }
        }
    }
    p.text(pos2(f.center().x, f.bottom() + 20.0), Align2::CENTER_TOP, &l.sumbu[0], kecil.clone(), tema::redup());
    let g = p.layout_no_wrap(l.sumbu[1].clone(), kecil.clone(), tema::redup());
    p.add(egui::epaint::TextShape::new(pos2(f.left() - TEPI[0] + 2.0, f.center().y + g.size().x / 2.0), g, tema::redup()).with_angle(-std::f32::consts::FRAC_PI_2));
    // satu jaring segitiga tanpa penghalusan tepi: blok yang bersentuhan tidak bercelah
    let mut m = Mesh::default();
    for (l, c) in &l.blok {
        let a = m.vertices.len() as u32;
        l.iter().for_each(|t| m.colored_vertex(s(*t), *c));
        (2..l.len() as u32).for_each(|i| m.add_triangle(a, a + i - 1, a + i));
    }
    q.add(m);
    for g in &l.jejak {
        q.line_segment(g.map(s), Stroke::new(0.7, tema::redup()));
    }
    for (g, c) in &l.garis {
        q.line_segment(g.map(s), Stroke::new(1.0, *c));
    }
    for (t, c) in &l.titik {
        match c {
            Some(c) => q.circle(s(*t), 1.9, *c, Stroke::new(0.7, tema::tx())),
            None => q.circle_filled(s(*t), 1.0, tema::tx()),
        };
    }
    // nama lubang: mendatar bila lapang, tegak bila bersinggungan; yang tetap bertumpuk saat tegak dilewati
    let nama: Vec<_> = l.nama.iter().map(|(t, n)| (s(*t) + vec2(0.0, -4.0), p.layout_no_wrap(n.clone(), FontId::proportional(8.5), tema::tx()))).filter(|(t, _)| f.x_range().contains(t.x)).collect();
    let kotak = |tegak: bool| -> Vec<Rect> {
        // lubang di tepi atas: namanya tetap di dalam bingkai
        nama.iter().map(|(t, g)| { let u = if tegak { g.size().yx() } else { g.size() }; Rect::from_min_size(pos2(t.x - u.x / 2.0, (t.y - u.y).max(f.top() + 1.0)), u) }).collect()
    };
    let datar = kotak(false);
    let tegak = (0..datar.len()).any(|i| datar[..i].iter().any(|k| k.intersects(datar[i])));
    let mut ada: Vec<Rect> = vec![];
    for (k, (_, g)) in kotak(tegak).into_iter().zip(&nama) {
        if tegak && ada.iter().any(|a| a.shrink(1.0).intersects(k)) {
            continue;
        }
        ada.push(k);
        q.add(egui::epaint::TextShape::new(if tegak { k.left_bottom() } else { k.min }, g.clone(), tema::tx()).with_angle(if tegak { -std::f32::consts::FRAC_PI_2 } else { 0.0 }));
    }
    for (g, n) in &l.potong {
        q.line_segment(g.map(s), Stroke::new(1.0, tema::pri()));
        let tebal = FontId::new(10.0, FontFamily::Name(tema::TEBAL.into()));
        q.text(s(g[0]) + vec2(3.0, -1.0), Align2::LEFT_BOTTOM, n, tebal.clone(), tema::pri());
        q.text(s(g[1]) + vec2(-3.0, -1.0), Align2::RIGHT_BOTTOM, format!("{n}′"), tebal, tema::pri());
    }
    p.line_segment([f.left_top(), f.left_bottom()], Stroke::new(1.0, tema::garis()));
    p.line_segment([f.left_bottom(), f.right_bottom()], Stroke::new(1.0, tema::garis()));
    f
}
/// Legenda satu baris, berpusat di `c` (atas).
fn gambar_legenda(p: &Painter, c: Pos2, l: &Panel, lebar: f32) {
    let (kecil, tebal) = (FontId::proportional(10.5), FontId::new(10.5, FontFamily::Name(tema::TEBAL.into())));
    match &l.legenda {
        Legenda::Tebal(maks) => {
            let w = 220.0f32.min(lebar - 30.0);
            let x = c.x - w / 2.0;
            for i in 0..44 {
                p.rect_filled(Rect::from_min_size(pos2(x + w * i as f32 / 44.0, c.y + 2.0), vec2(w / 44.0 + 0.3, 9.0)), 0.0, warna_tebal((i as f64 + 0.5) / 44.0));
            }
            let s = grafik::langkah(*maks, 5.0);
            for i in 0..=(maks / s + 1e-9) as usize {
                p.text(pos2(x + w * (i as f64 * s / maks) as f32, c.y + 13.0), Align2::CENTER_TOP, ribuan(i as f64 * s, (-s.log10().floor()).max(0.0) as usize), kecil.clone(), tema::tx());
            }
            p.text(pos2(c.x, c.y + 26.0), Align2::CENTER_TOP, "meter", kecil, tema::redup());
        }
        Legenda::Kelas(judul, isi) => {
            // tanda: kotak warna, lingkaran komposit, atau garis
            let mut b: Vec<(u8, Color32, String)> = isi.iter().map(|(c, t)| (0, *c, t.clone())).collect();
            if l.titik.iter().any(|t| t.1.is_some()) {
                b.push((1, tema::tx(), "komposit bor".into()));
            } else if !l.titik.is_empty() {
                b.push((3, tema::tx(), "komposit bor".into()));
            }
            if l.garis.iter().any(|g| g.1 != WARNA_TOPO) {
                b.push((2, tema::tx(), "batas solid".into()));
            }
            if l.garis.iter().any(|g| g.1 == WARNA_TOPO) {
                b.push((2, WARNA_TOPO, "topografi".into()));
            }
            let g: Vec<_> = b.into_iter().map(|(t, c, n)| (t, c, p.layout_no_wrap(n, kecil.clone(), tema::tx()))).collect();
            // beberapa baris bila tidak muat
            let mut baris: Vec<(f32, Vec<_>)> = vec![];
            for (t, c, g) in g {
                let w = g.size().x + 36.0;
                if baris.last().is_none_or(|b| b.0 + w > lebar) {
                    baris.push((0.0, vec![]));
                }
                let b = baris.last_mut().unwrap();
                b.0 += w;
                b.1.push((t, c, g));
            }
            p.text(c, Align2::CENTER_TOP, judul, tebal, tema::tx());
            for (n, (w, l)) in baris.into_iter().enumerate() {
                let (mut x, y) = (c.x - w / 2.0 + 6.0, c.y + 23.0 + 15.0 * n as f32);
                for (t, c, g) in l {
                    match t {
                        0 => { p.rect(Rect::from_center_size(pos2(x + 7.0, y), vec2(14.0, 8.0)), 0.0, c, Stroke::new(0.5, tema::garis()), egui::StrokeKind::Inside); }
                        1 => { p.circle_stroke(pos2(x + 7.0, y), 2.4, Stroke::new(0.9, c)); }
                        3 => { p.circle_filled(pos2(x + 7.0, y), 1.8, c); }
                        _ => { p.line_segment([pos2(x, y), pos2(x + 14.0, y)], Stroke::new(1.2, c)); }
                    }
                    let w = g.size();
                    p.galley(pos2(x + 20.0, y - w.y / 2.0), g, tema::tx());
                    x += w.x + 36.0;
                }
            }
        }
    }
}

impl App {
    // ------------------------------------------------------------ bawaan

    /// Azimut cross section bawaan: searah dip wireframe terbesar atau variogram, dibaca dari barat ke timur. Lapisan landai: barat ke timur.
    fn az_bawaan(&self) -> f64 {
        let w = self.padat.iter().filter(|w| w.tepi_terbuka == 0).max_by(|a, b| a.volume.abs().total_cmp(&b.volume.abs())).and_then(|w| w.arah());
        let v = self.tanda.nama.first().and_then(|n| self.par.domain.get(n)).map(|p| (p.vario.dip_dir, p.vario.dip, 0.0));
        w.or(v).filter(|a| a.1 >= 25.0).map_or(90.0, |a| {
            // hampir tepat timur atau utara: dibulatkan supaya sumbunya memakai koordinat asli
            let siku = (a.0 / 90.0).round() * 90.0;
            if (a.0 - siku).abs() <= 3.0 { siku } else { a.0.round() }.rem_euclid(180.0)
        })
    }
    fn az(&self) -> f64 {
        self.sect.az.unwrap_or_else(|| self.az_bawaan())
    }
    fn induk(&self) -> [f64; 3] {
        if let Some(i) = self.buka.as_ref().and_then(|b| b.induk()) { i.1 } else if self.b_buatan { self.par.blok() } else { self.b.isi.first().map_or(self.par.smu, |b| b.uk) }
    }
    /// Bidang gambar. Azimut timur atau utara memakai koordinat asli; azimut lain memakai jarak dari ujung data.
    fn bidang(&self, j: Jenis) -> Bidang {
        let mut b = match j {
            Jenis::Cross => Bidang::tegak(self.az()),
            Jenis::Long => Bidang::tegak((self.az() + 90.0).rem_euclid(180.0)),
            _ => Bidang::datar(),
        };
        if let Some(g) = self.batas() {
            let r = b.rentang(g);
            for k in [0, 2] {
                if (0..3).all(|d| b.sumbu[k][d].abs() < 1e-9 || (b.sumbu[k][d].abs() - 1.0).abs() < 1e-9) {
                    continue;
                }
                b.nol[k] = r[k][0].floor();
            }
        }
        b
    }
    fn ikut(&self, d: Option<u16>) -> bool {
        self.sect.domain.is_none_or(|x| d.is_some_and(|d| d as usize == x))
    }
    fn mesh_ikut(&self) -> impl Iterator<Item = &mesh::Mesh> {
        self.mesh.iter().filter(|m| self.sect.domain.is_none_or(|d| self.tanda.nama.get(d) == Some(&m.nama)))
    }
    /// Batas isi di sumbu bidang: blok dan wireframe domain yang dilihat, atau komposit bila keduanya belum ada.
    fn batas_section(&self, b: &Bidang) -> Option<[[f64; 2]; 3]> {
        let mut g = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
        let mut isi = |q: [f64; 3], j: [f64; 3]| (0..3).for_each(|k| g[k] = [g[k][0].min(q[k] - j[k]), g[k][1].max(q[k] + j[k])]);
        for (_, x) in self.b.isi.iter().enumerate().filter(|(n, _)| self.ikut(self.tanda.blok[*n])) {
            isi(b.ke(x.p), jari(b, x.uk, &self.par.putar));
        }
        self.mesh_ikut().flat_map(|m| &m.v).for_each(|v| isi(b.ke(*v), [0.0; 3]));
        if self.b.isi.is_empty() && self.mesh.is_empty() {
            self.k.isi.iter().for_each(|k| isi(b.ke(k.p), [5.0; 3]));
        }
        g[0][0].is_finite().then_some(g)
    }
    /// Lapisan tipis dan lebar dibesarkan tegak supaya terbaca; vein tetap berskala asli.
    fn ve(&self) -> f64 {
        self.sect.ve.unwrap_or_else(|| {
            let a = self.batas_section(&self.bidang(Jenis::Cross)).map_or(1.0, |g| (g[0][1] - g[0][0]) / (g[1][1] - g[1][0]).max(1e-6));
            [(30.0, 10.0), (12.0, 5.0), (8.0, 2.0)].into_iter().find(|v| a >= v.0).map_or(1.0, |v| v.1)
        })
    }
    fn koridor(&self, a: usize) -> f64 {
        self.sect.koridor[a].unwrap_or_else(|| if a == 0 { self.spasi_bor().unwrap_or(25.0).round().max(1.0) } else { self.induk()[2] })
    }
    /// Jarak antar section di laporan: langkah bulat yang memberi paling banyak 12 cross section atau 9 horizontal section.
    fn jarak(&self, a: usize) -> f64 {
        self.sect.jarak[a].unwrap_or_else(|| self.batas_section(&self.bidang([Jenis::Cross, Jenis::Horizontal][a])).map_or(25.0, |g| grafik::langkah((g[2][1] - g[2][0]).max(1.0), [12.0, 9.0][a])))
    }
    fn nama_letak(&self, j: Jenis, d: f64) -> String {
        match j {
            Jenis::Horizontal => format!("Elevasi {} m", ribuan(d, 1).trim_end_matches(",0")),
            _ if self.az() == 90.0 => format!("Utara {} m", ribuan(d, 0)),
            _ if self.az() == 0.0 => format!("Timur {} m", ribuan(d, 0)),
            _ => format!("{} m sepanjang strike", ribuan(d, 0)),
        }
    }

    // ------------------------------------------------------------ menyusun panel

    fn panel_kosong(&self, j: Jenis, judul: String) -> Option<Panel> {
        let g = self.batas_section(&self.bidang(j))?;
        let az = if j == Jenis::Cross { self.az() } else { (self.az() + 90.0).rem_euclid(180.0) };
        let mendatar = match (j.arah(), az) {
            (1, _) | (_, 90.0) => "Timur (m)".into(),
            (_, 0.0) => "Utara (m)".into(),
            _ => format!("Jarak sepanjang {} (m), {} ke {}", if j == Jenis::Cross { "section" } else { "strike" }, derajat(az + 180.0), derajat(az)),
        };
        let ve = if j.arah() == 1 { 1.0 } else { self.ve() };
        let judul = if ve != 1.0 { format!("{judul} · tegak diperbesar {}×", ribuan(ve, 1).trim_end_matches(",0")) } else { judul };
        let batas = [0, 1].map(|k| { let t = ((g[k][1] - g[k][0]) * 0.04).max(1.0); [g[k][0] - t, g[k][1] + t] });
        let tegak = if j.arah() == 1 { "Utara (m)" } else { "Elevasi (m)" };
        Some(Panel { judul, sumbu: [mendatar, tegak.into()], blok: vec![], garis: vec![], jejak: vec![], titik: vec![], nama: vec![], potong: vec![], batas, ve, legenda: { let (a, b) = self.isi_legenda(); Legenda::Kelas(a, b) } })
    }
    /// Potongan tegak atau mendatar pada letak `d`.
    fn panel_potong(&self, j: Jenis, d: f64, judul: String) -> Option<Panel> {
        let b = self.bidang(j);
        let mut l = self.panel_kosong(j, judul)?;
        let warna = self.pewarna();
        for (n, x) in self.b.isi.iter().enumerate().filter(|(n, _)| self.ikut(self.tanda.blok[*n])) {
            let p = iris_blok(&b, d, x.p, x.uk, &self.par.putar);
            if p.len() > 2 {
                l.blok.push((p, warna(n)));
            }
        }
        for m in self.mesh_ikut() {
            l.garis.extend(iris_mesh(&b, d, m).into_iter().map(|g| (g, tema::tx())));
        }
        if let Some((t, _)) = &self.topo {
            l.garis.extend(iris_mesh(&b, d, t).into_iter().map(|g| (g, WARNA_TOPO)));
        }
        let lebar = self.koridor(j.arah()) / 2.0;
        // titik teratas tiap lubang di dalam koridor, untuk namanya
        let mut atas: std::collections::BTreeMap<&str, [f64; 2]> = Default::default();
        let jejak = nw_core::bor::jejak(&self.bor);
        for (n, t) in &jejak {
            for w in t.windows(2) {
                let q = [b.ke(w[0]), b.ke(w[1])];
                if ((q[0][2] + q[1][2]) / 2.0 - d).abs() <= lebar {
                    l.jejak.push(q.map(|q| [q[0], q[1]]));
                    tertinggi(&mut atas, n, q[0]);
                }
            }
        }
        let palet = self.palet.warna(self.par.persen);
        for (i, k) in self.k.isi.iter().enumerate().filter(|(i, _)| self.ikut(self.tanda.komposit[*i])) {
            let q = b.ke(k.p);
            if (q[2] - d).abs() <= lebar {
                l.titik.push(([q[0], q[1]], Some(if self.warna == Warna::Domain { self.warna_domain(self.tanda.komposit[i]) } else { palet[kelas_ke(&self.kelas, k.kadar)] })));
                if !k.lubang.is_empty() {
                    tertinggi(&mut atas, &k.lubang, q);
                }
            }
        }
        if self.sect.nama && j == Jenis::Cross {
            // ruang untuk nama di atas lubang teratas
            if !atas.is_empty() {
                l.batas[1][1] += (l.batas[1][1] - l.batas[1][0]) * 0.2;
            }
            l.nama = atas.into_iter().map(|(n, q)| (q, n.to_string())).collect();
        }
        Some(l)
    }
    /// Kadar rata-rata dan tebal, diproyeksikan tegak lurus bidang gambar.
    fn panel_proyeksi(&self, j: Jenis) -> Option<[Panel; 2]> {
        let b = self.bidang(j);
        let isi: Vec<_> = self.b.isi.iter().enumerate().filter(|(n, _)| self.tanda.blok[*n].is_some() && self.ikut(self.tanda.blok[*n])).map(|(n, x)| (x.p, x.uk, self.nilai_blok(n))).collect();
        let uk = self.induk();
        let datar = uk[0].min(uk[1]);
        let p = proyeksi(&b, &isi, &self.par.putar, if j == Jenis::Long { [datar / 2.0, uk[2] / 2.0] } else { [datar / 2.0; 2] });
        let apa = match self.warna { Warna::Nn => "nearest neighbour", Warna::Luc => "LUC", Warna::Sim(i) => ["simulasi P10", "simulasi P50", "simulasi P90"][i - 1], _ => "kriging" };
        let apa = &match &self.sim { Some(s) if matches!(self.warna, Warna::Sim(_)) => format!("{apa} ({})", s.par.cara.nama()), _ => apa.to_string() };
        let (jk, jt) = if j == Jenis::Long { (format!("Kadar {apa} rata-rata tegak lurus strike"), "Tebal horizontal") } else { (format!("Kadar {apa} rata-rata tegak"), "Tebal tegak") };
        let (mut k, mut t) = (self.panel_kosong(j, jk)?, self.panel_kosong(j, jt.into())?);
        let palet = self.palet.warna(self.par.persen);
        k.legenda = Legenda::Kelas(format!("{} ({})", self.par.unsur, self.par.satuan()), palet.into_iter().zip(self.nama_kelas()).collect());
        let maks = p.tebal.iter().copied().fold(0.0, f64::max).max(1e-6);
        t.legenda = Legenda::Tebal(maks);
        let sel = |w: &dyn Fn(usize) -> Option<Color32>, o: &mut Vec<(Vec<[f64; 2]>, Color32)>| {
            // sel sewarna yang berurutan digabung menjadi satu persegi
            for y in 0..p.n[1] {
                let mut x = 0;
                while x < p.n[0] {
                    let c = w(y * p.n[0] + x);
                    let a = x;
                    while x < p.n[0] && w(y * p.n[0] + x) == c {
                        x += 1;
                    }
                    if let Some(c) = c {
                        let (u, v) = ([a, x].map(|x| p.asal[0] + x as f64 * p.sel[0]), [y, y + 1].map(|y| p.asal[1] + y as f64 * p.sel[1]));
                        o.push((vec![[u[0], v[0]], [u[1], v[0]], [u[1], v[1]], [u[0], v[1]]], c));
                    }
                }
            }
        };
        sel(&|i| (p.tebal[i] > 0.0).then(|| if p.nilai[i].is_finite() { palet[kelas_ke(&self.kelas, p.nilai[i])] } else { tanpa() }), &mut k.blok);
        sel(&|i| (p.tebal[i] > 0.0).then(|| warna_tebal((p.tebal[i] / maks * 48.0).round() / 48.0)), &mut t.blok);
        // peta: satu titik per lubang; long section: semua komposit
        let mut ada = std::collections::HashSet::new();
        for (_, x) in self.k.isi.iter().enumerate().filter(|(i, x)| self.ikut(self.tanda.komposit[*i]) && (j == Jenis::Long || x.lubang.is_empty() || ada.insert(&x.lubang))) {
            let q = b.ke(x.p);
            k.titik.push(([q[0], q[1]], None));
        }
        Some([k, t])
    }
    /// Denah letak cross section: tepi wireframe, lubang bor, dan garis section.
    fn panel_denah(&self, letak: &[f64]) -> Option<Panel> {
        let mut l = self.panel_kosong(Jenis::Peta, "Letak cross section".into())?;
        l.garis = self.mesh_ikut().flat_map(siluet).map(|g| (g, tema::redup())).collect();
        let mut ada = std::collections::HashSet::new();
        l.titik = if self.bor.collar.is_empty() { self.k.isi.iter().filter(|k| k.lubang.is_empty() || ada.insert(&k.lubang)).map(|k| ([k.p[0], k.p[1]], None)).collect() } else { self.bor.collar.iter().map(|c| ([c.p[0], c.p[1]], None)).collect() };
        let b = self.bidang(Jenis::Cross);
        let g = self.batas_section(&b)?;
        for (i, d) in letak.iter().enumerate() {
            let q = g[0].map(|u| b.dari([u, 0.0, *d])).map(|p| [p[0], p[1]]);
            l.potong.push((q, huruf(i)));
            q.iter().for_each(|q| (0..2).for_each(|k| l.batas[k] = [l.batas[k][0].min(q[k] - 5.0), l.batas[k][1].max(q[k] + 5.0)]));
        }
        l.legenda = Legenda::Kelas(String::new(), vec![]);
        Some(l)
    }

    // ------------------------------------------------------------ layar

    fn posisi(&self, j: Jenis) -> Option<(f64, [f64; 2])> {
        let g = self.batas_section(&self.bidang(j))?[2];
        Some((self.sect.posisi[j.arah()].unwrap_or(((g[0] + g[1]) / 2.0).round()).clamp(g[0], g[1]), g))
    }
    fn panel_layar(&self) -> Option<Vec<Panel>> {
        let j = self.sect.jenis;
        if !j.potongan() {
            return self.panel_proyeksi(j).map(|p| p.into());
        }
        let (d, _) = self.posisi(j)?;
        self.panel_potong(j, d, self.nama_letak(j, d)).map(|p| vec![p])
    }
    pub(crate) fn isi_section(&mut self, ui: &mut Ui) {
        let j = self.sect.jenis;
        let letak = if j.potongan() { self.posisi(j) } else { None };
        egui::Panel::top("alat_section").frame(egui::Frame::new().fill(tema::panel()).inner_margin(egui::Margin::symmetric(12, 7))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (k, n) in Jenis::SEMUA {
                    if ui.add(egui::Button::selectable(j == k, n)).clicked() {
                        (self.sect.jenis, self.sect.pandang) = (k, None);
                    }
                }
                if let Some((d, g)) = letak {
                    ui.separator();
                    let s = self.jarak(j.arah());
                    let mut v = d;
                    if ui.button("‹").on_hover_text("Section sebelumnya").clicked() {
                        v = d - s;
                    }
                    ui.spacing_mut().slider_width = 160.0;
                    ui.add(egui::Slider::new(&mut v, g[0]..=g[1]).fixed_decimals(1).suffix(" m"));
                    if ui.button("›").on_hover_text("Section berikutnya").clicked() {
                        v = d + s;
                    }
                    if v != d {
                        self.sect.posisi[j.arah()] = Some(v.clamp(g[0], g[1]));
                    }
                }
                ui.separator();
                if ui.button("Muat semua").clicked() {
                    self.sect.pandang = None;
                }
                if ui.button("Simpan gambar").on_hover_text("Section ini sebagai PNG berlatar putih").clicked() {
                    self.simpan_section(false);
                }
                if ui.button("Simpan PDF").on_hover_text("Section ini sebagai satu halaman A4 berskala bulat").clicked() {
                    self.simpan_section(true);
                }
                if ui.add(utama("Laporan PDF")).on_hover_text("Semua section, peta tebal, swath plot, dan grade-tonase").clicked() {
                    self.simpan_laporan();
                }
            });
        });
        let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if r.width() < 120.0 || r.height() < 120.0 {
            return;
        }
        let j = self.sect.jenis;
        let d = if j.potongan() { self.posisi(j).map_or(0.0, |p| p.0) } else { 0.0 };
        let kunci: Kunci = (j, self.adegan.versi, [self.az(), d, self.koridor(j.arah()), self.ve(), self.kelas.iter().sum()], self.sect.domain, self.sect.nama, tema::terang(), self.palet);
        if self.sect.simpanan.as_ref().is_none_or(|s| s.0 != kunci) {
            let l = self.panel_layar().unwrap_or_default();
            self.sect.simpanan = Some((kunci, Rc::new(l)));
        }
        let l = self.sect.simpanan.as_ref().unwrap().1.clone();
        let p = ui.painter_at(r);
        if l.is_empty() {
            p.text(r.center(), Align2::CENTER_CENTER, "Belum ada block model atau wireframe untuk dipotong", FontId::proportional(14.0), tema::redup());
            return;
        }
        const LEGENDA: f32 = 58.0;
        let susun = susunan(&l, r.size(), LEGENDA).0;
        let kotak: Vec<Rect> = (0..l.len()).map(|i| bagian(r, susun, i)).collect();
        let daerah = |k: &Rect| Rect::from_min_max(k.min, k.max - vec2(0.0, LEGENDA));
        let ukuran = bingkai(daerah(&kotak[0])).size();
        let (mut tengah, mut mpp) = self.sect.pandang.unwrap_or_else(|| ([0, 1].map(|k| (l[0].batas[k][0] + l[0].batas[k][1]) / 2.0), muat(&l[0], ukuran)));
        let ve = l[0].ve;
        if resp.dragged() {
            let g = resp.drag_delta();
            tengah = [tengah[0] - g.x as f64 * mpp, tengah[1] + g.y as f64 * mpp / ve];
            self.sect.pandang = Some((tengah, mpp));
        }
        let mut kursor = None;
        if let Some((h, f)) = resp.hover_pos().and_then(|h| Some((h, kotak.iter().map(|k| bingkai(daerah(k))).find(|f| f.contains(h))?))) {
            let di = |t: [f64; 2], m: f64| [t[0] + (h.x - f.center().x) as f64 * m, t[1] - (h.y - f.center().y) as f64 * m / ve];
            let z = ui.input(|i| i.smooth_scroll_delta().y as f64 * -0.0022).exp() / ui.input(|i| i.zoom_delta() as f64);
            if (z - 1.0).abs() > 1e-9 {
                let (a, m) = (di(tengah, mpp), (mpp * z).clamp(1e-3, 1e4));
                let b = di(tengah, m);
                (tengah, mpp) = ([tengah[0] + a[0] - b[0], tengah[1] + a[1] - b[1]], m);
                self.sect.pandang = Some((tengah, mpp));
            }
            kursor = Some(di(tengah, mpp));
        }
        for (k, l) in kotak.iter().zip(l.iter()) {
            gambar(&p, daerah(k), l, tengah, mpp, false);
            gambar_legenda(&p, pos2(k.center().x, k.bottom() - LEGENDA + 6.0), l, k.width());
        }
        if let Some(q) = kursor.filter(|_| j.potongan()) {
            let x = self.bidang(j).dari([q[0], q[1], d]);
            p.text(r.right_top() + vec2(-14.0, 6.0), Align2::RIGHT_TOP, format!("E {}  N {}  RL {}", ribuan(x[0], 1), ribuan(x[1], 1), ribuan(x[2], 1)), FontId::monospace(11.0), tema::redup());
        }
    }

    /// Palet, batas kelas kadar: berlaku untuk 3D, section, dan laporan.
    pub(crate) fn isian_warna(&mut self, ui: &mut Ui) {
        ui.label(tebal("Warna kadar"));
        let lama = (self.palet, self.kelas);
        egui::ComboBox::from_id_salt("palet").width(ui.available_width() - 8.0).selected_text(Palet::SEMUA.iter().find(|p| p.0 == self.palet).unwrap().1).show_ui(ui, |ui| {
            for (p, n) in Palet::SEMUA {
                ui.selectable_value(&mut self.palet, p, n);
            }
        });
        let c = self.palet.warna(self.par.persen);
        ui.horizontal_wrapped(|ui| {
            for i in 0..5 {
                ui.colored_label(c[i], "■");
                if i < 4 {
                    let (a, z) = (if i > 0 { self.kelas[i - 1] } else { 0.0 }, if i < 3 { self.kelas[i + 1] } else { f64::INFINITY });
                    ui.add(egui::DragValue::new(&mut self.kelas[i]).speed(0.02).range(a..=z).max_decimals(3));
                }
            }
        });
        if lama.1 != self.kelas {
            self.kelas_manual.insert(self.par.unsur.clone(), self.kelas);
        }
        if self.kelas_manual.contains_key(&self.par.unsur) && ui.button("Kembalikan batas bawaan").clicked() {
            self.kelas_manual.remove(&self.par.unsur);
            let m = self.muat;
            self.setel_kelas();
            self.muat = m;
        }
        self.kotor |= lama != (self.palet, self.kelas);
    }
    pub(crate) fn prop_section(&mut self, ui: &mut Ui) {
        ui.heading("Section & PDF");
        if self.b.isi.is_empty() && self.mesh.is_empty() {
            return catatan(ui, "Perlu block model atau wireframe.");
        }
        let mut az = self.az();
        if isian(ui, "Azimut cross section", &mut az, 1.0, 0.0..=360.0, "°") {
            (self.sect.az, self.sect.posisi[0], self.sect.pandang) = (Some(az.rem_euclid(180.0)), None, None);
        }
        baris(ui, "Azimut long section", derajat((az + 90.0).rem_euclid(180.0)));
        if self.sect.az.is_some() && ui.button("Ikuti arah wireframe").clicked() {
            (self.sect.az, self.sect.posisi[0], self.sect.pandang) = (None, None, None);
        }
        let mut ve = self.ve();
        if isian(ui, "Vertical exaggeration", &mut ve, 0.1, 1.0..=20.0, "×") {
            (self.sect.ve, self.sect.pandang) = (Some(ve), None);
        }
        for (a, n) in ["Koridor bor, cross section", "Koridor bor, horizontal"].iter().enumerate() {
            let mut v = self.koridor(a);
            if isian(ui, n, &mut v, 0.5, 0.1..=1000.0, " m") {
                self.sect.koridor[a] = Some(v);
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Domain").color(tema::redup()));
            let nama = |d: Option<usize>| d.and_then(|d| self.tanda.nama.get(d)).map_or("Semua", |n| n.as_str());
            egui::ComboBox::from_id_salt("sdomain").selected_text(nama(self.sect.domain)).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.sect.domain, None, "Semua");
                for (i, n) in self.tanda.nama.iter().enumerate() {
                    ui.selectable_value(&mut self.sect.domain, Some(i), n);
                }
            });
        });
        ui.checkbox(&mut self.sect.nama, "Nama lubang bor di cross section");
        ui.separator();
        self.isian_warna(ui);
        ui.separator();
        ui.label(tebal("Laporan PDF"));
        for (i, n) in ["Cross section", "Long section: kadar dan tebal", "Horizontal section", "Peta kadar dan tebal", "Swath plot", "Grade-tonase"].iter().enumerate() {
            ui.checkbox(&mut self.sect.bagian[i], *n);
        }
        for (a, n) in ["Jarak antar cross section", "Jarak antar horizontal"].iter().enumerate() {
            let mut v = self.jarak(a);
            if isian(ui, n, &mut v, 1.0, 0.5..=5000.0, " m") {
                self.sect.jarak[a] = Some(v);
            }
        }
        if ui.add(utama("Simpan laporan PDF")).clicked() {
            self.simpan_laporan();
        }
        catatan(ui, "Kertas A4 mendatar, skala bulat. Tebal dihitung tegak lurus bidang gambar: horizontal di long section, tegak di peta. Kadarnya rata-rata berbobot tebal.");
    }

    // ------------------------------------------------------------ simpan

    /// Tampilan 3D atau tab lain persis seperti di layar.
    pub(crate) fn minta_foto(&self, ctx: &egui::Context) {
        let (tx, c) = (self.foto.0.clone(), ctx.clone());
        ctx.request_screenshot(move |g| {
            let _ = tx.send(g);
            c.request_repaint();
        });
    }
    pub(crate) fn simpan_foto(&mut self, g: &egui::ColorImage) {
        let k = g.width() as f32 / self.lebar_layar.max(1.0);
        let r = |v: f32, n: usize| ((v * k).round().max(0.0) as usize).min(n);
        let (x, y) = ([r(self.area.left(), g.width()), r(self.area.right(), g.width())], [r(self.area.top(), g.height()), r(self.area.bottom(), g.height())]);
        if x[1] <= x[0] || y[1] <= y[0] {
            return;
        }
        let g = g.region_by_pixels([x[0], y[0]], [x[1] - x[0], y[1] - y[0]]);
        let rgb: Vec<u8> = g.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
        self.simpan_biner(if self.tab == Tab::Tiga { "nugget_wolf_3d.png" } else { "nugget_wolf_gambar.png" }, &cetak::tulis_png(g.width(), g.height(), &rgb));
    }
    fn simpan_section(&mut self, pdf: bool) {
        let j = self.sect.jenis;
        let nama = ["cross_section", "long_section", "horizontal_section", "peta_tebal"][j as usize];
        let judul = Jenis::SEMUA[j as usize].1;
        let isi = cetak::dengan_terang(|| {
            let l = self.panel_layar()?;
            let mut f = |ui: &mut Ui| self.halaman(ui, judul, &l, None);
            Some(if pdf {
                let mut p = Pdf::baru();
                p.tambah(f);
                p.tulis(judul)
            } else {
                cetak::png(A4, 3.0, &mut f)
            })
        });
        match isi {
            Some(o) => self.simpan_biner(&format!("nugget_wolf_{nama}.{}", if pdf { "pdf" } else { "png" }), &o),
            None => self.gagal("Belum ada block model atau wireframe untuk dipotong"),
        }
    }
    pub(crate) fn simpan_laporan(&mut self) {
        match self.laporan_pdf() {
            Ok(o) => self.simpan_biner("nugget_wolf_laporan.pdf", &o),
            Err(e) => self.gagal(e),
        }
    }
    /// Kepala dan kaki halaman; hasilnya daerah isi.
    fn kerangka_halaman(&self, ui: &Ui, judul: &str, kaki: &str, no: Option<usize>) -> Rect {
        let p = ui.painter();
        let t = |x: f32, y: f32, a: Align2, s: &str, f: FontId, c: Color32| { p.text(pos2(x, y), a, s, f, c); };
        t(36.0, 26.0, Align2::LEFT_TOP, &format!("{} · {}", self.par.unsur, if self.b.nama.is_empty() { "tanpa block model" } else { &self.b.nama }), FontId::proportional(10.5), tema::redup());
        t(36.0, 40.0, Align2::LEFT_TOP, judul, FontId::new(20.0, FontFamily::Name(tema::TEBAL.into())), tema::tx());
        t(36.0, A4.y - 24.0, Align2::LEFT_BOTTOM, kaki, FontId::proportional(9.0), tema::redup());
        t(A4.x - 36.0, A4.y - 24.0, Align2::RIGHT_BOTTOM, &format!("{}{}", crate::JUDUL, no.map_or(String::new(), |n| format!(" · {n}"))), FontId::proportional(9.0), tema::redup());
        Rect::from_min_max(pos2(28.0, 76.0), pos2(A4.x - 28.0, A4.y - 44.0))
    }
    /// Satu halaman berisi satu sampai tiga panel berskala sama, dengan legenda di bawahnya.
    fn halaman(&self, ui: &mut Ui, judul: &str, l: &[Panel], no: Option<usize>) {
        let r = Rect::from_min_max(pos2(28.0, 76.0), pos2(A4.x - 28.0, A4.y - 44.0));
        // legenda sendiri-sendiri bila panel kedua adalah peta tebal
        let beda = l.iter().any(|l| matches!(l.legenda, Legenda::Tebal(_)));
        let isi = Rect::from_min_max(r.min, r.max - vec2(0.0, 46.0));
        let (susun, mpp) = susunan(l, isi.size(), if beda { 48.0 } else { 0.0 });
        let skala = skala_bulat(mpp);
        let mpp = skala * METER_PER_POIN;
        let ve = l[0].ve;
        self.kerangka_halaman(ui, judul, &format!("Skala {}1:{} di A4. {}", if ve != 1.0 { "mendatar " } else { "" }, ribuan(skala, 0), if l[0].sumbu[1].starts_with("Elevasi") && ve == 1.0 { "Skala tegak sama dengan skala mendatar." } else { "" }), no);
        let p = ui.painter();
        let mut bawah = isi.top();
        let mut letak = vec![];
        for (i, l) in l.iter().enumerate() {
            let k = bagian(isi, susun, i);
            let k = if beda { Rect::from_min_max(k.min, k.max - vec2(0.0, 48.0)) } else { k };
            let f = gambar(p, k, l, [0, 1].map(|k| (l.batas[k][0] + l.batas[k][1]) / 2.0), mpp, true);
            bawah = bawah.max(f.bottom());
            letak.push(k);
        }
        if beda {
            for (l, k) in l.iter().zip(&letak) {
                gambar_legenda(p, pos2(k.center().x, if susun[1] == 1 { bawah + 42.0 } else { k.bottom() + 4.0 }), l, k.width());
            }
        } else {
            // legenda gabungan: panel yang memuat paling banyak jenis tanda
            let isi = l.iter().max_by_key(|l| (!l.titik.is_empty()) as u8 + (!l.garis.is_empty()) as u8).unwrap();
            gambar_legenda(p, pos2(r.center().x, (bawah + 44.0).min(r.bottom() - 34.0)), isi, r.width());
        }
    }
    /// Laporan A4: ringkasan, denah section, semua section, peta tebal, swath plot, dan grade-tonase.
    pub(crate) fn laporan_pdf(&mut self) -> Result<Vec<u8>, String> {
        let kelas = if self.b.isi.is_empty() || self.golongan.iter().all(|k| k.is_none()) { vec![] } else { self.tonase_kelas(0.0) };
        let a: &App = self;
        if a.b.isi.is_empty() && a.mesh.is_empty() {
            return Err("Belum ada block model atau wireframe untuk laporan".into());
        }
        let letak = |k: usize, j: Jenis| -> Vec<f64> {
            let (s, g) = (a.jarak(k), a.batas_section(&a.bidang(j)).map_or([0.0; 2], |g| g[2]));
            ((g[0] / s).floor() as i64 + 1..=(g[1] / s).ceil() as i64 - 1).map(|i| i as f64 * s).collect()
        };
        let (cross, datar) = (if a.sect.bagian[0] { letak(0, Jenis::Cross) } else { vec![] }, if a.sect.bagian[2] { letak(1, Jenis::Horizontal) } else { vec![] });
        if cross.len() + datar.len() > 120 {
            return Err(format!("Laporan akan berisi {} section. Perbesar jarak antar section di panel Section & PDF.", cross.len() + datar.len()));
        }
        Ok(cetak::dengan_terang(|| {
            let mut f = Pdf::baru();
            let mut no = 0;
            for l in bagi_tabel(a.tabel_ringkas(&kelas)) {
                no += 1;
                f.tambah(|ui| a.halaman_ringkas(ui, &l, no));
            }
            let mut lembar = |f: &mut Pdf, judul: &str, l: Vec<Panel>| {
                let n = if l.iter().any(|l| matches!(l.legenda, Legenda::Tebal(_))) { 2 } else { per_halaman(&l) };
                for l in l.chunks(n) {
                    no += 1;
                    f.tambah(|ui| a.halaman(ui, judul, l, Some(no)));
                }
            };
            // section yang tidak mengenai blok atau solid dilewati; hurufnya mengikuti denah
            let isi: Vec<(f64, Panel)> = cross.iter().filter_map(|d| Some((*d, a.panel_potong(Jenis::Cross, *d, String::new())?))).filter(|(_, p)| !p.blok.is_empty() || p.garis.iter().any(|g| g.1 != WARNA_TOPO)).collect();
            if !isi.is_empty() {
                lembar(&mut f, "Letak cross section", a.panel_denah(&isi.iter().map(|x| x.0).collect::<Vec<_>>()).into_iter().collect());
                lembar(&mut f, "Cross section", isi.into_iter().enumerate().map(|(i, (d, p))| Panel { judul: format!("Section {0}–{0}′ · {1}{2}", huruf(i), a.nama_letak(Jenis::Cross, d), p.judul), ..p }).collect());
            }
            if a.sect.bagian[1] && !a.b.isi.is_empty() {
                lembar(&mut f, "Long section: kadar dan tebal horizontal", a.panel_proyeksi(Jenis::Long).into_iter().flatten().collect());
            }
            lembar(&mut f, "Horizontal section", datar.iter().filter_map(|d| a.panel_potong(Jenis::Horizontal, *d, a.nama_letak(Jenis::Horizontal, *d))).filter(|p| !p.blok.is_empty() || p.garis.iter().any(|g| g.1 != WARNA_TOPO)).collect());
            if a.sect.bagian[3] && !a.b.isi.is_empty() {
                lembar(&mut f, "Peta kadar dan tebal tegak", a.panel_proyeksi(Jenis::Peta).into_iter().flatten().collect());
            }
            if a.hasil.is_some() && !a.basi {
                if a.sect.bagian[4] {
                    no += 1;
                    f.tambah(|ui| a.halaman_swath(ui, no));
                }
                if a.sect.bagian[5] {
                    no += 1;
                    f.tambah(|ui| a.halaman_gt(ui, no));
                }
            }
            f.tulis(&format!("Laporan block model {}", a.par.unsur))
        }))
    }
    /// Tabel laporan: tonase dan kadar, kelas, lalu data dan parameter.
    fn tabel_ringkas(&self, kelas: &[crate::estimasi::TonaseKelas]) -> Vec<Tabel> {
        let (sat, (mb, mt)) = (self.par.satuan(), self.par.metal());
        let mut l = vec![];
        if let Some(h) = self.hasil.as_ref().filter(|_| !self.basi) {
            let mut isi = vec![];
            let mut tambah = |n: &str, vol: f64, density: f64, k: &nw_core::hitung::Kurva, kal: Option<&nw_core::hitung::Kalibrasi>, f: Option<f64>| {
                let Some(t) = k.kriging.first() else { return };
                let nn = k.nn.first().map_or(f64::NAN, |t| t.kadar());
                isi.push(vec![n.to_string(), ribuan(vol, 0), ribuan(density, 2), ribuan(t.ton / 1e3, 1), ribuan(t.kadar(), 2), ribuan(nn, 2), persen((t.kadar() / nn - 1.0) * 100.0, 1), ribuan(t.metal / mb, 1), kal.map_or("-".into(), |k| ribuan(k.nisbah, 3)), f.map_or("-".into(), |f| ribuan(f, 3))]);
            };
            for d in &h.domain {
                tambah(&d.nama, d.volume_blok, self.density_rata(Some(&d.nama)), &d.kurva, d.kal.first(), Some(d.f));
            }
            if h.domain.len() > 1 {
                tambah("Total", h.domain.iter().map(|d| d.volume_blok).sum(), self.density_rata(None), &h.total, None, None);
            }
            let mut catatan = vec![format!("Angka pada cut-off {} {sat}. Nisbah varians yang dekat dengan f berarti kriging tidak terlalu halus untuk SMU {}.", ribuan(h.cutoff.first().copied().unwrap_or(0.0), 2), self.par.smu.map(|v| ribuan(v, 1)).join(" × "))];
            let bawaan = self.density_bawaan();
            if !bawaan.is_empty() {
                catatan.push(format!("Density {} memakai angka bawaan {} t/m³, bukan hasil ukur. Tonase dan metal mengikuti angka itu.", bawaan.join(", "), ribuan(nw_core::hitung::ParDomain::default().density, 2)));
            }
            l.push(Tabel { judul: "Tonase dan kadar per domain", kepala: ["Domain", "Volume (m³)", "Density (t/m³)", "Tonase (kt)", &format!("Kriging ({sat})"), &format!("NN ({sat})"), "Selisih", &format!("Metal ({mt})"), "Nisbah varians", "Target f"].map(String::from).into(), isi, catatan });
        } else {
            l.push(Tabel { judul: "Tonase dan kadar per domain", kepala: vec![], isi: vec![], catatan: vec!["Tabel tonase, swath plot, dan grade-tonase tidak dimuat: tekan Hitung di aplikasi lebih dulu.".into()] });
        }
        if !kelas.is_empty() {
            let isi = kelas.iter().map(|(k, n, ton, u)| vec![k.map_or("Belum dinilai", |k| k.nama()).to_string(), nw_core::js::ribuan(*n), ribuan(ton / 1e3, 1), ribuan(u[0].kadar(), 2), ribuan(u[0].metal / mb, 1)]).collect();
            l.push(Tabel { judul: "Tonase per kelas, usulan", kepala: vec!["Kelas".into(), "Blok".into(), "Tonase (kt)".into(), format!("{} ({sat})", self.par.unsur), format!("Metal ({mt})")], isi, catatan: vec![] });
        }
        let lubang = self.k.isi.iter().map(|k| &k.lubang).filter(|l| !l.is_empty()).collect::<std::collections::HashSet<_>>().len();
        let mut isi = vec![
            vec!["Komposit".into(), format!("{} dari {} lubang", nw_core::js::ribuan(self.k.isi.len()), nw_core::js::ribuan(lubang))],
            vec!["Block model".into(), format!("{} blok, induk {} m", nw_core::js::ribuan(self.b.isi.len()), self.induk().map(angka).join(" × "))],
        ];
        for n in &self.tanda.nama {
            if let Some(p) = self.par.domain.get(n).filter(|p| p.vario.periksa().is_ok()) {
                let v = &p.vario;
                let s = v.struktur.iter().rev().find(|s| s.sill > 0.0);
                isi.push(vec![format!("Variogram {n}"), format!("nugget {} % sill, range {} m, arah {}/{}/{}, top-cut {}", ribuan(100.0 * v.nugget / v.sill(), 0), s.map_or("-".into(), |s| s.range.map(|r| ribuan(r, 0)).join(" / ")), ribuan(v.dip_dir, 0), ribuan(v.dip, 0), ribuan(v.pitch, 0), p.top_cut.map_or("tidak ada".into(), angka))]);
            }
        }
        l.push(Tabel { judul: "Data dan parameter", kepala: vec!["Isi".into(), "Nilai".into()], isi, catatan: vec![] });
        l
    }
    /// Density rata-rata berbobot volume blok berdomain.
    fn density_rata(&self, nama: Option<&str>) -> f64 {
        let (mut v, mut t) = (0.0, 0.0);
        for (b, d) in self.b.isi.iter().zip(&self.tanda.blok) {
            let Some(n) = d.map(|d| &self.tanda.nama[d as usize]).filter(|n| nama.is_none_or(|x| x == n.as_str())) else { continue };
            let u = b.uk.iter().product::<f64>();
            v += u;
            t += u * b.density.unwrap_or_else(|| self.par.domain.get(n).cloned().unwrap_or_default().density);
        }
        t / v
    }
    /// Domain yang tonasenya memakai density bawaan aplikasi: tidak diisi pengguna dan bloknya tanpa density sendiri.
    fn density_bawaan(&self) -> Vec<&str> {
        let mut perlu = vec![false; self.tanda.nama.len()];
        self.b.isi.iter().zip(&self.tanda.blok).filter(|(b, _)| b.density.is_none()).filter_map(|(_, d)| *d).for_each(|d| perlu[d as usize] = true);
        let b = nw_core::hitung::ParDomain::default().density;
        self.tanda.nama.iter().zip(perlu).filter(|(n, p)| *p && self.par.domain.get(*n).is_none_or(|d| d.density == b)).map(|(n, _)| n.as_str()).collect()
    }
    fn halaman_ringkas(&self, ui: &mut Ui, l: &[Tabel], no: usize) {
        let r = self.kerangka_halaman(ui, &format!("Laporan block model {}", self.par.unsur), "Bahan validasi, bukan pernyataan Mineral Resource. Klasifikasi tetap wewenang Competent Person (JORC / KCMI).", Some(no));
        ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink2(vec2(8.0, 0.0))), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.spacing_mut().interact_size.y = 0.0;
            for (i, t) in l.iter().enumerate() {
                ui.add_space(8.0);
                ui.label(tebal(t.judul).size(12.5));
                egui::Grid::new(("ringkas", i)).striped(true).spacing([20.0, 6.0]).show(ui, |ui| {
                    t.kepala.iter().for_each(|t| { ui.label(tebal(t.as_str()).size(10.5)); });
                    ui.end_row();
                    for b in &t.isi {
                        for (i, x) in b.iter().enumerate() {
                            if i == 0 || t.kepala.len() == 2 { ui.label(RichText::new(x).size(10.5)) } else { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(x).size(10.5).monospace())).inner };
                        }
                        ui.end_row();
                    }
                });
                t.catatan.iter().for_each(|c| catatan(ui, c.as_str()));
            }
        });
    }
    fn halaman_swath(&self, ui: &mut Ui, no: usize) {
        let r = self.kerangka_halaman(ui, "Swath plot: kriging terhadap nearest neighbour", "Semua domain. Tiap titik = rata-rata satu irisan, berbobot volume blok. Komposit belum di-decluster.", Some(no));
        let lebar = self.lebar_swath();
        let nn = &self.hasil.as_ref().unwrap().nn;
        for (i, n) in ["Timur (m)", "Utara (m)", "Elevasi (m)"].into_iter().enumerate() {
            let l = nw_core::validasi::swath(&self.k.isi, &self.b.isi, &self.tanda, nn, &self.par, None, i, lebar[i]);
            let seri = |f: &dyn Fn(&nw_core::validasi::Swath) -> Option<f64>| -> Vec<[f64; 2]> { l.iter().filter_map(|s| Some([s.s, f(s)?])).collect() };
            ui.scope_builder(egui::UiBuilder::new().max_rect(bagian(r, [3, 1], i).shrink(3.0)), |ui| {
                let nama = |n| if i == 0 { n } else { "" };
                grafik::sebar(ui, 300.0, n, &format!("{} ({})", self.par.unsur, self.par.satuan()), &[
                    Seri { nama: nama("Kriging"), warna: tema::tx(), garis: true, putus: false, titik: seri(&|s| s.kriging) },
                    Seri { nama: nama("NN"), warna: tema::DOMAIN[2], garis: true, putus: false, titik: seri(&|s| s.nn) },
                    Seri { nama: nama("Komposit"), warna: tema::redup(), garis: false, putus: false, titik: seri(&|s| s.komposit) },
                ], true, None, None, Tanda::Otomatis, Tanda::Otomatis);
                grafik::sebar(ui, 140.0, n, "Volume (ribu m³)", &[Seri { nama: "", warna: tema::redup(), garis: true, putus: false, titik: seri(&|s| Some(s.volume / 1e3)) }], true, None, None, Tanda::Otomatis, Tanda::Otomatis);
            });
        }
    }
    fn halaman_gt(&self, ui: &mut Ui, no: usize) {
        let r = self.kerangka_halaman(ui, "Grade-tonase", "Semua domain. Teori = change of support (discrete Gaussian) pada ukuran SMU.", Some(no));
        let h = self.hasil.as_ref().unwrap();
        let co = format!("Cut-off {} ({})", self.par.unsur, self.par.satuan());
        let sim = self.sim.as_ref();
        for i in 0..2 {
            let nilai = |t: &nw_core::hitung::Titik| if i == 0 { t.ton / 1e3 } else { t.kadar() };
            let garis = |nama, warna, t: &[nw_core::hitung::Titik]| Garis { nama, warna, putus: false, titik: h.cutoff.iter().zip(t).filter(|(_, t)| t.ton > 0.0).map(|(c, t)| [*c, nilai(t)]).collect() };
            let mut l = vec![garis("Kriging", tema::tx(), &h.total.kriging), garis("Teori SMU", tema::pri(), &h.total.smu), garis("Nearest neighbour", tema::DOMAIN[2], &h.total.nn)];
            if !h.total.info.is_empty() {
                l.push(garis("SMU, information effect", tema::merah(), &h.total.info));
            }
            if let Some(u) = &self.luc {
                l.push(garis("UC", tema::emas(), &u.uc));
            }
            let pita = l.len();
            if let Some(s) = sim {
                for (n, k) in [("P10", 0), ("P90", 2)] {
                    l.push(Garis { nama: n, warna: tema::redup(), putus: true, titik: s.cutoff.iter().zip(&s.total).filter(|(_, r)| r.ton[1] > 0.0).map(|(c, r)| [*c, if i == 0 { r.ton[k] / 1e3 } else { r.kadar[k] }]).collect() });
                }
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(bagian(r, [2, 1], i).shrink(6.0)), |ui| {
                let judul = if i == 0 { "Tonase (kt)".to_string() } else { format!("Kadar {} ({})", self.par.unsur, self.par.satuan()) };
                ui.label(tebal(&judul));
                grafik::garis(ui, 330.0, &co, "", &l, None, sim.map(|_| (pita, pita + 1)));
            });
        }
    }
}
struct Tabel {
    judul: &'static str,
    kepala: Vec<String>,
    isi: Vec<Vec<String>>,
    catatan: Vec<String>,
}
/// Membagi tabel ke halaman yang masing-masing memuat paling banyak `BARIS` baris, termasuk judul, kepala, dan catatan.
fn bagi_tabel(l: Vec<Tabel>) -> Vec<Vec<Tabel>> {
    const BARIS: usize = 20;
    let (mut o, mut sisa) = (vec![vec![]], BARIS);
    for mut t in l {
        loop {
            let tinggi = 3 + t.catatan.len();
            // tabel yang muat di satu halaman tidak dipotong
            if tinggi + t.isi.len() > sisa && sisa < BARIS {
                o.push(vec![]);
                sisa = BARIS;
            }
            let lanjut = t.isi.split_off(t.isi.len().min(sisa - tinggi));
            sisa -= tinggi + t.isi.len();
            if lanjut.is_empty() {
                o.last_mut().unwrap().push(t);
                break;
            }
            let berikut = Tabel { judul: t.judul, kepala: t.kepala.clone(), isi: lanjut, catatan: std::mem::take(&mut t.catatan) };
            o.last_mut().unwrap().push(t);
            t = berikut;
            sisa = 0;
        }
    }
    o
}
fn tertinggi<'a>(atas: &mut std::collections::BTreeMap<&'a str, [f64; 2]>, n: &'a str, q: [f64; 3]) {
    let a = atas.entry(n).or_insert([q[0], q[1]]);
    if q[1] > a[1] {
        *a = [q[0], q[1]];
    }
}
/// Kotak ke-`i` dari susunan [kolom, baris].
fn bagian(r: Rect, s: [usize; 2], i: usize) -> Rect {
    let u = vec2(r.width() / s[0] as f32, r.height() / s[1] as f32);
    Rect::from_min_size(r.min + vec2((i % s[0]) as f32 * u.x, (i / s[0]) as f32 * u.y), u)
}
/// Perbandingan lebar terhadap tinggi isi panel.
fn aspek(l: &Panel) -> f64 {
    (l.batas[0][1] - l.batas[0][0]) / ((l.batas[1][1] - l.batas[1][0]) * l.ve)
}
fn per_halaman(l: &[Panel]) -> usize {
    match l.first().map_or(1.0, aspek) {
        a if a < 0.95 => 3,
        a if a < 4.0 => 2,
        _ => 3,
    }
}
/// Susunan [kolom, baris] yang memberi skala terbesar, dan meter per poinnya. `legenda` = tinggi legenda di bawah tiap panel.
fn susunan(l: &[Panel], u: Vec2, legenda: f32) -> ([usize; 2], f64) {
    let n = l.len();
    let coba = |s: [usize; 2]| {
        let k = bingkai(Rect::from_min_size(Pos2::ZERO, vec2(u.x / s[0] as f32, u.y / s[1] as f32 - legenda))).size();
        (s, l.iter().map(|l| muat(l, k)).fold(0.0, f64::max))
    };
    let (a, b) = (coba([n, 1]), coba([1, n]));
    if a.1 <= b.1 { a } else { b }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn nama_dan_skala() {
        assert_eq!([0, 25, 26, 27, 52].map(huruf), ["A", "Z", "AA", "AB", "BA"]);
        let s = |n: f64| skala_bulat(n * METER_PER_POIN).round();
        assert_eq!([500.0, 501.0, 1100.0, 1999.0, 7600.0].map(s), [500.0, 600.0, 1250.0, 2000.0, 10000.0]);
    }
    /// Data contoh: semua jenis section berisi, dan laporannya berkas PDF dengan halaman yang diharapkan.
    #[test]
    fn section_dan_laporan_contoh() {
        let mut a = App::baru(false);
        assert!(a.laporan_pdf().is_err());
        a.buka_contoh();
        for (j, _) in Jenis::SEMUA {
            a.sect.jenis = j;
            let l = a.panel_layar().unwrap();
            assert_eq!(l.len(), if j.potongan() { 1 } else { 2 });
            assert!(l.iter().all(|l| l.blok.len() > 10) && !l[0].titik.is_empty(), "{j:?}");
            assert!(l[0].garis.is_empty() != j.potongan());
        }
        let o = a.laporan_pdf().unwrap();
        let t = String::from_utf8_lossy(&o);
        let n: usize = t.split("/Count ").nth(1).unwrap().split('/').next().unwrap().parse().unwrap();
        assert!(n >= 7, "{n} halaman");
        if let Ok(d) = std::env::var("NW_TULIS_PDF") {
            std::fs::write(d, &o).unwrap();
        }
        a.sect.jarak = [Some(0.5); 2];
        assert!(a.laporan_pdf().unwrap_err().contains("Perbesar jarak"));
    }
    #[test]
    fn tabel_panjang_pindah_halaman() {
        let t = |n: usize| Tabel { judul: "", kepala: vec![], isi: vec![vec![]; n], catatan: vec![String::new()] };
        let n = |l: Vec<Tabel>| bagi_tabel(l).iter().map(|h| h.iter().map(|t| t.isi.len()).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(n(vec![t(3), t(4)]), [vec![3, 4]]);
        assert_eq!(n(vec![t(8), t(9)]), [vec![8], vec![9]]);
        assert_eq!(n(vec![t(40), t(2)]), [vec![16], vec![16], vec![8, 2]]);
    }
    /// Density bawaan disebut di laporan sampai diisi; lapisan tipis dibesarkan tegak, vein tidak.
    #[test]
    fn density_bawaan_dan_ve_otomatis() {
        let mut a = App::baru(false);
        a.buka_contoh();
        assert_eq!(a.ve(), 1.0);
        a.par.domain.get_mut("VN_01").unwrap().density = 2.61;
        a.par.domain.get_mut("VN_02").unwrap().density = 2.5;
        assert_eq!(a.density_bawaan(), ["VN_02"]);
        a.b.isi.iter_mut().for_each(|b| b.density = Some(2.7));
        assert!(a.density_bawaan().is_empty());
        a.mesh.clear();
        a.b.isi.iter_mut().for_each(|b| b.p[2] = 100.0 + (b.p[2] - 100.0) * 0.02);
        // sekitar 170 x 8 m
        assert_eq!(a.ve(), 5.0);
    }
    /// Volume dari peta tebal = volume block model, juga untuk satu domain.
    #[test]
    fn tebal_sesuai_volume() {
        let mut a = App::baru(false);
        a.buka_contoh();
        for d in [None, Some(0)] {
            a.sect.domain = d;
            let vol: f64 = a.b.isi.iter().zip(&a.tanda.blok).filter(|(_, t)| t.is_some_and(|t| d.is_none_or(|d| d == t as usize))).map(|(b, _)| b.uk.iter().product::<f64>()).sum();
            let isi: Vec<_> = a.b.isi.iter().enumerate().filter(|(n, _)| a.tanda.blok[*n].is_some() && a.ikut(a.tanda.blok[*n])).map(|(_, x)| (x.p, x.uk, x.kadar)).collect();
            let p = proyeksi(&a.bidang(Jenis::Long), &isi, &None, [1.0, 1.0]);
            let v = p.tebal.iter().sum::<f64>() * p.sel[0] * p.sel[1];
            assert!((v / vol - 1.0).abs() < 0.01, "{v} lawan {vol}");
        }
    }
    #[test]
    fn mode_terang_mengganti_palet() {
        tema::setel_terang(false);
        assert_eq!(Palet::Otomatis.warna(false), Palet::Baku.warna(false));
        cetak::dengan_terang(|| {
            assert_eq!(Palet::Otomatis.warna(false), Palet::Jingga.warna(false));
            assert_eq!(Palet::Otomatis.warna(true), Palet::Biru.warna(true));
        });
        assert!(!tema::terang());
    }
}
