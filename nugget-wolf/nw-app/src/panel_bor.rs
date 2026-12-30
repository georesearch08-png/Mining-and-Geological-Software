//! Data bor mentah, analisis top-cut, dan variogram eksperimental.
use crate::app::{App, Simpul};
use crate::grafik::{self, Seri, Tanda, angka, ribuan};
use crate::panel::{awas, baris, catatan, isian, utama};
use crate::tema::{self, tebal};
use eframe::egui::{self, RichText, Ui, vec2};
use nw_core::bor::SumberDomain;
use nw_core::eksperimen::{self, Arah};
use nw_core::topcut;

const ARAH: [&str; 5] = ["Segala arah", "Sepanjang lubang (downhole)", "Sumbu major", "Sumbu semi-major", "Sumbu minor"];

impl App {
    pub(crate) fn prop_bor(&mut self, ui: &mut Ui) {
        ui.heading("Data bor");
        let b = &self.bor;
        if b.collar.is_empty() && b.survey.is_empty() && b.assay.is_empty() && b.geo.is_empty() {
            return catatan(ui, "Belum ada data bor. Buka CSV collar, survey, assay, dan geologi sekaligus atau satu per satu; jenis tabel dikenali dari judul kolomnya.");
        }
        let n = nw_core::js::ribuan;
        baris(ui, "Collar", if b.collar.is_empty() { "belum dibuka".into() } else { format!("{} lubang", n(b.collar.len())) });
        baris(ui, "Survey", if b.survey.is_empty() { "tidak ada: lubang tegak".into() } else { format!("{} stasiun", n(b.survey.len())) });
        baris(ui, "Assay", if b.assay.is_empty() { "belum dibuka".into() } else { format!("{} interval", n(b.assay.len())) });
        if !b.assay.is_empty() {
            baris(ui, "Kolom kadar", std::iter::once(b.kolom_kadar.as_str()).chain(b.lain.iter().map(|l| l.kolom_kadar.as_str())).collect::<Vec<_>>().join(", "));
            baris(ui, "Di bawah deteksi", format!("{} (dipakai ½ LOD)", n(b.di_bawah_deteksi)));
            baris(ui, "Tanpa assay", n(b.tanpa_kadar));
        }
        baris(ui, "Geologi", if b.geo.is_empty() { "tidak ada".into() } else { format!("{} interval", n(b.geo.len())) });
        baris(ui, "Density", if b.density.is_empty() { "tidak ada: angka per domain".into() } else { format!("{} pengukuran", n(b.density.len())) });
        catatan(ui, "Desurvey memakai minimum curvature.");
        ui.add_space(8.0);
        ui.label(tebal("Komposit"));
        isian(ui, "Panjang komposit", &mut self.opsi_kom.panjang, 0.05, 0.1..=50.0, " m");
        isian(ui, "Sisa minimum", &mut self.opsi_kom.min_bagian, 0.01, 0.0..=1.0, " x panjang");
        ui.horizontal(|ui| {
            ui.label(RichText::new("Domain").color(tema::REDUP));
            let nama = |d| match d {
                SumberDomain::Tanpa => "Tanpa domain",
                SumberDomain::Kolom => "Kolom litologi / domain",
                SumberDomain::Wireframe => "Wireframe",
            };
            egui::ComboBox::from_id_salt("domkom").selected_text(nama(self.opsi_kom.domain)).show_ui(ui, |ui| {
                for d in [SumberDomain::Tanpa, SumberDomain::Kolom, SumberDomain::Wireframe] {
                    if d != SumberDomain::Kolom || self.bor.punya_domain() {
                        ui.selectable_value(&mut self.opsi_kom.domain, d, nama(d));
                    }
                }
            });
        });
        if self.opsi_kom.domain == SumberDomain::Kolom {
            ui.add_space(4.0);
            ui.label(tebal("Gabung kode litologi"));
            catatan(ui, "Ketik nama domain yang sama pada beberapa kode untuk menggabungnya, misalnya SAP dan RSAP menjadi Saprolit. Kotak kosong berarti kode dipakai apa adanya.");
            egui::Grid::new("gabkode").striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
                for t in ["Kode", "Interval", "Nama domain"] {
                    ui.label(tebal(t));
                }
                ui.end_row();
                for (kode, j) in self.bor.kode() {
                    ui.monospace(&kode);
                    ui.monospace(n(j));
                    ui.add(egui::TextEdit::singleline(self.opsi_kom.gabung.entry(kode.clone()).or_default()).hint_text(kode).desired_width(110.0));
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
        }
        catatan(ui, "Komposit dipotong dari atas tiap rangkaian sampel berdomain sama. Sisa di ujung yang lebih pendek dari sisa minimum digabung ke komposit sebelumnya. Sampel di luar semua wireframe tidak dipakai.");
        ui.add_space(6.0);
        if ui.add_enabled(self.bor.siap(), utama("Buat komposit").min_size(vec2(130.0, 28.0))).clicked() {
            self.buat_komposit();
        }
        if let Some((false, t)) = &self.pesan {
            awas(ui, t);
        }
        if let Some(c) = &self.cat_bor {
            ui.add_space(6.0);
            baris(ui, "Komposit terbentuk", n(self.k.isi.len()));
            baris(ui, "Lubang dipakai", n(c.lubang));
            for (j, t) in [(c.tanpa_collar, "lubang di assay tidak ada di collar"), (c.tanpa_survey, "lubang tanpa survey, dianggap tegak"), (c.di_luar, "sampel di luar semua wireframe"), (c.tumpang, "interval assay tumpang tindih")] {
                if j > 0 {
                    awas(ui, format!("{} {t}.", n(j)));
                }
            }
            if ui.button("Simpan komposit (CSV)...").clicked() {
                let s = nw_core::lapor::komposit(&self.k.isi, &self.par.unsur);
                self.simpan("nugget_wolf_komposit.csv", s);
            }
        }
    }

    /// Kadar komposit domain terpilih.
    fn kadar_domain(&self) -> Vec<f64> {
        self.komposit_domain(Some(self.domain)).iter().map(|k| k.kadar).collect()
    }

    pub(crate) fn isi_topcut(&mut self, ui: &mut Ui) {
        ui.label(tebal("Analisis top-cut").size(17.0));
        if self.k.isi.is_empty() {
            return catatan(ui, "Buka atau buat komposit dulu.");
        }
        self.pilih_domain(ui);
        let mut v = self.kadar_domain();
        if v.len() < 2 {
            return catatan(ui, "Domain ini belum punya komposit.");
        }
        v.sort_by(f64::total_cmp);
        let (s, sat) = (topcut::statistik(&v), self.par.satuan());
        let nama = self.tanda.nama.get(self.domain).cloned().unwrap_or_default();
        if self.tc.domain.as_ref() != Some(&nama) || !(self.tc.batas > 0.0) {
            (self.tc.batas, self.tc.domain) = (topcut::persentil(&v, 99.0), Some(nama.clone()));
        }
        ui.add_space(6.0);
        egui::Grid::new("tcs").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["Komposit", "Rata-rata", "CV", "Maksimum", "P50", "P90", "P95", "P97,5", "P99"] {
                ui.label(tebal(t));
            }
            ui.end_row();
            ui.monospace(nw_core::js::ribuan(s.n));
            for x in [s.rata, s.cv, s.maks].into_iter().chain([50.0, 90.0, 95.0, 97.5, 99.0].map(|p| topcut::persentil(&v, p))) {
                ui.monospace(angka(x));
            }
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Nilai potong yang dicoba");
            ui.add(egui::DragValue::new(&mut self.tc.batas).speed(s.maks / 400.0).max_decimals(3).range(s.min.max(1e-6)..=s.maks.max(1e-6)).suffix(format!(" {sat}")));
            let kini = self.par.domain.get(&nama).and_then(|p| p.top_cut);
            if ui.button("Pakai sebagai top-cut domain ini").clicked() {
                self.par.domain.entry(nama.clone()).or_default().top_cut = Some(self.tc.batas);
                self.par_ubah(true);
            }
            catatan(ui, kini.map_or("Top-cut domain: belum ada".to_string(), |c| format!("Top-cut domain sekarang: {} {sat}", angka(c))));
        });
        let p = topcut::potong(&v, self.tc.batas);
        egui::Grid::new("tcp").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["Komposit terpotong", "Rata-rata sesudah", "CV sesudah", "Logam hilang"] {
                ui.label(tebal(t));
            }
            ui.end_row();
            ui.monospace(format!("{} ({} %)", p.terpotong, ribuan(100.0 * p.terpotong as f64 / s.n as f64, 1)));
            ui.monospace(angka(p.sesudah.rata));
            ui.monospace(angka(p.sesudah.cv));
            ui.monospace(format!("{} %", ribuan(100.0 * p.metal_hilang, 1)));
            ui.end_row();
        });
        catatan(ui, "Pegangan umum: pilih nilai di patahan ujung atas log-probability plot; CV sesudah potong sebaiknya di bawah sekitar 2 dan logam yang hilang dicatat di laporan (JORC / KCMI: alasan top-cut harus dijelaskan).");
        ui.add_space(8.0);
        ui.checkbox(&mut self.tc.log, "Histogram skala log");
        let lebar = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        ui.allocate_ui(vec2(lebar, 0.0), |ui| {
            grafik::histogram(ui, 230.0, &format!("{} ({sat})", self.par.unsur), &topcut::histogram(&v, self.tc.kelas, self.tc.log), self.tc.log, Some(self.tc.batas));
            ui.add_space(6.0);
            let lp = topcut::log_prob(&v);
            let persen = [0.1, 1.0, 10.0, 50.0, 90.0, 99.0, 99.9].map(|q: f64| (nw_core::dukungan::kuantil(q / 100.0), ribuan(q, if q < 1.0 || q > 99.0 { 1 } else { 0 }))).to_vec();
            let dekade = (-6..=6).flat_map(|k| [1.0, 2.0, 5.0].map(|m| ((m * 10f64.powi(k)).log10(), angka(m * 10f64.powi(k))))).collect();
            grafik::sebar(ui, 260.0, "Peluang kumulatif (%)", &format!("{} ({sat}), skala log", self.par.unsur), &[Seri { nama: "", warna: tema::PRI, garis: false, putus: false, titik: lp }], false, Some((self.tc.batas.log10(), "top-cut")), None, Tanda::Daftar(persen), Tanda::Daftar(dekade));
        });
    }

    /// Komposit domain terpilih sesudah top-cut, seperti yang dipakai kriging.
    fn komposit_potong(&self, top_cut: Option<f64>) -> Vec<nw_core::data::Komposit> {
        let mut k: Vec<nw_core::data::Komposit> = self.komposit_domain(Some(self.domain)).into_iter().cloned().collect();
        if let Some(c) = top_cut {
            k.iter_mut().for_each(|k| k.kadar = k.kadar.min(c));
        }
        k
    }

    /// Pas otomatis satu struktur dengan lag, jumlah lag dan toleransi yang sedang dipakai; arah sumbu tidak diubah.
    fn pas_otomatis(&mut self, nama: &str, par: &nw_core::hitung::ParDomain) {
        let k = self.komposit_potong(par.top_cut);
        let r: Vec<&nw_core::data::Komposit> = k.iter().collect();
        let var = nw_core::dukungan::rata_var(k.iter().map(|k| (k.kadar, 1.0))).1;
        let (lag, n, sumbu) = (self.ve.lag, self.ve.n_lag, par.vario.sumbu());
        // sumbu yang kelasnya kurang dari 3 pada lag ini dicoba lagi dengan lag 5 dan 25 kali lebih kecil (mis. tegak lurus lapisan tipis)
        let cukup = |l: &[eksperimen::Lag]| l.iter().filter(|l| l.pasang >= 30).count() >= 3;
        let a = sumbu.map(|u| {
            let coba = |bagi: f64| eksperimen::variogram(&r, Arah::Vektor(u, self.ve.tol), lag / bagi, n);
            [5.0, 25.0].into_iter().fold(coba(1.0), |v, bagi| if cukup(&v) { v } else { let w = coba(bagi); if cukup(&w) { w } else { v } })
        });
        // sepanjang lubang dibaca pada panjang komposit, tempat nugget terlihat
        let lag_lubang = if self.cat_bor.is_some() { self.opsi_kom.panjang } else { lag / 10.0 };
        let (segala, lubang) = (eksperimen::variogram(&r, Arah::Segala, lag, n), eksperimen::variogram(&r, Arah::Lubang, lag_lubang, n));
        let jenis = par.vario.struktur.first().map_or(nw_core::vario::Jenis::Spherical, |s| s.jenis);
        let teks = match eksperimen::pas(jenis, var, [&a[0], &a[1], &a[2]], &segala, &[&lubang], 30) {
            Some(p) => {
                let v = &mut self.par.domain.entry(nama.to_string()).or_default().vario;
                v.nugget = p.nugget;
                v.struktur = vec![nw_core::vario::Struktur { jenis, sill: p.sill, range: p.range }];
                self.par_ubah(true);
                let dari: Vec<&str> = ["major", "semi-major", "minor"].into_iter().zip(p.dari_segala).filter(|x| x.1).map(|x| x.0).collect();
                format!("Nugget {} ({} % sill), sill {}, range {} / {} / {} m, selisih rata-rata {} % varians.{} Periksa kurvanya di tiap arah sebelum dipakai.", angka(p.nugget), ribuan(100.0 * p.nugget / var, 0), angka(p.sill), ribuan(p.range[0], 1), ribuan(p.range[1], 1), ribuan(p.range[2], 1), ribuan(100.0 * p.galat, 1), if dari.is_empty() { String::new() } else { format!(" Sumbu {} kurang pasangan, range-nya dari segala arah.", dari.join(", ")) })
            }
            None => "Pasangan komposit terlalu sedikit pada lag ini. Perbesar lag atau jumlah lag.".to_string(),
        };
        self.ve.pas = Some((nama.to_string(), teks));
    }

    pub(crate) fn isi_vario(&mut self, ui: &mut Ui) {
        ui.label(tebal("Variogram eksperimental dan model").size(17.0));
        if self.k.isi.is_empty() {
            return catatan(ui, "Buka atau buat komposit dulu.");
        }
        self.pilih_domain(ui);
        let Some(nama) = self.tanda.nama.get(self.domain).cloned() else { return };
        let par = self.par.domain.get(&nama).cloned().unwrap_or_default();
        let sumbu = par.vario.sumbu();
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("arahv").selected_text(ARAH[self.ve.arah]).show_ui(ui, |ui| {
                for (i, n) in ARAH.iter().enumerate() {
                    ui.selectable_value(&mut self.ve.arah, i, *n);
                }
            });
            ui.label("Lag");
            ui.add(egui::DragValue::new(&mut self.ve.lag).speed(0.25).range(0.1..=5000.0).suffix(" m"));
            ui.label("Jumlah lag");
            ui.add(egui::DragValue::new(&mut self.ve.n_lag).range(2..=60));
            if self.ve.arah >= 2 {
                ui.label("Toleransi sudut");
                ui.add(egui::DragValue::new(&mut self.ve.tol).speed(0.5).range(5.0..=90.0).suffix("°"));
            }
            if ui.add(utama("Hitung")).clicked() {
                let arah = match self.ve.arah {
                    0 => Arah::Segala,
                    1 => Arah::Lubang,
                    a => Arah::Vektor(sumbu[a - 2], self.ve.tol),
                };
                // top-cut domain dipakai, sama seperti saat kriging
                let k = self.komposit_potong(par.top_cut);
                let r: Vec<&nw_core::data::Komposit> = k.iter().collect();
                let var = nw_core::dukungan::rata_var(k.iter().map(|k| (k.kadar, 1.0))).1;
                let judul = format!("{nama} · {} · lag {} m", ARAH[self.ve.arah], angka(self.ve.lag));
                self.ve.hasil = Some((judul, eksperimen::variogram(&r, arah, self.ve.lag, self.ve.n_lag), var));
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Pas otomatis").on_hover_text("Mengisi nugget, sill dan range domain ini dari variogram eksperimental ketiga sumbu, segala arah, dan sepanjang lubang.").clicked() {
                self.pas_otomatis(&nama, &par);
            }
            if let Some((d, t)) = &self.ve.pas {
                if *d == nama {
                    catatan(ui, t);
                }
            }
        });
        catatan(ui, "Sumbu major, semi-major dan minor mengikuti dip direction, dip dan pitch di panel Variogram model. Ubah nugget, sill dan range di panel itu; kurva model di grafik ikut berubah.");
        if ui.button("Buka panel Variogram model").clicked() {
            self.simpul = Simpul::Variogram;
            self.kanan = true;
        }
        let Some((judul, lag, var)) = &self.ve.hasil else {
            return catatan(ui, "Tekan Hitung. Mulai dari \"Sepanjang lubang\" dengan lag = panjang komposit untuk membaca nugget.");
        };
        if lag.is_empty() {
            return awas(ui, "Tidak ada pasangan komposit pada lag dan arah ini.");
        }
        ui.add_space(6.0);
        ui.label(tebal(judul));
        let maks = lag.iter().map(|l| l.h).fold(0.0, f64::max) * 1.05;
        let kurva = |u: [f64; 3]| (0..=80).map(|i| i as f64 / 80.0 * maks).map(|h| [h, eksperimen::model(&par.vario, u, h.max(1e-9))]).collect::<Vec<_>>();
        let mut seri = vec![
            Seri { nama: "", warna: tema::REDUP, garis: true, putus: false, titik: lag.iter().map(|l| [l.h, l.gamma]).collect() },
            Seri { nama: "Eksperimental", warna: tema::TX, garis: false, putus: false, titik: lag.iter().map(|l| [l.h, l.gamma]).collect() },
        ];
        if par.vario.periksa().is_ok() {
            let warna = [tema::PRI, tema::EMAS, tema::OKE];
            for (i, n) in ["Model major", "Model semi-major", "Model minor"].into_iter().enumerate() {
                if self.ve.arah < 2 || self.ve.arah - 2 == i {
                    seri.push(Seri { nama: n, warna: warna[i], garis: true, putus: self.ve.arah < 2, titik: kurva(sumbu[i]) });
                }
            }
        }
        let lebar = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        ui.allocate_ui(vec2(lebar, 0.0), |ui| {
            grafik::sebar(ui, 300.0, "Jarak (m)", "Gamma", &seri, true, Some((*var, "varians komposit")), None, Tanda::Otomatis, Tanda::Otomatis);
        });
        if par.vario.periksa().is_ok() && (par.vario.sill() / var - 1.0).abs() > 0.15 {
            awas(ui, format!("Sill model {} berbeda lebih dari 15 % dari varians komposit {}.", angka(par.vario.sill()), angka(*var)));
        }
        ui.add_space(6.0);
        egui::Grid::new("lagv").striped(true).spacing([18.0, 5.0]).show(ui, |ui| {
            for t in ["Jarak rata-rata (m)", "Gamma", "Pasangan"] {
                ui.label(tebal(t));
            }
            ui.end_row();
            for l in lag {
                ui.monospace(ribuan(l.h, 1));
                ui.monospace(angka(l.gamma));
                ui.label(RichText::new(nw_core::js::ribuan(l.pasang)).monospace().color(if l.pasang < 30 { tema::AWAS } else { tema::TX }));
                ui.end_row();
            }
        });
        catatan(ui, "Kelas dengan kurang dari 30 pasangan (jingga) kurang bisa dipercaya.");
    }
}
