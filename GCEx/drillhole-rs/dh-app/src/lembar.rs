//! Layout & Ekspor: lembar peta A4/A3 dari gambar yang sedang dilihat, disimpan sebagai PDF atau PNG (`mapLayoutOut`).
//! Isi peta memakai renderer yang sama dengan jendela, dengan latar putih; pratinjaunya bisa digeser langsung.
use crate::bahasa::tr;
use crate::kamera::Pandang2;
use crate::pandang::{gulir, langkah, tanda, titik_layar, tunjam, warna_kode};
use crate::render3d::{Gambar, Ruas};
use crate::{App, Kerja, Tab, render3d, tema};
use dh_core::lembar::{self, Baris, Isi, Jangkar, KERTAS, Op, P2, SKALA};
use dh_core::statistik::WARNA;
use dh_core::waktu;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
use eframe::egui_wgpu::{self, RenderState, wgpu};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// poin per mm: 1 poin = 1/96 inci, sama dengan skala di jendela
const PT: f64 = 96.0 / 25.4;
/// titik per inci berkas PNG dan gambar di PDF
const DPI: f32 = 200.0;

pub struct Lembar {
    /// Level plan, Penampang, atau 3D
    pub isi: Tab,
    /// ukuran area gambar terakhir, untuk skala otomatis
    pub layar: egui::Vec2,
    /// kosong = otomatis
    pub skala: Option<f64>,
    /// ruas berwarna terang digelapkan supaya terbaca di kertas: versi asal, versi baru, isinya
    ruas: (u64, u64, Arc<Vec<Ruas>>),
}
impl Default for Lembar {
    fn default() -> Self {
        Lembar { isi: Tab::TigaD, layar: vec2(900.0, 600.0), skala: None, ruas: Default::default() }
    }
}

fn kertas(id: &str) -> (&'static str, &'static str, P2) {
    KERTAS.into_iter().find(|k| k.0 == id).unwrap_or(KERTAS[0])
}
fn warna32([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Kerja {
    fn peta(&self, k: &str) -> String {
        self.proyek.work["map"][k].as_str().unwrap_or("").into()
    }
    fn setel_peta(&mut self, k: &str, v: &str) {
        let w = Arc::make_mut(&mut self.proyek.work);
        if !w["map"].is_object() {
            w["map"] = serde_json::json!({});
        }
        w["map"][k] = v.into();
        self.ubah += 1;
    }
    fn bingkai_layar(&self) -> Rect {
        let f = lembar::bingkai(kertas(&self.peta("paper")).2);
        Rect::from_min_size(Pos2::ZERO, vec2((f[2] * PT) as f32, (f[3] * PT) as f32))
    }
    /// Jalankan `f` seolah tab yang dipilih untuk lembar sedang dibuka.
    fn sebagai_isi<T>(&mut self, f: impl FnOnce(&mut Kerja) -> T) -> T {
        let t = std::mem::replace(&mut self.tab, self.lembar.isi);
        let h = f(self);
        self.tab = t;
        h
    }
    /// Lembar dan isi petanya.
    pub fn susun_lembar(&mut self) -> (Vec<Op>, Gambar) {
        self.sebagai_isi(|k| {
            let l = k.bingkai_layar();
            let mm = |p: Pos2| [p.x as f64 / PT, (l.height() - p.y) as f64 / PT];
            let mut a = Isi { ukuran: kertas(&k.peta("paper")).2, judul: k.peta("title"), sub: k.peta("sub"), oleh: k.peta("auth"), tanggal: waktu::tampil(waktu::sekarang())[..10].into(), legenda: k.legenda_lembar(), ..Default::default() };
            if a.sub.is_empty() {
                a.sub = k.proyek.nama.clone();
            }
            let mut g;
            if k.lembar.isi == Tab::TigaD {
                if std::mem::take(&mut k.g.paskan[0]) {
                    k.g.kam.muat(k.bor.batas, l, 1.0);
                }
                let pr = k.g.kam.proyeksi(l, 1.0);
                g = k.gambar_3d(&pr, l);
                a.ket = if k.potong { format!("Pandangan 3D, {}", k.ket_sayatan().to_lowercase()) } else { "Pandangan 3D".into() };
                let [r, u, _] = k.g.kam.basis();
                a.utara = Some([r.y, u.y]);
                if k.g.kam.orto {
                    a.skala = Some(k.g.kam.mpp(l) * PT * 1000.0);
                }
                if k.model.og_tampil && !k.potong {
                    a.label = k.model.shoot().into_iter().filter_map(|x| Some((mm(titik_layar(&pr, x.s.p[1])?), format!("{} {}", x.nama, tunjam(&x.s))))).collect();
                }
            } else {
                let v = k.pandang_lembar(l);
                let datar = k.sayatan().0.datar();
                g = k.gambar_2d(&v, l);
                a.skala = Some(v.mpp * PT * 1000.0);
                a.ket = k.ket_sayatan();
                let [p, q] = [v.dari_layar(l.left_bottom(), l, 1.0), v.dari_layar(l.right_top(), l, 1.0)];
                a.kisi = [0, 1].map(|i| {
                    let (nama, s, o) = k.sumbu_2d()[i];
                    let (lo, hi) = (o + s * p[i], o + s * q[i]);
                    // jarak kisi kira-kira 30 mm di kertas
                    tanda(lo.min(hi), lo.max(hi), langkah(v.mpp * PT * 30.0)).map(|t| (((t - o) * s - p[i]) / v.mpp / PT, format!("{nama} {}", tema::angka(t, 0)))).collect()
                });
                if datar { a.utara = Some([0.0, 1.0]) } else { a.ujung = Some(k.ujung_2d().map(String::from)) }
            }
            if k.lembar.ruas.0 != g.versi {
                let mut r = g.ruas.to_vec();
                r.iter_mut().for_each(crate::pandang::gelapkan);
                k.lembar.ruas = (g.versi, crate::pandang::nomor_baru(), Arc::new(r));
            }
            (g.area, g.versi, g.ruas) = (2, k.lembar.ruas.1, k.lembar.ruas.2.clone());
            // diterjemahkan sebelum disusun supaya lebarnya pas, lalu teks bawaan lembarnya sendiri
            a.ket = tr(a.ket);
            a.legenda.iter_mut().for_each(|b| match b {
                Baris::Judul(t) | Baris::Butir { nama: t, .. } => *t = tr(&*t),
            });
            let mut o = lembar::susun(&a);
            o.iter_mut().for_each(|x| {
                if let Op::Teks(t) = x {
                    t.t = if t.t == "U" { crate::pandang::mata_angin(0.0).into() } else { tr(&t.t) };
                }
            });
            (o, g)
        })
    }
    /// Pusat yang sama dengan tabnya; skalanya bulat dan memuat selebar layar terakhir.
    fn pandang_lembar(&mut self, l: Rect) -> Pandang2 {
        let iv = (!self.sayatan().0.datar()) as usize;
        if std::mem::take(&mut self.g.paskan[iv + 1]) {
            self.g.p2[iv].muat(self.rentang_2d(), l, 1.0);
            self.lembar.layar = l.size();
        }
        let v = self.g.p2[iv].clone();
        let s = self.lembar.layar;
        let muat = v.mpp * (s.x / l.width()).max(s.y / l.height()) as f64 * PT * 1000.0;
        Pandang2 { mpp: self.lembar.skala.unwrap_or_else(|| lembar::skala_bulat(muat)) / 1000.0 / PT, ..v }
    }
    fn legenda_lembar(&mut self) -> Vec<Baris> {
        let mut o = vec![];
        let butir = |warna, nama: String, garis| Baris::Butir { warna, nama, garis };
        let kelas = |i: usize| WARNA[i.min(WARNA.len() - 1)];
        if self.tampil_bor && self.unsur < self.bor.unsur.len() {
            o.push(Baris::Judul(format!("Data bor, {}", self.bor.unsur[self.unsur])));
            o.extend((0..=self.kelas.batas.len()).map(|i| butir(kelas(i), self.kelas.nama(i).replace('.', ","), true)));
        }
        if let Some(b) = self.bm_lihat().filter(|b| b.tampak) {
            o.push(Baris::Judul(format!("Block model, {}", b.atribut)));
            if let Some(k) = b.m.kat.get(&b.atribut) {
                o.extend(k.kamus.iter().enumerate().map(|(i, t)| butir(warna_kode(i).to_array()[..3].try_into().unwrap(), t.to_string(), false)));
            } else {
                o.extend((b.mulai..=self.kelas.batas.len()).map(|i| butir(kelas(i), self.kelas.nama(i).replace('.', ","), false)));
            }
        }
        let muka: Vec<_> = self.muka.iter().filter(|t| t.muka.tampak).map(|t| butir(t.muka.warna, t.muka.m.nama.clone(), self.lembar.isi != Tab::TigaD)).collect();
        if !muka.is_empty() {
            o.push(Baris::Judul("Permukaan".into()));
            o.extend(muka);
        }
        for (judul, isi) in self.isi_legenda() {
            if !isi.is_empty() {
                o.push(Baris::Judul(judul.into()));
                o.extend(isi.into_iter().map(|(w, t)| butir(w, t, false)));
            }
        }
        o
    }
    /// Panel kanan; `Some(true)` = simpan PDF, `Some(false)` = simpan PNG.
    pub fn ui_lembar(&mut self, ui: &mut egui::Ui) -> Option<bool> {
        let mut minta = None;
        ui.label(tema::tebal("Layout & Ekspor").size(15.0));
        ui.label(tema::redup("Isi peta dan legenda mengikuti yang sedang tampil. Geser peta langsung di pratinjau."));
        ui.add_space(4.0);
        let baris = |ui: &mut egui::Ui, t: &str, isi: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(86.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_width(86.0);
                    ui.label(tr(t));
                });
                isi(ui);
            });
        };
        baris(ui, "Isi peta", &mut |ui| {
            for (t, n) in [(Tab::Denah, "Level plan"), (Tab::Penampang, "Penampang"), (Tab::TigaD, "3D")] {
                if ui.add(tema::sakelar(n, self.lembar.isi == t)).clicked() {
                    self.lembar.isi = t;
                }
            }
        });
        let id = kertas(&self.peta("paper")).0;
        baris(ui, "Kertas", &mut |ui| {
            egui::ComboBox::from_id_salt("kertas").width(ui.available_width() - 8.0).selected_text(tr(kertas(id).1)).show_ui(ui, |ui| {
                for (k, n, _) in KERTAS {
                    if ui.selectable_label(k == id, tr(n)).clicked() && k != id {
                        self.setel_peta("paper", k);
                    }
                }
            });
        });
        if self.lembar.isi != Tab::TigaD {
            baris(ui, "Skala", &mut |ui| {
                let nama = |s: Option<f64>| s.map_or("Otomatis".to_string(), |v| format!("1 : {}", tema::angka(v, 0)));
                egui::ComboBox::from_id_salt("skala").width(ui.available_width() - 8.0).selected_text(tr(nama(self.lembar.skala))).show_ui(ui, |ui| {
                    for s in std::iter::once(None).chain(SKALA.map(Some)) {
                        ui.selectable_value(&mut self.lembar.skala, s, tr(nama(s)));
                    }
                });
            });
        }
        for (k, t, contoh) in [("title", "Judul", "Peta Geologi"), ("sub", "Lokasi", self.proyek.nama.as_str().to_owned().as_str()), ("auth", "Dibuat oleh", "Nama")] {
            let mut v = self.peta(k);
            let mut ubah = false;
            baris(ui, t, &mut |ui| ubah = ui.add(egui::TextEdit::singleline(&mut v).hint_text(tr(contoh)).desired_width(ui.available_width() - 12.0)).changed());
            if ubah {
                self.setel_peta(k, &v);
            }
        }
        ui.add_space(6.0);
        let lebar = vec2(ui.available_width(), 30.0);
        if ui.add(tema::utama("Simpan PDF…").min_size(lebar)).on_hover_text(tr("Skala tepat bila dicetak pada ukuran kertas yang sama, tanpa penyesuaian ke halaman")).clicked() {
            minta = Some(true);
        }
        if ui.add(egui::Button::new(tr("Simpan PNG…")).min_size(lebar)).on_hover_text(tr("Lembar yang sama sebagai gambar")).clicked() {
            minta = Some(false);
        }
        minta
    }
}

impl App {
    pub fn ui_lembar_tab(&mut self, ui: &mut egui::Ui, l: Rect) {
        let Some(k) = &mut self.kerja else { return };
        let [w, h] = kertas(&k.peta("paper")).2;
        let s = ((l.width() - 40.0) / w as f32).min((l.height() - 40.0) / h as f32);
        let r = Rect::from_center_size(l.center(), vec2(w as f32, h as f32) * s);
        let f = lembar::bingkai([w, h]);
        let peta = Rect::from_min_size(r.min + vec2(f[0] as f32, (h - f[1] - f[3]) as f32) * s, vec2(f[2] as f32, f[3] as f32) * s);
        let e = ui.interact(peta, ui.scope_id().with("lembar"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Grab);
        let layar = k.bingkai_layar();
        let ke = layar.width() / peta.width();
        let (d, z) = (e.drag_delta() * ke, gulir(ui, &e));
        let kursor = e.hover_pos().map(|p| ((p - peta.min) * ke).to_pos2());
        let tiga = k.lembar.isi == Tab::TigaD;
        let kanan = e.dragged_by(egui::PointerButton::Secondary) || ui.input(|i| i.modifiers.shift);
        k.sebagai_isi(|k| {
            if tiga {
                if kanan { k.g.kam.geser(d, layar, 1.0) } else { k.g.kam.putar(d) }
                if let Some(z) = z {
                    k.g.kam.dekat(z, kursor, layar, 1.0);
                }
            } else if d != egui::Vec2::ZERO {
                let mpp = k.pandang_lembar(layar).mpp;
                let iv = (!k.sayatan().0.datar()) as usize;
                let p = &mut k.g.p2[iv].pusat;
                *p = [p[0] - d.x as f64 * mpp, p[1] + d.y as f64 * mpp];
            }
        });
        let (isi, g) = k.susun_lembar();
        let p = ui.painter_at(l);
        p.rect_filled(l, 0.0, tema::dasar());
        lukis(&p, r, [w, h], &isi, Some(g));
    }
    pub fn pilih_lembar(&mut self, pdf: bool) {
        let Some(k) = &self.kerja else { return };
        let (nama, jenis, eks) = (k.nama_lembar(), if pdf { "PDF" } else { "Gambar PNG" }, if pdf { "pdf" } else { "png" });
        if let Some(f) = rfd::FileDialog::new().add_filter(tr(jenis), &[eks]).set_file_name(format!("{nama}.{eks}")).save_file() {
            self.simpan_lembar(&f, pdf);
        }
    }
    pub fn simpan_lembar(&mut self, f: &Path, pdf: bool) {
        let r = self.tulis_lembar(f, pdf);
        self.lapor_simpan("Lembar", f, r);
    }
    fn lapor_simpan(&mut self, apa: &str, f: &Path, r: Result<(), String>) {
        match r {
            Ok(()) => self.catat(false, format!("{apa} disimpan: {}", f.display())),
            Err(e) => self.gagal(format!("{apa} tidak tersimpan. {e}")),
        }
    }
    fn tulis_lembar(&mut self, f: &Path, pdf: bool) -> Result<(), String> {
        let rs = self.gpu.clone().ok_or("Kartu grafis tidak terbaca.")?;
        let k = self.kerja.as_mut().ok_or("Belum ada proyek.")?;
        let ukuran = kertas(&k.peta("paper")).2;
        let (isi, g) = k.susun_lembar();
        let kotak = |[w, h]: P2| Rect::from_min_size(Pos2::ZERO, vec2((w * PT) as f32, (h * PT) as f32));
        let b = if pdf {
            let fr = lembar::bingkai(ukuran);
            let l = kotak([fr[2], fr[3]]);
            let mut g = Some(g);
            let peta = foto(&rs, l.size(), |p| {
                p.extend(g.take().map(|g| egui::Shape::from(egui_wgpu::Callback::new_paint_callback(l, g))));
            })?;
            lembar::pdf(ukuran, &isi, Some(&peta), &k.nama_lembar())
        } else {
            let l = kotak(ukuran);
            let mut g = Some(g);
            png(&foto(&rs, l.size(), |p| lukis(p, l, ukuran, &isi, g.take()))?)
        };
        std::fs::write(f, b).map_err(|e| e.to_string())
    }
    /// Gambar yang sedang tampil, tanpa panel di sekelilingnya (`savePNG`).
    pub fn pilih_tampilan(&mut self, ctx: &egui::Context) {
        let Some(k) = &self.kerja else { return };
        let nama = format!("{}_{}.png", js_nama(&k.proyek.nama), waktu::ringkas(waktu::sekarang()));
        if let Some(f) = rfd::FileDialog::new().add_filter(tr("Gambar PNG"), &["png"]).set_file_name(nama).save_file() {
            self.potret_tampilan(f, ctx);
        }
    }
    pub fn potret_tampilan(&mut self, f: PathBuf, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        let c = ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |g| {
            let _ = tx.send(g);
            c.request_repaint();
        })));
        self.potretan = Some((f, rx));
    }
    pub fn detak_tampilan(&mut self, ctx: &egui::Context) {
        let Some((f, g)) = self.potretan.as_ref().and_then(|(f, rx)| Some((f.clone(), rx.try_recv().ok()?))) else { return };
        self.potretan = None;
        let g = g.region(&self.layar.shrink(1.0), Some(ctx.pixels_per_point()));
        let [w, h] = g.resolution();
        let r = std::fs::write(&f, png(&lembar::Gambar { w, h, rgb: g.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect() }));
        self.lapor_simpan("Gambar tampilan", &f, r.map_err(|e| e.to_string()));
    }
}
pub type Potretan = (PathBuf, Receiver<Arc<egui::ColorImage>>);

fn js_nama(t: &str) -> String {
    t.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect()
}
impl Kerja {
    fn nama_lembar(&self) -> String {
        let t = self.peta("title");
        format!("{}_{}", js_nama(if t.trim().is_empty() { "Peta_Geologi" } else { t.trim() }), waktu::ringkas(waktu::sekarang()))
    }
}

/// Lembar di atas kertas putih seluas `r`.
fn lukis(p: &egui::Painter, r: Rect, [w, h]: P2, isi: &[Op], mut g: Option<Gambar>) {
    let s = r.width() / w as f32;
    let ke = |q: &P2| pos2(r.left() + q[0] as f32 * s, r.top() + (h - q[1]) as f32 * s);
    let kotak = |q: &[f64; 4]| Rect::from_two_pos(ke(&[q[0], q[1]]), ke(&[q[0] + q[2], q[1] + q[3]]));
    let garis = |t: f64, c| Stroke::new((t as f32 * s).max(0.4), warna32(c));
    p.rect_filled(r, 0.0, Color32::WHITE);
    for u in isi {
        match u {
            Op::Peta(q) => p.extend(g.take().map(|g| egui::Shape::from(egui_wgpu::Callback::new_paint_callback(kotak(q), g)))),
            Op::Kotak { r, isi, tepi } => {
                if let Some(c) = isi {
                    p.rect_filled(kotak(r), 0.0, warna32(*c));
                }
                if let Some((c, t)) = tepi {
                    p.rect_stroke(kotak(r), 0.0, garis(*t, *c), egui::StrokeKind::Middle);
                }
            }
            Op::Garis { p: q, warna, tebal } => drop(p.add(egui::Shape::line(q.iter().map(ke).collect(), garis(*tebal, *warna)))),
            Op::Poli { p: q, isi } => {
                let mut m = egui::Mesh::default();
                q.iter().for_each(|q| m.colored_vertex(ke(q), warna32(*isi)));
                (2..q.len() as u32).for_each(|i| m.add_triangle(0, i - 1, i));
                p.add(m);
            }
            Op::Teks(t) => {
                let u = t.s as f32 * s * 0.95;
                if u < 1.0 || t.t.is_empty() {
                    continue;
                }
                let j = p.layout_no_wrap(t.t.clone(), if t.tebal { tema::huruf_tebal(u) } else { FontId::proportional(u) }, warna32(t.warna));
                let dx = match t.jangkar {
                    Jangkar::Awal => 0.0,
                    Jangkar::Tengah => j.size().x / 2.0,
                    Jangkar::Akhir => j.size().x,
                };
                // garis dasar huruf kira-kira 80% tinggi baris
                let di = ke(&t.p) - vec2(dx, j.size().y * 0.8);
                if t.halo {
                    let h = (u * 0.1).max(0.6);
                    for d in [vec2(h, 0.0), vec2(-h, 0.0), vec2(0.0, h), vec2(0.0, -h)] {
                        p.add(egui::epaint::TextShape::new(di + d, j.clone(), Color32::WHITE).with_override_text_color(Color32::WHITE));
                    }
                }
                p.galley(di, j, warna32(t.warna));
            }
        }
    }
}

/// Lukis di luar layar pada `DPI`, latar putih.
fn foto(rs: &RenderState, ukuran: egui::Vec2, mut isi: impl FnMut(&egui::Painter)) -> Result<lembar::Gambar, String> {
    let ppp = DPI / 96.0;
    let [w, h] = [ukuran.x, ukuran.y].map(|v| (v * ppp).round() as u32);
    let (dev, q) = (&rs.device, &rs.queue);
    let maks = dev.limits().max_texture_dimension_2d;
    if w.max(h) > maks {
        return Err(format!("Kartu grafis hanya mendukung gambar sampai {maks} piksel."));
    }
    let ctx = egui::Context::default();
    tema::pasang(&ctx);
    let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, ukuran)), max_texture_side: Some(maks as usize), ..Default::default() };
    raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
    let mut o = ctx.run_ui(raw, |ui| isi(&ui.ctx().layer_painter(egui::LayerId::background())));
    let bentuk = ctx.tessellate(o.shapes, o.pixels_per_point);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let opsi = egui_wgpu::RendererOptions { msaa_samples: render3d::MSAA, depth_stencil_format: Some(render3d::DEPTH), dithering: false, ..Default::default() };
    let luar = RenderState { target_format: format, renderer: Arc::new(egui::mutex::RwLock::new(egui_wgpu::Renderer::new(dev, format, opsi))), ..rs.clone() };
    render3d::pasang(&luar);
    let mut r = luar.renderer.write();
    for (id, d) in &o.textures_delta.set {
        d.iter().for_each(|d| r.update_texture(dev, q, *id, d));
    }
    o.textures_delta.clear();
    let ekstent = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let tekstur = |format, sample_count, usage| dev.create_texture(&wgpu::TextureDescriptor { label: Some("lembar"), size: ekstent, mip_level_count: 1, sample_count, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
    use wgpu::TextureUsages as T;
    let (halus, dalam, hasil) = (tekstur(format, render3d::MSAA, T::RENDER_ATTACHMENT), tekstur(render3d::DEPTH, render3d::MSAA, T::RENDER_ATTACHMENT), tekstur(format, 1, T::RENDER_ATTACHMENT | T::COPY_SRC));
    let [vh, vd, vs] = [&halus, &dalam, &hasil].map(|t| t.create_view(&Default::default()));
    let mut enc = dev.create_command_encoder(&Default::default());
    let layar = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: o.pixels_per_point };
    let mut perintah = r.update_buffers(dev, q, &mut enc, &bentuk, &layar);
    {
        let mut rp = enc
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lembar"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &vh, resolve_target: Some(&vs), depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::WHITE), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &vd, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            })
            .forget_lifetime();
        r.render(&mut rp, &bentuk, &layar);
    }
    let baris = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("lembar"), size: baris as u64 * h as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    enc.copy_texture_to_buffer(hasil.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(baris), rows_per_image: None } }, ekstent);
    perintah.push(enc.finish());
    q.submit(perintah);
    let (tx, rx) = std::sync::mpsc::channel();
    buf.slice(..).map_async(wgpu::MapMode::Read, move |r| drop(tx.send(r)));
    dev.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let isi = buf.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
    let rgb = isi.chunks(baris as usize).flat_map(|b| b[..w as usize * 4].chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]])).collect();
    Ok(lembar::Gambar { w: w as usize, h: h as usize, rgb })
}
pub fn png(g: &lembar::Gambar) -> Vec<u8> {
    let mut o = vec![];
    let mut e = png::Encoder::new(&mut o, g.w as u32, g.h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_pixel_dims(Some(png::PixelDimensions { xppu: (DPI / 0.0254) as u32, yppu: (DPI / 0.0254) as u32, unit: png::Unit::Meter }));
    e.write_header().and_then(|mut w| w.write_image_data(&g.rgb)).expect("ukuran gambar sesuai");
    o
}
