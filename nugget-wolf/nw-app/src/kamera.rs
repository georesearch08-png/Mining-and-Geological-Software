//! Kamera 3D, disalin dari Block Model (`bm-app/src/kamera.rs`). Posisi = koordinat lokal adegan.
use eframe::egui::{Pos2, Rect, Vec2};
use glam::{DMat4, DVec3, DVec4};

pub type P3 = [f64; 3];
const FOV: f64 = 0.7;

#[derive(Debug, Clone, PartialEq)]
pub struct Kamera {
    pub pusat: P3,
    /// arah dari pusat ke mata: azimuth (derajat, 0 = dari utara) dan kemiringan (90 = dari atas)
    pub az: f64,
    pub miring: f64,
    pub jarak: f64,
    /// ortografik: tanpa perspektif
    pub orto: bool,
}
impl Default for Kamera {
    fn default() -> Self {
        Kamera { pusat: [0.0; 3], az: 215.0, miring: 32.0, jarak: 1000.0, orto: false }
    }
}
impl Kamera {
    /// (kanan, atas, ke arah mata) di ruang yang Z-nya sudah dikali eksagerasi
    pub fn basis(&self) -> [DVec3; 3] {
        let (a, m) = (self.az.to_radians(), self.miring.to_radians());
        let mata = DVec3::new(m.cos() * a.sin(), m.cos() * a.cos(), m.sin());
        let kanan = DVec3::new(-a.cos(), a.sin(), 0.0);
        [kanan, mata.cross(kanan), mata]
    }
    pub fn proyeksi(&self, layar: Rect, zx: f64) -> DMat4 {
        let [r, u, m] = self.basis();
        let c = DVec3::new(self.pusat[0], self.pusat[1], self.pusat[2] * zx);
        let mata = c + m * self.jarak;
        let lihat = DMat4::from_cols(DVec4::new(r.x, u.x, m.x, 0.0), DVec4::new(r.y, u.y, m.y, 0.0), DVec4::new(r.z, u.z, m.z, 0.0), DVec4::new(-r.dot(mata), -u.dot(mata), -m.dot(mata), 1.0));
        let aspek = (layar.width() / layar.height()) as f64;
        let p = if self.orto {
            let h = self.jarak * (FOV / 2.0).tan();
            DMat4::orthographic_rh(-h * aspek, h * aspek, -h, h, -self.jarak * 20.0, self.jarak * 20.0)
        } else {
            DMat4::perspective_rh(FOV, aspek, self.jarak * 0.01, self.jarak * 20.0)
        };
        p * lihat * DMat4::from_scale(DVec3::new(1.0, 1.0, zx))
    }
    /// meter per piksel di pusat pandangan
    pub fn mpp(&self, layar: Rect) -> f64 {
        2.0 * self.jarak * (FOV / 2.0).tan() / layar.height() as f64
    }
    pub fn putar(&mut self, d: Vec2) {
        self.az = (self.az + d.x as f64 * 0.35).rem_euclid(360.0);
        self.miring = (self.miring + d.y as f64 * 0.35).clamp(-90.0, 90.0);
    }
    pub fn geser(&mut self, d: Vec2, layar: Rect, zx: f64) {
        let [r, u, _] = self.basis();
        let k = self.mpp(layar);
        let v = u * (d.y as f64 * k) - r * (d.x as f64 * k);
        self.pusat = [self.pusat[0] + v.x, self.pusat[1] + v.y, self.pusat[2] + v.z / zx];
    }
    /// Mendekat ke titik di bawah kursor.
    pub fn dekat(&mut self, f: f64, kursor: Option<Pos2>, layar: Rect, zx: f64) {
        let j = (self.jarak * f).clamp(1.0, 1e7);
        if let Some(p) = kursor {
            self.geser((layar.center() - p) * (1.0 - j / self.jarak) as f32, layar, zx);
        }
        self.jarak = j;
    }
    pub fn muat(&mut self, g: [f64; 6], layar: Rect, zx: f64) {
        self.pusat = [(g[0] + g[1]) / 2.0, (g[2] + g[3]) / 2.0, (g[4] + g[5]) / 2.0];
        let r = (DVec3::new(g[1] - g[0], g[3] - g[2], (g[5] - g[4]) * zx).length() / 2.0).max(5.0);
        let aspek = (layar.width() / layar.height()).min(1.0) as f64;
        self.jarak = r / (FOV / 2.0).sin() / aspek.max(0.2) * 0.85;
    }
}

