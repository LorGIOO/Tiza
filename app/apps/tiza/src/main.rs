#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
fn carpeta() -> Option<PathBuf> {
    let v = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let base = if cfg!(windows) { v("APPDATA") } else { v("XDG_CONFIG_HOME").or_else(|| v("HOME").map(|p| p.join(".config"))) }?;
    let nueva = base.join("Tiza");
    // La app se llamó antes Encerado: la primera vez se copian de allí los ajustes y la pizarra en curso.
    if !nueva.exists() && std::fs::create_dir_all(&nueva).is_ok() {
        for (de, a) in [("config.json", "config.json"), ("pizarra.encerado", "pizarra.tiza")] {
            let _ = std::fs::copy(base.join("Encerado").join(de), nueva.join(a));
        }
    }
    Some(nueva)
}
/// En el navegador la página pone el lienzo.
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;
    let lienzo = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("lienzo")).and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok());
    let Some(lienzo) = lienzo else { return };
    wasm_bindgen_futures::spawn_local(async move {
        let op = eframe::WebOptions::default();
        let r = eframe::WebRunner::new().start(lienzo, op, Box::new(|cc| Ok(Box::new(tiza::App::new(&cc.egui_ctx, Some("web".into()), None))))).await;
        if let Some(w) = web_sys::window() {
            // La página quita el letrero de carga, o cuenta que no ha podido.
            let _ = js_sys::Reflect::get(&w, &"tiza".into()).and_then(|t| js_sys::Reflect::get(&t, &"lista".into())).and_then(|f| f.dyn_into::<js_sys::Function>()).and_then(|f| f.call1(&w, &r.is_ok().into()));
        }
    });
}
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let abre = std::env::args_os().nth(1).map(PathBuf::from).filter(|p| p.is_file());
    let mut v = egui::ViewportBuilder::default().with_title("Tiza").with_inner_size([1360.0, 860.0]).with_min_inner_size([720.0, 480.0]).with_decorations(false).with_resizable(true).with_maximized(true);
    if let Ok(i) = image::load_from_memory(include_bytes!("../../../assets/app-icon/icono-256.png")) {
        let i = i.to_rgba8();
        v = v.with_icon(egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() });
    }
    let op = eframe::NativeOptions { viewport: v, ..Default::default() };
    eframe::run_native("Tiza", op, Box::new(|cc| Ok(Box::new(tiza::App::new(&cc.egui_ctx, carpeta(), abre)))))
}
