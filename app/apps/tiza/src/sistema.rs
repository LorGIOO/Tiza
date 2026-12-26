//! Lo que depende de dónde corre la app: elegir archivos, guardarlos y recordar el trabajo.
use egui::Pos2;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Para qué se ha pedido un archivo.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Para {
    /// Una pizarra que sustituye a la abierta.
    Abrir,
    /// PDF, imágenes o datos que se ponen en la pizarra.
    Importar(Pos2),
    /// Cualquier archivo, sólo como tarjeta.
    Tarjeta(Pos2),
    /// Datos para el gráfico que se está preparando.
    Datos(u64),
    /// La imagen de una fórmula, para sacar su código.
    Foto,
}
pub(crate) struct Llega {
    pub para: Para,
    pub nombre: String,
    pub ruta: Option<PathBuf>,
    pub bytes: Vec<u8>,
}
pub(crate) enum Guardado {
    #[cfg_attr(target_arch = "wasm32", expect(dead_code))]
    Cancelado,
    Mal,
    /// Dónde ha quedado, si se sabe.
    Bien(Option<PathBuf>),
}
/// Con qué se está tocando la pantalla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Puntero {
    Raton,
    Dedo,
    Lapiz,
}
/// Archivos elegidos. En la web llegan más tarde que la petición, así que siempre se dejan aquí.
pub(crate) type Cola = Arc<Mutex<Vec<Llega>>>;
pub(crate) type Filtros<'a> = &'a [(&'a str, &'a [&'a str])];
/// La app lleva sus propios botones de ventana.
pub(crate) const VENTANA: bool = !cfg!(target_arch = "wasm32");
const TOPE: u64 = 1 << 30;

#[cfg(not(target_arch = "wasm32"))]
mod aqui {
    use super::*;
    pub(crate) fn puntero() -> Puntero {
        Puntero::Raton
    }
    /// Pantalla sin teclado propio.
    pub(crate) fn tactil() -> bool {
        false
    }
    pub(crate) fn pide(_: &egui::Context, cola: &Cola, para: Para, f: Filtros<'_>, varios: bool) {
        let mut d = rfd::FileDialog::new();
        for (n, e) in f {
            d = d.add_filter(*n, e);
        }
        let v = if varios { d.pick_files().unwrap_or_default() } else { d.pick_file().into_iter().collect() };
        for p in v {
            lee(cola, para, p);
        }
    }
    /// Deja en la cola un archivo del disco. `false` si no se puede leer.
    pub(crate) fn lee(cola: &Cola, para: Para, p: PathBuf) -> bool {
        let b = std::fs::metadata(&p).ok().filter(|m| m.is_file() && m.len() <= TOPE).and_then(|_| std::fs::read(&p).ok());
        let nombre = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match (b, cola.lock()) {
            (Some(bytes), Ok(mut c)) => {
                c.push(Llega { para, nombre, ruta: Some(p), bytes });
                true
            }
            _ => false,
        }
    }
    /// Un archivo soltado encima de la ventana.
    pub(crate) fn suelta(_: &egui::Context, cola: &Cola, para: Para, f: egui::DroppedFileHandle) {
        lee(cola, para, f.path().to_path_buf());
    }
    /// Pregunta dónde y guarda.
    pub(crate) fn guarda(nombre: &str, tipo: &str, ext: &str, b: &[u8]) -> Guardado {
        let mut d = rfd::FileDialog::new().set_file_name(nombre);
        if !ext.is_empty() {
            d = d.add_filter(tipo, &[ext]);
        }
        let Some(p) = d.save_file() else { return Guardado::Cancelado };
        if crate::pizarra::escribe_seguro(&p, b) { Guardado::Bien(Some(p)) } else { Guardado::Mal }
    }
    /// Abre un documento con el programa que tenga el equipo para él.
    pub(crate) fn abre(nombre: &str, b: &[u8]) -> bool {
        let d = std::env::temp_dir().join("Tiza");
        let p = d.join(nombre);
        if std::fs::create_dir_all(&d).is_err() || std::fs::write(&p, b).is_err() {
            return false;
        }
        // Windows lo trata como llegado de fuera: Office lo abre en vista protegida.
        if cfg!(windows) {
            let mut z = p.clone().into_os_string();
            z.push(":Zone.Identifier");
            let _ = std::fs::write(z, "[ZoneTransfer]\r\nZoneId=3\r\n");
        }
        let orden = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(orden).arg(p).spawn().is_ok()
    }
    pub(crate) fn recuerda(carpeta: Option<&std::path::Path>, nombre: &str, b: &[u8]) -> bool {
        carpeta.is_some_and(|c| std::fs::create_dir_all(c).is_ok() && crate::pizarra::escribe_seguro(&c.join(nombre), b))
    }
    pub(crate) fn recordado(carpeta: Option<&std::path::Path>, nombre: &str) -> Option<Vec<u8>> {
        std::fs::read(carpeta?.join(nombre)).ok()
    }
}
#[cfg(target_arch = "wasm32")]
mod aqui {
    use super::*;
    use wasm_bindgen::{JsCast as _, JsValue};
    /// Función que la página deja en `window.tiza`.
    fn llama(f: &str, a: &[JsValue]) -> Option<JsValue> {
        let w = web_sys::window()?;
        let t = js_sys::Reflect::get(&w, &"tiza".into()).ok()?;
        let f: js_sys::Function = js_sys::Reflect::get(&t, &f.into()).ok()?.dyn_into().ok()?;
        f.apply(&t, &a.iter().cloned().collect::<js_sys::Array>()).ok()
    }
    pub(crate) fn pide(ctx: &egui::Context, cola: &Cola, para: Para, f: Filtros<'_>, varios: bool) {
        let mut d = rfd::AsyncFileDialog::new();
        for (n, e) in f {
            d = d.add_filter(*n, e);
        }
        let (ctx, cola) = (ctx.clone(), cola.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let v = if varios { d.pick_files().await.unwrap_or_default() } else { d.pick_file().await.into_iter().collect() };
            for a in v {
                let (nombre, bytes) = (a.file_name(), a.read().await);
                if let Ok(mut c) = cola.lock()
                    && bytes.len() as u64 <= TOPE
                {
                    c.push(Llega { para, nombre, ruta: None, bytes });
                }
            }
            ctx.request_repaint();
        });
    }
    pub(crate) fn suelta(ctx: &egui::Context, cola: &Cola, para: Para, f: egui::DroppedFileHandle) {
        let (ctx, cola) = (ctx.clone(), cola.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let nombre = f.path().to_string_lossy().into_owned();
            if let Ok(bytes) = f.bytes_async().await
                && bytes.len() as u64 <= TOPE
                && let Ok(mut c) = cola.lock()
            {
                c.push(Llega { para, nombre, ruta: None, bytes });
            }
            ctx.request_repaint();
        });
    }
    /// Imagen que acaba de pegar el navegador.
    pub(crate) fn pegada() -> Option<Vec<u8>> {
        Some(llama("pegada", &[])?.dyn_into::<js_sys::Uint8Array>().ok()?.to_vec())
    }
    /// Encarga leer una fórmula al hilo de la página. Lo que vaya pasando sale por `leido`.
    pub(crate) fn lee_formula(n: u64, img: &image::RgbaImage) {
        llama("lee", &[(n as f64).into(), img.width().into(), img.height().into(), js_sys::Uint8Array::from(img.as_raw().as_slice()).into()]);
    }
    /// Encargo, qué ha pasado, un número y el código.
    pub(crate) fn leido() -> Option<(u64, String, f32, String)> {
        let v = llama("leido", &[])?.dyn_into::<js_sys::Array>().ok()?;
        Some((v.get(0).as_f64()? as u64, v.get(1).as_string()?, v.get(2).as_f64()? as f32, v.get(3).as_string()?))
    }
    pub(crate) fn puntero() -> Puntero {
        match llama("puntero", &[]).and_then(|v| v.as_string()).as_deref() {
            Some("pen") => Puntero::Lapiz,
            Some("touch") => Puntero::Dedo,
            _ => Puntero::Raton,
        }
    }
    pub(crate) fn tactil() -> bool {
        llama("tactil", &[]).is_some_and(|v| v.is_truthy())
    }
    /// Enlace a una sesión con el que se ha abierto la página.
    pub(crate) fn enlace() -> Option<String> {
        llama("enlace", &[])?.as_string()
    }
    pub(crate) fn guarda(nombre: &str, _: &str, _: &str, b: &[u8]) -> Guardado {
        if llama("descarga", &[nombre.into(), js_sys::Uint8Array::from(b).into()]).is_some_and(|v| v.is_truthy()) { Guardado::Bien(None) } else { Guardado::Mal }
    }
    pub(crate) fn abre(nombre: &str, b: &[u8]) -> bool {
        matches!(guarda(nombre, "", "", b), Guardado::Bien(_))
    }
    pub(crate) fn recuerda(_: Option<&std::path::Path>, nombre: &str, b: &[u8]) -> bool {
        llama("recuerda", &[nombre.into(), js_sys::Uint8Array::from(b).into()]).is_some_and(|v| v.is_truthy())
    }
    pub(crate) fn recordado(_: Option<&std::path::Path>, nombre: &str) -> Option<Vec<u8>> {
        let v = llama("recordado", &[nombre.into()])?;
        Some(v.dyn_into::<js_sys::Uint8Array>().ok()?.to_vec())
    }
}
pub(crate) use aqui::*;
