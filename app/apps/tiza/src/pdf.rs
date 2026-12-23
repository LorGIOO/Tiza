//! Páginas de PDF puestas en la pizarra. Se dibujan aparte, con el detalle que pide el aumento.
use egui::{ColorImage, TextureHandle, TextureId, TextureOptions};
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::util::TransformExt as _;
use hayro::hayro_interpret::{BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, interpret_page};
use hayro::kurbo::{BezPath, Rect, Shape as _};
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;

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
/// Una letra de la página, en fracciones de su ancho y su alto.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LetraPdf {
    pub r: egui::Rect,
    pub linea: u32,
}
struct Lector {
    v: Vec<LetraPdf>,
    tam: (f64, f64),
}
impl<'a> Device<'a> for Lector {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_glyph_run(&mut self, g: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for g in g.glyphs() {
            let t = props.transform * g.transform();
            // El cuadro va del trazo de la letra a lo ancho y de una altura fija a lo alto.
            let (a, b) = match &**g {
                Glyph::Outline(o) => {
                    let c = o.outline().bounding_box();
                    if c.width() <= 0.0 && c.height() <= 0.0 {
                        continue;
                    }
                    (c.x0 - 30.0, c.x1 + 30.0)
                }
                Glyph::Type3(g) => (0.0, g.advance_width().map_or(500.0, f64::from)),
            };
            let c = t.transform_rect_bbox(Rect::new(a, -230.0, b, 790.0));
            let r = egui::Rect::from_min_max(egui::pos2((c.x0 / self.tam.0) as f32, (c.y0 / self.tam.1) as f32), egui::pos2((c.x1 / self.tam.0) as f32, (c.y1 / self.tam.1) as f32));
            if !r.is_finite() || !r.intersects(egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0))) {
                continue;
            }
            let linea = self.v.last().map_or(0, |u| {
                let misma = (u.r.center().y - r.center().y).abs() < 0.45 * u.r.height().min(r.height()) && r.min.x > u.r.min.x - 0.01 && r.min.x - u.r.max.x < 0.06;
                if misma { u.linea } else { u.linea + 1 }
            });
            self.v.push(LetraPdf { r, linea });
        }
    }
    fn draw_image(&mut self, _: hayro::hayro_interpret::Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
/// Letras de una página en el orden en que están escritas. Vacío si es una imagen escaneada.
pub(crate) fn letras(pdf: &Pdf, n: usize) -> Vec<LetraPdf> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let p = pdf.pages().get(n)?;
        let (w, h) = p.render_dimensions();
        let tam = (f64::from(w), f64::from(h));
        let cache = InterpreterCache::new();
        let mut c = Context::new(p.initial_transform(true).to_kurbo(), Rect::new(0.0, 0.0, tam.0, tam.1), &cache, p.xref(), InterpreterSettings::default());
        let mut l = Lector { v: vec![], tam };
        interpret_page(p, &mut c, &mut l);
        l.v.truncate(200_000);
        Some(l.v)
    }))
    .ok()
    .flatten()
    .unwrap_or_default()
}
/// Un rectángulo por renglón para las letras de `a` a `b`.
pub(crate) fn renglones(v: &[LetraPdf], a: usize, b: usize) -> Vec<egui::Rect> {
    let mut o: Vec<(u32, egui::Rect)> = vec![];
    for l in v.get(a.min(b)..=a.max(b).min(v.len().saturating_sub(1))).unwrap_or_default() {
        match o.last_mut() {
            Some(u) if u.0 == l.linea => u.1 = u.1.union(l.r),
            _ => o.push((l.linea, l.r)),
        }
    }
    o.into_iter().map(|x| x.1).collect()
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
    #[cfg(target_arch = "wasm32")]
    taller: Option<Taller>,
    reloj: u64,
    /// Texto de las páginas ya leídas y el último documento abierto para leerlo.
    letras: HashMap<Clave, Arc<Vec<LetraPdf>>>,
    abierto: Option<(String, Option<Pdf>)>,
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
            #[cfg(target_arch = "wasm32")]
            let taller = &mut self.taller;
            let (tx, _) = self.canal.get_or_insert_with(|| {
                #[cfg(not(target_arch = "wasm32"))]
                return arranca(ctx.clone());
                #[cfg(target_arch = "wasm32")]
                {
                    let ((tx, cola), (sale, rx)) = (channel(), channel());
                    *taller = Some(Taller { cola, sale, abierto: None });
                    ctx.request_repaint();
                    (tx, rx)
                }
            });
            if tx.send(Encargo { clave: clave.clone(), datos: datos.clone(), nivel }).is_err() {
                self.canal = None;
            }
        }
        let hecha = self.hechas.get_mut(&clave)?;
        hecha.2 = self.reloj;
        Some(hecha.1.id())
    }
    /// Letras de una página, leídas la primera vez que se piden.
    pub fn letras(&mut self, doc: &str, datos: &str, n: u32) -> Arc<Vec<LetraPdf>> {
        let k = (doc.to_string(), n);
        if let Some(v) = self.letras.get(&k) {
            return v.clone();
        }
        if self.abierto.as_ref().is_none_or(|a| a.0 != doc) {
            self.abierto = Some((doc.into(), lee(datos)));
        }
        let v = Arc::new(self.abierto.as_ref().and_then(|a| a.1.as_ref()).map(|p| letras(p, n as usize)).unwrap_or_default());
        self.letras.insert(k, v.clone());
        v
    }
    fn recibe(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        if let Some(t) = &mut self.taller {
            t.una(ctx);
        }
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
/// En el navegador no hay hilos: las páginas se dibujan de una en una entre fotograma y fotograma.
#[cfg(target_arch = "wasm32")]
struct Taller {
    cola: Receiver<Encargo>,
    sale: Sender<(Clave, u32, Option<Lienzo>)>,
    abierto: Option<(String, Option<Pdf>)>,
}
#[cfg(target_arch = "wasm32")]
impl Taller {
    fn una(&mut self, ctx: &egui::Context) {
        let Ok(e) = self.cola.try_recv() else { return };
        if self.abierto.as_ref().is_none_or(|a| a.0 != e.clave.0) {
            self.abierto = Some((e.clave.0.clone(), lee(&e.datos)));
        }
        let l = self.abierto.as_ref().and_then(|a| a.1.as_ref()).and_then(|p| dibuja(p, e.clave.1 as usize, (256 << e.nivel) as f32));
        let _ = self.sale.send((e.clave, e.nivel, l));
        ctx.request_repaint();
    }
}
#[cfg(not(target_arch = "wasm32"))]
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
