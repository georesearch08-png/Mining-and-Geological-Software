//! Jejak lubang bor (desurvey) cara tangen, sama dengan `dirV`, `buildPath`, `getXYZ` (spesifikasi/02_HITUNGAN.md bagian 2).
pub type P3 = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Survei {
    pub dalam: f64,
    pub dip: f64,
    pub az: f64,
}
#[derive(Debug, Clone, Copy)]
pub struct Stasiun {
    pub dalam: f64,
    pub p: P3,
    pub arah: P3,
}

/// Tanda dip diabaikan: lubang selalu mengarah ke bawah.
pub fn arah(dip: f64, az: f64) -> P3 {
    let (d, a) = (dip.abs().to_radians(), az.to_radians());
    [d.cos() * a.sin(), d.cos() * a.cos(), -d.sin()]
}
pub fn maju(p: P3, v: P3, l: f64) -> P3 {
    [p[0] + v[0] * l, p[1] + v[1] * l, p[2] + v[2] * l]
}
/// Arah stasiun survei dipakai lurus sampai stasiun berikutnya. Tanpa survei = tegak; survei pertama yang tidak di 0 disalin ke 0.
pub fn bangun(collar: P3, mut s: Vec<Survei>) -> Vec<Stasiun> {
    s.sort_by(|a, b| a.dalam.total_cmp(&b.dalam));
    match s.first().copied() {
        None => s.push(Survei { dalam: 0.0, dip: 90.0, az: 0.0 }),
        Some(a) if a.dalam > 0.0 => s.insert(0, Survei { dalam: 0.0, ..a }),
        _ => {}
    }
    let mut j: Vec<Stasiun> = Vec::with_capacity(s.len());
    for x in s {
        let p = j.last().map_or(collar, |q| maju(q.p, q.arah, x.dalam - q.dalam));
        j.push(Stasiun { dalam: x.dalam, p, arah: arah(x.dip, x.az) });
    }
    j
}
pub fn titik(j: &[Stasiun], dalam: f64) -> P3 {
    let q = &j[j.partition_point(|s| s.dalam <= dalam).saturating_sub(1)];
    maju(q.p, q.arah, dalam - q.dalam)
}
