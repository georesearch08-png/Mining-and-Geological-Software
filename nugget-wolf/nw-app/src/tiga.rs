//! Renderer wgpu di dalam panel egui: kotak blok (instansi), garis tebal, dan segitiga. Diringkas dari Block Model (`render3d.rs`).
use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use glam::Mat4;
use std::sync::Arc;

/// eframe di browser tidak memakai antialias
pub const MSAA: u32 = if cfg!(target_arch = "wasm32") { 1 } else { 4 };
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

const SHADER: &str = r#"
// op: x = opasitas; y = 1: garis tepi blok digambar; zw = ukuran layar (poin)
struct U { mvp: mat4x4<f32>, sumbu: mat3x3<f32>, cahaya: vec4<f32>, op: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct V { @invariant @builtin(position) p: vec4<f32>, @location(0) c: vec4<f32>, @location(1) uv: vec2<f32> };
// satu kotak per instansi: pusat, ukuran, warna. kolom `sumbu` = arah sumbu x, y, z model (block model terotasi atau miring)
@vertex fn vs_kotak(@builtin(vertex_index) i: u32, @location(0) pos: vec3<f32>, @location(1) uk: vec3<f32>, @location(2) col: vec4<f32>) -> V {
  let sisi = i / 6u;
  var sudut = array<vec2<f32>, 6>(vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(0.5, 0.5), vec2(-0.5, -0.5), vec2(0.5, 0.5), vec2(-0.5, 0.5));
  let q = sudut[i % 6u];
  let t = select(-0.5, 0.5, sisi % 2u == 1u);
  var k: vec3<f32>;
  var n: vec3<f32>;
  switch sisi / 2u {
    case 0u: { k = vec3(t, q.x, q.y); n = vec3(1.0, 0.0, 0.0); }
    case 1u: { k = vec3(q.x, t, q.y); n = vec3(0.0, 1.0, 0.0); }
    default: { k = vec3(q.x, q.y, t); n = vec3(0.0, 0.0, 1.0); }
  }
  let w = u.sumbu * (k * uk);
  let nw = u.sumbu * n;
  var o: V;
  o.p = u.mvp * vec4<f32>(pos + w, 1.0);
  // cahaya.w = 0: warna rata (penampang 2D, supaya warnanya sama dengan legenda)
  let l = mix(1.0, 0.62 + 0.38 * abs(dot(nw, normalize(u.cahaya.xyz))), u.cahaya.w);
  o.c = vec4<f32>(col.rgb * l, 1.0);
  o.uv = q;
  return o;
}
// permukaan berlapis: opasitasnya dari `u`, warnanya sudah memuat bayangan
@vertex fn vs_muka(@location(0) pos: vec3<f32>, @location(1) col: vec4<f32>) -> V {
  var o: V;
  o.p = u.mvp * vec4<f32>(pos, 1.0);
  o.c = vec4<f32>(col.rgb, u.op.x);
  return o;
}
// ruas garis setebal `tebal` poin, menghadap layar, sedikit di depan permukaan yang ditempelinya. Ruas sepanjang nol = titik persegi
@vertex fn vs_garis(@builtin(vertex_index) i: u32, @location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) col: vec4<f32>, @location(3) tebal: f32) -> V {
  var p = u.mvp * vec4<f32>(a, 1.0);
  var q = u.mvp * vec4<f32>(b, 1.0);
  let e = 0.0001;
  var o: V;
  o.c = col;
  if p.w < e && q.w < e {
    o.p = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    return o;
  }
  if p.w < e { p = mix(p, q, (e - p.w) / (q.w - p.w)); } else if q.w < e { q = mix(q, p, (e - q.w) / (p.w - q.w)); }
  let s = u.op.zw * 0.5;
  var d = (q.xy / q.w - p.xy / p.w) * s;
  let l = length(d);
  let nol = l < 0.001;
  d = select(d / max(l, 0.001), vec2(1.0, 0.0), nol);
  var sudut = array<vec2<f32>, 6>(vec2(0.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(0.0, -1.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
  let k = sudut[i];
  o.p = select(p, q, k.x > 0.5);
  let geser = vec2(-d.y, d.x) * k.y + d * (k.x * 2.0 - 1.0) * select(0.35, 1.0, nol);
  o.p.x += geser.x * tebal * 0.5 / s.x * o.p.w;
  o.p.y += geser.y * tebal * 0.5 / s.y * o.p.w;
  o.p.z = o.p.z - 0.0005 * o.p.w;
  return o;
}
@fragment fn fs(i: V) -> @location(0) vec4<f32> {
  // tepi blok sedikit lebih gelap, setebal satu piksel; memudar bila bloknya hanya beberapa piksel
  let w = max(fwidth(i.uv), vec2(1e-6));
  let e = (vec2(0.5) - abs(i.uv)) / w;
  let t = u.op.y * (1.0 - smoothstep(0.4, 1.3, min(e.x, e.y))) * (1.0 - smoothstep(0.08, 0.3, max(w.x, w.y)));
  return vec4<f32>(i.c.rgb * (1.0 - 0.3 * t) * i.c.a, i.c.a);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Kotak {
    pub pos: [f32; 3],
    pub ukuran: [f32; 3],
    pub warna: [u8; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Titik {
    pub pos: [f32; 3],
    pub warna: [u8; 4],
}
/// Satu ruas garis; `a == b` = titik persegi.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Ruas {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub warna: [u8; 4],
    pub tebal: f32,
}
/// Isi adegan, diunggah ke kartu grafis hanya bila `versi` berubah.
#[derive(Default)]
pub struct Adegan {
    /// garis tepi blok
    pub tepi: bool,
    pub versi: u64,
    pub kotak: Vec<Kotak>,
    pub ruas: Vec<Ruas>,
    pub segitiga: Vec<Titik>,
    /// arah sumbu block model; `None` = tidak terotasi
    pub putar: Option<[[f64; 3]; 3]>,
}

struct Gpu {
    kotak: wgpu::RenderPipeline,
    garis: wgpu::RenderPipeline,
    muka_padat: wgpu::RenderPipeline,
    muka: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    versi: u64,
    isi: [Vec<(wgpu::Buffer, u32)>; 3],
}

pub fn pasang(rs: &egui_wgpu::RenderState) {
    let dev = &rs.device;
    let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("nw"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
    let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }],
    });
    let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
    let atr_k = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4];
    let atr_t = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];
    let atr_r = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32];
    use wgpu::CompareFunction as C;
    use wgpu::VertexStepMode as S;
    let buat = |vs: &str, tulis_dalam: bool, banding: C| {
        let (stride, step_mode, attributes): (_, _, &[wgpu::VertexAttribute]) = match vs {
            "vs_kotak" => (28, S::Instance, &atr_k),
            "vs_garis" => (32, S::Instance, &atr_r),
            _ => (16, S::Vertex, &atr_t),
        };
        dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(vs),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: stride, step_mode, attributes })] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(tulis_dalam), depth_compare: Some(banding), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: MSAA, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: rs.target_format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let ubuf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 144, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }] });
    let g = Gpu {
        kotak: buat("vs_kotak", true, C::Less),
        garis: buat("vs_garis", true, C::LessEqual),
        muka_padat: buat("vs_muka", true, C::Less),
        muka: buat("vs_muka", false, C::Less),
        ubuf,
        bg,
        versi: 0,
        isi: Default::default(),
    };
    rs.renderer.write().callback_resources.insert(g);
}

/// Satu frame.
pub struct Gambar {
    pub mvp: Mat4,
    /// opasitas wireframe
    pub op: f32,
    /// ukuran layar dalam poin
    pub layar: [f32; 2],
    pub adegan: Arc<Adegan>,
}

/// Batas satu buffer (256 MB dijamin wgpu).
const MAKS_BUFFER: usize = 256 << 20;

impl egui_wgpu::CallbackTrait for Gambar {
    fn prepare(&self, dev: &wgpu::Device, q: &wgpu::Queue, _: &egui_wgpu::ScreenDescriptor, _: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let g: &mut Gpu = res.get_mut().expect("Gpu terpasang");
        if g.versi != self.adegan.versi {
            g.versi = self.adegan.versi;
            let pecah = |isi: &[u8], tiap: usize| {
                isi.chunks((MAKS_BUFFER / tiap / 3 * 3) * tiap)
                    .map(|c| {
                        let b = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("nw"), size: c.len() as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                        q.write_buffer(&b, 0, c);
                        (b, (c.len() / tiap) as u32)
                    })
                    .collect::<Vec<_>>()
            };
            g.isi = [pecah(bytemuck::cast_slice(&self.adegan.kotak), 28), pecah(bytemuck::cast_slice(&self.adegan.ruas), 32), pecah(bytemuck::cast_slice(&self.adegan.segitiga), 16)];
        }
        let mut u = [0f32; 36];
        u[..16].copy_from_slice(&self.mvp.to_cols_array());
        // tiap kolom mat3x3 menempati empat angka
        for k in 0..3 {
            for i in 0..3 {
                u[16 + 4 * k + i] = self.adegan.putar.map_or((i == k) as u8 as f32, |r| r[i][k] as f32);
            }
        }
        u[28..32].copy_from_slice(&[0.35, -0.45, 0.82, 1.0]);
        u[32..].copy_from_slice(&[self.op, self.adegan.tepi as u8 as f32, self.layar[0], self.layar[1]]);
        q.write_buffer(&g.ubuf, 0, bytemuck::cast_slice(&u));
        vec![]
    }

    fn paint(&self, info: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let g: &Gpu = res.get().expect("Gpu terpasang");
        let v = info.viewport_in_pixels();
        if v.width_px <= 0 || v.height_px <= 0 {
            return;
        }
        rp.set_viewport(v.left_px as f32, v.top_px as f32, v.width_px as f32, v.height_px as f32, 0.0, 1.0);
        rp.set_bind_group(0, &g.bg, &[]);
        for (k, p, titik) in [(0, &g.kotak, 36), (1, &g.garis, 6), (2, if self.op >= 1.0 { &g.muka_padat } else { &g.muka }, 0)] {
            for (b, n) in &g.isi[k] {
                rp.set_pipeline(p);
                rp.set_vertex_buffer(0, b.slice(..));
                if titik > 0 { rp.draw(0..titik, 0..*n) } else { rp.draw(0..*n, 0..1) }
            }
        }
    }
}

#[cfg(test)]
mod uji {
    /// Shader dikompilasi saat jendela dibuka; galatnya menutup aplikasi, jadi diperiksa di sini tanpa kartu grafis.
    #[test]
    fn shader_sah() {
        use super::wgpu::naga::{front::wgsl, valid};
        let m = wgsl::parse_str(super::SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(super::SHADER)));
        valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty()).validate(&m).unwrap();
        assert_eq!((size_of::<super::Kotak>(), size_of::<super::Titik>(), size_of::<super::Ruas>()), (28, 16, 32));
    }
}
