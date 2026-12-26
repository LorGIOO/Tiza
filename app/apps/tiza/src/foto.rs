//! Sacar el LaTeX de la imagen de una fórmula. Lo lee `crates/lector` en este equipo, en un hilo aparte: aquí se
//! elige la imagen, se recorta, se corrige el código y se copia o se pone en la pizarra.
use crate::kit;
use crate::mates::l;
use crate::modelo::{Cosa, Formula};
use crate::pizarra::Pizarra;
use crate::sistema::{self, Para};
use crate::theme::{self, Tokens};
use egui::{Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use image::RgbaImage;

/// Lo que cuenta el lector de un encargo.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Va {
    /// Falta rodear la fórmula: una página entera no se puede leer de una vez.
    Falta,
    /// Se está descargando, en tanto por ciento. Sólo en la web y la primera vez.
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code))]
    Baja(u32),
    Lee,
    /// Lo seguro que está, de 0 a 1, y el código.
    Hecho(f32, String),
    /// No hay nada que leer.
    Nada,
    Mal,
}
/// Ventana abierta.
pub(crate) struct Foto {
    img: Option<(RgbaImage, TextureHandle)>,
    /// Zona elegida, en fracciones de la imagen.
    zona: Option<Rect>,
    desde: Option<Pos2>,
    encargo: u64,
    va: Va,
    tex: String,
    /// Objeto de la pizarra del que sale, para poner la fórmula debajo.
    de: Option<u64>,
}
const ANCHO: f32 = 560.0;
/// Lado mayor con el que se guarda la imagen: de sobra para leer y para cualquier tarjeta gráfica.
const LADO: u32 = 4096;

/// Lee un archivo de imagen, derecho aunque la cámara lo guardara tumbado.
pub(crate) fn abre(b: &[u8]) -> Option<RgbaImage> {
    use image::ImageDecoder as _;
    let r = || image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok();
    let (w, h) = r()?.into_dimensions().ok()?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 120_000_000 {
        return None;
    }
    let mut d = r()?.into_decoder().ok()?;
    let gira = d.orientation().ok();
    let mut i = image::DynamicImage::from_decoder(d).ok()?;
    if let Some(g) = gira {
        i.apply_orientation(g);
    }
    Some(if w.max(h) > LADO { i.resize(LADO, LADO, image::imageops::FilterType::Triangle) } else { i }.into_rgba8())
}
impl Foto {
    fn de(ctx: &egui::Context, img: Option<RgbaImage>) -> Foto {
        let img = img.map(|i| {
            // La vista previa no necesita más de lo que se ve.
            let k = (1400.0 / i.width().max(i.height()) as f32).min(1.0);
            let v = if k < 1.0 { image::imageops::thumbnail(&i, ((i.width() as f32 * k) as u32).max(1), ((i.height() as f32 * k) as u32).max(1)) } else { i.clone() };
            let c = egui::ColorImage::from_rgba_unmultiplied([v.width() as usize, v.height() as usize], &v);
            (i, ctx.load_texture("foto de una formula", c, egui::TextureOptions::LINEAR))
        });
        Foto { img, zona: None, desde: None, encargo: 0, va: Va::Nada, tex: String::new(), de: None }
    }
}
impl Pizarra {
    /// Abre la ventana, vacía o ya con una imagen.
    pub fn abre_foto(&mut self, ctx: &egui::Context, img: Option<RgbaImage>, de: Option<u64>) {
        self.cierra_edicion();
        let mut f = Foto::de(ctx, img);
        f.de = de;
        if de.and_then(|i| self.item(i)).is_some_and(|i| matches!(i.cosa, Cosa::Pagina { .. })) {
            f.va = Va::Falta;
        } else {
            self.encarga(ctx, &mut f);
        }
        self.foto = Some(f);
    }
    /// La imagen o la página de PDF elegida en la pizarra.
    pub fn foto_de(&mut self, ctx: &egui::Context, id: u64) {
        use base64::Engine as _;
        let img = match self.item(id).map(|i| &i.cosa) {
            Some(Cosa::Imagen { datos }) => base64::engine::general_purpose::STANDARD.decode(datos.as_bytes()).ok().and_then(|b| abre(&b)),
            Some(Cosa::Pagina { doc, n, .. }) => self.docs.get(doc).and_then(|d| crate::pdf::lee(d)).and_then(|p| crate::pdf::dibuja(&p, *n as usize, 2400.0)).and_then(|z| RgbaImage::from_raw(z.w as u32, z.h as u32, z.rgba)),
            _ => None,
        };
        match img {
            Some(i) => self.abre_foto(ctx, Some(i), Some(id)),
            None => self.di(ctx, l("No se puede leer esta imagen", "Can't read this image")),
        }
    }
    /// Llega una imagen para la ventana, elegida, soltada o pegada.
    pub fn foto_nueva(&mut self, ctx: &egui::Context, b: &[u8]) {
        match abre(b) {
            Some(i) => self.abre_foto(ctx, Some(i), None),
            None => self.di(ctx, l("Ese archivo no es una imagen que se pueda leer", "That file isn't a readable image")),
        }
    }
    fn encarga(&mut self, ctx: &egui::Context, f: &mut Foto) {
        let Some((i, _)) = &f.img else { return };
        let (w, h) = (i.width() as f32, i.height() as f32);
        let r = f.zona.unwrap_or(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)));
        let c = image::imageops::crop_imm(i, (r.min.x * w) as u32, (r.min.y * h) as u32, ((r.width() * w) as u32).max(1), ((r.height() * h) as u32).max(1)).to_image();
        self.encargos += 1;
        f.encargo = self.encargos;
        f.va = Va::Lee;
        f.tex.clear();
        self.lector.lee(ctx, f.encargo, c);
    }
    pub fn ventana_foto(&mut self, ctx: &egui::Context, t: &Tokens, imagen: &mut Option<Vec<u8>>) {
        while let Some((n, va)) = self.lector.dice() {
            if let Some(f) = self.foto.as_mut().filter(|f| f.encargo == n) {
                if let Va::Hecho(_, s) = &va {
                    f.tex.clone_from(s);
                }
                f.va = va;
            }
        }
        if self.foto.is_none() {
            return;
        }
        if let Some(b) = imagen.take() {
            self.foto_nueva(ctx, &b);
        }
        for f in ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files)) {
            sistema::suelta(ctx, &self.cola, Para::Foto, f);
        }
        let Some(mut f) = self.foto.take() else { return };
        let (mut cierra, mut otra, mut pon, mut relee) = (false, false, false, false);
        let m = egui::Modal::new(Id::unique("foto de una formula")).frame(kit::marco(t).inner_margin(18)).show(ctx, |ui| {
            ui.set_width(ANCHO.min(self.vista.width() - 60.0));
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(l("Código de una imagen", "Code from an image")).font(theme::semibold(15.0)).color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| cierra = kit::boton(ui, "cerrar", l("Cerrar", "Close"), false, 26.0).clicked());
            });
            if f.img.is_none() {
                otra = hueco(ui, t);
                return;
            }
            relee = vista(ui, t, &mut f, (self.vista.height() - 330.0).clamp(90.0, 300.0));
            resultado(ui, t, &mut f);
            let corto = ui.available_width() < 430.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let w = (ui.available_width() - 12.0) / 3.0;
                ui.add_enabled_ui(!f.tex.trim().is_empty(), |ui| {
                    pon = kit::texto(ui, if corto { l("Poner", "Place") } else { l("Poner en la pizarra", "Put on the board") }, true, w).clicked();
                    if kit::texto(ui, if corto { l("Copiar", "Copy") } else { l("Copiar el código", "Copy the code") }, false, w).clicked() {
                        ctx.copy_text(f.tex.trim().to_string());
                        self.di(ctx, l("Código copiado", "Code copied"));
                    }
                });
                otra = kit::texto(ui, l("Otra imagen…", "Another image…"), false, w).clicked();
            });
        });
        if otra {
            sistema::pide(ctx, &self.cola, Para::Foto, &[(l("Imágenes", "Images"), &crate::importa::IMAGENES)], false);
        }
        if relee {
            self.encarga(ctx, &mut f);
        }
        if pon {
            let p = f.de.and_then(|i| self.item(i)).map_or_else(|| self.cruz.unwrap_or_else(|| self.cam().de(self.libre.center())), |i| i.rect().left_bottom() + vec2(0.0, 40.0));
            // Un renglón: la fórmula no lleva saltos.
            let tex = f.tex.split_whitespace().collect::<Vec<_>>().join(" ");
            let id = self.agrega(Rect::from_min_size(p - vec2(0.0, 20.0), vec2(20.0, 30.0)), Cosa::Mate(Formula { tex, ..Formula::default() }));
            self.sel = vec![id];
            self.cruz = None;
        } else if !cierra && !m.should_close() {
            self.foto = Some(f);
        }
    }
}
/// Sitio para la imagen cuando todavía no hay. `true` si se quiere elegir un archivo.
fn hueco(ui: &mut Ui, t: &Tokens) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 210.0), Sense::click());
    let encima = resp.hovered() || ui.input(|i| !i.raw.hovered_files.is_empty());
    ui.painter().rect(r, 10.0, if encima { t.hover } else { t.input }, Stroke::NONE, StrokeKind::Inside);
    let e = Stroke::new(1.0, if encima { t.text_dim } else { t.border_strong });
    let q = r.shrink(0.5);
    ui.painter().extend(egui::Shape::dashed_line(&[q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom(), q.left_top()], e, 5.0, 4.0));
    crate::iconos::icono(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 42.0), Vec2::splat(30.0)), "foto", t.icon);
    ui.painter().text(r.center() + vec2(0.0, 2.0), Align2::CENTER_CENTER, l("Pulsa para elegir la imagen de una fórmula", "Click to choose an image of a formula"), theme::medium(14.0), t.text);
    let pie = if sistema::tactil() { l("Una foto o una captura", "A photo or a screenshot") } else { l("También puedes soltarla aquí o pegarla con Ctrl+V", "You can also drop it here or paste it with Ctrl+V") };
    ui.painter().text(r.center() + vec2(0.0, 25.0), Align2::CENTER_CENTER, pie, theme::regular(12.5), t.text_dim);
    ui.painter().text(r.center() + vec2(0.0, 45.0), Align2::CENTER_CENTER, l("La imagen no sale de este equipo", "The image never leaves this device"), theme::regular(12.5), t.text_dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l("Elegir una imagen", "Choose an image")));
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
/// La imagen, con la zona elegida. `true` si ha cambiado la zona.
fn vista(ui: &mut Ui, t: &Tokens, f: &mut Foto, alto: f32) -> bool {
    let Some((img, tex)) = &f.img else { return false };
    let (w, h) = (img.width() as f32, img.height() as f32);
    // El hueco se ajusta a la imagen: una fórmula de un renglón no necesita tanto alto.
    let alto = alto.min(((ui.available_width() - 16.0) / w).min(2.0) * h + 16.0).max(90.0);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::click_and_drag());
    ui.painter().rect(r, 8.0, t.input, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let k = ((r.width() - 16.0) / w).min((r.height() - 16.0) / h).min(2.0);
    let q = Rect::from_center_size(r.center(), vec2(w, h) * k);
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter().image(tex.id(), q, uv, Color32::WHITE);
    let en = |p: Pos2| pos2(((p.x - q.min.x) / q.width()).clamp(0.0, 1.0), ((p.y - q.min.y) / q.height()).clamp(0.0, 1.0));
    let mut cambia = false;
    if resp.drag_started() {
        f.desde = ui.input(|i| i.pointer.press_origin()).map(en);
    }
    if let (Some(a), Some(p)) = (f.desde, resp.interact_pointer_pos()) {
        f.zona = Some(Rect::from_two_pos(a, en(p)));
        if resp.drag_stopped() {
            f.desde = None;
            // Un arrastre de nada no es una zona.
            f.zona = f.zona.filter(|z| z.width() * w >= 6.0 && z.height() * h >= 6.0);
            cambia = true;
        }
    } else if resp.clicked() && f.zona.take().is_some() {
        cambia = true;
    }
    if let Some(z) = f.zona {
        let a = |p: Pos2| q.min + p.to_vec2() * q.size();
        let z = Rect::from_min_max(a(z.min), a(z.max));
        let velo = Color32::from_black_alpha(130);
        for v in [Rect::from_min_max(q.min, pos2(q.max.x, z.min.y)), Rect::from_min_max(pos2(q.min.x, z.max.y), q.max), Rect::from_min_max(pos2(q.min.x, z.min.y), pos2(z.min.x, z.max.y)), Rect::from_min_max(pos2(z.max.x, z.min.y), pos2(q.max.x, z.max.y))] {
            ui.painter().rect_filled(v, 0.0, velo);
        }
        ui.painter().rect_stroke(z, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Outside);
        ui.painter().rect_stroke(z.expand(1.5), 0.0, Stroke::new(1.0, Color32::from_gray(40)), StrokeKind::Outside);
    }
    resp.on_hover_cursor(CursorIcon::Crosshair);
    let pie = if f.zona.is_some() { l("Pulsa en la imagen para volver a leerla entera.", "Click the image to read all of it again.") } else { l("Si hay más de una fórmula, arrastra para rodear la que quieres.", "If there is more than one formula, drag around the one you want.") };
    ui.label(egui::RichText::new(pie).font(theme::regular(12.0)).color(t.text_dim));
    cambia
}
/// Cómo queda la fórmula y su código, que se puede corregir.
fn resultado(ui: &mut Ui, t: &Tokens, f: &mut Foto) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::hover());
    ui.painter().rect(r, 8.0, t.lienzo, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let di = |s: &str| {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, s, theme::regular(13.0), t.text_dim);
    };
    match &f.va {
        Va::Baja(p) => di(&format!("{} {p} %", l("Preparando el lector, sólo la primera vez:", "Getting the reader ready, first time only:"))),
        Va::Falta => di(l("Rodea en la página la fórmula que quieres", "Drag around the formula you want on the page")),
        Va::Lee => {
            di(l("Leyendo…", "Reading…"));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        }
        Va::Nada => di(l("Aquí no se ve ninguna fórmula", "No formula to be seen here")),
        Va::Mal => di(l("No se ha podido leer. Comprueba la conexión y prueba otra vez", "Couldn't read it. Check the connection and try again")),
        Va::Hecho(..) if f.tex.trim().is_empty() => di(l("Aquí no se ve ninguna fórmula", "No formula to be seen here")),
        Va::Hecho(..) => {
            let c = crate::formula::compone(ui.ctx(), &f.tex, 22.0, t.text);
            let tam = vec2(c.w, c.asc + c.desc);
            let k = ((r.width() - 24.0) / tam.x.max(1.0)).min((r.height() - 14.0) / tam.y.max(1.0)).min(1.0);
            crate::mates::visor::pinta(&ui.painter().with_clip_rect(r), &c, pos2(r.center().x - tam.x * k / 2.0, r.center().y - tam.y * k / 2.0 + c.asc * k), k);
        }
    }
    if let Va::Hecho(seguro, _) = f.va {
        egui::ScrollArea::vertical().id_salt("codigo de la foto").max_height(84.0).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut f.tex).font(theme::mono(13.0)).desired_width(f32::INFINITY).desired_rows(2).margin(egui::Margin::symmetric(8, 6)));
        });
        let (s, c) = if seguro < 0.95 { (l("La imagen no se lee con claridad: revisa el código antes de usarlo.", "The image is hard to read: check the code before using it."), t.text) } else { (l("Compáralo con la imagen: puede haber confundido alguna letra.", "Compare it with the image: a letter may be wrong."), t.text_dim) };
        ui.label(egui::RichText::new(s).font(theme::regular(12.0)).color(c));
    }
}

// ---------------------------------------------------------------- el lector
#[cfg(not(target_arch = "wasm32"))]
type Encargo = (egui::Context, u64, RgbaImage);
/// Hilo que lee. No arranca hasta que hace falta.
#[derive(Default)]
pub(crate) struct Servicio {
    #[cfg(not(target_arch = "wasm32"))]
    canal: Option<(std::sync::mpsc::Sender<Encargo>, std::sync::mpsc::Receiver<(u64, Va)>)>,
    /// El último encargo: lo que se estuviera leyendo antes ya no interesa.
    #[cfg(not(target_arch = "wasm32"))]
    ultimo: std::sync::Arc<std::sync::atomic::AtomicU64>,
}
#[cfg(not(target_arch = "wasm32"))]
impl Servicio {
    fn lee(&mut self, ctx: &egui::Context, n: u64, img: RgbaImage) {
        use std::sync::atomic::Ordering::Relaxed;
        self.ultimo.store(n, Relaxed);
        let ultimo = self.ultimo.clone();
        let (tx, _) = self.canal.get_or_insert_with(|| {
            let (tx, cola) = std::sync::mpsc::channel::<Encargo>();
            let (sale, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut lector = None;
                for (ctx, n, img) in cola {
                    let vale = || ultimo.load(Relaxed) == n;
                    if !vale() {
                        continue;
                    }
                    if lector.is_none() {
                        lector = lector::Lector::propio().map_err(|e| log::warn!("lector: {e}")).ok();
                    }
                    let va = match lector.as_ref().map(|l| l.lee(&img, |_| vale())) {
                        Some(Ok(Some(x))) => Va::Hecho(x.seguro, x.tex),
                        Some(Ok(None)) => Va::Nada,
                        _ => Va::Mal,
                    };
                    if sale.send((n, va)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
            (tx, rx)
        });
        if tx.send((ctx.clone(), n, img)).is_err() {
            self.canal = None;
        }
    }
    fn dice(&mut self) -> Option<(u64, Va)> {
        self.canal.as_ref()?.1.try_recv().ok()
    }
}
#[cfg(target_arch = "wasm32")]
impl Servicio {
    fn lee(&mut self, _: &egui::Context, n: u64, img: RgbaImage) {
        sistema::lee_formula(n, &img);
    }
    fn dice(&mut self) -> Option<(u64, Va)> {
        let (n, que, valor, tex) = sistema::leido()?;
        Some((
            n,
            match que.as_str() {
                "baja" => Va::Baja(valor as u32),
                "lee" => Va::Lee,
                "hecho" => Va::Hecho(valor, tex),
                "nada" => Va::Nada,
                _ => Va::Mal,
            },
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lo_que_no_es_una_imagen_no_se_abre() {
        assert!(abre(b"").is_none() && abre(b"\x89PNG\r\n\x1a\nxx").is_none());
        let mut o = std::io::Cursor::new(vec![]);
        RgbaImage::new(5000, 10).write_to(&mut o, image::ImageFormat::Png).unwrap();
        assert_eq!(abre(o.get_ref()).unwrap().width(), LADO);
    }
}
