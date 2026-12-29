//! Proyek native = proyek HTML. Kunci jawaban: `alat/rekam_proyek.py`, data rekaan.
use dh_core::bor::{Bor, Buangan, Masukan, data};
use dh_core::rujukan::{self, Muka};
use dh_core::spasial::{self, Peran};
use dh_core::{mesh, simpan, tabel::Tabel};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

fn di(n: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../data")).join(n)
}
fn isi(n: &str) -> mesh::Berkas {
    (n.into(), std::fs::read(di(n)).unwrap())
}
fn masukan() -> Masukan {
    Masukan { tabel: ["collar", "survey", "assay", "geologi"].map(|k| Some(Tabel::baca("x.csv", &isi(&format!("mini_{k}.csv")).1).unwrap())) }
}
fn sementara(n: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dh_{}_{n}", std::process::id()))
}

#[test]
fn isi_data_sama_dengan_html() {
    let h: Value = serde_json::from_slice(&isi("mini_data.json").1).unwrap();
    let (n, b) = data("uji", &masukan()).unwrap();
    for (k, v) in h.as_object().unwrap() {
        if let (Some(a), Some(c)) = (v.as_array(), n[k].as_array()) {
            assert_eq!(a.len(), c.len(), "{k}");
            a.iter().zip(c).for_each(|(a, c)| assert_eq!(c, a, "{k}"));
        }
        assert_eq!(&n[k], v, "{k}");
    }
    assert_eq!(b.sampel_kosong, 2);
}

/// Bor dari proyek HTML yang dibuka = bor dari CSV-nya; topografi dan wireframe impor native = isi proyek HTML.
#[test]
fn proyek_html_terbuka() {
    let p = simpan::buka(&di("mini_html.prj")).unwrap();
    assert!(!simpan::lanjut(&p));
    let a = Bor::dari_data(&p.data, Buangan::default()).unwrap();
    let b = Bor::susun("uji", &masukan()).unwrap();
    assert_eq!((a.lubang.len(), a.batas, a.offset, a.n_assay()), (11, b.batas, b.offset, b.n_assay()));
    assert_eq!(a.buangan.assay_yatim, b.buangan.assay_yatim);
    assert_eq!(a.buangan.assay_yatim.len(), 1);

    let mut n = simpan::proyek_baru(data("uji", &masukan()).unwrap().0, false, 0);
    spasial::pasang(Arc::make_mut(&mut n.data), Peran::Topo, spasial::baca(&[isi("mini_topo.dxf")]).unwrap(), 5);
    assert_eq!(n.data["topoData"], p.data["topoData"]);
    let (h, k) = (&p.data["spv"]["topo"][0], &n.data["spv"]["topo"][0]);
    for f in ["name", "src", "info", "user", "note", "data", "tin"] {
        assert_eq!(k[f], h[f], "{f}");
    }
    let t = spasial::permukaan(&p.data, Peran::Topo).unwrap();
    assert_eq!((t.nama.as_str(), t.v.len(), t.t.len()), ("mini_topo", 169, 288));
    assert!(spasial::permukaan(&p.data, Peran::Pit).is_none());

    let m = mesh::baca(&[isi("mini_wf.obj")], false).unwrap().0.remove(0);
    let w = Arc::make_mut(&mut n.work);
    assert_eq!(rujukan::tambah(w, &Muka::baru(m, false, 0)), 0);
    let h = &p.work["md"]["models"][0];
    for (f, v) in h.as_object().unwrap() {
        assert_eq!(&w["md"]["models"][0][f], v, "{f}");
    }
    let (b, galat) = rujukan::baca(&p.work);
    assert!(galat.is_empty() && b.len() == 1 && b[0].1.tampak && !b[0].1.permukaan);
}

/// Disimpan ulang tanpa perubahan: semua bidang HTML, termasuk yang tidak dikenal native, tetap sama.
#[test]
fn simpan_ulang_tidak_menghilangkan_apa_pun() {
    let p = simpan::buka(&di("mini_html.prj")).unwrap();
    let f = sementara("ulang.prj");
    simpan::simpan(&p, Some(&di("mini_html.prj")), None, &f, 0).unwrap();
    let q = simpan::buka(&f).unwrap();
    assert_eq!((&q.nama, &q.tanggal, &q.data, &q.work), (&p.nama, &p.tanggal, &p.data, &p.work));
    // berkas block model besar disertakan, lalu ikut lagi saat disimpan ulang
    simpan::simpan(&p, None, Some(&di("mini.mdl")), &f, 0).unwrap();
    simpan::simpan(&p, Some(&f), None, &f, 0).unwrap();
    assert_eq!(dh_core::prj::Arsip::buka(&f).unwrap().sumber(), [("mini.mdl".to_string(), 62477)]);
    // disimpan di atas dirinya sendiri
    simpan::simpan(&q, Some(&f), None, &f, 0).unwrap();
    assert_eq!(simpan::buka(&f).unwrap().data, p.data);
    std::fs::remove_file(f).unwrap();
}

#[test]
fn versi_topografi_lama_tetap_tersimpan() {
    let mut p = simpan::buka(&di("mini_html.prj")).unwrap();
    let lama = p.data["topoData"].clone();
    let xyz = ("titik.csv".to_string(), b"x,y,z\n504650,9011550,340\n504700,9011550,342\n504700,9011600,341\n504650,9011600,345\n".to_vec());
    let d = Arc::make_mut(&mut p.data);
    spasial::pasang(d, Peran::Topo, spasial::baca(&[xyz]).unwrap(), 7);
    let v = d["spv"]["topo"].as_array().unwrap();
    assert_eq!((v.len(), &v[0]["data"], &v[1]["data"]), (2, &lama, &Value::Null));
    assert_eq!(d["spAct"]["topo"], v[1]["id"]);
    assert_eq!(v[1]["name"], "titik");
    let t = spasial::permukaan(d, Peran::Topo).unwrap();
    assert_eq!((t.nama.as_str(), t.v.len(), t.t.len()), ("titik", 4, 2));
    // versi lama diaktifkan lagi: isinya kembali, versi baru tetap ada
    let id = spasial::versi(d, Peran::Topo)[0].id.clone();
    let baru = d["topoData"].clone();
    spasial::aktifkan(d, Peran::Topo, &id, 8);
    assert_eq!((&d["topoData"], &d["spv"]["topo"][1]["data"], &d["spv"]["topo"][0]["data"]), (&lama, &baru, &Value::Null));
    assert_eq!(spasial::permukaan(d, Peran::Topo).unwrap().t.len(), 288);
}

#[test]
fn berkas_rusak_ditolak() {
    let f = sementara("rusak.prj");
    std::fs::write(&f, b"bukan zip").unwrap();
    assert!(simpan::buka(&f).is_err());
    std::fs::remove_file(f).unwrap();
}

/// Block model CSV impor native = `BX.m` di proyek HTML; `.mdl` rekaan terbaca; keduanya selamat disimpan dan dibuka.
#[test]
fn block_model_sama_dengan_html() {
    use dh_core::blok;
    let mut p = simpan::buka(&di("mini_html.prj")).unwrap();
    let h = p.work["bx"].clone();
    let m = blok::baca(&di("mini_bm.csv")).unwrap();
    let n = m.ke_json();
    for (k, v) in h.as_object().unwrap() {
        if k != "src" {
            assert_eq!(&n[k], v, "{k}");
        }
    }
    for (k, v) in h["src"]["cfg"].as_object().unwrap() {
        assert_eq!(&n["src"]["cfg"][k], v, "cfg {k}");
    }
    let q = blok::baca(&di("mini.mdl")).unwrap();
    assert!(q.n > 0 && q.atribut().count() > 0);
    for m in [&m, &q] {
        blok::pasang(Arc::make_mut(&mut p.work), Some(m));
        let b = blok::dari_kerja(&p.work).unwrap().unwrap();
        assert_eq!((b.n, &b.x, &b.num, &b.kat, b.ext), (m.n, &m.x, &m.num, &m.kat, m.ext));
    }
    blok::pasang(Arc::make_mut(&mut p.work), None);
    assert!(blok::dari_kerja(&p.work).unwrap().is_none() && p.work["hasBx"] == false);
}
