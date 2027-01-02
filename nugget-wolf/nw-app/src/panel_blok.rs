//! Panel AOI dan ukuran blok, peta digitasi, klasifikasi, dan validasi.
use crate::app::{App, Simpul, Tab, WARNA_GOLONGAN, WARNA_TOPO, Warna};
use crate::grafik::{self, Seri, Tanda, angka, ribuan};
use crate::panel::{awas, baris, catatan, isian, persen, utama};
use crate::tema::{self, tebal};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, RichText, Sense, Stroke, Ui, pos2, vec2};
use nw_core::hitung::{Lingkup, SumberZ};
use nw_core::kelas::{Ambang, Kelas};
use nw_core::kerangka::MAKS_SUB;
use nw_core::kriging::{Sembunyi, Tipe};
use nw_core::mesh::Mesh;
use std::collections::HashMap;

const NN: Color32 = Color32::from_rgb(0xA9, 0xAE, 0xB6);
pub const VALIDASI: [&str; 4] = ["Rata-rata dan volume", "Swath plot", "Validasi silang", "Sebelum dan sesudah"];

fn ukuran(u: [f64; 3]) -> String {
    let r = |v: f64| ribuan(v, [0, 1, 2, 3].into_iter().find(|d| (v * 10f64.powi(*d)).fract().abs() < 1e-9).unwrap_or(3) as usize);
    format!("{} × {} × {} m", r(u[0]), r(u[1]), r(u[2]))
}

/// Garis tepi wireframe dilihat dari atas: sisi segitiga tempat permukaannya berbalik, dan sisi yang terbuka.
pub fn siluet(m: &Mesh) -> Vec<[[f64; 2]; 2]> {
    let mut sisi: HashMap<(u32, u32), [u8; 2]> = HashMap::new();
    for t in &m.t {
        let [a, b, c] = t.map(|i| m.v[i as usize]);
        let atas = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0;
        for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            sisi.entry((p.min(q), p.max(q))).or_default()[atas as usize] += 1;
        }
    }
    let mut o: Vec<_> = sisi.into_iter().filter(|(_, n)| n[0] != 0 && n[1] != 0 || n[0] + n[1] == 1).map(|x| x.0).collect();
    o.sort_unstable();
    o.into_iter().map(|(a, b)| [a, b].map(|i| [m.v[i as usize][0], m.v[i as usize][1]])).collect()
}

impl App {
    fn hapus_boundary(&mut self) {
        self.par.poligon.clear();
        self.par.z.poligon = None;
        if self.par.lingkup == Lingkup::Boundary {
            self.par.lingkup = Lingkup::Aoi;
        }
    }
    // ------------------------------------------------------------ AOI & blok

    pub(crate) fn prop_aoi(&mut self, ui: &mut Ui) {
        ui.heading("AOI & blok");
        if !self.b.isi.is_empty() && !self.b_buatan {
            awas(ui, format!("Block model {} sedang dipakai, jadi kisi dan ukuran bloknya mengikuti model itu. Isian ukuran blok di bawah hanya untuk Mulai dari nol; AOI dan boundary tetap berlaku.", self.b.nama));
            if ui.button("Lepas block model ini").on_hover_text("Hasil di layar dibuang; berkas aslinya tidak berubah.").clicked() {
                self.lepas_model();
            }
            ui.separator();
        }
        ui.label(tebal("Ukuran blok"));
        let mut uk = self.par.blok();
        let mut ubah = false;
        for (k, n) in ["Timur (X)", "Utara (Y)", "Tinggi (Z)"].iter().enumerate() {
            ubah |= isian(ui, n, &mut uk[k], 0.5, 0.1..=1000.0, " m");
        }
        if ubah {
            self.setel_blok(uk);
        }
        ui.horizontal(|ui| {
            catatan(ui, "Isi 1/8 spasi bor:");
            for (n, t) in [("Vein", Tipe::Vein), ("Laterit", Tipe::Laterit)] {
                if ui.small_button(n).on_hover_text(ukuran(self.blok_bawaan(t))).clicked() {
                    self.setel_blok(self.blok_bawaan(t));
                    ubah = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Sub-blok minimum").color(tema::redup()));
            let nama = |s: u8| if s == 0 { "tanpa sub-blok".to_string() } else { format!("÷{}: {}", 1 << s, ukuran(self.par.blok().map(|u| u / (1u32 << s) as f64))) };
            let kini = nama(self.par.sub.min(MAKS_SUB));
            let pilihan: Vec<String> = (0..=MAKS_SUB).map(nama).collect();
            egui::ComboBox::from_id_salt("sub").width(170.0).selected_text(kini).show_ui(ui, |ui| {
                for (s, n) in pilihan.into_iter().enumerate() {
                    ubah |= ui.selectable_value(&mut self.par.sub, s as u8, n).changed();
                }
            });
        });
        catatan(ui, "Hanya blok di batas wireframe dan topografi yang dipecah. Kadar sub-blok sama dengan kadar blok induknya.");
        let isi = |p: [f64; 3]| p[0] * p[1] * p[2];
        let v: f64 = self.padat.iter().map(|p| p.volume).sum();
        if v > 0.0 {
            let n = (v / isi(self.par.blok())).ceil();
            baris(ui, "Perkiraan blok induk", format!("± {}", ribuan(n, 0)));
            if n > 1e6 {
                awas(ui, "Lebih dari sejuta blok: kriging akan lama. Pertimbangkan blok yang lebih besar.");
            }
        }
        ui.horizontal(|ui| {
            let bisa = !self.padat.is_empty() && (self.b.isi.is_empty() || self.b_buatan);
            if ui.add_enabled(bisa, egui::Button::new("Buat blok sekarang")).on_disabled_hover_text("Perlu wireframe domain, dan tidak ada block model dari berkas").on_hover_text("Melihat blok dan jumlah pastinya sebelum kriging.").clicked() {
                match self.buat_kerangka() {
                    Ok(()) => {
                        let sub = self.b.isi.iter().filter(|b| b.uk != self.par.blok()).count();
                        self.pesan = Some((true, format!("{} blok, {} di antaranya sub-blok. {}", nw_core::js::ribuan(self.b.isi.len()), nw_core::js::ribuan(sub), self.teks_terpotong().unwrap_or_default())));
                        self.tab = Tab::Tiga;
                    }
                    Err(e) => self.gagal(e),
                }
            }
        });
        if let Some(t) = self.teks_terpotong().filter(|_| self.b_buatan) {
            awas(ui, t);
        }
        ui.separator();
        ui.label(tebal("Area of interest"));
        if let Some(mut a) = self.aoi() {
            let mut geser = false;
            for (k, n) in ["Timur minimum", "Timur maksimum", "Utara minimum", "Utara maksimum"].iter().enumerate() {
                geser |= isian(ui, n, &mut a[k], 1.0, -1e8..=1e8, " m");
            }
            let sumber = self.par.sumber_z();
            let mut pilih = sumber;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Batas Z").color(tema::redup()));
                for (s, n, t) in [(SumberZ::Bor, "Drill hole", "Dari sebaran data bor, ditambah 20 m ke bawah dan 10 m ke atas"), (SumberZ::Poligon, "Poligon", "Dari elevasi terendah dan tertinggi boundary"), (SumberZ::Set, "Set elevasi", "RL minimum dan maksimum diketik sendiri")] {
                    ui.selectable_value(&mut pilih, s, n).on_hover_text(t);
                }
            });
            if sumber == SumberZ::Set {
                for (k, n) in [(4, "RL minimum"), (5, "RL maksimum")] {
                    geser |= isian(ui, n, &mut a[k], 1.0, -1e8..=1e8, " m");
                }
            } else {
                if sumber == SumberZ::Poligon {
                    ubah |= isian(ui, "Tambahan ke bawah", &mut self.par.z.tambah[0], 1.0, 0.0..=5000.0, " m");
                    ubah |= isian(ui, "Tambahan ke atas", &mut self.par.z.tambah[1], 1.0, 0.0..=5000.0, " m");
                    match (self.par.rl_poligon(), self.par.z.poligon) {
                        (Some(z), _) => [a[4], a[5]] = z,
                        (None, Some(z)) => awas(ui, format!("Semua titik poligon di RL {} m, jadi tebalnya nol. RL semula dipertahankan; isi tambahan ke bawah atau ke atas untuk memakai poligon.", ribuan(z[0], 1))),
                        _ => awas(ui, "Belum ada poligon berelevasi: yang digambar di peta atau yang semua elevasinya 0 tidak punya RL. RL semula dipertahankan."),
                    }
                }
                baris(ui, "RL minimum", format!("{} m", ribuan(a[4], 1)));
                baris(ui, "RL maksimum", format!("{} m", ribuan(a[5], 1)));
            }
            if pilih != sumber || geser {
                // sumber Z yang sedang dipakai ditetapkan, supaya kotak samping yang diketik tidak ikut mengunci RL
                self.par.z.sumber = Some(pilih);
                if geser && pilih != SumberZ::Set {
                    // RL dari poligon atau bor tidak ikut tersimpan di kotak
                    if let Some(l) = self.par.aoi.or_else(|| self.aoi_bawaan()) {
                        [a[4], a[5]] = [l[4], l[5]];
                    }
                }
                if geser || pilih == SumberZ::Set {
                    self.par.aoi = Some(a);
                }
                ubah = true;
            }
            if self.par.lingkup == Lingkup::Boundary && self.par.poligon.iter().flatten().any(|p| p[0] < a[0] || p[0] > a[1] || p[1] < a[2] || p[1] > a[3]) {
                awas(ui, "Boundary keluar dari kotak AOI. Bagian yang di luar kotak tidak diestimasi; luaskan Timur dan Utara bila perlu.");
            }
            if self.par.aoi.is_some() || self.par.z.sumber.is_some() {
                if ui.button("Kembali ke bawaan").clicked() {
                    (self.par.aoi, self.par.z.sumber) = (None, None);
                    ubah = true;
                }
            } else {
                catatan(ui, if self.buka.is_some() { "Bawaan: seluruh block model yang dibuka dan sebaran data bor." } else { "Bawaan: sebaran data bor ditambah 50 m ke samping, 20 m ke bawah, dan 10 m ke atas." });
            }
        } else {
            catatan(ui, "Terisi sendiri dari sebaran data bor sesudah collar atau komposit dibuka.");
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Boundary").color(tema::redup()));
            ui.label(if self.par.poligon.is_empty() { "tidak ada".to_string() } else { self.par.poligon.len().to_string() });
            if ui.button("Gambar di peta").clicked() {
                self.tab = Tab::Aoi;
                self.denah.gambar = Some(vec![]);
            }
            if !self.par.poligon.is_empty() && ui.button("Hapus").clicked() {
                self.hapus_boundary();
                ubah = true;
            }
        });
        catatan(ui, "Boundary dari luar: buka .str atau .dxf berisi garis lewat Buka data. Dipakai pada mode Di dalam boundary (panel Kriging), untuk blok induk yang titik tengahnya di dalam poligon.");
        ui.separator();
        ui.label(tebal("Topografi"));
        if let Some((m, _)) = &self.topo {
            let n = m.nama.clone();
            ui.horizontal(|ui| {
                ui.colored_label(WARNA_TOPO, "■");
                ui.label(n);
                if ui.small_button("Lepas").on_hover_text("Kembali menjadi wireframe biasa").clicked() {
                    self.lepas_topo();
                    self.data_berubah();
                }
            });
            catatan(ui, "Blok di atas permukaan ini tidak dibuat.");
        } else {
            catatan(ui, "Belum ada. Permukaan yang namanya memuat \"topo\" dikenali sendiri; yang lain dipilih di panel Wireframe.");
        }
        if !self.density.is_empty() {
            ui.separator();
            ui.label(tebal("Density"));
            let mut pakai = !self.par.tanpa_density_data;
            if ui.checkbox(&mut pakai, format!("Dari {} pengukuran, per blok", nw_core::js::ribuan(self.density.len()))).changed() {
                self.par.tanpa_density_data = !pakai;
                self.isi_density();
                ubah = true;
                self.kotor = true;
            }
            catatan(ui, "Inverse distance di dalam domain yang sama. Blok yang tidak terjangkau memakai density di Domain.");
        }
        ui.separator();
        egui::CollapsingHeader::new("Titik asal model").show(ui, |ui| {
            for (k, n) in ["Timur (X)", "Utara (Y)", "RL (Z)"].iter().enumerate() {
                ubah |= isian(ui, n, &mut self.par.asal[k], 0.5, -1e8..=1e8, " m");
            }
            catatan(ui, "Sudut blok selalu berada di kelipatan ukuran blok dari titik ini. Nilai 0 cocok untuk hampir semua model.");
        });
        self.par_ubah(ubah);
    }

    /// Peta dari atas: bor, tepi wireframe, AOI, dan poligon yang digambar.
    pub(crate) fn isi_denah(&mut self, ui: &mut Ui) {
        egui::Panel::top("alat_denah").frame(egui::Frame::new().fill(tema::panel()).inner_margin(egui::Margin::symmetric(12, 7))).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(g) = &mut self.denah.gambar {
                    let n = g.len();
                    let selesai = ui.add_enabled(n > 2, utama("Selesai")).clicked();
                    if ui.add_enabled(n > 0, egui::Button::new("Urungkan titik")).clicked() {
                        g.pop();
                    }
                    let batal = ui.button("Batal").clicked();
                    catatan(ui, format!("Klik peta untuk menambah titik ({n} titik). Seret untuk menggeser peta."));
                    if selesai {
                        self.par.poligon.extend(self.denah.gambar.take());
                        self.par.lingkup = Lingkup::Boundary;
                        self.par_ubah(true);
                    } else if batal {
                        self.denah.gambar = None;
                    }
                } else {
                    if ui.add(utama("Gambar boundary")).clicked() {
                        self.denah.gambar = Some(vec![]);
                    }
                    if ui.add_enabled(!self.par.poligon.is_empty(), egui::Button::new("Hapus boundary")).clicked() {
                        self.hapus_boundary();
                        self.par_ubah(true);
                    }
                }
                if ui.button("Muat semua").clicked() {
                    self.denah.pandang = None;
                }
            });
        });
        let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if r.width() < 40.0 || r.height() < 40.0 {
            return;
        }
        let aoi = self.aoi();
        let (mut tengah, mut mpp) = self.denah.pandang.unwrap_or_else(|| {
            let mut g = self.batas().map_or([0.0, 100.0, 0.0, 100.0], |g| [g[0], g[1], g[2], g[3]]);
            for p in aoi.iter().flat_map(|a| [[a[0], a[2]], [a[1], a[3]]]).chain(self.par.poligon.iter().flatten().copied()) {
                g = [g[0].min(p[0]), g[1].max(p[0]), g[2].min(p[1]), g[3].max(p[1])];
            }
            ([(g[0] + g[1]) / 2.0, (g[2] + g[3]) / 2.0], (((g[1] - g[0]) / r.width() as f64).max((g[3] - g[2]) / r.height() as f64) * 1.12).max(1e-3))
        });
        if resp.dragged() {
            let d = resp.drag_delta();
            tengah = [tengah[0] - d.x as f64 * mpp, tengah[1] + d.y as f64 * mpp];
            self.denah.pandang = Some((tengah, mpp));
        }
        let ke_peta = |p: Pos2, t: [f64; 2], m: f64| [t[0] + (p.x - r.center().x) as f64 * m, t[1] - (p.y - r.center().y) as f64 * m];
        if let Some(h) = resp.hover_pos() {
            let z = ui.input(|i| i.smooth_scroll_delta().y as f64 * -0.0022).exp() / ui.input(|i| i.zoom_delta() as f64);
            if (z - 1.0).abs() > 1e-9 {
                let (a, m) = (ke_peta(h, tengah, mpp), (mpp * z).clamp(1e-3, 1e4));
                let b = ke_peta(h, tengah, m);
                (tengah, mpp) = ([tengah[0] + a[0] - b[0], tengah[1] + a[1] - b[1]], m);
                self.denah.pandang = Some((tengah, mpp));
            }
        }
        if let (true, Some(p), Some(g)) = (resp.clicked(), resp.interact_pointer_pos(), &mut self.denah.gambar) {
            g.push(ke_peta(p, tengah, mpp).map(|v| (v * 100.0).round() / 100.0));
            self.denah.pandang = Some((tengah, mpp));
        }
        let s = |p: [f64; 2]| pos2(r.center().x + ((p[0] - tengah[0]) / mpp) as f32, r.center().y - ((p[1] - tengah[1]) / mpp) as f32);
        let p = ui.painter_at(r);
        // kisi koordinat
        let l = grafik::langkah(r.width() as f64 * mpp, 8.0);
        let (a, z) = (ke_peta(r.left_bottom(), tengah, mpp), ke_peta(r.right_top(), tengah, mpp));
        let kecil = FontId::proportional(11.0);
        for d in 0..2 {
            for i in (a[d] / l).ceil() as i64..=(z[d] / l).floor() as i64 {
                let v = i as f64 * l;
                let q = if d == 0 { s([v, tengah[1]]) } else { s([tengah[0], v]) };
                let (u, w) = if d == 0 { (pos2(q.x, r.top()), pos2(q.x, r.bottom())) } else { (pos2(r.left(), q.y), pos2(r.right(), q.y)) };
                p.line_segment([u, w], Stroke::new(1.0, tema::bd().gamma_multiply(0.6)));
                let t = ribuan(v, if l < 1.0 { 1 } else { 0 });
                if d == 0 { p.text(pos2(q.x + 3.0, r.bottom() - 3.0), Align2::LEFT_BOTTOM, t, kecil.clone(), tema::redup()) } else { p.text(pos2(r.left() + 4.0, q.y - 2.0), Align2::LEFT_BOTTOM, t, kecil.clone(), tema::redup()) };
            }
        }
        let siluet = self.denah.siluet.get_or_insert_with(|| self.mesh.iter().map(siluet).collect());
        for (i, l) in siluet.iter().enumerate() {
            let nama = &self.mesh[i].nama;
            let c = tema::DOMAIN[self.tanda.nama.iter().position(|n| n == nama).unwrap_or(i) % tema::DOMAIN.len()];
            l.iter().for_each(|g| { p.line_segment(g.map(s), Stroke::new(1.5, c)); });
        }
        let lubang = self.denah.lubang.get_or_insert_with(|| {
            let mut ada = std::collections::HashSet::new();
            if self.bor.collar.is_empty() { self.k.isi.iter().filter(|k| k.lubang.is_empty() || ada.insert(&k.lubang)).map(|k| [k.p[0], k.p[1]]).collect() } else { self.bor.collar.iter().map(|c| [c.p[0], c.p[1]]).collect() }
        });
        for h in lubang.iter().map(|h| s(*h)).filter(|h| r.contains(*h)) {
            p.circle_filled(h, 2.5, tema::tx());
        }
        if let Some(a) = aoi {
            let q = [[a[0], a[2]], [a[1], a[2]], [a[1], a[3]], [a[0], a[3]], [a[0], a[2]]].map(s);
            p.extend(egui::Shape::dashed_line(&q, Stroke::new(1.5, tema::emas()), 7.0, 5.0));
        }
        for g in &self.par.poligon {
            p.add(egui::Shape::closed_line(g.iter().map(|q| s(*q)).collect(), Stroke::new(2.0, tema::pri())));
        }
        if let Some(g) = &self.denah.gambar {
            let mut t: Vec<Pos2> = g.iter().map(|q| s(*q)).collect();
            t.iter().for_each(|t| { p.circle_filled(*t, 4.0, tema::pri()); });
            t.extend(resp.hover_pos());
            p.add(egui::Shape::line(t, Stroke::new(2.0, tema::pri())));
        }
        p.text(r.right_top() + vec2(-12.0, 10.0), Align2::RIGHT_TOP, "Titik = lubang bor · garis putus emas = AOI · biru = boundary", kecil, tema::redup());
    }

    // ------------------------------------------------------------ klasifikasi

    pub(crate) fn prop_kelas(&mut self, ui: &mut Ui) {
        ui.heading("Klasifikasi");
        catatan(ui, "Kelas usulan dari mutu kriging tiap blok. Semua syarat satu baris harus terpenuhi; blok terisi lainnya Inferred.");
        let mut ubah = false;
        if !self.lembar.is_empty() {
            let kini = self.unsur_kelas().to_string();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Menurut kriging unsur").color(tema::redup()));
                egui::ComboBox::from_id_salt("ukelas").selected_text(&kini).show_ui(ui, |ui| {
                    for u in self.daftar_unsur() {
                        if ui.selectable_label(u == kini, &u).clicked() {
                            self.par.unsur_kelas = u;
                            ubah = true;
                        }
                    }
                });
            });
        }
        for (n, c, s) in [("Measured", WARNA_GOLONGAN[0], &mut self.par.ambang.measured), ("Indicated", WARNA_GOLONGAN[1], &mut self.par.ambang.indicated)] {
            ui.separator();
            ui.horizontal(|ui| {
                ui.colored_label(c, "■");
                ui.label(tebal(n));
            });
            ubah |= isian(ui, "Jarak paling jauh", &mut s.jarak, 0.05, 0.1..=5.0, " × range");
            ubah |= isian(ui, "Komposit paling sedikit", &mut s.komposit, 0.1, 1..=40, "");
            ubah |= isian(ui, "Slope of regression paling kecil", &mut s.sor, 0.01, 0.0..=1.0, "");
            ubah |= isian(ui, "Lubang paling sedikit", &mut s.lubang, 0.1, 1..=20, "");
            ubah |= isian(ui, "Spasi bor paling besar", &mut s.spasi, 1.0, 1.0..=1000.0, " m");
        }
        ui.separator();
        if ui.button("Kembali ke nilai awal").clicked() {
            self.par.ambang = Ambang::default();
            ubah = true;
        }
        if ubah {
            self.isi_kelas();
        }
        awas(ui, "Usulan awal, bukan pernyataan Mineral Resource. Penetapan kelas tetap wewenang Competent Person (JORC / KCMI).");
    }

    pub(crate) fn isi_klasifikasi(&mut self, ui: &mut Ui) {
        ui.label(tebal("Tonase per kelas").size(17.0));
        if self.golongan.iter().all(|k| k.is_none()) {
            return catatan(ui, "Jalankan kriging dulu. Kelas dihitung dari jumlah komposit dan lubang di dalam jarak tertentu, slope of regression, dan spasi bor tiap blok, jadi tidak bisa dinilai dari CSV block model.");
        }
        if let Some((n, m)) = self.kelas_mentok() {
            awas(ui, format!("{n}: pass 1 hanya memakai {m} komposit, di bawah syarat Indicated ({}), jadi bloknya pasti Inferred. Setel otomatis sengaja mengurangi komposit supaya varians cocok dengan SMU. Untuk klasifikasi, naikkan maksimum komposit di panel Kriging, lalu Jalankan apa adanya.", self.par.ambang.indicated.komposit));
        }
        let sat = self.par.satuan();
        ui.horizontal(|ui| {
            ui.label(format!("Cut-off {}", self.par.unsur));
            ui.add(egui::DragValue::new(&mut self.cut_kelas).speed(0.05).range(0.0..=1e6).suffix(format!(" {sat}")));
            if ui.button("Warnai 3D menurut kelas").clicked() {
                (self.warna, self.kotor) = (Warna::Kelas, true);
                self.lapis[2] = true;
                self.tab = Tab::Tiga;
            }
        });
        let c = self.cut_kelas;
        if self.tonase.as_ref().is_none_or(|t| t.0 != c) {
            self.tonase = Some((c, self.tonase_kelas(c)));
        }
        let unsur: Vec<(String, bool)> = std::iter::once((self.par.unsur.clone(), self.par.persen)).chain(self.lembar.iter().filter(|l| l.nilai.iter().any(|n| n.0.is_some())).map(|l| (l.unsur.clone(), l.persen))).collect();
        let t = &self.tonase.as_ref().unwrap().1;
        ui.add_space(6.0);
        let total: f64 = t.iter().map(|x| x.2).sum();
        egui::Grid::new("tkelas").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            ["Kelas", "Blok", "kt", "Bagian"].iter().for_each(|t| { ui.label(tebal(*t)); });
            for (u, p) in &unsur {
                ui.label(tebal(format!("{u} ({})", if *p { "%" } else { "g/t" })));
                ui.label(tebal(format!("{u} ({})", if *p { "t" } else { "koz" })));
            }
            ui.end_row();
            for (k, blok, ton, l) in t {
                ui.horizontal(|ui| {
                    ui.colored_label(k.map_or(tema::redup(), |k| WARNA_GOLONGAN[k as usize]), "■");
                    ui.label(k.map_or("Belum dinilai", Kelas::nama));
                });
                ui.monospace(nw_core::js::ribuan(*blok));
                ui.monospace(ribuan(ton / 1e3, 0));
                ui.monospace(format!("{} %", ribuan(100.0 * ton / total, 0)));
                for (u, (_, p)) in l.iter().zip(&unsur) {
                    ui.monospace(if u.ton > 0.0 { ribuan(u.kadar(), 2) } else { "-".into() });
                    ui.monospace(ribuan(u.metal / if *p { 100.0 } else { 31_103.4768 }, 1));
                }
                ui.end_row();
            }
        });
        catatan(ui, "Semua domain digabung. Rincian per domain dan per cut-off ada di Laporan, Tonase per kelas (CSV).");
        awas(ui, "Usulan awal, bukan pernyataan Mineral Resource. Penetapan kelas tetap wewenang Competent Person (JORC / KCMI).");
    }

    // ------------------------------------------------------------ validasi

    pub(crate) fn prop_validasi(&mut self, ui: &mut Ui) {
        ui.heading("Validasi");
        for (i, n) in VALIDASI.iter().enumerate() {
            if ui.selectable_label(self.tab == Tab::Validasi && self.val == i, *n).clicked() {
                (self.tab, self.val) = (Tab::Validasi, i);
            }
        }
        if ui.selectable_label(false, "Kalibrasi pass").clicked() {
            self.ke(Simpul::Kalibrasi, Tab::Kalibrasi);
        }
        ui.separator();
        self.pilih_domain(ui);
        ui.label(tebal("Validasi silang"));
        catatan(ui, "Tiap komposit ditaksir dari komposit lain dengan variogram dan pencarian yang sama seperti blok.");
        let siap = !self.k.isi.is_empty();
        if ui.add_enabled(siap, utama("Sembunyikan satu lubang")).on_hover_text("Semua komposit lubang yang sama disembunyikan: lebih jujur untuk bor yang rapat ke bawah.").clicked() {
            self.mulai_silang(Sembunyi::Lubang);
        }
        if ui.add_enabled(siap, egui::Button::new("Sembunyikan satu komposit")).clicked() {
            self.mulai_silang(Sembunyi::Komposit);
        }
    }

    pub(crate) fn isi_validasi(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, n) in VALIDASI.iter().enumerate() {
                if ui.add(egui::Button::selectable(self.val == i, *n)).clicked() {
                    self.val = i;
                }
            }
            if ui.add(egui::Button::selectable(false, "Kalibrasi pass")).clicked() {
                self.ke(Simpul::Kalibrasi, Tab::Kalibrasi);
            }
        });
        ui.add_space(8.0);
        match self.val {
            2 => self.isi_silang(ui),
            3 => self.isi_banding(ui),
            _ if self.hasil.is_none() => catatan(ui, "Belum ada hasil. Jalankan kriging, atau buka block model lalu tekan Hitung."),
            1 => self.isi_swath(ui),
            _ => self.isi_rata(ui),
        }
    }
    fn isi_rata(&mut self, ui: &mut Ui) {
        let (h, sat) = (self.hasil.as_ref().unwrap(), self.par.satuan());
        ui.label(tebal(format!("Rata-rata {} ({sat})", self.par.unsur)).size(17.0));
        let sel = |ui: &mut Ui, v: f64| { ui.label(RichText::new(persen(v * 100.0, 1)).monospace().color(if v.abs() > 0.05 { tema::awas() } else { tema::tx() })); };
        egui::Grid::new("vrata").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["Domain", "Kriging", "Nearest neighbour", "Selisih", "Komposit", "Selisih", "Volume blok (m³)", "Volume wireframe (m³)", "Selisih"] {
                ui.label(tebal(t));
            }
            ui.end_row();
            for d in &h.domain {
                let k = &d.kal[0];
                let no = self.tanda.nama.iter().position(|n| *n == d.nama);
                let c = self.par.domain.get(&d.nama).and_then(|p| p.top_cut).unwrap_or(f64::INFINITY);
                let kom = nw_core::dukungan::rata_var(self.komposit_domain(no).iter().map(|k| (k.kadar.min(c), 1.0))).0;
                ui.label(tebal(&d.nama));
                ui.monospace(angka(k.rata_est));
                ui.monospace(angka(k.rata_nn));
                sel(ui, k.bias());
                ui.monospace(angka(kom));
                ui.monospace(persen((k.rata_est / kom - 1.0) * 100.0, 1));
                ui.monospace(ribuan(d.volume_blok, 0));
                match self.padat.iter().find(|w| w.nama == d.nama).filter(|_| self.par.dari_wireframe) {
                    Some(w) => {
                        ui.monospace(ribuan(w.volume, 0));
                        sel(ui, d.volume_blok / w.volume - 1.0);
                    }
                    None => (0..2).for_each(|_| { ui.monospace("-"); }),
                }
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        catatan(ui, "Pembanding utama adalah nearest neighbour, karena sudah memperhitungkan bor yang bergerombol. Rata-rata komposit belum, jadi selisihnya boleh lebih besar. Jingga = lebih dari 5 %.");
        catatan(ui, "Volume blok hanya menghitung blok yang terisi kadar. Selisih negatif bisa berarti blok tidak terjangkau, terpotong AOI, atau terpotong topografi.");
    }
    fn isi_swath(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            self.pilih_domain(ui);
            for (i, n) in ["Timur", "Utara", "Elevasi"].iter().enumerate() {
                if ui.add(egui::Button::selectable(self.val_sumbu == i, *n)).clicked() {
                    self.val_sumbu = i;
                }
            }
        });
        let kunci = (self.domain, self.val_sumbu);
        let lebar = self.lebar_swath()[self.val_sumbu];
        if self.swath.as_ref().is_none_or(|s| s.0 != kunci) {
            self.swath = Some((kunci, nw_core::validasi::swath(&self.k.isi, &self.b.isi, &self.tanda, &self.hasil.as_ref().unwrap().nn, &self.par, Some(self.domain), self.val_sumbu, lebar)));
        }
        let l = &self.swath.as_ref().unwrap().1;
        if l.is_empty() {
            return catatan(ui, "Domain ini belum punya blok terisi.");
        }
        let seri = |f: &dyn Fn(&nw_core::validasi::Swath) -> Option<f64>| -> Vec<[f64; 2]> { l.iter().filter_map(|s| Some([s.s, f(s)?])).collect() };
        let (kr, nn, ko) = (seri(&|s| s.kriging), seri(&|s| s.nn), seri(&|s| s.komposit));
        let sumbu = ["Timur (m)", "Utara (m)", "Elevasi (m)"][self.val_sumbu];
        let w = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        ui.allocate_ui(vec2(w, 0.0), |ui| {
            grafik::sebar(ui, 300.0, sumbu, &format!("{} ({})", self.par.unsur, self.par.satuan()), &[
                Seri { nama: "Kriging", warna: tema::pri(), garis: true, putus: false, titik: kr },
                Seri { nama: "Nearest neighbour", warna: NN, garis: true, putus: true, titik: nn },
                Seri { nama: "Komposit", warna: tema::emas(), garis: false, putus: false, titik: ko },
            ], true, None, None, Tanda::Otomatis, Tanda::Otomatis);
            ui.add_space(6.0);
            grafik::sebar(ui, 170.0, sumbu, "Jumlah komposit", &[Seri { nama: "", warna: tema::emas(), garis: true, putus: false, titik: l.iter().map(|s| [s.s, s.n_komposit as f64]).collect() }], true, None, None, Tanda::Otomatis, Tanda::Otomatis);
        });
        catatan(ui, format!("Tiap titik = rata-rata satu irisan selebar {} m, berbobot volume blok. Garis kriging semestinya mengikuti arah naik turun nearest neighbour dengan ayunan lebih halus; irisan dengan sedikit komposit boleh menyimpang.", angka(lebar)));
    }
    fn isi_silang(&mut self, ui: &mut Ui) {
        let Some((cara, l)) = &self.silang else {
            ui.label(tebal("Belum ada validasi silang").size(17.0));
            catatan(ui, "Tiap komposit disembunyikan bergantian, lalu ditaksir dari komposit lain. Selisihnya menunjukkan apakah variogram dan pencariannya masuk akal.");
            if self.kerja.is_none() && ui.add_enabled(!self.k.isi.is_empty(), utama("Jalankan validasi silang")).clicked() {
                self.mulai_silang(Sembunyi::Lubang);
            }
            return;
        };
        ui.label(tebal(if *cara == Sembunyi::Lubang { "Validasi silang, satu lubang disembunyikan" } else { "Validasi silang, satu komposit disembunyikan" }).size(17.0));
        if self.basi {
            awas(ui, "Parameter berubah sejak validasi silang ini. Jalankan lagi.");
        }
        if self.par_lama {
            awas(ui, crate::panel::PAR_LAMA);
        }
        egui::Grid::new("vsilang").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["Domain", "Komposit", "Tertaksir", "Rata-rata asli", "Rata-rata taksiran", "Selisih", "RMSE", "Korelasi", "Kemiringan", "Galat baku²"] {
                ui.label(tebal(t));
            }
            ui.end_row();
            for (no, n) in self.tanda.nama.iter().enumerate() {
                let Some(r) = nw_core::validasi::ringkas(l.iter().filter(|d| d.domain as usize == no)) else { continue };
                ui.label(tebal(n));
                ui.monospace(nw_core::js::ribuan(r.n));
                ui.monospace(nw_core::js::ribuan(r.tertaksir));
                ui.monospace(angka(r.rata_benar));
                ui.monospace(angka(r.rata_taksir));
                ui.label(RichText::new(persen(r.bias() * 100.0, 1)).monospace().color(if r.bias().abs() > 0.05 { tema::awas() } else { tema::tx() }));
                [r.rmse, r.r, r.regresi, r.baku].into_iter().for_each(|v| { ui.monospace(ribuan(v, 2)); });
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        self.pilih_domain(ui);
        let l = &self.silang.as_ref().unwrap().1;
        let titik: Vec<[f64; 2]> = l.iter().filter(|d| d.domain as usize == self.domain).filter_map(|d| Some([d.taksir?, d.benar])).collect();
        let maks = titik.iter().map(|t| t[0]).fold(0.0, f64::max);
        let w = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        ui.allocate_ui(vec2(w, 0.0), |ui| {
            grafik::sebar(ui, 320.0, &format!("Taksiran ({})", self.par.satuan()), "Sebenarnya", &[
                Seri { nama: "Komposit", warna: tema::pri(), garis: false, putus: false, titik },
                Seri { nama: "Taksiran = sebenarnya", warna: tema::emas(), garis: true, putus: true, titik: vec![[0.0, 0.0], [maks, maks]] },
            ], true, None, None, Tanda::Otomatis, Tanda::Otomatis);
        });
        catatan(ui, "Yang diharapkan: selisih rata-rata mendekati 0 %, kemiringan mendekati 1, dan galat baku² mendekati 1. Galat baku² jauh di atas 1 berarti varians kriging terlalu optimis, biasanya karena nugget terlalu kecil. Korelasi rendah wajar pada emas dengan nugget tinggi.");
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    /// Kubus dari atas = persegi: 4 sisi atas dan 4 sisi bawah berimpit, tanpa garis di dalamnya.
    #[test]
    fn siluet_kubus() {
        let v = (0..8).map(|i| [0, 1, 2].map(|d| (i >> d & 1) as f64)).collect();
        let t = vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6]];
        let m = Mesh { nama: "k".into(), v, t, buang: 0 };
        // tutup atas dan bawah saja: 8 sisi terbuka, dua diagonal tidak ikut
        assert_eq!(siluet(&m).len(), 8);
        assert_eq!(ukuran([6.5, 0.25, 1.0]), "6,5 × 0,25 × 1 m");
    }
}
