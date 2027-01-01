//! Laporan CSV.
use crate::data::Blok;
use crate::hitung::{Hasil, Kurva, Par, Tanda, Titik};
use crate::kelas::{Ambang, Kelas};
use crate::kriging::{Duga, Mutu};
use crate::luc::HasilLuc;
use crate::mdl::Atribut;
use crate::padat::Padat;
use crate::simulasi::{HasilSim, Rentang};
use std::fmt::Write;

pub(crate) fn petik(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() }
}

/// Kalibrasi dan grade-tonase dalam satu berkas; angka penuh supaya bisa dibandingkan antar versi.
pub fn ringkasan(h: &Hasil, par: &Par) -> String {
    let mut o = format!("Nugget Wolf {}\nSMU (m),{},{},{}\nToleransi varians,{}\n\n", env!("CARGO_PKG_VERSION"), par.smu[0], par.smu[1], par.smu[2], par.toleransi);
    o.push_str("KALIBRASI\nDomain,Pass,Blok,Komposit NN,Rata-rata kriging,Rata-rata NN,Bias,Varians kriging,Varians NN,Nisbah varians,Target f,Putusan\n");
    for d in &h.domain {
        for k in &d.kal {
            let _ = writeln!(o, "{},{},{},{},{},{},{},{},{},{},{},{}", petik(&d.nama), petik(k.pas.as_deref().unwrap_or("Semua")), k.blok, k.komposit, k.rata_est, k.rata_nn, k.bias(), k.var_est, k.var_nn, k.nisbah, d.f, k.putusan.teks());
        }
    }
    // laporan Au g/t tidak berubah; unsur lain menyebut dirinya, dan metal persen ditulis dalam ton
    let bagi = if par.persen { 100.0 } else { 1.0 };
    if par.persen || par.unsur != "Au" {
        let _ = writeln!(o, "\nUnsur,{},{}", petik(&par.unsur), par.satuan());
    }
    o.push_str(&"\nGRADE-TONASE\nDomain,Cut-off,Ton kriging,Kadar kriging,Metal kriging (g),Ton SMU,Kadar SMU,Metal SMU (g),Ton NN,Kadar NN,Metal NN (g)\n".replace("(g)", if par.persen { "(t)" } else { "(g)" }));
    let mut kurva = |n: &str, k: &Kurva| {
        for (i, c) in h.cutoff.iter().enumerate() {
            let _ = write!(o, "{},{c}", petik(n));
            for t in [k.kriging[i], k.smu[i], k.nn[i]] {
                let g = if t.ton > 0.0 { t.kadar().to_string() } else { String::new() };
                let _ = write!(o, ",{},{g},{}", t.ton, t.metal / bagi);
            }
            o.push('\n');
        }
    };
    h.domain.iter().for_each(|d| kurva(&d.nama, &d.kurva));
    kurva("TOTAL", &h.total);
    if let Some(j) = par.info {
        let _ = writeln!(o, "\nINFORMATION EFFECT\nSpasi grade control (m),{},{},{}\nDomain,Target f,f dengan information effect", j[0], j[1], j[2]);
        h.domain.iter().filter_map(|d| Some((d, d.info?))).for_each(|(d, i)| { let _ = writeln!(o, "{},{},{}", petik(&d.nama), d.f, i.0); });
        let _ = writeln!(o, "\nDomain,Cut-off,Ton SMU,Kadar SMU,Metal SMU ({})", if par.persen { "t" } else { "g" });
        for (n, k) in h.domain.iter().map(|d| (d.nama.as_str(), &d.kurva)).chain([("TOTAL", &h.total)]) {
            for (c, t) in h.cutoff.iter().zip(&k.info) {
                let _ = writeln!(o, "{},{c},{},{},{}", petik(n), t.ton, if t.ton > 0.0 { t.kadar().to_string() } else { String::new() }, t.metal / bagi);
            }
        }
    }
    if !h.lewat.is_empty() {
        o.push_str("\nDILEWATI\nDomain,Alasan\n");
        h.lewat.iter().for_each(|(n, a)| { let _ = writeln!(o, "{},{}", petik(n), petik(a)); });
    }
    o
}

/// Rentang P10, P50, P90 per cut-off di samping kurva kriging.
pub fn simulasi(s: &HasilSim, h: &Hasil, par: &Par) -> String {
    let mut o = format!("Nugget Wolf {}\nMetode,{}\nRealisasi,{}\nBenih,{}\nP10 = nilai rendah: 10% realisasi di bawahnya\n\nVARIANS\nDomain,Varians blok simulasi / varians komposit,Target f\n", env!("CARGO_PKG_VERSION"), s.par.cara.nama(), s.par.realisasi, s.par.benih);
    s.domain.iter().for_each(|d| { let _ = writeln!(o, "{},{},{}", petik(&d.nama), d.nisbah, d.f); });
    let bagi = if par.persen { 100.0 } else { 1.0 };
    if par.persen || par.unsur != "Au" {
        let _ = writeln!(o, "\nUnsur,{},{}", petik(&par.unsur), par.satuan());
    }
    o.push_str(&"\nGRADE-TONASE\nDomain,Cut-off,Ton P10,Ton P50,Ton P90,Ton kriging,Kadar P10,Kadar P50,Kadar P90,Kadar kriging,Metal P10 (g),Metal P50 (g),Metal P90 (g),Metal kriging (g)\n".replace("(g)", if par.persen { "(t)" } else { "(g)" }));
    let mut kurva = |n: &str, r: &[Rentang], k: &[Titik]| {
        for ((c, r), k) in s.cutoff.iter().zip(r).zip(k) {
            let _ = write!(o, "{},{c}", petik(n));
            for (r, k) in [(r.ton, k.ton), (r.kadar, k.kadar()), (r.metal.map(|m| m / bagi), k.metal / bagi)] {
                for v in r.into_iter().chain([k]) {
                    let _ = if v.is_finite() { write!(o, ",{v}") } else { write!(o, ",") };
                }
            }
            o.push('\n');
        }
    };
    for d in &s.domain {
        if let Some(k) = h.domain.iter().find(|k| k.nama == d.nama) {
            kurva(&d.nama, &d.rentang, &k.kurva.kriging);
        }
    }
    kurva("TOTAL", &s.total, &h.total.kriging);
    if !s.lewat.is_empty() {
        o.push_str("\nDILEWATI\nDomain,Alasan\n");
        s.lewat.iter().for_each(|(n, a)| { let _ = writeln!(o, "{},{}", petik(n), petik(a)); });
    }
    o
}

/// UC dan LUC: grade-tonase per domain, lalu tonase dan kadar SMU tiap panel di atas setiap cut-off.
pub fn luc(l: &HasilLuc, h: &Hasil, par: &Par) -> String {
    let u = [0, 1, 2].map(|k| l.kali[k] as f64 * par.smu[k]);
    let mut o = format!("Nugget Wolf {}\nUnsur,{},{}\nSMU (m),{},{},{}\nPanel (m),{},{},{}\nKomposit per panel,{}\nInformation effect,{}\n\nDomain,Panel,Median SMU per panel,Koefisien support SMU (r),Koefisien support panel (S),Rata-rata panel,Rata-rata kriging blok\n", env!("CARGO_PKG_VERSION"), petik(&par.unsur), par.satuan(), par.smu[0], par.smu[1], par.smu[2], u[0], u[1], u[2], l.maks, l.info.map_or("tidak dihitung".into(), |j| format!("spasi grade control {} x {} x {} m", j[0], j[1], j[2])));
    for d in &l.domain {
        let _ = writeln!(o, "{},{},{},{},{},{},{}", petik(&d.nama), d.panel, d.isi, d.r, d.s, d.rata_panel, d.rata_kriging);
    }
    let (bagi, sat) = if par.persen { (100.0, "t") } else { (1.0, "g") };
    let _ = writeln!(o, "\nGRADE-TONASE\nDomain,Cut-off,Ton UC,Ton LUC,Ton teori SMU,Ton kriging,Kadar UC,Kadar LUC,Kadar teori SMU,Kadar kriging,Metal UC ({sat}),Metal LUC ({sat}),Metal teori SMU ({sat}),Metal kriging ({sat})");
    let mut kurva = |n: &str, uc: &[Titik], luc: &[Titik], k: &Kurva| {
        let teori = if k.info.is_empty() { &k.smu } else { &k.info };
        for (i, c) in l.cutoff.iter().enumerate() {
            let t = [uc[i], luc[i], teori[i], k.kriging[i]];
            let _ = write!(o, "{},{c}", petik(n));
            for v in t.iter().map(|t| t.ton).chain(t.iter().map(|t| t.kadar())).chain(t.iter().map(|t| t.metal / bagi)) {
                let _ = if v.is_finite() { write!(o, ",{v}") } else { write!(o, ",") };
            }
            o.push('\n');
        }
    };
    for (d, k) in l.domain.iter().zip(&h.domain) {
        kurva(&d.nama, &d.uc, &d.luc, &k.kurva);
    }
    kurva("TOTAL", &l.uc, &l.luc, &h.total);
    o.push_str("\nPANEL\nNomor,Domain,X,Y,Z,SMU,Ton,Kadar");
    l.cutoff.iter().for_each(|c| { let _ = write!(o, ",Proporsi >= {c},Kadar >= {c}"); });
    o.push('\n');
    for (i, p) in l.panel.iter().enumerate() {
        let _ = write!(o, "{},{},{},{},{},{},{},{}", i + 1, petik(&l.domain[p.domain].nama), p.p[0], p.p[1], p.p[2], p.smu, p.ton, p.kadar);
        for t in &p.uc {
            let _ = if t.ton > 0.0 { write!(o, ",{},{}", t.ton / p.ton, t.kadar()) } else { write!(o, ",0,") };
        }
        o.push('\n');
    }
    o
}

/// Komposit dengan koordinat, bisa dibuka lagi sebagai CSV komposit.
pub fn komposit(k: &[crate::data::Komposit], unsur: &str) -> String {
    let mut o = format!("HOLE_ID,X,Y,Z,{},DOMAIN\n", petik(unsur));
    for k in k {
        let _ = writeln!(o, "{},{},{},{},{},{}", petik(&k.lubang), k.p[0], k.p[1], k.p[2], k.kadar, petik(&k.domain));
    }
    o
}

/// Hasil satu unsur untuk ekspor.
pub struct Lembar<'a> {
    pub unsur: &'a str,
    pub persen: bool,
    pub kadar: Vec<Option<f64>>,
    pub pas: Vec<&'a str>,
    /// nearest neighbour per blok; kosong bila belum dihitung
    pub nn: &'a [f32],
    pub mutu: &'a [Option<Mutu>],
    pub sim: Option<&'a HasilSim>,
    pub luc: Option<&'a HasilLuc>,
}

/// Atribut block model untuk `.mdl` dan CSV: per unsur kadar, nearest neighbour, pass dan mutu kriging, lalu domain, density dan kelas.
/// `density` = yang dipakai menghitung tonase.
pub fn atribut<'a>(b: &[Blok], t: &'a Tanda, l: &[Lembar<'a>], density: &[f64], kelas: &[Option<Kelas>]) -> Vec<Atribut<'a>> {
    let mut a = vec![];
    for l in l {
        let mut angka = |n: &str, v: Vec<f64>| a.push(Atribut::Angka(format!("{}_{n}", l.unsur), v));
        angka("est", l.kadar.iter().map(|k| k.unwrap_or(f64::NAN)).collect());
        if !l.nn.is_empty() {
            angka("nn", l.nn.iter().map(|v| *v as f64).collect());
        }
        for (j, n) in ["sim_rata", "sim_p10", "sim_p50", "sim_p90"].iter().enumerate() {
            if let Some(s) = l.sim {
                angka(n, s.blok.iter().map(|v| v[j] as f64).collect());
            }
        }
        if let Some(u) = l.luc {
            angka("luc", u.blok.iter().map(|v| *v as f64).collect());
            angka("panel", u.nomor());
        }
        if l.mutu.iter().any(|m| m.is_some()) {
            let f: [(&str, fn(&Mutu) -> f64); 6] = [("nsamp", |m| m.komposit as f64), ("nhole", |m| m.lubang as f64), ("spasi", |m| m.spasi as f64), ("kv", |m| m.kv as f64), ("sor", |m| m.sor as f64), ("ke", |m| m.ke as f64)];
            for (n, f) in f {
                angka(n, l.mutu.iter().map(|m| m.as_ref().map_or(f64::NAN, f)).collect());
            }
        }
    }
    a.push(Atribut::Angka("density".into(), density.to_vec()));
    a.push(Atribut::Teks("domain".into(), (0..b.len()).map(|i| t.blok.get(i).copied().flatten().map_or("", |d| t.nama[d as usize].as_str())).collect()));
    if let [satu] = l {
        a.push(Atribut::Teks("pass".into(), satu.pas.clone()));
    } else {
        l.iter().for_each(|l| a.push(Atribut::Teks(format!("{}_pass", l.unsur), l.pas.clone())));
    }
    if kelas.iter().any(|k| k.is_some()) {
        a.push(Atribut::Angka("klasifikasi_kode".into(), kelas.iter().map(|k| k.map_or(0.0, |k| k as u8 as f64 + 1.0)).collect()));
        a.push(Atribut::Teks("klasifikasi".into(), kelas.iter().map(|k| k.map_or("", |k| k.nama())).collect()));
    }
    a
}
/// Block model sebagai CSV; bisa dibuka lagi di aplikasi.
pub fn blok(b: &[Blok], a: &[Atribut]) -> String {
    let mut o = String::from("X,Y,Z,DX,DY,DZ");
    for a in a {
        let (Atribut::Angka(n, _) | Atribut::Teks(n, _)) = a;
        let _ = write!(o, ",{}", petik(&n.to_uppercase()));
    }
    o.push('\n');
    for (i, b) in b.iter().enumerate() {
        let _ = write!(o, "{},{},{},{},{},{}", b.p[0], b.p[1], b.p[2], b.uk[0], b.uk[1], b.uk[2]);
        for a in a {
            let _ = match a {
                Atribut::Angka(_, v) if v[i].is_finite() => write!(o, ",{}", v[i]),
                Atribut::Angka(..) => write!(o, ","),
                Atribut::Teks(_, v) => write!(o, ",{}", petik(v[i])),
            };
        }
        o.push('\n');
    }
    o
}

/// Tonase satu kelompok blok; `kelas` = `None` untuk blok yang belum bisa diklasifikasi.
#[derive(Debug, Clone, PartialEq)]
pub struct BarisTonase {
    pub domain: String,
    pub kelas: Option<Kelas>,
    pub blok: usize,
    pub volume: f64,
    pub ton: f64,
    /// per unsur: tonase blok yang punya kadar unsur itu, dan ton x kadar
    pub unsur: Vec<Titik>,
}
/// Tonase dan kadar tiap unsur per domain dan kelas, untuk blok yang kadar unsur `acuan`-nya paling sedikit `cutoff`.
/// Blok tanpa kadar unsur acuan tidak dihitung.
pub fn tonase(b: &[Blok], t: &Tanda, l: &[Lembar], density: &[f64], kelas: &[Option<Kelas>], acuan: usize, cutoff: f64) -> Vec<BarisTonase> {
    let mut o: std::collections::BTreeMap<(u16, u8), BarisTonase> = Default::default();
    for (i, b) in b.iter().enumerate() {
        let (Some(d), Some(k)) = (t.blok[i], l[acuan].kadar[i]) else { continue };
        if k < cutoff {
            continue;
        }
        let g = kelas.get(i).copied().flatten();
        let r = o.entry((d, g.map_or(9, |g| g as u8))).or_insert_with(|| BarisTonase { domain: t.nama[d as usize].clone(), kelas: g, blok: 0, volume: 0.0, ton: 0.0, unsur: vec![Titik::default(); l.len()] });
        let v = b.uk[0] * b.uk[1] * b.uk[2];
        (r.blok, r.volume, r.ton) = (r.blok + 1, r.volume + v, r.ton + v * density[i]);
        for (u, l) in r.unsur.iter_mut().zip(l) {
            if let Some(k) = l.kadar[i] {
                (u.ton, u.metal) = (u.ton + v * density[i], u.metal + v * density[i] * k);
            }
        }
    }
    o.into_values().collect()
}
/// Laporan tonase per domain dan kelas untuk satu unsur acuan, di setiap cut-off.
pub fn sumber_daya(b: &[Blok], t: &Tanda, l: &[Lembar], density: &[f64], kelas: &[Option<Kelas>], acuan: usize, cutoff: &[f64], a: &Ambang) -> String {
    let mut o = format!("Nugget Wolf {}\nBahan pertimbangan Competent Person, bukan pernyataan Mineral Resource (JORC / KCMI)\nCut-off memakai,{}\n\nKelas,Jarak paling jauh (x range),Komposit paling sedikit,Slope of regression,Lubang paling sedikit,Spasi bor paling besar (m)\n", env!("CARGO_PKG_VERSION"), petik(l[acuan].unsur));
    for (n, s) in [("Measured", a.measured), ("Indicated", a.indicated)] {
        let _ = writeln!(o, "{n},{},{},{},{},{}", s.jarak, s.komposit, s.sor, s.lubang, s.spasi);
    }
    o.push_str("Inferred,blok terisi lainnya\n\nCut-off,Domain,Kelas,Blok,Volume (m3),Ton");
    for l in l {
        let _ = write!(o, ",{} ({}),Metal {} ({})", petik(l.unsur), if l.persen { "%" } else { "g/t" }, petik(l.unsur), if l.persen { "t" } else { "g" });
    }
    o.push('\n');
    for c in cutoff {
        for r in tonase(b, t, l, density, kelas, acuan, *c) {
            let _ = write!(o, "{c},{},{},{},{},{}", petik(&r.domain), r.kelas.map_or("belum diklasifikasi", |k| k.nama()), r.blok, r.volume, r.ton);
            for (u, l) in r.unsur.iter().zip(l) {
                let _ = if u.ton > 0.0 { write!(o, ",{},{}", u.kadar(), u.metal / if l.persen { 100.0 } else { 1.0 }) } else { write!(o, ",,") };
            }
            o.push('\n');
        }
    }
    o
}

/// Validasi satu unsur dalam satu berkas: rata-rata, volume, swath tiga arah, dan validasi silang.
#[allow(clippy::too_many_arguments)]
pub fn validasi(k: &[crate::data::Komposit], b: &[Blok], t: &Tanda, h: &Hasil, par: &Par, w: &[Padat], lebar: [f64; 3], silang: Option<&[Duga]>) -> String {
    let mut o = format!("Nugget Wolf {}\nUnsur,{},{}\n\nRATA-RATA\nDomain,Kriging,Nearest neighbour,Selisih,Komposit,Volume blok,Volume wireframe,Selisih volume\n", env!("CARGO_PKG_VERSION"), petik(&par.unsur), par.satuan());
    let isi = |v: Option<f64>| v.filter(|v| v.is_finite()).map_or(String::new(), |v| v.to_string());
    for d in &h.domain {
        let no = t.nama.iter().position(|n| *n == d.nama);
        let s = crate::validasi::swath(k, &[], t, &[], par, no, 0, 1e12);
        let n: usize = s.iter().map(|s| s.n_komposit).sum();
        let kom = s.iter().map(|s| s.komposit.unwrap_or(0.0) * s.n_komposit as f64).sum::<f64>() / n as f64;
        let vw = w.iter().find(|w| w.nama == d.nama).filter(|_| par.dari_wireframe).map(|w| w.volume);
        let _ = writeln!(o, "{},{},{},{},{},{},{},{}", petik(&d.nama), d.kal[0].rata_est, d.kal[0].rata_nn, d.kal[0].bias(), isi(Some(kom)), d.volume_blok, isi(vw), isi(vw.map(|v| d.volume_blok / v - 1.0)));
    }
    o.push_str("\nSWATH\nDomain,Arah,Tengah,Kriging,Nearest neighbour,Komposit,Volume,Jumlah komposit\n");
    for (no, n) in t.nama.iter().enumerate() {
        for (s, arah) in ["Timur", "Utara", "Elevasi"].iter().enumerate() {
            for x in crate::validasi::swath(k, b, t, &h.nn, par, Some(no), s, lebar[s]) {
                let _ = writeln!(o, "{},{arah},{},{},{},{},{},{}", petik(n), x.s, isi(x.kriging), isi(x.nn), isi(x.komposit), x.volume, x.n_komposit);
            }
        }
    }
    if let Some(l) = silang {
        o.push_str("\nVALIDASI SILANG\nDomain,Komposit,Tertaksir,Rata-rata sebenarnya,Rata-rata taksiran,Selisih,RMSE,Korelasi,Kemiringan regresi,Kuadrat galat baku\n");
        for (no, n) in t.nama.iter().enumerate() {
            if let Some(r) = crate::validasi::ringkas(l.iter().filter(|d| d.domain as usize == no)) {
                let _ = writeln!(o, "{},{},{},{},{},{},{},{},{},{}", petik(n), r.n, r.tertaksir, r.rata_benar, r.rata_taksir, r.bias(), r.rmse, r.r, r.regresi, r.baku);
            }
        }
        o.push_str("\nHOLE_ID,X,Y,Z,DOMAIN,SEBENARNYA,TAKSIRAN,VARIANS_KRIGING\n");
        for d in l {
            let c = &k[d.i];
            let _ = writeln!(o, "{},{},{},{},{},{},{},{}", petik(&c.lubang), c.p[0], c.p[1], c.p[2], petik(&t.nama[d.domain as usize]), d.benar, isi(d.taksir), isi(Some(d.kv)));
        }
    }
    o
}
