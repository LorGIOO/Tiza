//! Páginas de PDF puestas en la pizarra. Se dibujan aparte, con el detalle que pide el aumento.
use egui::{ColorImage, TextureHandle, TextureId, TextureOptions};
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// Puntos de la pizarra por punto tipográfico: 96 por pulgada frente a 72.
const ESCALA: f32 = 96.0 / 72.0;
const MAX_PAGINAS: usize = 2000;

/// Tamaño de cada página en la pizarra. `None` si no es un PDF legible.
pub(crate) fn medidas(b: &[u8]) -> Option<Vec<[f32; 2]>> {
    let b = b.to_vec();
    let v = std::panic::catch_unwind(move || {
        let pdf = Pdf::new(b).ok()?;
        Some(pdf.pages().iter().take(MAX_PAGINAS).map(|p| p.render_dimensions()).map(|(w, h)| [(w * ESCALA).clamp(10.0, 20_000.0), (h * ESCALA).clamp(10.0, 20_000.0)]).collect::<Vec<_>>())
    });
    v.ok().flatten().filter(|v| !v.is_empty())
}
pub(crate) struct Lienzo {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}
/// Dibuja la página `n` con el ancho pedido en píxeles.
pub(crate) fn dibuja(pdf: &Pdf, n: usize, ancho: f32) -> Option<Lienzo> {
    // Un PDF estropeado puede hacer fallar al intérprete: que no se lleve la app por delante.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let p = pdf.pages().get(n)?;
        let (w, h) = p.render_dimensions();
        if !(w > 0.0 && h > 0.0) {
            return None;
        }
        let k = (ancho / w).min(6000.0 / w.max(h)).max(0.02);
        let px = render(p, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &PixmapSettings { x_scale: k, y_scale: k, bg_color: WHITE });
        Some(Lienzo { w: usize::from(px.width()), h: usize::from(px.height()), rgba: px.data_as_u8_slice().to_vec() })
    }))
    .ok()
    .flatten()
}
pub(crate) fn lee(datos: &str) -> Option<Pdf> {
    use base64::Engine as _;
    let b = base64::engine::general_purpose::STANDARD.decode(datos.as_bytes()).ok()?;
    std::panic::catch_unwind(move || Pdf::new(b).ok()).ok().flatten()
}

type Clave = (String, u32);
struct Encargo {
    clave: Clave,
    datos: Arc<str>,
    nivel: u32,
}
/// Texturas de las páginas a la vista. Un hilo aparte las dibuja.
#[derive(Default)]
pub(crate) struct Paginas {
    hechas: HashMap<Clave, (u32, TextureHandle, u64)>,
    pedidas: HashSet<(Clave, u32)>,
    canal: Option<(Sender<Encargo>, Receiver<(Clave, u32, Option<Lienzo>)>)>,
    reloj: u64,
}
impl Paginas {
    /// Textura de una página, quizá de menos detalle mientras llega la buena.
    pub fn textura(&mut self, ctx: &egui::Context, doc: &str, datos: &Arc<str>, n: u32, ancho: f32, escala: f32) -> Option<TextureId> {
        self.recibe(ctx);
        self.reloj += 1;
        // Niveles de detalle en potencias de dos: no se rehace a cada paso de la rueda.
        let nivel = ((ancho * escala / 256.0).max(1.0).log2().ceil() as u32).min(4);
        let clave = (doc.to_string(), n);
        let hecha = self.hechas.get_mut(&clave);
        let bien = hecha.as_ref().is_some_and(|h| h.0 >= nivel);
        if !bien && self.pedidas.insert((clave.clone(), nivel)) {
            let (tx, _) = self.canal.get_or_insert_with(|| arranca(ctx.clone()));
            if tx.send(Encargo { clave: clave.clone(), datos: datos.clone(), nivel }).is_err() {
                self.canal = None;
            }
        }
        let hecha = self.hechas.get_mut(&clave)?;
        hecha.2 = self.reloj;
        Some(hecha.1.id())
    }
    fn recibe(&mut self, ctx: &egui::Context) {
        let Some((_, rx)) = &self.canal else { return };
        while let Ok((clave, nivel, l)) = rx.try_recv() {
            self.pedidas.remove(&(clave.clone(), nivel));
            let img = l.map_or_else(|| ColorImage::filled([2, 2], egui::Color32::WHITE), |l| ColorImage::from_rgba_premultiplied([l.w, l.h], &l.rgba));
            if self.hechas.get(&clave).is_some_and(|h| h.0 > nivel) {
                continue;
            }
            let op = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
            let t = ctx.load_texture(format!("pdf{}-{}", clave.0, clave.1), img, op);
            self.hechas.insert(clave, (nivel, t, self.reloj));
        }
        // Las que hace mucho que no se ven dejan sitio.
        if self.hechas.len() > 60 {
            let mut v: Vec<(u64, Clave)> = self.hechas.iter().map(|(k, h)| (h.2, k.clone())).collect();
            v.sort();
            for (_, k) in v.into_iter().take(self.hechas.len() - 50) {
                self.hechas.remove(&k);
            }
        }
    }
}
fn arranca(ctx: egui::Context) -> (Sender<Encargo>, Receiver<(Clave, u32, Option<Lienzo>)>) {
    let (tx, cola) = channel::<Encargo>();
    let (sale, rx) = channel();
    let cola = Arc::new(Mutex::new(cola));
    for _ in 0..2 {
        let (cola, sale, ctx) = (cola.clone(), sale.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut abiertos: HashMap<String, Option<Pdf>> = HashMap::new();
            loop {
                let Ok(Ok(e)) = cola.lock().map(|c| c.recv()) else { return };
                let pdf = abiertos.entry(e.clave.0.clone()).or_insert_with(|| lee(&e.datos));
                let l = pdf.as_ref().and_then(|p| dibuja(p, e.clave.1 as usize, (256 << e.nivel) as f32));
                if sale.send((e.clave, e.nivel, l)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }
    (tx, rx)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lo_que_no_es_pdf_no_falla() {
        for b in [&b""[..], b"%PDF-1.7", b"%PDF-1.7\n1 0 obj<<>>endobj trailer<</Root 1 0 R>>"] {
            assert!(medidas(b).is_none());
        }
    }
}
