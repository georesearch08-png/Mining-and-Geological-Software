//! Membuat data contoh fiktif di `contoh/`: dua vein, lubang bor, wireframe, dan block model hasil Ordinary Kriging tiga pass.
//! Kadar berasal dari medan acak yang diketahui, jadi grade-tonase blok yang sebenarnya ikut ditulis untuk uji.
use nw_core::mesh::Mesh;
use nw_core::padat::Padat;
use nw_core::vario::{Jenis, Struktur, Variogram};
use std::fmt::Write;

struct Acak(u64);
impl Acak {
    fn u(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn n(&mut self) -> f64 {
        (-2.0 * (1.0 - self.u()).ln()).sqrt() * (std::f64::consts::TAU * self.u()).cos()
    }
}
/// Medan gaussian dengan kovarians eksponensial (jumlah gelombang acak).
struct Medan(Vec<([f64; 3], f64)>);
impl Medan {
    fn baru(a: &mut Acak, v: &Variogram, range: [f64; 3]) -> Medan {
        let s = v.sumbu();
        Medan((0..1500).map(|_| {
            let g = a.n().abs().max(1e-9);
            let k = [0, 1, 2].map(|i| a.n() / g / (range[i] / 3.0));
            ([0, 1, 2].map(|d| (0..3).map(|i| s[i][d] * k[i]).sum()), a.u() * std::f64::consts::TAU)
        }).collect())
    }
    fn di(&self, p: [f64; 3]) -> f64 {
        let s: f64 = self.0.iter().map(|(k, f)| (k[0] * p[0] + k[1] * p[1] + k[2] * p[2] + f).cos()).sum();
        s * (2.0 / self.0.len() as f64).sqrt()
    }
}

struct Vein { nama: &'static str, x0: f64, y: [f64; 2], z: [f64; 2], tebal: f64, rata: f64, s: f64, c0: f64, range: [f64; 3] }
impl Vein {
    fn tengah(&self, y: f64, z: f64) -> f64 {
        self.x0 + (z - 200.0) * 0.36 + 14.0 * (y / 95.0).sin() + 4.0 * (y / 31.0 + z / 40.0).sin()
    }
    fn lebar(&self, y: f64, z: f64) -> f64 {
        self.tebal * (1.0 + 0.35 * (y / 57.0).sin() * (z / 45.0).cos())
    }
    fn mesh(&self) -> Mesh {
        let (ny, nz) = (((self.y[1] - self.y[0]) / 20.0) as usize, ((self.z[1] - self.z[0]) / 20.0) as usize);
        let mut m = Mesh { nama: self.nama.into(), ..Default::default() };
        for sisi in [-0.5, 0.5] {
            for j in 0..=nz {
                for i in 0..=ny {
                    let (y, z) = (self.y[0] + 20.0 * i as f64, self.z[0] + 20.0 * j as f64);
                    m.v.push([self.tengah(y, z) + sisi * self.lebar(y, z), y, z]);
                }
            }
        }
        let n = ((ny + 1) * (nz + 1)) as u32;
        let id = |i: usize, j: usize| (j * (ny + 1) + i) as u32;
        for j in 0..nz {
            for i in 0..ny {
                let q = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
                m.t.extend([[q[0], q[2], q[1]], [q[0], q[3], q[2]], [q[0] + n, q[1] + n, q[2] + n], [q[0] + n, q[2] + n, q[3] + n]]);
            }
        }
        let mut tepi: Vec<u32> = (0..=ny).map(|i| id(i, 0)).collect();
        tepi.extend((1..=nz).map(|j| id(ny, j)));
        tepi.extend((0..ny).rev().map(|i| id(i, nz)));
        tepi.extend((0..nz).rev().map(|j| id(0, j)));
        for w in tepi.windows(2) {
            m.t.extend([[w[0], w[1], w[1] + n], [w[0], w[1] + n, w[0] + n]]);
        }
        m
    }
}

fn pecahkan(mut a: Vec<Vec<f64>>) -> Vec<f64> {
    let n = a.len();
    for i in 0..n {
        let p = (i..n).max_by(|&x, &y| a[x][i].abs().total_cmp(&a[y][i].abs())).unwrap();
        a.swap(i, p);
        for r in i + 1..n {
            let f = a[r][i] / a[i][i];
            for c in i..=n {
                let t = a[i][c];
                a[r][c] -= f * t;
            }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        x[i] = (a[i][n] - (i + 1..n).map(|c| a[i][c] * x[c]).sum::<f64>()) / a[i][i];
    }
    x
}

fn main() {
    let mut a = Acak(20261229);
    let vein = [
        Vein { nama: "VN_01", x0: 1200.0, y: [1000.0, 1600.0], z: [40.0, 200.0], tebal: 11.0, rata: 2.1, s: 0.85, c0: 0.35, range: [130.0, 75.0, 14.0] },
        Vein { nama: "VN_02", x0: 1262.0, y: [1120.0, 1480.0], z: [60.0, 200.0], tebal: 9.0, rata: 1.3, s: 0.75, c0: 0.30, range: [100.0, 60.0, 12.0] },
    ];
    let bidang = Variogram { dip_dir: 270.0, dip: 70.0, pitch: 5.0, ..Default::default() };
    let medan: Vec<Medan> = vein.iter().map(|v| Medan::baru(&mut a, &bidang, v.range)).collect();
    let mesh: Vec<Mesh> = vein.iter().map(Vein::mesh).collect();
    let padat: Vec<Padat> = mesh.iter().map(Padat::baru).collect();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../contoh");
    for m in &mesh {
        let mut o = String::from("# data fiktif\n");
        m.v.iter().for_each(|p| { let _ = writeln!(o, "v {:.3} {:.3} {:.3}", p[0], p[1], p[2]); });
        m.t.iter().for_each(|t| { let _ = writeln!(o, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1); });
        std::fs::write(dir.join(format!("{}.obj", m.nama)), o).unwrap();
    }

    // komposit 1 m, lubang miring 60 derajat ke timur; pola 40 x 40 m, dirapatkan 20 m di bagian tengah
    let mut csv = String::from("HOLE_ID,X,Y,Z,AU,DOMAIN\n");
    let mut data: Vec<Vec<([f64; 3], f64)>> = vec![vec![]; 2];
    let mut no = 0;
    let mut baris = vec![];
    let mut y = 1010.0;
    while y < 1600.0 {
        baris.push(y);
        y += if (1200.0..1360.0).contains(&y) { 20.0 } else { 40.0 };
    }
    for (iy, &y0) in baris.iter().enumerate() {
        for ix in 0..5 {
            no += 1;
            let (x0, y0) = (1040.0 + 40.0 * ix as f64 + 20.0 * (iy % 2) as f64 + 4.0 * a.n(), y0 + 2.0 * a.n());
            for m in 0..240 {
                let l = m as f64 + 0.5;
                let p = [x0 + 0.5 * l, y0, 205.0 - 0.866 * l];
                if let Some(d) = padat.iter().position(|w| w.memuat(p)) {
                    let v = &vein[d];
                    let g = v.c0.sqrt() * a.n() + (1.0 - v.c0).sqrt() * medan[d].di(p);
                    let z = v.rata * (v.s * g - 0.5 * v.s * v.s).exp();
                    data[d].push((p, (z * 1000.0).round() / 1000.0));
                    let _ = writeln!(csv, "NW{no:03},{:.3},{:.3},{:.3},{:.3},{}", p[0], p[1], p[2], z, v.nama);
                } else if (0..6).any(|k| padat.iter().any(|w| w.memuat([p[0] + k as f64 - 3.0, p[1], p[2]]))) {
                    let z = 0.06 * (0.6 * a.n()).exp();
                    let s = if z < 0.05 { "<0.05".to_string() } else { format!("{z:.3}") };
                    let _ = writeln!(csv, "NW{no:03},{:.3},{:.3},{:.3},{s},", p[0], p[1], p[2]);
                }
            }
        }
    }
    std::fs::write(dir.join("komposit.csv"), csv).unwrap();

    let uk = [5.0, 10.0, 5.0];
    let mut csv = String::from("X,Y,Z,DX,DY,DZ,AU_OK,PASS,DOMAIN\n");
    let mut benar = String::from("DOMAIN,AU\n");
    let mut par = String::new();
    for (d, v) in vein.iter().enumerate() {
        // variogram kadar mentah dari medan lognormal: nugget dan sill setara
        let c1 = ((v.s * v.s * (1.0 - v.c0)).exp() - 1.0) / ((v.s * v.s).exp() - 1.0);
        let bulat = |x: f64| (x * 100.0).round() / 100.0;
        let vg = Variogram { nugget: bulat(1.0 - c1), struktur: vec![Struktur { jenis: Jenis::Exponential, sill: bulat(c1), range: v.range.map(|r| (r * 0.93).round()) }], ..bidang.clone() };
        let _ = writeln!(par, "{}: {vg:?}", v.nama);
        let (s, sb) = (vg.sumbu(), data[d].len());
        println!("{}: {sb} komposit, f = {:.3}", v.nama, vg.faktor_f(uk));
        let mut n = 0;
        for iz in 0..34 { for iy in 0..62 { for ix in 0..60 {
            let p = [1050.0 + 5.0 * (ix as f64 + 0.5), 990.0 + 10.0 * (iy as f64 + 0.5), 35.0 + 5.0 * (iz as f64 + 0.5)];
            if !padat[d].memuat(p) { continue }
            let titik: Vec<[f64; 3]> = (0..48).map(|k| [(k % 4) as f64, (k / 4 % 4) as f64, (k / 16) as f64]).map(|q| [p[0] + (q[0] - 1.5) * uk[0] / 4.0, p[1] + (q[1] - 1.5) * uk[1] / 4.0, p[2] + (q[2] - 1.0) * uk[2] / 3.0]).collect();
            let z = titik.iter().map(|q| v.rata * (v.s * (1.0 - v.c0).sqrt() * medan[d].di(*q) - 0.5 * v.s * v.s * (1.0 - v.c0)).exp()).sum::<f64>() / 48.0;
            let _ = writeln!(benar, "{},{z:.4}", v.nama);
            let mut j: Vec<(f64, usize)> = data[d].iter().enumerate().map(|(i, c)| {
                let h = [0, 1, 2].map(|k| c.0[k] - p[k]);
                ((0..3).map(|k| ((s[k][0] * h[0] + s[k][1] * h[1] + s[k][2] * h[2]) / vg.struktur[0].range[k]).powi(2)).sum::<f64>().sqrt(), i)
            }).collect();
            j.sort_by(|a, b| a.0.total_cmp(&b.0));
            // pass 2 dan 3 sengaja memakai banyak komposit supaya kalibrasinya terlihat
            let pilih = [(0.3, 4, 6), (0.7, 4, 24), (3.0, 2, 24)].iter().enumerate().find_map(|(k, &(r, min, maks))| {
                let l: Vec<usize> = j.iter().take_while(|x| x.0 <= r).take(maks).map(|x| x.1).collect();
                (l.len() >= min).then_some((k + 1, l))
            });
            let _ = write!(csv, "{},{},{},5,10,5,", p[0], p[1], p[2]);
            if let Some((pas, l)) = pilih {
                let m = l.len();
                let selisih = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
                let mut k = vec![vec![1.0; m + 2]; m + 1];
                for r in 0..m {
                    for c in 0..m {
                        k[r][c] = if r == c { vg.sill() } else { vg.kovarians(selisih(data[d][l[r]].0, data[d][l[c]].0), &s) };
                    }
                    k[r][m + 1] = titik.iter().map(|q| vg.kovarians(selisih(data[d][l[r]].0, *q), &s)).sum::<f64>() / 48.0;
                }
                k[m][m] = 0.0;
                let w = pecahkan(k);
                let e: f64 = (0..m).map(|r| w[r] * data[d][l[r]].1).sum();
                let _ = writeln!(csv, "{e:.4},{pas},{}", v.nama);
            } else {
                let _ = writeln!(csv, "-99,,{}", v.nama);
            }
            n += 1;
        }}}
        println!("{}: {n} blok", v.nama);
    }
    std::fs::write(dir.join("block_model.csv"), csv).unwrap();
    std::fs::write(dir.join("kadar_blok_sebenarnya.csv"), benar).unwrap();
    print!("{par}");
}
