//! Panel kanan Domain Estimasi dan Ore Geometry.
use crate::bahasa::tr;
use crate::panel::{fakta, node};
use crate::pandang::{angka, tunjam};
use crate::pemodelan::{MintaModel, num};
use crate::simpanan::Asal;
use crate::{Kerja, Tab, tema};
use dh_core::domain::{self, im_bawaan};
use dh_core::oregeo::{self, daftar_angka};
use dh_core::rujukan::rgb;
use dh_core::js;
use eframe::egui::{self, Color32, Sense, vec2};
use serde_json::{Map, Value};
use std::ops::RangeInclusive;

pub type Ubahan = Vec<(&'static str, Value)>;
pub fn a(v: f64, d: usize) -> String {
    tema::angka(v, d)
}
pub fn sub(ui: &mut egui::Ui, t: &str) {
    ui.add_space(6.0);
    ui.label(tema::tebal(t));
}
/// Judul yang bisa dibuka-tutup.
pub fn lipat<R>(ui: &mut egui::Ui, t: &str, buka: bool, isi: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    egui::CollapsingHeader::new(tema::tebal(t)).id_salt(t).default_open(buka).show_unindented(ui, isi).body_returned
}
pub fn baris(ui: &mut egui::Ui, t: &str, isi: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(tr(t));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), isi);
    });
}
pub fn lebar(ui: &mut egui::Ui, b: egui::Button) -> egui::Response {
    ui.add(b.min_size(vec2(ui.available_width(), 30.0)))
}
/// Beberapa tombol sama lebar dalam satu baris; hasilnya yang diklik.
pub fn deret(ui: &mut egui::Ui, l: &[(&str, &str)]) -> Option<usize> {
    let w = (ui.available_width() - 6.0 * (l.len() - 1) as f32) / l.len() as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding.x = 4.0;
        l.iter().enumerate().filter(|(_, (t, h))| ui.add(egui::Button::new(tr(*t)).min_size(vec2(w, 28.0))).on_hover_text(tr(*h)).clicked()).map(|x| x.0).last()
    }).inner
}
pub struct Kolom {
    k: &'static str,
    t: &'static str,
    r: RangeInclusive<f64>,
    d: usize,
    akhir: &'static str,
    ket: &'static str,
}
pub const fn kol(k: &'static str, t: &'static str, r: RangeInclusive<f64>, d: usize, akhir: &'static str, ket: &'static str) -> Kolom {
    Kolom { k, t, r, d, akhir, ket }
}
pub fn isian(ui: &mut egui::Ui, p: &Value, l: &[Kolom], u: &mut Ubahan) {
    for c in l {
        let mut v = num(&p[c.k], 0.0);
        baris(ui, c.t, |ui| {
            if angka(ui, &mut v, c.r.clone(), c.d, "", c.akhir, c.ket) {
                u.push((c.k, js::nilai(js::r_fixed(v, 4))));
            }
        });
    }
}
pub fn centang(ui: &mut egui::Ui, p: &Value, k: &'static str, t: &str, bawaan: bool, u: &mut Ubahan) {
    let mut on = p[k].as_bool().unwrap_or(bawaan);
    if ui.checkbox(&mut on, tr(t)).changed() {
        u.push((k, on.into()));
    }
}
pub fn pilihan(ui: &mut egui::Ui, p: &Value, k: &'static str, t: &str, l: &[(Value, &str)], u: &mut Ubahan) {
    let sama = |v: &Value| p[k] == *v || (v.is_number() && num(&p[k], f64::NAN) == num(v, 0.0));
    let kini = l.iter().find(|x| sama(&x.0)).unwrap_or(&l[0]);
    baris(ui, t, |ui| {
        egui::ComboBox::from_id_salt(k).width(150.0).selected_text(tr(kini.1)).show_ui(ui, |ui| {
            for x in l {
                if ui.selectable_label(x.0 == kini.0, tr(x.1)).clicked() && x.0 != kini.0 {
                    u.push((k, x.0.clone()));
                }
            }
        });
    });
}
/// Daftar angka dipisah titik koma; disimpan dalam bentuk yang dibaca HTML ("0.5, 1, 2").
fn daftar(ui: &mut egui::Ui, p: &Value, k: &'static str, t: &str, petunjuk: &str, u: &mut Ubahan) {
    let rapi = daftar_angka(p[k].as_str().unwrap_or("")).iter().map(|v| js::angka(*v).replace('.', ",")).collect::<Vec<_>>().join("; ");
    let id = ui.make_persistent_id(k);
    let mut isi: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| rapi.clone());
    baris(ui, t, |ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut isi).desired_width(150.0).hint_text(tr(petunjuk))).on_hover_text(tr("Dipisah titik koma, contoh: 0,5; 1; 2"));
        if r.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, isi.clone()));
        } else {
            ui.data_mut(|d| d.remove_temp::<String>(id));
        }
        if r.lost_focus() && isi != rapi {
            let l = daftar_angka(&if isi.contains(';') { isi.clone() } else { isi.clone() + ";" });
            u.push((k, l.iter().map(|v| js::angka(*v)).collect::<Vec<_>>().join(", ").into()));
        }
    });
}
pub fn kotak_warna(ui: &mut egui::Ui, w: &str) {
    let ([r, g, b], (k, _)) = (rgb(w), ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover()));
    ui.painter().rect_filled(k, 2.0, Color32::from_rgb(r, g, b));
}

impl Kerja {
    pub fn ui_domain(&mut self, ui: &mut egui::Ui) -> Option<MintaModel> {
        let mut minta = None;
        ui.horizontal(|ui| {
            ui.label(tema::tebal("Domain Estimasi").size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n = self.model.n_urung();
                if ui.add_enabled(n > 0, egui::Button::new(tr("Urungkan"))).on_hover_text(tr("Batalkan perubahan domain terakhir (Ctrl+Z)")).clicked() {
                    self.urungkan();
                }
            });
        });
        self.ui_daftar_domain(ui);
        ui.separator();
        // terlipat sendiri begitu domain pertama jadi, supaya pengaturan domainnya langsung terlihat
        let ada = !self.model.gm.dom.is_empty();
        egui::CollapsingHeader::new(tema::tebal("Buat domain dari data")).default_open(!ada).open((ada != self.model.isian.ada).then_some(!ada)).show_unindented(ui, |ui| self.ui_sumber(ui, &mut minta));
        self.model.isian.ada = ada;
        ui.separator();
        if let Some(id) = self.model.gm.aktif.clone().filter(|i| self.model.gm.cari(i).is_some()) {
            self.ui_domain_aktif(ui, &id);
            ui.separator();
            self.ui_solid(ui, &id, &mut minta);
        }
        minta
    }
    fn ui_daftar_domain(&mut self, ui: &mut egui::Ui) {
        let isi = self.isi_domain();
        if self.model.gm.dom.is_empty() {
            ui.label(tema::redup("Belum ada domain. Buat dari kode geologi, kadar, atau wireframe di bawah ini."));
        }
        let (mut aktif, mut tampak) = (None, None);
        // cabang ditulis di bawah induknya
        let g = &self.model.gm;
        let urut: Vec<usize> = g.dom.iter().filter(|d| g.induk(d).is_none()).flat_map(|d| std::iter::once(d).chain(g.cabang(&d.id))).filter_map(|d| g.urut(&d.id)).collect();
        for i in urut {
            let d = &g.dom[i];
            let s = &isi[i];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if g.induk(d).is_some() {
                    ui.add_space(14.0);
                }
                let mut on = d.tampak;
                if ui.checkbox(&mut on, "").on_hover_text(tr("Tampilkan domain ini")).changed() {
                    tampak = Some((d.id.clone(), on));
                }
                kotak_warna(ui, &d.warna);
                let t = if s.n == 0 { "kosong".into() } else { format!("{} lubang, {} m", s.lubang, a(s.panjang, 0)) };
                if node(ui, &d.nama, Ok(t), g.aktif.as_deref() == Some(&d.id)) {
                    aktif = Some(d.id.clone());
                }
            });
        }
        if let Some(id) = aktif {
            // memilih domain bukan perubahan yang perlu diurungkan
            self.model.gm.aktif = Some(id);
        }
        if let Some((id, on)) = tampak {
            self.ubah_gm(false, |g| g.cari_mut(&id).unwrap().tampak = on);
        }
        ui.horizontal(|ui| {
            let w = ui.available_width() - 84.0;
            let r = ui.add(egui::TextEdit::singleline(&mut self.model.isian.nama).hint_text(tr("Nama domain baru")).desired_width(w));
            if ui.button(tr("Tambah")).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                let n = domain::rapikan(&std::mem::take(&mut self.model.isian.nama));
                self.ubah_gm(false, |g| g.tambah(&n));
            }
        });
    }
    fn ui_sumber(&mut self, ui: &mut egui::Ui, minta: &mut Option<MintaModel>) {
        // dari kode geologi
        sub(ui, "Dari kode geologi");
        let kolom = self.kolom_kode();
        if kolom.is_empty() {
            ui.label(tema::redup("Data bor ini tidak punya kolom kode geologi."));
        } else {
            let i = self.model.isian.kolom.unwrap_or(0);
            let mut j = i;
            baris(ui, "Kolom", |ui| {
                egui::ComboBox::from_id_salt("kolom-kode").width(150.0).selected_text(tr(&kolom[i].nama)).show_ui(ui, |ui| {
                    kolom.iter().enumerate().for_each(|(n, k)| drop(ui.selectable_value(&mut j, n, tr(&k.nama))));
                });
            });
            if j != i {
                self.pilih_kolom(j, &kolom);
            }
            egui::ScrollArea::vertical().id_salt("kode").max_height(170.0).show(ui, |ui| {
                for m in self.model.isian.peta.iter_mut() {
                    ui.horizontal(|ui| {
                        let nama = if m.kode.is_empty() { "(kosong)" } else { &m.kode };
                        ui.checkbox(&mut m.pakai, tr(nama)).on_hover_text(tr(format!("{} interval di {} lubang, {} m", m.n, m.lubang, a(m.panjang, 0))));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled(m.pakai, egui::TextEdit::singleline(&mut m.ke).desired_width(120.0)).on_hover_text(tr("Nama domain. Beberapa kode dengan nama sama menjadi satu domain."));
                        });
                    });
                }
            });
            baris(ui, "Sambung sela sampai", |ui| {
                angka(ui, &mut self.model.isian.sela, 0.0..=20.0, 1, "", " m", "Interval kode sama yang terputus tidak lebih dari ini dianggap menerus");
            });
            let n = self.model.isian.peta.iter().filter(|m| m.pakai && !m.ke.is_empty()).count();
            if ui.add_enabled_ui(n > 0, |ui| lebar(ui, tema::utama("Buat domain dari kode"))).inner.on_hover_text(tr("Flag lama di domain bernama sama diganti")).clicked() {
                let (d, b, p, s) = (self.proyek.data.clone(), self.bor.clone(), self.model.isian.peta.clone(), self.model.isian.sela);
                self.ubah_gm(false, |g| g.dari_kolom(&d, &b, &kolom[i], &p, s));
            }
        }
        // dari kadar
        sub(ui, "Dari kadar");
        if self.bor.unsur.is_empty() {
            ui.label(tema::redup("Tidak ada data assay."));
        } else {
            let o = self.usul();
            let p = Value::Object(Map::from_iter([("cut".into(), o.cut.into()), ("minL".into(), o.min.into()), ("dil".into(), o.dilusi.into()), ("el".into(), self.bor.unsur[o.unsur].as_str().into()), ("keep".into(), o.jaga.into()), ("scope".into(), self.model.gm.opsi("scope").clone())]));
            let mut u = vec![];
            let el: Vec<(Value, &str)> = self.bor.unsur.iter().map(|u| (u.as_str().into(), u.as_str())).collect();
            pilihan(ui, &p, "el", "Unsur", &el, &mut u);
            isian(ui, &p, &[
                kol("cut", "Cut-off", 0.0..=1e6, 2, "", "Kadar paling rendah untuk masuk domain"),
                kol("minL", "Panjang minimum", 0.0..=100.0, 1, " m", "Lebih pendek dari ini dibuang, kecuali kadarnya cukup tinggi"),
                kol("dil", "Dilusi internal maksimum", 0.0..=100.0, 1, " m", "Sela waste sampai panjang ini ikut masuk selama rata-ratanya tetap di atas cut-off"),
            ], &mut u);
            pilihan(ui, &p, "scope", "Lubang", &[("slab".into(), "Di sayatan sekarang"), ("all".into(), "Semua lubang")], &mut u);
            centang(ui, &p, "keep", "Jangan timpa domain lain", true, &mut u);
            if !u.is_empty() {
                // pilihan panel, bukan perubahan domain
                u.into_iter().for_each(|(k, v)| self.model.gm.atur_opsi(k, v));
            }
            let aktif = self.model.gm.aktif.as_ref().and_then(|i| self.model.gm.cari(i)).map(|d| (d.id.clone(), d.nama.clone()));
            let t = aktif.as_ref().map_or("Usulkan ke domain baru".into(), |x| format!("Usulkan ke {}", x.1));
            if lebar(ui, tema::utama(&t)).clicked() {
                let (b, s) = (self.bor.clone(), (*self.model.gm.opsi("scope") != "all").then(|| self.slab()));
                self.ubah_gm(false, |g| {
                    let id = aktif.map_or_else(|| g.tambah(""), |x| x.0);
                    g.dari_kadar(&b, &id, &o, s.as_ref())
                });
            }
        }
        // dari wireframe
        let wf: Vec<(usize, String)> = self.muka.iter().enumerate().filter(|(_, t)| matches!(t.asal, Asal::Model(_)) && !t.muka.permukaan).map(|(i, t)| (i, t.muka.m.nama.clone())).collect();
        if !wf.is_empty() {
            sub(ui, "Dari wireframe geologi");
            for (i, n) in wf {
                if self.model.gm.dom.iter().any(|d| d.wfx.as_ref() == Some(&n)) {
                    ui.label(tema::redup(format!("{n}: sudah menjadi domain")));
                } else if lebar(ui, egui::Button::new(tr(format!("Jadikan domain: {n}")))).on_hover_text(tr("Batas domain persis wireframe, dan interval di dalamnya diberi flag")).clicked() {
                    self.domain_dari_wireframe(i);
                }
            }
        }
        sub(ui, "Berkas flag (CSV)");
        match deret(ui, &[("Import…", "Kolom HoleID, From, To, Domain. Flag lubang yang ada di berkas diganti."), ("Ekspor…", "Semua flag interval domain")]) {
            Some(0) => *minta = Some(MintaModel::ImporFlag),
            Some(_) => *minta = Some(MintaModel::EksporFlag),
            None => {}
        }
    }
    fn ui_domain_aktif(&mut self, ui: &mut egui::Ui, id: &str) {
        let isi = self.isi_domain();
        let g = &self.model.gm;
        let (d, s) = (g.cari(id).unwrap().clone(), isi[g.urut(id).unwrap()].clone());
        let induk = g.induk(&d).map(|p| (p.id.clone(), p.nama.clone()));
        let boleh: Vec<(String, String)> = g.dom.iter().filter(|x| x.id != d.id && g.induk(x).is_none() && g.cabang(id).is_empty()).map(|x| (x.id.clone(), x.nama.clone())).collect();
        ui.label(tema::tebal(&d.nama).size(15.0));
        // nama
        let kunci = ui.make_persistent_id(("nama-domain", id));
        let mut nama: String = ui.data(|x| x.get_temp(kunci)).unwrap_or_else(|| d.nama.clone());
        let mut galat = None;
        baris(ui, "Nama", |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut nama).desired_width(150.0));
            if r.has_focus() {
                ui.data_mut(|x| x.insert_temp(kunci, nama.clone()));
            } else {
                ui.data_mut(|x| x.remove_temp::<String>(kunci));
            }
            if r.lost_focus() && nama != d.nama {
                galat = self.ubah_gm(false, |g| g.ganti_nama(id, &nama)).err();
            }
        });
        let pesan = ui.make_persistent_id("galat-nama");
        if let Some(e) = galat {
            ui.data_mut(|x| x.insert_temp(pesan, (id.to_string(), e)));
        }
        if let Some((i, e)) = ui.data(|x| x.get_temp::<(String, String)>(pesan)).filter(|x| x.0 == id && nama == d.nama) {
            let _ = i;
            ui.colored_label(tema::kuning(), tr(e));
        }
        baris(ui, "Warna", |ui| {
            let mut w = rgb(&d.warna);
            if ui.color_edit_button_srgb(&mut w).changed() {
                self.ubah_gm(true, |g| g.cari_mut(id).unwrap().warna = format!("#{:02x}{:02x}{:02x}", w[0], w[1], w[2]));
            }
        });
        if !boleh.is_empty() || induk.is_some() {
            baris(ui, "Cabang dari", |ui| {
                egui::ComboBox::from_id_salt("induk").width(150.0).selected_text(tr(induk.as_ref().map_or("Berdiri sendiri", |p| &p.1))).show_ui(ui, |ui| {
                    for x in std::iter::once(None).chain(boleh.iter().map(Some)) {
                        let on = x.map(|x| &x.0) == induk.as_ref().map(|p| &p.0);
                        if ui.selectable_label(on, tr(x.map_or("Berdiri sendiri", |x| &x.1))).clicked() && !on {
                            self.ubah_gm(false, |g| g.atur_induk(id, x.map(|x| x.0.clone())));
                        }
                    }
                });
            });
        }
        let u = self.bor.unsur.get(self.unsur).cloned().unwrap_or_default();
        fakta(ui, &[
            ("Lubang", s.lubang.to_string()),
            ("Interval", s.n.to_string()),
            ("Panjang", format!("{} m", a(s.panjang, 1))),
            ("Rata-rata berbobot panjang", if s.berkadar > 0.0 { format!("{u} {}", a(s.metal / s.berkadar, 3)) } else { "—".into() }),
        ]);
        // flag manual
        if let Some(l) = self.lubang.map(|i| self.bor.lubang[i].clone()) {
            lipat(ui, &format!("Flag manual di {}", l.id), false, |ui| {
                for f in self.model.gm.flag.get(&l.id).into_iter().flatten() {
                    let n = self.model.gm.cari(&f.2).map_or("?", |d| &d.nama);
                    ui.label(tema::mono(format!("{} – {} m  {n}", a(f.0, 2), a(f.1, 2))));
                }
                let [f, t] = &mut self.model.isian.rentang;
                ui.horizontal(|ui| {
                    angka(ui, f, 0.0..=l.dasar, 2, "Dari ", " m", "Kedalaman atas");
                    angka(ui, t, 0.0..=l.dasar, 2, "Ke ", " m", "Kedalaman bawah");
                });
                let (f, t) = (*f, *t);
                if t > f && let Some(x) = deret(ui, &[("Masukkan ke domain", "Interval ini menjadi milik domain aktif"), ("Lepas", "Hapus flag domain di interval ini")]) {
                    self.ubah_gm(false, |g| g.setel(&l.id, f, t, (x == 0).then_some(id)));
                }
            });
        }
        // string kontrol
        if d.wfx.is_none() {
            let n = self.model.gm.untai.iter().filter(|s| s.dom == id).count();
            lipat(ui, "String kontrol HW dan FW", false, |ui| {
                ui.label(tema::redup("Garis kontak hanging wall (penuh) dan footwall (putus-putus) di tiap penampang. Tidak wajib: solid bisa dibangun dari kontak bor saja."));
                if let Some(x) = deret(ui, &[("Penampang ini", "Tarik string di posisi sayatan sekarang"), ("Semua penampang", "Tarik string di semua penampang sejajar, jaraknya = tebal sayatan")]) {
                    let (b, (bid, pos), tebal) = (self.bor.clone(), self.sayatan(), self.tebal);
                    let p = if x == 0 { vec![pos] } else { domain::sejajar(&bid, &b.batas, pos, tebal) };
                    let [baru, ganti, lewat] = self.ubah_gm(false, |g| g.tarik(&b, id, &bid, &p, tebal));
                    let t = if baru + ganti + lewat == 0 { "Tidak ada string: perlu dua lubang ber-flag domain ini di sayatan yang sama. Tambah tebal sayatan atau geser posisinya.".to_string() } else { format!("{baru} string baru, {ganti} diperbarui, {lewat} sudah diedit dan tidak diubah.") };
                    ui.data_mut(|x| x.insert_temp(egui::Id::unique("hasil-tarik"), t));
                }
                if let Some(t) = ui.data(|x| x.get_temp::<String>(egui::Id::unique("hasil-tarik"))) {
                    ui.label(tema::redup(t));
                }
                let mut aksi = None;
                egui::ScrollArea::vertical().id_salt("untai").max_height(150.0).show(ui, |ui| {
                    for (i, s) in self.model.gm.untai.iter().enumerate().filter(|x| x.1.dom == id) {
                        ui.horizontal(|ui| {
                            let mut on = s.tampak;
                            if ui.checkbox(&mut on, tr(&s.nama)).on_hover_text(tr(format!("{} titik. String yang disembunyikan tidak dipakai membentuk solid.", s.titik.len()))).changed() {
                                aksi = Some((i, Some(on)));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").on_hover_text(tr(format!("Hapus {}", s.nama))).clicked() {
                                    aksi = Some((i, None));
                                }
                            });
                        });
                    }
                });
                match aksi {
                    Some((i, Some(on))) => self.ubah_gm(false, |g| g.untai[i].tampak = on),
                    Some((i, None)) => self.ubah_gm(false, |g| drop(g.untai.remove(i))),
                    None => {}
                }
                if n > 0 && lebar(ui, egui::Button::new(tr("Hapus semua string domain ini"))).clicked() {
                    self.ubah_gm(false, |g| g.untai.retain(|s| s.dom != id));
                }
            });
        }
        if lebar(ui, egui::Button::new(tr(format!("Hapus domain {}", d.nama)))).on_hover_text(tr("Flag, string, dan solidnya ikut terhapus. Bisa diurungkan.")).clicked() {
            self.ubah_gm(false, |g| g.hapus(id));
        }
    }
    fn ui_solid(&mut self, ui: &mut egui::Ui, id: &str, minta: &mut Option<MintaModel>) {
        let Some(d) = self.model.gm.cari(id).cloned() else { return };
        ui.label(tema::tebal("Solid vein").size(15.0));
        if d.halo {
            ui.label(tema::redup("Domain ini selubung mineralisasi. Datanya tetap tersimpan, tetapi solidnya baru bisa dibangun di GC-Ex Drill Hole yang biasa."));
            return;
        }
        let mut u: Ubahan = vec![];
        let p = Value::Object(d.par());
        centang(ui, &p, "on", "Bangun solid domain ini", false, &mut u);
        if self.model.sibuk[0] {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Membangun solid…"));
            });
        }
        let sg = num(self.model.gm.opsi("imSG"), 2.6);
        match self.model.solid.get(id).map(|s| &s.1).filter(|_| d.solid()) {
            Some(Err(e)) => drop(ui.colored_label(tema::kuning(), tr(e))),
            Some(Ok(s)) => {
                let r = &s.r;
                let mut l = vec![("Volume", format!("{} m³", a(r.volume, 0))), ("Tonase", format!("{} t", a(r.volume * sg, 0)))];
                if d.wfx.is_none() {
                    l.extend([
                        ("Dip dan arahnya", format!("{}° ke {}°", a(r.dip, 0), a(r.ddir, 0))),
                        ("Tebal rata-rata", format!("{} m", a(r.tebal[0], 2))),
                        ("Tebal terkecil, terbesar", format!("{} dan {} m", a(r.tebal[1], 2), a(r.tebal[2], 2))),
                        ("Selisih ke kontak bor (RMS)", format!("{} m", a(r.rms, 2))),
                    ]);
                }
                l.push(("Interval di dalam solid", format!("{} dari {}", r.flag[1], r.flag[0] - r.flag[2])));
                if let Some(g) = self.model.gabung.get(id).filter(|_| !self.model.gm.cabang(id).is_empty()) {
                    l.push(("Volume bersama cabang", format!("{} m³", a(g[2], 0))));
                }
                fakta(ui, &l);
                if r.flag[2] > 0 {
                    ui.label(tema::redup(format!("{} interval berada di atas topografi (sudah ditambang).", r.flag[2])));
                }
                if r.jauh[0] > 0.25 {
                    ui.colored_label(tema::kuning(), tr(format!("{}% volume lebih dari 15 m dari kontak bor. Kecilkan radius strike atau pinch-out bila datanya jarang.", a(r.jauh[0] * 100.0, 0))));
                }
                if r.terbuka > 0 {
                    ui.colored_label(tema::kuning(), tr(format!("{} sisi solid terbuka; volumenya bisa keliru.", r.terbuka)));
                }
            }
            None => {}
        }
        if d.wfx.is_some() {
            ui.label(tema::redup(format!("Batasnya persis wireframe {}.", d.wfx.as_ref().unwrap())));
        } else {
            lipat(ui, "Pengaturan solid", false, |ui| {
                isian(ui, &p, &[
                    kol("aoi", "Radius searah strike", 0.0..=1000.0, 1, " m", "Solid diperpanjang sejauh ini dari data terluar, lalu dipotong tegas"),
                    kol("pinD", "Pinch-out searah dip", 0.0..=1000.0, 1, " m", "Jarak penipisan sampai nol"),
                    kol("minT", "Tebal minimum", 0.0..=100.0, 1, " m", "Solid tidak pernah lebih tipis dari ini di zona data"),
                ], &mut u);
                pilihan(ui, &p, "top", "Ujung atas", &[("topo".into(), "Potong di topografi"), ("pinch".into(), "Pinch-out")], &mut u);
                centang(ui, &p, "pinE", "Menipis di lubang tanpa vein", true, &mut u);
                if let Some(n) = self.model.gm.induk(&d).map(|p| p.nama.clone()) {
                    centang(ui, &p, "join", &format!("Sambung ke {n}"), true, &mut u);
                }
                pilihan(ui, &p, "ori", "Orientasi vein", &[("auto".into(), "Otomatis dari data"), ("man".into(), "Diisi manual")], &mut u);
                if p["ori"] == "man" {
                    isian(ui, &p, &[kol("dip", "Dip", 0.0..=90.0, 0, "°", "Kemiringan vein"), kol("ddir", "Dip direction", 0.0..=360.0, 0, "°", "Arah kemiringan vein")], &mut u);
                }
                isian(ui, &p, &[
                    kol("aS", "Elipsoid, sumbu mayor", 0.1..=10000.0, 0, " m", "Hanya rasionya terhadap semi-mayor yang berpengaruh"),
                    kol("aD", "Elipsoid, semi-mayor", 0.1..=10000.0, 0, " m", "Sama dengan mayor = sama menerus ke segala arah"),
                    kol("pitch", "Pitch sumbu mayor", 0.0..=180.0, 0, "°", "0 = searah strike, 90 = searah dip"),
                    kol("res", "Resolusi mesh", 0.5..=100.0, 1, " m", "Lebih kecil = lebih halus dan lebih lama"),
                ], &mut u);
                pilihan(ui, &p, "smo", "Kehalusan", &[(1.into(), "Halus"), (0.into(), "Tepat di data"), (2.into(), "Sangat halus"), (3.into(), "Maksimum")], &mut u);
                pilihan(ui, &p, "src", "Sumber titik", &[("both".into(), "String dan kontak bor"), ("str".into(), "String saja"), ("con".into(), "Kontak bor saja")], &mut u);
                centang(ui, &p, "rob", "Abaikan titik string yang tajam", true, &mut u);
                match deret(ui, &[("Kembali ke bawaan", "Pengaturan awal untuk domain ini"), ("Pakai di semua", "Terapkan pengaturan ini ke semua domain")]) {
                    Some(0) => {
                        let on = p["on"].clone();
                        self.ubah_gm(false, |g| {
                            let d = g.cari_mut(id).unwrap();
                            d.im = im_bawaan();
                            d.im.insert("on".into(), on);
                        });
                    }
                    Some(_) => self.ubah_gm(false, |g| {
                        for d in g.dom.iter_mut().filter(|d| d.wfx.is_none() && !d.halo) {
                            let on = d.solid();
                            d.im = p.as_object().unwrap().clone();
                            d.im.insert("on".into(), on.into());
                        }
                    }),
                    None => {}
                }
            });
        }
        if !u.is_empty() {
            let seret = u.iter().all(|x| x.1.is_number());
            self.ubah_gm(seret, |g| {
                let d = g.cari_mut(id).unwrap();
                u.into_iter().for_each(|(k, v)| d.atur(k, v));
            });
        }
        if self.model.jadi().next().is_some() {
            lipat(ui, "Ekspor solid yang tampil", false, |ui| {
                let mut v = sg;
                baris(ui, "SG untuk tonase", |ui| {
                    if angka(ui, &mut v, 0.1..=10.0, 2, "", " t/m³", "Berat jenis, hanya untuk angka tonase") {
                        self.ubah_gm(true, |g| g.atur_opsi("imSG", js::nilai(js::r_fixed(v, 3))));
                    }
                });
                let mut hw = *self.model.gm.opsi("imSurf") == true;
                if ui.checkbox(&mut hw, tr("Sertakan permukaan HW dan FW")).changed() {
                    self.ubah_gm(false, |g| g.atur_opsi("imSurf", hw));
                }
                if let Some(i) = deret(ui, &[("OBJ…", "Leapfrog dan umum"), ("DXF…", "3DFACE"), ("STR + DTM…", "Surpac")]) {
                    *minta = Some(MintaModel::Solid(["obj", "dxf", "str"][i]));
                }
            });
        }
    }

    pub fn ui_ore(&mut self, ui: &mut egui::Ui) -> Option<MintaModel> {
        let mut minta = None;
        ui.label(tema::tebal("Ore Geometry").size(15.0));
        if self.bor.unsur.is_empty() {
            ui.label(tema::redup("Ore Geometry memerlukan data assay."));
            return None;
        }
        // Intercept
        let (p, mut u) = (self.model.og.clone(), vec![]);
        lipat(ui, "Intercept", true, |ui| {
            let kini = self.model.unsur_ore(&self.bor);
            let mut q = p.clone();
            q["el"] = self.bor.unsur[kini].as_str().into();
            let el: Vec<(Value, &str)> = self.bor.unsur.iter().map(|u| (u.as_str().into(), u.as_str())).collect();
            pilihan(ui, &q, "el", "Unsur", &el, &mut u);
            isian(ui, &p, &[
                kol("cut", "Cut-off", 0.0..=1e6, 2, "", "Kadar paling rendah untuk disebut intercept"),
                kol("minL", "Panjang minimum", 0.0..=100.0, 1, " m", "Intercept yang lebih pendek dibuang"),
                kol("dil", "Dilusi internal maksimum", 0.0..=100.0, 1, " m", "Sela waste sampai panjang ini ikut masuk selama rata-ratanya tetap di atas cut-off"),
                kol("zTol", "Jarak lubang GT 0", 0.0..=1000.0, 0, " m", "Lubang tanpa intercept dihitung GT 0 bila sedekat ini dari bidang vein"),
            ], &mut u);
            pilihan(ui, &p, "plane", "Bidang vein", &[("auto".into(), "Cocokkan ke intercept"), ("man".into(), "Diisi manual")], &mut u);
            if p["plane"] == "man" {
                isian(ui, &p, &[kol("pdip", "Dip", 0.0..=90.0, 0, "°", "Kemiringan vein"), kol("pddir", "Dip direction", 0.0..=360.0, 0, "°", "Arah kemiringan vein")], &mut u);
            }
            if self.model.sibuk[1] {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Menghitung…"));
                });
            } else if self.model.ore.is_none() && lebar(ui, tema::utama("Hitung intercept")).clicked() {
                self.hitung_ore();
                self.tab = Tab::Long;
            }
            if let Some((h, _)) = &self.model.ore {
                fakta(ui, &[
                    ("Intercept", h.h.iter().map(|h| h.ic.len()).sum::<usize>().to_string()),
                    ("Lubang ber-intercept", h.kena().to_string()),
                    ("Lubang GT 0", (h.h.len() - h.kena()).to_string()),
                    ("Lubang di luar jangkauan", h.lewat.to_string()),
                    ("Bidang vein", format!("dip {}° ke {}°", a(h.v.dip, 0), a(h.v.ddir, 0))),
                ]);
                if lebar(ui, egui::Button::new(tr("Ekspor intercept (CSV)…"))).clicked() {
                    minta = Some(MintaModel::CsvIntercept);
                }
            }
        });
        if self.model.ore.is_some() {
            ui.separator();
            lipat(ui, "Long section", false, |ui| {
                pilihan(ui, &p, "ls", "Bidang", &[("v".into(), "Vertikal"), ("vein".into(), "Sejajar vein"), ("man".into(), "Diisi manual")], &mut u);
                if p["ls"] != "vein" {
                    let h = &self.model.ore.as_ref().unwrap().0;
                    let mut q = p.clone();
                    if num(&p["lsAz"], f64::NAN).is_nan() {
                        q["lsAz"] = h.v.strike().into();
                    }
                    isian(ui, &q, &[kol("lsAz", "Azimuth", 0.0..=360.0, 0, "°", "Arah long section; bawaannya strike vein")], &mut u);
                }
                if p["ls"] == "man" {
                    isian(ui, &p, &[kol("lsDip", "Dip bidang", 1.0..=90.0, 0, "°", "Kemiringan bidang long section")], &mut u);
                }
                isian(ui, &p, &[
                    kol("lsR1", "Jangkauan sumbu panjang", 0.0..=10000.0, 0, " m", "0 = otomatis dari jarak antar lubang"),
                    kol("lsR2", "Jangkauan sumbu pendek", 0.0..=10000.0, 0, " m", "0 = sama dengan sumbu panjang"),
                    kol("lsAng", "Kemiringan sumbu panjang", -90.0..=90.0, 0, "°", "0 = mendatar"),
                    kol("lsNug", "Nugget", 0.0..=0.95, 2, "", "0 = tepat melalui nilai lubang; lebih besar = lebih rata"),
                ], &mut u);
                daftar(ui, &p, "lsCls", "Batas kelas GT", "otomatis", &mut u);
                centang(ui, &p, "show3d", "Tampilkan GT di 3D", true, &mut u);
                if self.tab != Tab::Long && lebar(ui, egui::Button::new(tr("Buka tab Long section"))).clicked() {
                    self.tab = Tab::Long;
                }
            });
            ui.separator();
            self.ui_shoot(ui, &mut minta);
        }
        if !u.is_empty() {
            let hitung = u.iter().any(|x| !["show3d", "lsCls"].contains(&x.0));
            u.into_iter().for_each(|(k, v)| self.model.og[k] = v);
            self.og_berganti(hitung);
        }
        ui.separator();
        self.ui_shell(ui, &mut minta);
        minta
    }
    fn ui_shoot(&mut self, ui: &mut egui::Ui, minta: &mut Option<MintaModel>) {
        lipat(ui, "Ore shoot", true, |ui| {
            let Some((h, _)) = self.model.ore.clone() else { return };
            let l = self.model.shoot();
            if l.is_empty() {
                ui.label(tema::redup("Belum ada sumbu shoot. Gambar di long section, atau minta usulan dari kemenerusan GT."));
            }
            let mut hapus = None;
            for (i, s) in l.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(tema::tebal(&s.nama));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text(tr(format!("Hapus sumbu {}", s.nama))).clicked() {
                            hapus = Some(i);
                        }
                    });
                });
                ui.label(tr(format!("Plunge {}, pitch {}°, panjang {} m", tunjam(&s.s), a(s.s.pitch, 0), a(s.s.panjang(), 0))));
            }
            if let Some(i) = hapus {
                // `shoot()` melewati sumbu yang tidak terbaca, jadi dicari menurut urutan yang terbaca
                let baca = |v: &Value| v["p1"][2].is_number() && v["vein"]["ddir"].is_number();
                if let Some(j) = self.model.sumbu.iter().enumerate().filter(|x| baca(x.1)).nth(i).map(|x| x.0) {
                    self.model.sumbu.remove(j);
                    self.og_berganti(false);
                }
            }
            match deret(ui, &[("Gambar sumbu", "Klik dua titik di long section"), ("Usulkan otomatis", "Arah GT paling menerus di bidang vein")]) {
                Some(0) => (self.model.gambar, self.tab) = (Some(None), Tab::Long),
                Some(_) => {
                    let r = oregeo::usul_sumbu(&h);
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("usul-kurang"), r.is_none()));
                    if let Some((s, r)) = r {
                        self.tambah_sumbu(s, true, Some(r));
                    }
                }
                None => {}
            }
            if ui.data(|d| d.get_temp::<bool>(egui::Id::unique("usul-kurang"))) == Some(true) {
                ui.colored_label(tema::kuning(), tr("Data GT belum cukup. Usulan perlu paling sedikit lima lubang ber-intercept."));
            }
            if let Some(r) = self.model.sumbu.iter().find(|x| x["auto"] == true).and_then(|x| x["el"].as_f64()) {
                ui.label(tema::redup(format!("Usulan: GT {} kali lebih menerus di sumbu ini daripada tegak lurusnya.{}", a(r, 1), if r < 1.3 { " Arahnya lemah, periksa dengan data struktur." } else { "" })));
            }
            if !l.is_empty() && lebar(ui, egui::Button::new(tr("Ekspor sumbu shoot (CSV)…"))).clicked() {
                *minta = Some(MintaModel::CsvSumbu);
            }
        });
    }
    fn ui_shell(&mut self, ui: &mut egui::Ui, minta: &mut Option<MintaModel>) {
        lipat(ui, "Grade shell", !self.model.shell.is_empty(), |ui| {
            let (g, mut u) = (self.model.og["gs"].clone(), vec![]);
            daftar(ui, &g, "cuts", "Cut-off", "0,5; 1; 2", &mut u);
            pilihan(ui, &g, "mode", "Cara", &[("ind".into(), "Indikator (peluang)"), ("num".into(), "Kadar")], &mut u);
            if g["mode"] != "num" {
                isian(ui, &g, &[kol("pth", "Batas peluang", 0.01..=0.99, 2, "", "0,5 = batas yang paling seimbang")], &mut u);
            }
            pilihan(ui, &g, "ori", "Orientasi", &[("plane".into(), "Bidang vein"), ("man".into(), "Diisi manual")], &mut u);
            if g["ori"] == "man" || self.model.ore.is_none() {
                isian(ui, &g, &[kol("dip", "Dip", 0.0..=90.0, 0, "°", "Kemiringan bidang"), kol("ddir", "Dip direction", 0.0..=360.0, 0, "°", "Arah kemiringan bidang")], &mut u);
            }
            isian(ui, &g, &[
                kol("pitch", "Pitch sumbu mayor", 0.0..=180.0, 0, "°", "0 = searah strike, 90 = searah dip"),
                kol("r1", "Jangkauan mayor", 0.5..=10000.0, 0, " m", "Searah pitch"),
                kol("r2", "Jangkauan semi-mayor", 0.5..=10000.0, 0, " m", "Di bidang vein, tegak lurus pitch"),
                kol("r3", "Jangkauan minor", 0.2..=10000.0, 1, " m", "Tegak lurus vein"),
                kol("comp", "Panjang komposit", 0.0..=50.0, 1, " m", "0 = pakai interval assay apa adanya"),
                kol("nug", "Nugget", 0.0..=0.95, 2, "", "Lebih besar = lebih rata"),
                kol("res", "Ukuran grid", 0.0..=100.0, 1, " m", "0 = otomatis"),
            ], &mut u);
            centang(ui, &g, "show", "Tampilkan grade shell", true, &mut u);
            if !u.is_empty() {
                u.into_iter().for_each(|(k, v)| self.model.og["gs"][k] = v);
                self.og_berganti(false);
            }
            if self.model.sibuk[2] {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Menghitung grade shell…"));
                });
            } else if lebar(ui, tema::utama(if self.model.shell.is_empty() { "Hitung grade shell" } else { "Hitung ulang grade shell" })).clicked() {
                self.hitung_shell(&ui.ctx().clone());
            }
            if let Some(e) = &self.model.galat_shell {
                ui.colored_label(tema::kuning(), tr(e));
            }
            let mut ganti = false;
            for (s, m) in &mut self.model.shell {
                ui.horizontal(|ui| {
                    let [r, g, b] = m.warna;
                    let (k, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(k, 2.0, Color32::from_rgb(r, g, b));
                    ganti |= ui.checkbox(&mut m.tampak, tr(format!("≥ {}", js::angka(s.cut).replace('.', ",")))).changed();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(tema::mono(format!("{} m³", a(s.volume, 0)))));
                });
                let persen = |i: usize| if s.cek[i] > 0 { format!("{}%", a(100.0 * s.cek[i + 1] as f64 / s.cek[i] as f64, 0)) } else { "—".into() };
                ui.label(tema::redup(format!("Di dalamnya: {} sampel di atas cut-off, {} sampel di bawahnya", persen(0), persen(2))).size(11.5));
            }
            if ganti {
                self.versi_muka += 1;
            }
            if !self.model.shell.is_empty()
                && let Some(i) = deret(ui, &[("OBJ…", "Leapfrog dan umum"), ("DXF…", "3DFACE"), ("STR + DTM…", "Surpac")])
            {
                *minta = Some(MintaModel::Shell(["obj", "dxf", "str"][i]));
            }
        });
    }
}
