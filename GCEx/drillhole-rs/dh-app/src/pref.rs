//! Pilihan tampilan per komputer (tema, bahasa), seperti `localStorage` di HTML: tidak ikut berkas proyek.
use crate::bahasa::tr;
use crate::{App, bahasa, tema};
use dh_core::lisensi::folder_appdata;
use eframe::egui;
use serde_json::{Value, json};
use std::path::PathBuf;

pub fn berkas() -> PathBuf {
    folder_appdata().join("GC-Ex Drillhole HA").join("native.json")
}
impl App {
    /// `f` kosong = pilihan tidak disimpan (uji dan alat potret).
    pub fn pasang_pref(&mut self, f: Option<PathBuf>, ctx: &egui::Context) {
        let v: Value = f.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let i = tema::PALET.iter().position(|p| v["palet"] == p.0).unwrap_or(0);
        tema::setel(ctx, i, v["gelap"].as_bool().unwrap_or(i == 0));
        bahasa::setel(bahasa::BAHASA.iter().position(|b| v["bahasa"] == b.0).unwrap_or(0));
        self.pref = f;
    }
    /// Pilihan yang tidak bisa ditulis tetap berlaku sampai aplikasi ditutup.
    pub fn simpan_pref(&self) {
        let Some(f) = &self.pref else { return };
        let (i, gelap) = tema::kini();
        let isi = json!({"palet": tema::PALET[i].0, "gelap": gelap, "bahasa": bahasa::BAHASA[bahasa::kini()].0});
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(f, isi.to_string());
    }
    pub fn menu_bahasa(&mut self, ui: &mut egui::Ui) {
        for (i, b) in bahasa::BAHASA.iter().enumerate() {
            if ui.radio(i == bahasa::kini(), b.1).clicked() {
                bahasa::setel(i);
                self.simpan_pref();
            }
        }
    }
    pub fn menu_tema(&mut self, ui: &mut egui::Ui) {
        let (i, gelap) = tema::kini();
        let mut baru = None;
        for (j, p) in tema::PALET.iter().enumerate() {
            // palet bawaan dibuat untuk mode gelap, palet lama untuk mode terang; Mode gelap tetap bisa diganti sesudahnya
            if ui.radio(i == j, tr(p.1)).clicked() {
                baru = Some((j, j == 0));
            }
        }
        ui.separator();
        let mut g = gelap;
        if ui.checkbox(&mut g, tr("Mode gelap")).changed() {
            baru = Some((i, g));
        }
        if let Some((i, g)) = baru {
            tema::setel(ui.ctx(), i, g);
            self.simpan_pref();
        }
    }
}
