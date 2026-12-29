//! Proyek contoh buatan native untuk `alat/rekam_proyek.py buka`: cargo run --example buat_prj -- keluar.prj
use dh_core::rujukan::Muka;
use dh_core::spasial::{self, Peran};
use dh_core::{bor, mesh, simpan, tabel::Tabel};
use std::sync::Arc;

fn main() {
    let isi = |n: &str| (n.to_string(), std::fs::read(format!("{}/../data/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap());
    let baca = |n: &str| Some(Tabel::baca(n, &isi(n).1).unwrap());
    let m = bor::Masukan { tabel: [baca("mini_collar.csv"), baca("mini_survey.csv"), baca("mini_assay.csv"), baca("mini_geologi.csv")] };
    let mut p = simpan::proyek_baru(bor::data("Dari native", &m).unwrap().0, true, 1_800_000_000_000);
    spasial::pasang(Arc::make_mut(&mut p.data), Peran::Topo, spasial::baca(&[isi("mini_topo.dxf")]).unwrap(), 1_800_000_000_000);
    for m in mesh::baca(&[isi("mini_wf.obj")], false).unwrap().0 {
        dh_core::rujukan::tambah(Arc::make_mut(&mut p.work), &Muka::baru(m, false, 0));
    }
    let bm = dh_core::blok::baca(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/mini.mdl").as_ref()).unwrap();
    dh_core::blok::pasang(Arc::make_mut(&mut p.work), Some(&bm));
    simpan::simpan(&p, None, None, std::env::args().nth(1).expect("jalur berkas keluaran").as_ref(), 1_800_000_000_000).unwrap();
}
