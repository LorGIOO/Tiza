//! Tiza: una pizarra infinita que calcula, dibuja y representa.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
mod atajos;
mod barras;
mod compartida;
mod estudio;
mod exporta;
mod fichas;
mod fondo;
mod formula;
mod fuentes;
mod grafica;
mod hoja;
mod i18n;
mod iconos;
mod importa;
mod instrumentos;
mod kit;
mod lienzo;
mod marcos;
mod mates;
mod modelo;
mod nodos;
mod pdf;
mod pizarra;
mod sistema;
mod texto;
mod theme;
mod tiza;
mod unidades;

use std::path::PathBuf;

/// Número corto para rótulos, con los separadores elegidos.
pub(crate) fn numero(x: f64) -> String {
    let s = format!("{x:.3}");
    strix_plot::fig::separa(s.trim_end_matches('0').trim_end_matches('.')).replace('-', "−")
}

/// La aplicación entera, lista para una ventana de eframe o para las capturas de prueba.
pub struct App {
    z: pizarra::Pizarra,
    ajustes: Option<pizarra::Ajustes>,
}
impl App {
    pub fn new(ctx: &egui::Context, carpeta: Option<PathBuf>, abre: Option<PathBuf>) -> App {
        let mut z = pizarra::Pizarra::nueva(carpeta);
        if let Some(p) = abre {
            z.abre_ruta(ctx, p);
        }
        let a = App { ajustes: Some(z.ajustes.clone()), z };
        a.prepara(ctx);
        a
    }
    /// Pone las letras y los colores de la app en `ctx`.
    pub fn prepara(&self, ctx: &egui::Context) {
        ctx.set_fonts(theme::fuentes());
        self.z.ajustes.idioma();
        // La rueda y Ctrl+más acercan la pizarra, no la interfaz.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        theme::aplica(ctx, self.z.ajustes.oscuro);
    }
    pub fn muestra(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let imagen = pegada(&ctx);
        self.z.muestra(ui, imagen);
        if self.ajustes.as_ref() != Some(&self.z.ajustes) {
            theme::aplica(&ctx, self.z.ajustes.oscuro);
            self.z.ajustes.idioma();
            // Con el ratón pulsado se está arrastrando un control: se guarda al soltarlo.
            if !ctx.input(|i| i.pointer.any_down()) {
                self.z.guarda_ajustes();
                self.ajustes = Some(self.z.ajustes.clone());
            }
        }
    }
    /// Órdenes para las pruebas.
    pub fn orden(&mut self, p: &serde_json::Value) -> Result<serde_json::Value, String> {
        self.z.orden(p)
    }
    /// Exporta sin preguntar dónde: «svg», «pdf» o «png».
    pub fn exporta(&mut self, ctx: &egui::Context, ext: &str, todo: bool) -> Option<Vec<u8>> {
        let m = self.z.lamina(ctx, if todo { exporta::Que::Todo } else { exporta::Que::Capa }, true);
        match ext {
            "svg" => m.svg().map(String::into_bytes),
            "png" => m.png(1.5),
            _ => m.pdf(),
        }
    }
    pub fn termina(&mut self) {
        self.z.cierra_edicion();
        self.z.autoguarda(0.0, true);
        self.z.guarda_ajustes();
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.muestra(ui);
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn on_exit(&mut self) {
        self.termina();
    }
    #[cfg(target_arch = "wasm32")]
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.termina();
    }
}
/// Imagen del portapapeles al pulsar Ctrl+V.
#[cfg(target_arch = "wasm32")]
fn pegada(_: &egui::Context) -> Option<Vec<u8>> {
    sistema::pegada()
}
/// Imagen del portapapeles al pulsar Ctrl+V.
#[cfg(not(target_arch = "wasm32"))]
fn pegada(ctx: &egui::Context) -> Option<Vec<u8>> {
    let pide = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::V) && !i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
    if !pide {
        return None;
    }
    let img = arboard::Clipboard::new().ok()?.get_image().ok()?;
    let m = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())?;
    let mut o = std::io::Cursor::new(vec![]);
    m.write_to(&mut o, image::ImageFormat::Png).ok()?;
    Some(o.into_inner())
}
