//! Nugget Wolf: kalibrasi kriging, change of support, dan grade-tonase. Satu kode untuk exe Windows dan satu file HTML.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod berkas_io;
mod bulanan;
mod cetak;
mod estimasi;
mod dasbor;
mod grafik;
mod kamera;
mod panel;
mod panel_blok;
mod panel_bor;
mod panel_luc;
mod panel_stat;
mod saring;
mod section;
mod tema;
mod tiga;

pub const JUDUL: &str = concat!("Nugget Wolf ", env!("CARGO_PKG_VERSION"));

fn buat(cc: &eframe::CreationContext<'_>) -> app::App {
    tema::pasang(&cc.egui_ctx);
    if let Some(rs) = &cc.wgpu_render_state {
        tiga::pasang(rs);
    }
    app::App::baru(cc.wgpu_render_state.is_some())
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use eframe::egui;
    let ikon = eframe::icon_data::from_png_bytes(include_bytes!("../ikon.png")).expect("ikon sah");
    let opsi = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(JUDUL).with_inner_size([1440.0, 880.0]).with_min_inner_size([640.0, 480.0]).with_icon(ikon),
        depth_buffer: 32,
        multisampling: tiga::MSAA as u16,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("NuggetWolf", opsi, Box::new(|cc| Ok(Box::new(buat(cc))))) {
        let isi = format!("Tampilan 3D tidak bisa dibuka di komputer ini. Perbarui driver kartu grafis, lalu coba lagi.\n\n{e}");
        eprintln!("{isi}");
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(JUDUL).set_description(isi).show();
        std::process::exit(1);
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::{egui_wgpu, wgpu};
    use wasm_bindgen::JsCast;
    let kanvas = web_sys::window().unwrap().document().unwrap().get_element_by_id("kanvas").unwrap().dyn_into::<web_sys::HtmlCanvasElement>().unwrap();
    let mut opsi = eframe::WebOptions { depth_buffer: 32, ..Default::default() };
    // WebGL di semua browser, supaya perilakunya sama saat dibuka dari file lokal
    if let egui_wgpu::WgpuSetup::CreateNew(s) = &mut opsi.wgpu_options.wgpu_setup {
        s.instance_descriptor.backends = wgpu::Backends::GL;
    }
    wasm_bindgen_futures::spawn_local(async move {
        let r = eframe::WebRunner::new().start(kanvas, opsi, Box::new(|cc| Ok(Box::new(buat(cc))))).await;
        let f = js_sys::Reflect::get(&js_sys::global(), &"nwSiap".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok());
        if let Some(f) = f {
            let _ = f.call1(&wasm_bindgen::JsValue::NULL, &r.err().unwrap_or(wasm_bindgen::JsValue::NULL));
        }
    });
}
