//! Halaman ke PDF (vektor, huruf bisa dicari) dan PNG. Halamannya digambar dengan egui di luar layar dan selalu bermode terang,
//! jadi grafik di layar dan di laporan memakai kode yang sama.
use crate::tema;
use eframe::egui::{self, Color32, FontFamily, Mesh, Pos2, Rect, Shape, Vec2, epaint, pos2, vec2};
use epaint::{ClippedShape, ColorMode, Primitive, StrokeKind, TextureId, textures::TexturesDelta};
use skrifa::{FontRef, MetadataProvider, instance::{LocationRef, Size}};
use std::collections::BTreeMap;
use std::fmt::Write;

/// A4 mendatar, dalam poin (1/72 inci).
pub const A4: Vec2 = vec2(842.0, 595.0);
/// Meter per poin di skala 1:1.
pub const METER_PER_POIN: f64 = 0.0254 / 72.0;

/// Menjalankan `f` dengan mode terang, lalu mengembalikan mode semula.
pub fn dengan_terang<R>(f: impl FnOnce() -> R) -> R {
    let lama = tema::terang();
    tema::setel_terang(true);
    let r = f();
    tema::setel_terang(lama);
    r
}
/// Satu halaman digambar di luar layar.
fn lukis(ukuran: Vec2, ppp: f32, f: &mut dyn FnMut(&mut egui::Ui)) -> (egui::Context, Vec<ClippedShape>, TexturesDelta) {
    let ctx = egui::Context::default();
    tema::pasang(&ctx);
    let mut tekstur = TexturesDelta::default();
    let mut bentuk = vec![];
    // tiga kali: huruf dan lebar kolom tabel baru pasti sesudah putaran pertama
    for i in 0..3 {
        let mut m = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, ukuran)), time: Some(i as f64), ..Default::default() };
        m.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        let mut o = ctx.run_ui(m, |ui| {
            ui.painter().rect_filled(ui.ctx().content_rect(), 0.0, Color32::WHITE);
            f(ui);
        });
        tekstur.append(std::mem::take(&mut o.textures_delta));
        bentuk = std::mem::take(&mut o.shapes);
    }
    (ctx, bentuk, tekstur)
}

// ------------------------------------------------------------ PNG

/// Satu halaman menjadi PNG, `ppp` piksel per poin.
pub fn png(ukuran: Vec2, ppp: f32, mut f: impl FnMut(&mut egui::Ui)) -> Vec<u8> {
    dengan_terang(|| {
        let (ctx, bentuk, mut tekstur) = lukis(ukuran, ppp, &mut f);
        let mut atlas = egui::ColorImage::default();
        for d in tekstur.set.remove(&TextureId::default()).into_iter().flatten() {
            let egui::ImageData::Color(g) = &d.image;
            match d.pos {
                None => atlas = (**g).clone(),
                Some([x, y]) => {
                    let [w, h] = g.resolution();
                    let lebar = atlas.width();
                    (0..h).for_each(|b| atlas.pixels_mut()[(y + b) * lebar + x..][..w].copy_from_slice(&g.pixels()[b * w..][..w]));
                }
            }
        }
        tekstur.clear();
        let (w, h) = ((ukuran.x * ppp).round() as usize, (ukuran.y * ppp).round() as usize);
        let mut o = vec![[255.0f32; 3]; w * h];
        for p in ctx.tessellate(bentuk, ppp) {
            if let Primitive::Mesh(m) = p.primitive {
                isi_segitiga(&mut o, w, h, &m, p.clip_rect, ppp, &atlas);
            }
        }
        tulis_png(w, h, &o.iter().flat_map(|p| p.map(|v| v.round() as u8)).collect::<Vec<_>>())
    })
}
fn isi_segitiga(o: &mut [[f32; 3]], w: usize, h: usize, m: &Mesh, klip: Rect, ppp: f32, atlas: &egui::ColorImage) {
    let (k0, k1) = (klip.min * ppp, klip.max * ppp);
    let batas = |a: f32, z: f32, b0: f32, b1: f32, n: usize| ((a.max(b0) - 0.5).ceil().max(0.0) as usize, ((z.min(b1) - 0.5).ceil().max(0.0) as usize).min(n));
    let [aw, ah] = atlas.resolution();
    let texel = |x: isize, y: isize| atlas.pixels()[y.clamp(0, ah as isize - 1) as usize * aw + x.clamp(0, aw as isize - 1) as usize].to_array().map(f32::from);
    for t in m.indices.chunks_exact(3) {
        let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
        let p = v.map(|v| v.pos * ppp);
        let luas = (p[1] - p[0]).x * (p[2] - p[0]).y - (p[1] - p[0]).y * (p[2] - p[0]).x;
        if luas.abs() < 1e-9 {
            continue;
        }
        let r = |f: fn(f32, f32) -> f32, g: fn(&Pos2) -> f32| f(f(g(&p[0]), g(&p[1])), g(&p[2]));
        let (x0, x1) = batas(r(f32::min, |p| p.x), r(f32::max, |p| p.x), k0.x, k1.x, w);
        let (y0, y1) = batas(r(f32::min, |p| p.y), r(f32::max, |p| p.y), k0.y, k1.y, h);
        // tepi yang dipakai bersama dua segitiga hanya mengisi satu piksel sekali
        let tepi = |a: Pos2, b: Pos2, q: Pos2| ((b - a).x * (q - a).y - (b - a).y * (q - a).x) * luas.signum();
        let milik = |a: Pos2, b: Pos2| { let d = (b - a) * luas.signum(); d.y < 0.0 || (d.y == 0.0 && d.x > 0.0) };
        let sisi = [(p[1], p[2]), (p[2], p[0]), (p[0], p[1])];
        let warna = v.map(|v| v.color.to_array().map(f32::from));
        for y in y0..y1 {
            for x in x0..x1 {
                let q = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let e = sisi.map(|(a, b)| tepi(a, b, q));
                if (0..3).any(|i| e[i] < 0.0 || (e[i] == 0.0 && !milik(sisi[i].0, sisi[i].1))) {
                    continue;
                }
                let b = e.map(|e| e / luas.abs());
                let u = (0..3).map(|i| v[i].uv.x * b[i]).sum::<f32>() * aw as f32 - 0.5;
                let s = (0..3).map(|i| v[i].uv.y * b[i]).sum::<f32>() * ah as f32 - 0.5;
                let (ux, sy) = (u - u.floor(), s - s.floor());
                let g = [(0, 0, (1.0 - ux) * (1.0 - sy)), (1, 0, ux * (1.0 - sy)), (0, 1, (1.0 - ux) * sy), (1, 1, ux * sy)].map(|(i, j, b)| (texel(u.floor() as isize + i, s.floor() as isize + j), b));
                let c = [0, 1, 2, 3].map(|k| (0..3).map(|i| warna[i][k] * b[i]).sum::<f32>() * g.iter().map(|(t, b)| t[k] * b).sum::<f32>() / 255.0);
                let o = &mut o[y * w + x];
                (0..3).for_each(|k| o[k] = (c[k] + o[k] * (1.0 - c[3] / 255.0)).min(255.0));
            }
        }
    }
}
pub fn tulis_png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    let mut o = vec![];
    let mut e = png::Encoder::new(&mut o, w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let mut t = e.write_header().expect("ukuran gambar sah");
    t.write_image_data(rgb).expect("isi sesuai ukuran");
    t.finish().expect("menulis ke memori");
    o
}

// ------------------------------------------------------------ PDF

/// Huruf yang dipakai, berurutan: utama tiap keluarga, lalu cadangannya.
const HURUF: [&str; 5] = ["PlexSans", "PlexSansTebal", "PlexMono", "Simbol", "Ubuntu-Light"];
/// Isi berkas huruf ke-`i`; yang terakhir huruf bawaan egui, dipakai layar untuk tanda seperti ≥.
fn huruf(i: usize) -> &'static [u8] {
    tema::HURUF.get(i).copied().unwrap_or(epaint_default_fonts::UBUNTU_LIGHT)
}
fn nomor_huruf(k: &FontFamily) -> usize {
    match k {
        FontFamily::Monospace => 2,
        FontFamily::Name(_) => 1,
        FontFamily::Proportional => 0,
    }
}
/// Glyph yang terpakai tiap huruf: nomor glyph -> karakter.
type Terpakai = [BTreeMap<u16, char>; 5];

pub struct Pdf {
    halaman: Vec<String>,
    pakai: Terpakai,
}
impl Pdf {
    pub fn baru() -> Pdf {
        Pdf { halaman: vec![], pakai: Default::default() }
    }
    /// Menambah satu halaman A4 mendatar.
    pub fn tambah(&mut self, mut f: impl FnMut(&mut egui::Ui)) {
        dengan_terang(|| {
            let (_ctx, bentuk, mut tekstur) = lukis(A4, 1.0, &mut f);
            tekstur.clear();
            let mut s = format!("1 0 0 -1 0 {} cm\n1 J 1 j\n", A4.y);
            let mut klip = None;
            for b in bentuk {
                if klip != Some(b.clip_rect) {
                    if klip.is_some() {
                        s.push_str("Q\n");
                    }
                    let k = b.clip_rect.intersect(Rect::from_min_size(Pos2::ZERO, A4));
                    let _ = writeln!(s, "q {} {} {} {} re W n", d(k.min.x), d(k.min.y), d(k.width().max(0.0)), d(k.height().max(0.0)));
                    klip = Some(b.clip_rect);
                }
                bentuk_pdf(&mut s, &b.shape, &mut self.pakai);
            }
            if klip.is_some() {
                s.push_str("Q\n");
            }
            self.halaman.push(s);
        })
    }
    pub fn tulis(self, judul: &str) -> Vec<u8> {
        let mut o: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut letak = vec![];
        // 1 katalog, 2 daftar halaman, 3 keterangan, lalu 5 objek per huruf, lalu 2 per halaman
        let awal_h = 4 + 5 * HURUF.len();
        let mut objek = |o: &mut Vec<u8>, isi: &[u8]| {
            letak.push(o.len());
            o.extend(format!("{} 0 obj\n", letak.len()).bytes());
            o.extend(isi);
            o.extend(b"\nendobj\n");
        };
        let aliran = |kamus: &str, isi: &[u8]| {
            let z = miniz_oxide::deflate::compress_to_vec_zlib(isi, 6);
            let mut v = format!("<<{kamus}/Filter/FlateDecode/Length {}>>stream\n", z.len()).into_bytes();
            v.extend(z);
            v.extend(b"\nendstream");
            v
        };
        objek(&mut o, b"<</Type/Catalog/Pages 2 0 R>>");
        let anak: String = (0..self.halaman.len()).map(|i| format!("{} 0 R ", awal_h + 2 * i)).collect();
        objek(&mut o, format!("<</Type/Pages/Count {}/Kids[{anak}]>>", self.halaman.len()).as_bytes());
        let hex: String = judul.encode_utf16().map(|c| format!("{c:04X}")).collect();
        objek(&mut o, format!("<</Title<FEFF{hex}>/Producer(Nugget Wolf {})>>", env!("CARGO_PKG_VERSION")).as_bytes());
        for (i, n) in HURUF.iter().enumerate() {
            let f = FontRef::new(huruf(i)).expect("huruf bawaan sah");
            let m = f.metrics(Size::unscaled(), LocationRef::default());
            let k = 1000.0 / m.units_per_em as f32;
            let g = f.glyph_metrics(Size::unscaled(), LocationRef::default());
            let lebar: String = self.pakai[i].keys().map(|n| format!("{n}[{}]", d(g.advance_width((*n as u32).into()).unwrap_or(0.0) * k))).collect();
            let b = m.bounds.unwrap_or_default();
            let a = 4 + 5 * i;
            objek(&mut o, format!("<</Type/Font/Subtype/Type0/BaseFont/{n}/Encoding/Identity-H/DescendantFonts[{} 0 R]/ToUnicode {} 0 R>>", a + 1, a + 4).as_bytes());
            objek(&mut o, format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/{n}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/CIDToGIDMap/Identity/FontDescriptor {} 0 R/W[{lebar}]>>", a + 2).as_bytes());
            objek(&mut o, format!("<</Type/FontDescriptor/FontName/{n}/Flags 4/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight 700/StemV 80/FontFile2 {} 0 R>>", d(b.x_min * k), d(b.y_min * k), d(b.x_max * k), d(b.y_max * k), d(m.ascent * k), d(m.descent * k), a + 3).as_bytes());
            objek(&mut o, &aliran(&format!("/Length1 {}", huruf(i).len()), huruf(i)));
            let mut peta = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Peta def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
            for c in self.pakai[i].iter().collect::<Vec<_>>().chunks(100) {
                let _ = writeln!(peta, "{} beginbfchar", c.len());
                for (g, c) in c {
                    let _ = writeln!(peta, "<{g:04X}> <{}>", c.encode_utf16(&mut [0; 2]).iter().map(|u| format!("{u:04X}")).collect::<String>());
                }
                peta.push_str("endbfchar\n");
            }
            peta.push_str("endcmap end end");
            objek(&mut o, &aliran("", peta.as_bytes()));
        }
        let sumber: String = (0..HURUF.len()).map(|i| format!("/F{i} {} 0 R", 4 + 5 * i)).collect();
        for (i, s) in self.halaman.iter().enumerate() {
            objek(&mut o, format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<</Font<<{sumber}>>>>/Contents {} 0 R>>", A4.x, A4.y, awal_h + 2 * i + 1).as_bytes());
            objek(&mut o, &aliran("", s.as_bytes()));
        }
        let x = o.len();
        o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", letak.len() + 1).bytes());
        letak.iter().for_each(|l| o.extend(format!("{l:010} 00000 n \n").bytes()));
        o.extend(format!("trailer\n<</Size {}/Root 1 0 R/Info 3 0 R>>\nstartxref\n{x}\n%%EOF\n", letak.len() + 1).bytes());
        o
    }
}
/// Angka PDF: paling banyak dua desimal, tanpa nol di belakang.
fn d(v: f32) -> String {
    let t = format!("{v:.2}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.into() }
}
/// Warna di atas kertas putih; PDF tidak memakai transparansi.
fn rgb(c: Color32) -> String {
    let [r, g, b, a] = c.to_array();
    [r, g, b].map(|v| d((v as f32 + 255.0 - a as f32) / 255.0)).join(" ")
}
fn jalur(s: &mut String, p: &[Pos2], tutup: bool) {
    for (i, q) in p.iter().enumerate() {
        let _ = write!(s, "{} {} {} ", d(q.x), d(q.y), if i == 0 { "m" } else { "l" });
    }
    if tutup {
        s.push_str("h ");
    }
}
fn goresan(s: &mut String, w: f32, c: Color32) -> bool {
    let ada = w > 0.0 && c.a() > 0;
    if ada {
        let _ = write!(s, "{} w {} RG ", d(w), rgb(c));
    }
    ada
}
fn bentuk_pdf(s: &mut String, b: &Shape, pakai: &mut Terpakai) {
    match b {
        Shape::Vec(l) => l.iter().for_each(|b| bentuk_pdf(s, b, pakai)),
        Shape::LineSegment { points, stroke } => {
            if goresan(s, stroke.width, stroke.color) {
                jalur(s, points, false);
                s.push_str("S\n");
            }
        }
        Shape::Path(p) => {
            if p.fill.a() > 0 {
                let _ = write!(s, "{} rg ", rgb(p.fill));
                jalur(s, &p.points, true);
                s.push_str("f\n");
            }
            if let ColorMode::Solid(c) = p.stroke.color {
                if goresan(s, p.stroke.width, c) {
                    jalur(s, &p.points, p.closed);
                    s.push_str("S\n");
                }
            }
        }
        Shape::Rect(r) => {
            let k = |s: &mut String, r: Rect, a: &str| { let _ = writeln!(s, "{} {} {} {} re {a}", d(r.min.x), d(r.min.y), d(r.width()), d(r.height())); };
            if r.fill.a() > 0 {
                let _ = write!(s, "{} rg ", rgb(r.fill));
                k(s, r.rect, "f");
            }
            if goresan(s, r.stroke.width, r.stroke.color) {
                k(s, if r.stroke_kind == StrokeKind::Inside { r.rect.shrink(r.stroke.width / 2.0) } else { r.rect }, "S");
            }
        }
        Shape::Circle(c) => {
            // empat busur Bezier
            let (r, k) = (c.radius, c.radius * 0.5523);
            let mut l = format!("{} {} m ", d(c.center.x + r), d(c.center.y));
            for (a, b, e) in [([r, k], [k, r], [0.0, r]), ([-k, r], [-r, k], [-r, 0.0]), ([-r, -k], [-k, -r], [0.0, -r]), ([k, -r], [r, -k], [r, 0.0])] {
                for q in [a, b, e] {
                    let _ = write!(l, "{} {} ", d(c.center.x + q[0]), d(c.center.y + q[1]));
                }
                l.push_str("c ");
            }
            if c.fill.a() > 0 {
                let _ = writeln!(s, "{} rg {l}f", rgb(c.fill));
            }
            if goresan(s, c.stroke.width, c.stroke.color) {
                let _ = writeln!(s, "{l}h S");
            }
        }
        Shape::Mesh(m) if m.texture_id == TextureId::default() => {
            // segitiga berurutan dengan titik pertama yang sama = satu poligon cembung; garis tipis sewarna menutup celah antar poligon
            let mut i = 0;
            while i < m.indices.len() {
                let t = &m.indices[i..];
                let mut p = vec![t[0], t[1], t[2]];
                while t.get(3 * (p.len() - 2)) == Some(&t[0]) && t.get(3 * (p.len() - 2) + 1) == p.last() {
                    p.push(t[3 * (p.len() - 2) + 2]);
                }
                i += 3 * (p.len() - 2);
                let c = rgb(m.vertices[p[0] as usize].color);
                let _ = write!(s, "{c} rg {c} RG 0.15 w ");
                jalur(s, &p.iter().map(|i| m.vertices[*i as usize].pos).collect::<Vec<_>>(), true);
                s.push_str("B\n");
            }
        }
        Shape::Text(t) => teks_pdf(s, t, pakai),
        _ => {}
    }
}
fn teks_pdf(s: &mut String, t: &epaint::TextShape, pakai: &mut Terpakai) {
    let job = &t.galley.job;
    // letak karakter di teks asal, untuk menemukan bagian (huruf, ukuran, warna) tiap glyph
    let mut sisa = job.text.char_indices().peekable();
    let (sn, cs) = t.angle.sin_cos();
    for b in &t.galley.rows {
        for g in &b.row.glyphs {
            while sisa.peek().is_some_and(|c| c.1 != g.chr) && job.text[sisa.peek().unwrap().0..].contains(g.chr) {
                sisa.next();
            }
            let i = sisa.next().map_or(job.text.len().saturating_sub(1), |c| c.0);
            if g.chr.is_whitespace() {
                continue;
            }
            let Some(bagian) = job.sections.iter().find(|s| s.byte_range.start.0 <= i && i < s.byte_range.end.0).or(job.sections.last()) else { continue };
            let utama = nomor_huruf(&bagian.format.font_id.family);
            let Some((h, no)) = [utama, 3, 4].into_iter().find_map(|h| Some((h, FontRef::new(huruf(h)).ok()?.charmap().map(g.chr)?.to_u32() as u16))) else { continue };
            pakai[h].insert(no, g.chr);
            let warna = t.override_text_color.unwrap_or(if bagian.format.color == Color32::PLACEHOLDER { t.fallback_color } else { bagian.format.color });
            let q = b.pos.to_vec2() + g.pos.to_vec2();
            let p = t.pos + vec2(q.x * cs - q.y * sn, q.x * sn + q.y * cs);
            let _ = writeln!(s, "BT {} rg /F{h} {} Tf {cs:.4} {sn:.4} {sn:.4} {:.4} {} {} Tm <{no:04X}> Tj ET", rgb(warna), d(bagian.format.font_id.size), -cs, d(p.x), d(p.y));
        }
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    fn isi(ui: &mut egui::Ui) {
        let p = ui.painter();
        p.rect_filled(Rect::from_min_size(pos2(100.0, 100.0), vec2(50.0, 40.0)), 0.0, Color32::from_rgb(200, 30, 10));
        p.text(pos2(20.0, 20.0), egui::Align2::LEFT_TOP, "Tebal ≥ 5 m", egui::FontId::proportional(12.0), Color32::BLACK);
    }
    #[test]
    fn png_berisi_kotak_dan_huruf() {
        tema::setel_terang(false);
        let g = png(vec2(200.0, 160.0), 2.0, isi);
        assert!(!tema::terang(), "mode layar kembali seperti semula");
        let mut r = png::Decoder::new(std::io::Cursor::new(g)).read_info().unwrap();
        let mut b = vec![0; r.output_buffer_size().unwrap()];
        let i = r.next_frame(&mut b).unwrap();
        assert_eq!((i.width, i.height), (400, 320));
        let di = |x: usize, y: usize| &b[(y * 400 + x) * 3..][..3];
        assert_eq!((di(250, 240), di(4, 300)), (&[200, 30, 10][..], &[255, 255, 255][..]));
        let gelap = (40..64).flat_map(|y| (40..180).map(move |x| (x, y))).filter(|(x, y)| di(*x, *y)[0] < 100).count();
        assert!(gelap > 200, "huruf tergambar: {gelap} piksel");
    }
    #[test]
    fn pdf_sah() {
        let mut f = Pdf::baru();
        f.tambah(isi);
        f.tambah(isi);
        let (s, o) = (f.halaman[0].clone(), f.tulis("Uji"));
        assert!(s.contains("0.78 0.12 0.04 rg 100 100 50 40 re f"), "{s}");
        // delapan huruf bukan spasi: "Tebal≥5m"
        assert_eq!(s.matches("Tj").count(), 8);
        let t = String::from_utf8_lossy(&o);
        assert!(t.starts_with("%PDF-1.7") && t.ends_with("%%EOF\n") && t.contains("/Count 2"));
        // tiap letak di tabel xref menunjuk awal objeknya
        let x: usize = t.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        for (i, l) in String::from_utf8_lossy(&o[x..]).lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
            let a: usize = l[..10].parse().unwrap();
            assert!(o[a..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
        }
    }
}
