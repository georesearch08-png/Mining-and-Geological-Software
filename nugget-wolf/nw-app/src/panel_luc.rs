//! Tab UC & LUC: uniform conditioning per panel dan kadar per SMU.
use crate::app::{App, Kerja};
use crate::grafik::{self, Garis};
use crate::panel::{awas, baris, catatan, isian, utama};
use crate::tema::{self, tebal};
use eframe::egui::{self, Ui, vec2};
use nw_core::hitung::Titik;
use nw_core::js::ribuan as bulat;
use nw_core::luc::{HasilLuc, Luc, MAKS_KOMPOSIT};

impl App {
    pub fn mulai_luc(&mut self) {
        if self.basi || self.hasil.is_none() {
            self.hitung();
        }
        let Some(h) = &self.hasil else { return };
        let asal = if self.b_buatan { Some(self.par.asal) } else { self.buka.as_ref().and_then(|b| b.induk()).map(|i| i.0) };
        match Luc::siapkan(&self.k.isi, &self.b.isi, &self.tanda, &self.par, h, asal, self.spasi_bor()) {
            Ok(l) => {
                (self.kerja, self.pesan) = (Some(Kerja::Luc(Box::new(l))), None);
                self.langkah_awal(4);
            }
            Err(e) => self.gagal(e),
        }
    }
    fn ukuran_panel(&self, l: &HasilLuc) -> String {
        let u = [0, 1, 2].map(|k| grafik::angka(l.kali[k] as f64 * self.par.smu[k]));
        format!("{} × {} × {} m", u[0], u[1], u[2])
    }
    pub(crate) fn prop_luc(&mut self, ui: &mut Ui) {
        ui.heading("UC & LUC");
        catatan(ui, "Uniform conditioning menaksir tonase dan kadar SMU di dalam panel besar. LUC membagikannya menjadi satu kadar per SMU.");
        ui.label(tebal("Panel"));
        let mut otomatis = self.par.luc.panel.is_none();
        if ui.checkbox(&mut otomatis, "Ukuran otomatis dari spasi bor").changed() {
            self.par.luc.panel = if otomatis { None } else { Some(self.luc.as_ref().map_or([4, 4, 1], |l| l.kali)) };
        }
        if let Some(p) = &mut self.par.luc.panel {
            for (k, n) in ["SMU ke timur (X)", "SMU ke utara (Y)", "SMU ke atas (Z)"].into_iter().enumerate() {
                isian(ui, n, &mut p[k], 0.1, 1..=100, "");
            }
            let u = [0, 1, 2].map(|k| grafik::angka(p[k] as f64 * self.par.smu[k]));
            baris(ui, "Ukuran panel", format!("{} × {} × {} m", u[0], u[1], u[2]));
        }
        isian(ui, "Maksimum komposit per panel", &mut self.par.luc.maks, 0.3, 5..=MAKS_KOMPOSIT, "");
        ui.add_space(4.0);
        if ui.add_enabled(self.siap(), utama("Hitung UC dan LUC")).on_disabled_hover_text("Perlu komposit dan block model berkadar").clicked() {
            self.mulai_luc();
        }
        catatan(ui, format!("SMU, information effect ({}), dan daftar cut-off sama dengan Change of support dan Grade-tonase. Kadar kriging tidak diubah.", if self.par.info.is_some() { "dipakai" } else { "tidak dipakai" }));
        if let Some(l) = &self.luc {
            ui.separator();
            ui.label(tebal("Hasil di layar"));
            baris(ui, "Panel", self.ukuran_panel(l));
            for d in &l.domain {
                baris(ui, &d.nama, format!("{} panel × {} SMU", bulat(d.panel), d.isi));
            }
            if l.maks != self.par.luc.maks || self.par.luc.panel.is_some_and(|p| p != l.kali) {
                awas(ui, "Pilihan UC berubah sejak hasil ini. Hitung lagi.");
            }
        }
        ui.separator();
        catatan(ui, "LUC memberi sebaran kadar SMU yang benar di dalam panel, tetapi letak tiap SMU hanya perkiraan dari urutan kadar krigingnya. Bukan untuk memilih ore dan waste per blok, dan bukan dasar otomatis kelas Measured atau Indicated (JORC / KCMI).");
    }
    pub(crate) fn isi_luc(&mut self, ui: &mut Ui) {
        if self.luc.is_none() || self.hasil.is_none() {
            ui.label(tebal("UC dan LUC belum dihitung").size(17.0));
            ui.label("Hasilnya tonase dan kadar SMU per panel di atas tiap cut-off (UC), lalu satu kadar per SMU (LUC) sebagai atribut block model.");
            ui.add_space(6.0);
            if !self.siap() {
                awas(ui, if self.k.isi.is_empty() { "Belum ada komposit. Buka data bor atau komposit dulu." } else { "Belum ada blok berkadar. Jalankan Kriging dulu, atau buka block model." });
            } else if self.kerja.is_none() && ui.add(utama("Hitung UC dan LUC")).clicked() {
                self.mulai_luc();
            }
            return;
        }
        let (Some(h), Some(l)) = (&self.hasil, &self.luc) else { return };
        let (sat, (mb, mt)) = (self.par.satuan(), self.par.metal());
        ui.horizontal_wrapped(|ui| {
            ui.label(tebal("Uniform conditioning dan LUC").size(17.0));
            ui.add_space(8.0);
            for (i, n) in std::iter::once((None, "Total")).chain(h.domain.iter().enumerate().map(|(i, d)| (Some(i), d.nama.as_str()))) {
                if ui.add(egui::Button::selectable(self.gt == i, n)).clicked() {
                    self.gt = i;
                }
            }
        });
        let d = self.gt.and_then(|i| h.domain.get(i));
        let k = d.map_or(&h.total, |d| &d.kurva);
        let Some((uc, luc)) = d.map_or(Some((&l.uc, &l.luc)), |d| l.domain.iter().find(|x| x.nama == d.nama).map(|x| (&x.uc, &x.luc))) else {
            return awas(ui, "Domain ini tidak dihitung.");
        };
        ui.label(format!("{} panel {}, SMU {} × {} × {} m.", bulat(l.panel.len()), self.ukuran_panel(l), grafik::angka(self.par.smu[0]), grafik::angka(self.par.smu[1]), grafik::angka(self.par.smu[2])));
        for d in &l.domain {
            let beda = d.rata_panel / d.rata_kriging - 1.0;
            if beda.abs() > 0.05 {
                awas(ui, format!("{}: rata-rata panel {} terhadap kriging blok. Periksa pencarian kriging atau tambah komposit per panel.", d.nama, crate::panel::persen(beda * 100.0, 1)));
            }
            if l.info.is_some() && d.s > 0.99 * d.r {
                awas(ui, format!("{}: grade control serenggang ini tidak menambah keterangan di dalam panel, jadi kadar SMU-nya hampir sama dengan kadar panel. Rapatkan spasi grade control atau perbesar panel.", d.nama));
            }
            if d.isi < 4 {
                awas(ui, format!("{}: separuh panelnya berisi kurang dari 4 SMU, jadi LUC hampir sama dengan kadar panel. Perbesar panel.", d.nama));
            }
        }
        if l.kasar > 0.01 {
            awas(ui, format!("{} volume memakai blok yang lebih besar daripada SMU. LUC memberi satu kadar per blok, jadi buat block model seukuran SMU untuk hasil per SMU.", crate::panel::persen(l.kasar * 100.0, 0).trim_start_matches('+')));
        }
        let co = format!("Cut-off ({sat})");
        let teori = if k.info.is_empty() { ("Teori SMU", tema::redup(), true, &k.smu) } else { ("Teori SMU, information effect", tema::redup(), true, &k.info) };
        let seri = |f: &dyn Fn(&Titik) -> f64| -> Vec<Garis<'static>> {
            [("Kriging", tema::pri(), false, &k.kriging), teori, ("UC", tema::emas(), false, uc), ("LUC", tema::DOMAIN[2], true, luc)]
                .into_iter()
                .map(|(nama, warna, putus, t)| Garis { nama, warna, putus, titik: l.cutoff.iter().zip(t).filter(|(_, t)| t.ton > 0.0).map(|(c, t)| [*c, f(t)]).collect() })
                .collect()
        };
        ui.add_space(6.0);
        let lebar = ui.clip_rect().width().min(ui.available_width()) - 12.0;
        ui.allocate_ui(vec2(lebar, 0.0), |ui| {
            grafik::garis(ui, 230.0, &co, "Tonase (kt)", &seri(&|t| t.ton / 1000.0), None, None);
            ui.add_space(6.0);
            grafik::garis(ui, 230.0, &co, &format!("Kadar {} ({sat})", self.par.unsur), &seri(&|t| t.kadar()), None, None);
        });
        ui.add_space(10.0);
        egui::Grid::new("luc").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
            for t in ["Cut-off".into(), "kt UC".into(), "LUC".into(), "Kriging".into(), format!("{sat} UC"), "LUC".into(), "Kriging".into(), format!("{mt} UC"), "LUC".into(), "Kriging".into()] {
                ui.label(tebal(t));
            }
            ui.end_row();
            for (i, c) in l.cutoff.iter().enumerate().filter(|x| uc[x.0].ton > 0.0) {
                ui.monospace(grafik::ribuan(*c, 2));
                let t = [&uc[i], &luc[i], &k.kriging[i]];
                for (f, d) in [(&(|t: &Titik| t.ton / 1e3) as &dyn Fn(&Titik) -> f64, 0), (&|t: &Titik| t.kadar(), 2), (&|t: &Titik| t.metal / mb, 1)] {
                    t.iter().for_each(|t| { ui.monospace(grafik::ribuan(f(t), d)); });
                }
                ui.end_row();
            }
        });
        catatan(ui, format!("LUC sedikit berbeda dengan UC karena jumlah SMU per panel terbatas. {}", l.info.map_or("Information effect tidak dihitung; nyalakan di Change of support bila perlu.".into(), |j| format!("Information effect dihitung untuk grade control {} × {} × {} m.", grafik::angka(j[0]), grafik::angka(j[1]), grafik::angka(j[2])))));
    }
}
