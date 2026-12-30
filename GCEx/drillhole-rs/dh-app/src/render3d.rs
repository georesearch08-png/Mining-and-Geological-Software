//! Renderer wgpu di dalam panel egui: ruas garis tebal (lubang bor) dan segitiga tembus pandang (bidang sayatan).
//! Diringkas dari `block-model/blockmodel-rs/bm-app/src/render3d.rs`; tiap area gambar (3D, 2D) punya buffer sendiri.
use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};
use glam::Mat4;
use std::collections::HashMap;
use std::sync::Arc;

pub const MSAA: u32 = 4;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

const SHADER: &str = r#"
struct U { mvp: mat4x4<f32>, layar: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct V { @builtin(position) p: vec4<f32>, @location(0) c: vec4<f32> };
@vertex fn vs_isi(@location(0) pos: vec3<f32>, @location(1) col: vec4<f32>) -> V {
  var o: V;
  o.p = u.mvp * vec4<f32>(pos, 1.0);
  o.c = col;
  return o;
}
// ruas setebal `tebal` poin, menghadap layar; ruas sepanjang nol = titik persegi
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
  let s = u.layar.xy * 0.5;
  var d = (q.xy / q.w - p.xy / p.w) * s;
  let l = length(d);
  let nol = l < 0.001;
  d = select(d / max(l, 0.001), vec2(1.0, 0.0), nol);
  var sudut = array<vec2<f32>, 6>(vec2(0.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(0.0, -1.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
  let k = sudut[i];
  o.p = select(p, q, k.x > 0.5);
  let geser = vec2(-d.y, d.x) * k.y + d * (k.x * 2.0 - 1.0) * select(0.0, 1.0, nol);
  o.p.x += geser.x * tebal * 0.5 / s.x * o.p.w;
  o.p.y += geser.y * tebal * 0.5 / s.y * o.p.w;
  return o;
}
@fragment fn fs(i: V) -> @location(0) vec4<f32> { return vec4<f32>(i.c.rgb * i.c.a, i.c.a); }
"#;

/// Posisi lokal; `a == b` = titik persegi.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Ruas {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub warna: [u8; 4],
    pub tebal: f32,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Titik {
    pub pos: [f32; 3],
    pub warna: [u8; 4],
}

struct Area {
    ubuf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    versi: u64,
    ruas: Vec<(wgpu::Buffer, u32)>,
    segitiga: Option<(wgpu::Buffer, u32)>,
    versi_muka: u64,
    muka: Vec<(wgpu::Buffer, u32)>,
    versi_padat: u64,
    padat: Vec<(wgpu::Buffer, u32)>,
}
struct Gpu {
    garis: wgpu::RenderPipeline,
    garis_atas: wgpu::RenderPipeline,
    isi: wgpu::RenderPipeline,
    padat: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    area: HashMap<u8, Area>,
}

pub fn pasang(rs: &egui_wgpu::RenderState) {
    let dev = &rs.device;
    let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("dh"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
    let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }],
    });
    let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
    let atr_r = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32];
    let atr_t = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];
    let buat = |vs: &str, tulis: bool, banding: wgpu::CompareFunction| {
        let (array_stride, step_mode, attributes): (_, _, &[wgpu::VertexAttribute]) = if vs == "vs_garis" { (32, wgpu::VertexStepMode::Instance, &atr_r) } else { (16, wgpu::VertexStepMode::Vertex, &atr_t) };
        dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(vs),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride, step_mode, attributes })] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(tulis), depth_compare: Some(banding), stencil: Default::default(), bias: Default::default() }),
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
    use wgpu::CompareFunction as C;
    let g = Gpu { garis: buat("vs_garis", true, C::LessEqual), garis_atas: buat("vs_garis", false, C::Always), isi: buat("vs_isi", false, C::Less), padat: buat("vs_isi", true, C::Less), bgl, area: HashMap::new() };
    rs.renderer.write().callback_resources.insert(g);
}

/// Satu frame satu area. `ruas` hanya diunggah bila `versi` berubah.
pub struct Gambar {
    pub area: u8,
    pub mvp: Mat4,
    /// ukuran layar dalam poin
    pub layar: [f32; 2],
    pub versi: u64,
    pub ruas: Arc<Vec<Ruas>>,
    pub segitiga: Vec<Titik>,
    /// topografi dan wireframe; hanya diunggah bila versinya berubah
    pub muka: (u64, Arc<Vec<Titik>>),
    /// block model; di 3D menutupi yang di belakangnya, di 2D berada paling bawah
    pub padat: (u64, Arc<Vec<Titik>>),
    /// penampang dan denah: urutan gambar menentukan yang di atas, bukan kedalaman
    pub dua_d: bool,
}

fn buf(dev: &wgpu::Device, q: &wgpu::Queue, isi: &[u8]) -> wgpu::Buffer {
    let b = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("bor"), size: isi.len() as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    q.write_buffer(&b, 0, isi);
    b
}
/// ruas per buffer: 128 MB, di bawah batas 256 MB yang dijamin wgpu
const PER_BUFFER: usize = (128 << 20) / 32;

impl egui_wgpu::CallbackTrait for Gambar {
    fn prepare(&self, dev: &wgpu::Device, q: &wgpu::Queue, _: &egui_wgpu::ScreenDescriptor, _: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        let g: &mut Gpu = res.get_mut().expect("Gpu terpasang");
        let bgl = &g.bgl;
        let a = g.area.entry(self.area).or_insert_with(|| {
            let ubuf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 80, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }] });
            Area { ubuf, bg, versi: 0, ruas: vec![], segitiga: None, versi_muka: 0, muka: vec![], versi_padat: 0, padat: vec![] }
        });
        if a.versi != self.versi {
            a.versi = self.versi;
            a.ruas = self.ruas.chunks(PER_BUFFER).map(|c| (buf(dev, q, bytemuck::cast_slice(c)), c.len() as u32)).collect();
        }
        for (lama, isi, baru) in [(&mut a.versi_muka, &mut a.muka, &self.muka), (&mut a.versi_padat, &mut a.padat, &self.padat)] {
            if *lama != baru.0 {
                *lama = baru.0;
                *isi = baru.1.chunks(PER_BUFFER / 3 * 3).map(|c| (buf(dev, q, bytemuck::cast_slice(c)), c.len() as u32)).collect();
            }
        }
        a.segitiga = (!self.segitiga.is_empty()).then(|| (buf(dev, q, bytemuck::cast_slice(&self.segitiga)), self.segitiga.len() as u32));
        let mut u = [0f32; 20];
        u[..16].copy_from_slice(&self.mvp.to_cols_array());
        u[16..18].copy_from_slice(&self.layar);
        q.write_buffer(&a.ubuf, 0, bytemuck::cast_slice(&u));
        vec![]
    }

    fn paint(&self, info: egui::PaintCallbackInfo, rp: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let g: &Gpu = res.get().expect("Gpu terpasang");
        let (Some(a), v) = (g.area.get(&self.area), info.viewport_in_pixels()) else { return };
        if v.width_px <= 0 || v.height_px <= 0 {
            return;
        }
        rp.set_viewport(v.left_px as f32, v.top_px as f32, v.width_px as f32, v.height_px as f32, 0.0, 1.0);
        rp.set_bind_group(0, &a.bg, &[]);
        rp.set_pipeline(if self.dua_d { &g.isi } else { &g.padat });
        for (b, n) in &a.padat {
            rp.set_vertex_buffer(0, b.slice(..));
            rp.draw(0..*n, 0..1);
        }
        rp.set_pipeline(if self.dua_d { &g.garis_atas } else { &g.garis });
        for (b, n) in &a.ruas {
            rp.set_vertex_buffer(0, b.slice(..));
            rp.draw(0..6, 0..*n);
        }
        rp.set_pipeline(&g.isi);
        for (b, n) in a.muka.iter().chain(&a.segitiga) {
            rp.set_vertex_buffer(0, b.slice(..));
            rp.draw(0..*n, 0..1);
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
        assert_eq!((std::mem::size_of::<super::Ruas>(), std::mem::size_of::<super::Titik>()), (32, 16));
    }
}
