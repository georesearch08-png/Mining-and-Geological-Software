//! Waktu hitung untuk block model besar: data contoh digandakan ke arah timur.
use nw_core::{data::*, hitung::*};
fn main() {
    let f = |n: &str| Tabel::baca(&std::fs::read(format!("{}/../contoh/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let (tk, tb) = (f("komposit.csv"), f("block_model.csv"));
    let (k, _) = komposit(&tk, &Peta::komposit(&tk)).unwrap();
    let (b, _) = blok(&tb, &Peta::blok(&tb), None).unwrap();
    let ganda = |p: [f64; 3], n: usize| [p[0] + 400.0 * n as f64, p[1], p[2]];
    let k: Vec<_> = (0..30).flat_map(|n| k.iter().cloned().map(move |mut c| { c.p = ganda(c.p, n); c })).collect();
    let b: Vec<_> = (0..30).flat_map(|n| b.iter().cloned().map(move |mut c| { c.p = ganda(c.p, n); c })).collect();
    let mut par: Par = serde_json::from_slice(&std::fs::read(format!("{}/../contoh/parameter.nwolf.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    par.dari_wireframe = false;
    let t = std::time::Instant::now();
    let h = hitung(&k, &b, &tandai(&k, &b, &[], false), &par).unwrap();
    println!("{} blok, {} komposit, {} domain: {:.2} detik", b.len(), k.len(), h.domain.len(), t.elapsed().as_secs_f64());
}
