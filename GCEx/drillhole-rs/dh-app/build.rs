// Data latihan rekaan dimampatkan ke dalam exe; ikon dan info versi hanya untuk target Windows.
use std::io::Write;

fn main() {
    let keluar = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for n in ["collar", "survey", "assay", "geologi"] {
        let f = format!("../../docs/tutorial-gcex/data/SIM_{n}.csv");
        println!("cargo:rerun-if-changed={f}");
        let isi = std::fs::read(&f).unwrap_or_else(|e| panic!("data latihan {f}: {e}"));
        let mut z = flate2::write::GzEncoder::new(std::fs::File::create(keluar.join(format!("{n}.gz"))).unwrap(), flate2::Compression::best());
        z.write_all(&isi).and_then(|_| z.finish().map(drop)).unwrap();
    }
    // berkas yang diimpor demo Lanjutkan
    for n in ["SIM_topo_akhir_juni.dxf", "SIM_topo_akhir_juli.dxf", "QV_Lensa2_Leapfrog.obj", "SIM_BM_GC_kadar.csv"] {
        let f = format!("../../docs/tutorial-gcex/data/{n}");
        println!("cargo:rerun-if-changed={f}");
        let mut z = flate2::write::GzEncoder::new(std::fs::File::create(keluar.join(format!("{n}.gz"))).unwrap(), flate2::Compression::best());
        z.write_all(&std::fs::read(&f).unwrap_or_else(|e| panic!("data demo {f}: {e}"))).and_then(|_| z.finish().map(drop)).unwrap();
    }
    println!("cargo:rerun-if-changed=../../build/icon-dh.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../build/icon-dh.ico").set("ProductName", "GC-Ex Drillhole Native HA").set("FileDescription", "GC-Ex Drillhole HA (native)").set("CompanyName", "Habil Abdillah").set("LegalCopyright", "Copyright (c) 2026 Habil Abdillah");
        if let Err(e) = r.compile() {
            panic!("ikon/resource Windows gagal dikompilasi: {e}");
        }
    }
}
