//! Pilih dan simpan berkas: dialog Windows di exe, pemilih berkas dan unduhan di browser.
use eframe::egui;
use std::sync::mpsc::Sender;

pub type Berkas = Vec<(String, Vec<u8>)>;
/// Berkas terpilih, atau pesan galat.
pub type Kiriman = Result<Berkas, String>;

#[cfg(not(target_arch = "wasm32"))]
const EKSTENSI: [&str; 10] = ["mdl", "csv", "txt", "tsv", "json", "obj", "dxf", "dtm", "str", "msh"];

#[cfg(not(target_arch = "wasm32"))]
pub fn pilih(tx: Sender<Kiriman>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let Some(l) = rfd::FileDialog::new().add_filter("Data Nugget Wolf", &EKSTENSI).add_filter("Semua berkas", &["*"]).pick_files() else { return };
        let _ = tx.send(l.iter().map(|p| std::fs::read(p).map(|b| (nama(p), b)).map_err(|e| format!("{} tidak bisa dibaca: {e}", nama(p)))).collect());
        ctx.request_repaint();
    });
}
fn nama(p: &std::path::Path) -> String {
    p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// Berkas yang diseret ke jendela.
#[cfg(not(target_arch = "wasm32"))]
pub fn jatuh(l: Vec<egui::DroppedFileHandle>, tx: Sender<Kiriman>, ctx: egui::Context) {
    let _ = tx.send(l.iter().map(|f| f.bytes().map(|b| (nama(f.path()), b))).collect());
    ctx.request_repaint();
}
#[cfg(target_arch = "wasm32")]
pub fn jatuh(l: Vec<egui::DroppedFileHandle>, tx: Sender<Kiriman>, ctx: egui::Context) {
    wasm_bindgen_futures::spawn_local(async move {
        let mut o: Berkas = vec![];
        for f in l {
            match f.bytes_async().await {
                Ok(b) => o.push((nama(f.path()), b)),
                Err(e) => return drop(tx.send(Err(e))),
            }
        }
        let _ = tx.send(Ok(o));
        ctx.request_repaint();
    });
}

/// `Ok(None)` = dibatalkan.
#[cfg(not(target_arch = "wasm32"))]
pub fn simpan(nama: &str, isi: &[u8]) -> Result<Option<String>, String> {
    let e = nama.rsplit('.').next().unwrap_or("csv").to_string();
    let Some(p) = rfd::FileDialog::new().set_file_name(nama).add_filter(e.to_uppercase(), &[e.as_str()]).save_file() else { return Ok(None) };
    std::fs::write(&p, isi).map_err(|e| format!("Tidak bisa menyimpan: {e}"))?;
    Ok(Some(p.display().to_string()))
}

#[cfg(target_arch = "wasm32")]
pub fn pilih(tx: Sender<Kiriman>, ctx: egui::Context) {
    use wasm_bindgen::{JsCast, closure::Closure};
    let jalan = || -> Option<()> {
        let dok = web_sys::window()?.document()?;
        let i: web_sys::HtmlInputElement = dok.create_element("input").ok()?.dyn_into().ok()?;
        i.set_type("file");
        i.set_multiple(true);
        // tanpa penyaring `accept`: iPhone tidak mengenal .dtm / .str dan akan menolaknya
        let j = i.clone();
        let f = Closure::once_into_js(move || {
            wasm_bindgen_futures::spawn_local(async move {
                let mut o: Kiriman = Ok(vec![]);
                let Some(l) = j.files() else { return };
                for k in 0..l.length() {
                    let Some(b) = l.get(k) else { continue };
                    match wasm_bindgen_futures::JsFuture::from(b.array_buffer()).await {
                        Ok(a) => {
                            if let Ok(o) = &mut o {
                                o.push((b.name(), js_sys::Uint8Array::new(&a).to_vec()));
                            }
                        }
                        Err(_) => o = Err(format!("{} tidak bisa dibaca", b.name())),
                    }
                }
                let _ = tx.send(o);
                ctx.request_repaint();
            });
        });
        i.set_onchange(Some(f.unchecked_ref()));
        i.click();
        Some(())
    };
    jalan();
}
#[cfg(target_arch = "wasm32")]
pub fn simpan(nama: &str, isi: &[u8]) -> Result<Option<String>, String> {
    use wasm_bindgen::JsCast;
    let jalan = || -> Result<(), wasm_bindgen::JsValue> {
        let dok = web_sys::window().and_then(|w| w.document()).ok_or("dokumen")?;
        let bagian = js_sys::Array::of1(&js_sys::Uint8Array::from(isi));
        let opsi = web_sys::BlobPropertyBag::new();
        opsi.set_type("application/octet-stream");
        let url = web_sys::Url::create_object_url_with_blob(&web_sys::Blob::new_with_u8_array_sequence_and_options(&bagian, &opsi)?)?;
        let a: web_sys::HtmlAnchorElement = dok.create_element("a")?.dyn_into()?;
        a.set_href(&url);
        a.set_download(nama);
        a.click();
        // alamatnya dibiarkan hidup: Safari mengunduh sesudah klik selesai
        Ok(())
    };
    jalan().map(|_| Some(nama.to_string())).map_err(|_| "Browser menolak menyimpan berkas".into())
}
