//! Imágenes paramétricas en la pizarra: cómo se pintan, su panel y la ventana donde se editan.
use crate::kit;
use crate::mates::l;
use crate::modelo::{AUTO, Cosa, a2, rgb, sobre};
use crate::nodos::{Clase, Nodo, Res};
use crate::parametrica::{self as par, Cuadro, Doc, El, Fuente, Hecho, Hijo, PLANTILLAS, UNIDADES, VACIA, Viva, cifra, sin_llaves};
use crate::pizarra::Pizarra;
use crate::sistema::{self, Para};
use crate::theme::{self, Tokens};
use egui::{Align2, Color32, CursorIcon, Id, Key, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// Un dibujo ya compuesto y su última imagen.
pub(crate) struct Visto {
    hecho: Arc<Hecho>,
    tinta: Color32,
    cuadro: Arc<Cuadro>,
    tex: Option<(u32, TextureHandle)>,
    /// La imagen es de este dibujo, y no del que había antes.
    al_dia: bool,
    /// Cuándo cambió por última vez.
    quieto: f64,
}
#[derive(Default)]
pub(crate) struct Taller {
    pub id: u64,
    /// Elemento elegido, por su orden en el código.
    sel: Option<usize>,
    codigo: bool,
    /// Casilla en la que había un número y lo que valía, por si se cambia por un nombre nuevo.
    habia: Option<(Option<Id>, String)>,
}
const PANEL: f32 = 372.0;

/// Lo que se puede cambiar de cada clase de elemento.
fn campos(n: &str) -> &'static [&'static str] {
    match n {
        "rect" => &["x", "y", "width", "height", "rx"],
        "circle" => &["cx", "cy", "r"],
        "ellipse" => &["cx", "cy", "rx", "ry"],
        "line" => &["x1", "y1", "x2", "y2"],
        "path" => &["d"],
        "polygon" | "polyline" => &["points"],
        "text" => &["x", "y", "font-size", "text-anchor"],
        "cota" => &["x1", "y1", "x2", "y2", "sep", "texto", "letra"],
        "image" => &["x", "y", "width", "height"],
        _ => &[],
    }
}
const PINTURA: [&str; 4] = ["fill", "fill-opacity", "stroke", "stroke-width"];
fn rotulo(a: &str) -> Option<&'static str> {
    Some(match a {
        "x" => "X",
        "y" => "Y",
        "width" => l("Ancho", "Width"),
        "height" => l("Alto", "Height"),
        "rx" => l("Radio X", "X radius"),
        "ry" => l("Radio Y", "Y radius"),
        "cx" => l("Centro X", "Centre X"),
        "cy" => l("Centro Y", "Centre Y"),
        "r" => l("Radio", "Radius"),
        "x1" => l("X inicial", "Start X"),
        "y1" => l("Y inicial", "Start Y"),
        "x2" => l("X final", "End X"),
        "y2" => l("Y final", "End Y"),
        "d" => l("Trazado", "Path"),
        "points" => l("Puntos", "Points"),
        "font-size" | "letra" => l("Tamaño de letra", "Text size"),
        "text-anchor" => l("Alineación", "Anchor"),
        "sep" => l("Separación", "Offset"),
        "texto" => l("Texto", "Text"),
        "fill" => l("Relleno", "Fill"),
        "fill-opacity" => l("Opacidad", "Opacity"),
        "stroke" => l("Línea", "Line"),
        "stroke-width" => l("Grosor", "Line width"),
        "transform" => l("Transformación", "Transform"),
        "for" => l("Repetir", "Repeat"),
        "if" => l("Sólo si", "Only if"),
        _ => return None,
    })
}
/// Lleva un solo número: se escribe sin llaves.
fn numerico(a: &str) -> bool {
    matches!(a, "x" | "y" | "width" | "height" | "rx" | "ry" | "cx" | "cy" | "r" | "x1" | "y1" | "x2" | "y2" | "font-size" | "letra" | "sep" | "grosor" | "fill-opacity" | "stroke-opacity" | "opacity" | "stroke-width")
}
fn nombre(e: &str) -> String {
    match e {
        "rect" => l("Rectángulo", "Rectangle"),
        "circle" => l("Círculo", "Circle"),
        "ellipse" => l("Elipse", "Ellipse"),
        "line" => l("Línea", "Line"),
        "path" => l("Trazado", "Path"),
        "polygon" => l("Polígono", "Polygon"),
        "polyline" => l("Polilínea", "Polyline"),
        "text" => l("Texto", "Text"),
        "cota" => l("Cota", "Dimension"),
        "g" => l("Grupo", "Group"),
        "use" => l("Copia", "Copy"),
        "image" => l("Imagen", "Image"),
        e => return format!("<{e}>"),
    }
    .into()
}
/// El código con un trozo cambiado.
fn cambia(s: &str, r: Range<usize>, por: &str) -> Fuente {
    match (s.get(..r.start), s.get(r.end..)) {
        (Some(a), Some(b)) => format!("{a}{por}{b}").as_str().into(),
        _ => s.into(),
    }
}
/// Pone un atributo, o lo quita si queda vacío.
fn atributo(s: &str, e: &El, n: &str, valor: &str) -> Fuente {
    match e.atr.iter().find(|a| a.nombre == n) {
        Some(a) if valor.trim().is_empty() => {
            let r = a.todo.clone();
            let antes = s.get(..r.start).map_or(r.start, |q| q.trim_end().len());
            cambia(s, antes..r.end, "")
        }
        Some(a) => cambia(s, a.todo.clone(), &format!("{n}=\"{}\"", cifra(valor))),
        None if valor.trim().is_empty() => s.into(),
        None => {
            // Detrás del último, para que se lean en el orden en que se pusieron.
            let en = e.atr.iter().map(|a| a.todo.end).max().unwrap_or(e.tras);
            cambia(s, en..en, &format!(" {n}=\"{}\"", cifra(valor)))
        }
    }
}
/// Pone el valor de partida de una medida, o la declara si no lo estaba.
fn medida(s: &str, d: &Doc, n: &str, valor: &str) -> Fuente {
    if let Some(m) = d.medidas.iter().find(|m| m.nombre == n) {
        return cambia(s, m.r.clone(), &cifra(valor));
    }
    let en = if d.raiz.abre > 0 { d.raiz.abre } else { d.raiz.elementos().next().map_or(0, |e| e.abre) };
    cambia(s, en..en, &format!("\n  <param name=\"{}\" value=\"{}\"/>", cifra(&n.replace(['{', '}', '\\'], "")), cifra(valor)))
}
fn busca<'a>(e: &'a El, f: &dyn Fn(&El) -> bool) -> Option<&'a El> {
    e.elementos().find_map(|x| if f(x) { Some(x) } else { busca(x, f) })
}
/// «300 mm» → número y unidad.
fn parte(s: &str) -> Option<(f64, String)> {
    let s = s.trim();
    let n = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-'))).unwrap_or(s.len());
    let u = s[n..].trim();
    (!u.contains([' ', '(', '+'])).then_some(())?;
    Some((s[..n].parse().ok()?, u.to_string()))
}

impl Pizarra {
    // ------------------------------------------------------------ en la pizarra
    /// Pone una imagen paramétrica con el tamaño que pide su dibujo.
    pub fn nueva_parametrica(&mut self, viva: Viva, en: Option<Pos2>) -> u64 {
        let mut n = Nodo::nuevo(Clase::Dibujo, String::new());
        let suelta = viva.solo;
        n.viva = Some(viva);
        let r = crate::nodos::calcula(&mut self.calc.ambito.clone(), 0, &n);
        let a = r.hecho.as_ref().map_or(1.0, |h| Cuadro::nuevo(h, Color32::BLACK).aspecto);
        let tam = vec2((300.0 * a).clamp(60.0, 520.0), (520.0 / a).clamp(60.0, 300.0));
        let tam = if suelta { tam } else { tam.max(vec2(200.0, 160.0)) + vec2(60.0, 36.0) };
        self.cruz = en.or(self.cruz);
        let id = self.nuevo_grande(Cosa::Nodo(n), tam);
        self.pon_panel(true);
        id
    }
    /// El dibujo de una caja, compuesto con la tinta dada.
    fn compuesto(&mut self, id: u64, h: &Arc<Hecho>, tinta: Color32, ahora: f64) -> &mut Visto {
        let x = self.cuadros.entry(id).or_insert_with(|| Visto { hecho: h.clone(), tinta, cuadro: Arc::new(Cuadro::nuevo(h, tinta)), tex: None, al_dia: false, quieto: 0.0 });
        if x.tinta != tinta || !Arc::ptr_eq(&x.hecho, h) && x.hecho != *h {
            (x.cuadro, x.hecho, x.tinta, x.al_dia, x.quieto) = (Arc::new(Cuadro::nuevo(h, tinta)), h.clone(), tinta, false, ahora);
        }
        x
    }
    /// Pinta el dibujo de una caja en `q`. Devuelve el sitio que ocupa.
    pub fn pinta_viva(&mut self, p: &Painter, q: Rect, id: u64, n: &Nodo, res: Option<&Arc<Hecho>>, fondo: Color32, exporta: bool) -> Option<Rect> {
        let (viva, h) = (n.viva.as_ref()?, res?);
        let base = viva.papel.map_or(fondo, rgb);
        let x = self.compuesto(id, h, sobre(AUTO, base), p.ctx().input(|i| i.time));
        let c = x.cuadro.clone();
        c.arbol.as_ref()?;
        let r = c.sitio(q);
        if viva.papel.is_some() {
            p.rect_filled(r, 0.0, base);
        }
        if exporta {
            return Some(r);
        }
        let ppp = p.ctx().pixels_per_point();
        let pide = ((r.width() * ppp).round() as u32).clamp(4, 4096);
        // Un dibujo con muchas piezas se pinta a menos tamaño mientras algo se mueve, y nítido al parar.
        let grande = c.partes.len() > 700;
        let mueve = grande && p.ctx().input(|i| i.pointer.any_down() || i.time - x.quieto < 0.25 || i.zoom_delta() != 1.0 || i.smooth_scroll_delta() != Vec2::ZERO);
        let vale = x.tex.as_ref().is_some_and(|t| x.al_dia && t.0.abs_diff(pide) <= pide / 60);
        if !vale && (!mueve || !x.al_dia || x.tex.is_none()) {
            let w = if mueve { (pide / 3).clamp(4, 420) } else { pide };
            let img = c.imagen(w)?;
            match &mut x.tex {
                Some(t) => {
                    t.0 = w;
                    t.1.set(img, egui::TextureOptions::LINEAR);
                }
                None => x.tex = Some((w, p.ctx().load_texture(format!("viva{id}"), img, egui::TextureOptions::LINEAR))),
            }
            x.al_dia = true;
        }
        if mueve {
            p.ctx().request_repaint_after(std::time::Duration::from_millis(260));
        }
        // En píxeles enteros, para que las líneas finas no se emborronen.
        let r = Rect::from_min_size(pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp), r.size());
        p.image(x.tex.as_ref()?.1.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        Some(r)
    }
    /// El dibujo de una caja en contornos y, si no se puede, en imagen.
    pub fn viva_exportada(&mut self, id: u64, q: Rect, fondo: Color32, t: &Tokens) -> Option<(Rect, Result<Vec<par::Camino>, egui::ColorImage>)> {
        let Cosa::Nodo(n) = self.item(id)?.cosa.clone() else { return None };
        let f = self.cajas.get(&id)?.fig?;
        let h = self.calc.nodos.get(&id)?.hecho.clone()?;
        let base = n.viva.as_ref()?.papel.map_or(if n.suelta() { fondo } else { crate::nodos::cuerpo(&n, t) }, rgb);
        let c = self.compuesto(id, &h, sobre(AUTO, base), 0.0).cuadro.clone();
        let r = c.sitio(Rect::from_min_max(q.min + f.min.to_vec2(), q.min + f.max.to_vec2()));
        Some((r, match c.caminos(r) {
            Some(v) => Ok(v),
            None => Err(c.imagen((r.width() * 3.0) as u32)?),
        }))
    }

    // ------------------------------------------------------------ medidas
    /// Un cambio de lo que se está escribiendo en una casilla es un solo paso atrás.
    fn recuerda_campo(&mut self, ctx: &egui::Context) {
        let f = ctx.memory(|m| m.focused());
        if f.is_none() || self.tocado != f {
            self.recuerda();
        }
        self.tocado = f;
    }
    /// Lista de medidas del dibujo, con de dónde viene cada una.
    fn medidas(&mut self, ui: &mut Ui, id: u64, n: &mut Nodo, t: &Tokens) {
        let Some(viva) = &mut n.viva else { return };
        let doc = par::lee(&viva.fuente);
        kit::rotulo(ui, l("Medidas", "Measures"));
        let puertos = self.calc.nodos.get(&id).map(|r| r.puertos.clone()).unwrap_or_default();
        if puertos.is_empty() {
            ui.label(egui::RichText::new(l("Este dibujo aún no tiene ninguna. Al editarlo, escribe un nombre, como b, donde haya un número.", "This drawing has none yet. While editing it, type a name, such as b, where there's a number.")).font(theme::regular(12.0)).color(t.text_dim));
        }
        for (p, e) in &puertos {
            let m = doc.medidas.iter().find(|m| m.nombre == *p);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 29.0), Sense::hover());
            let g = crate::mates::visor::compone(ui.ctx(), &crate::mates::caja::lee(&crate::formula::arregla(p)), 14.5, t.text, false);
            crate::mates::visor::pinta(ui.painter(), &g, r.left_center() + vec2(2.0, 5.0), 1.0);
            let q = Rect::from_min_max(pos2(r.max.x - 180.0, r.min.y), r.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(q).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                if matches!(e, 1 | 2) {
                    ui.label(egui::RichText::new(if *e == 2 { l("de otra caja", "from another box") } else { l("de la pizarra", "from the board") }).font(theme::regular(12.0)).color(t.text_dim));
                    return;
                }
                let mut s = m.map_or(String::new(), |m| m.valor.clone());
                let c = kit::campo(ui, ("medida", id, p), &mut s, l("Valor, como 30 cm", "Value, such as 30 cm"), true, 180.0);
                if c.changed() {
                    viva.fuente = medida(&viva.fuente, &doc, p, &s);
                }
            });
        }
    }
    /// Panel de una imagen paramétrica elegida en la pizarra.
    pub fn panel_viva(&mut self, ui: &mut Ui, id: u64, t: &Tokens) {
        let Some(Cosa::Nodo(antes)) = self.item(id).map(|i| i.cosa.clone()) else { return };
        let mut n = antes.clone();
        if kit::texto(ui, l("Editar el dibujo", "Edit the drawing"), true, ui.available_width()).clicked() {
            self.abre_taller(id);
            return;
        }
        ui.add_space(6.0);
        self.medidas(ui, id, &mut n, t);
        let libres: Vec<String> = self.calc.nodos.get(&id).map(|r| r.puertos.iter().filter(|p| matches!(p.1, 0 | 3)).map(|p| p.0.clone()).collect()).unwrap_or_default();
        if !libres.is_empty() {
            ui.add_space(3.0);
            ui.label(egui::RichText::new(l("Una caja conectada por cada medida:", "One connected box per measure:")).font(theme::regular(12.0)).color(t.text_dim));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let w = (ui.available_width() - 5.0) / 2.0;
                for (c, s) in [(Clase::Dato, l("Datos", "Values")), (Clase::Deslizador, l("Deslizadores", "Sliders"))] {
                    if kit::texto(ui, s, true, w).clicked() {
                        self.cajas_de(id, &libres, c);
                    }
                }
            });
        }
        // Las cajas nuevas ya están conectadas: lo de aquí se aplica sobre ellas.
        let Some(Cosa::Nodo(ahora)) = self.item(id).map(|i| i.cosa.clone()) else { return };
        n.entradas = ahora.entradas.clone();
        ui.add_space(6.0);
        if let Some(v) = &mut n.viva {
            kit::rotulo(ui, l("Dibujo", "Drawing"));
            kit::fila(ui, l("Una unidad es", "One unit is"), |ui| {
                let k = UNIDADES.iter().map(|u| u.0).collect::<Vec<_>>();
                if let Some(i) = kit::lista(ui, &v.unidad.clone(), 74.0, &k) {
                    v.unidad = k[i].into();
                }
            });
            for (s, x, e) in [(l("Ancho total", "Total width"), &mut v.ancho, "b"), (l("Alto total", "Total height"), &mut v.alto, "h")] {
                kit::fila(ui, s, |ui| kit::campo(ui, ("total", id, e), x, l("Libre", "Free"), true, 112.0));
            }
            if v.ancho.trim().is_empty() != v.alto.trim().is_empty() {
                ui.label(egui::RichText::new(l("Escribe los dos para estirar el dibujo entero", "Fill in both to stretch the whole drawing")).font(theme::regular(11.5)).color(t.text_dim));
            }
            kit::fila(ui, l("Papel", "Paper"), |ui| {
                if let Some(c) = kit::color(ui, l("Color del papel", "Paper colour"), v.papel, true, false) {
                    v.papel = c;
                }
            });
            kit::fila(ui, l("Ajustar el marco", "Fit the frame"), |ui| kit::interruptor(ui, &mut v.encaja, "encaja"));
            kit::fila(ui, l("Sin la caja", "Without the box"), |ui| kit::interruptor(ui, &mut v.solo, "solo"));
        }
        if !n.suelta() {
            kit::fila(ui, l("Color de la caja", "Box colour"), |ui| {
                if let Some(c) = kit::color(ui, l("Color de la caja", "Box colour"), n.color, true, false) {
                    n.color = c;
                }
            });
        }
        if n != ahora {
            self.recuerda_campo(ui.ctx());
            if let Some(Cosa::Nodo(x)) = self.muta(id).map(|i| &mut i.cosa) {
                *x = n;
            }
        }
        if let Some(e) = self.calc.nodos.get(&id).and_then(|r| r.error.as_ref()) {
            ui.label(egui::RichText::new(e).font(theme::regular(12.0)).color(crate::mates::ERROR));
        }
    }
    /// Pone a la izquierda una caja por cada medida, conectada a su entrada.
    pub fn cajas_de(&mut self, id: u64, medidas: &[String], clase: Clase) {
        let Some((r, Cosa::Nodo(n))) = self.item(id).map(|i| (i.rect(), i.cosa.clone())) else { return };
        let doc = n.viva.as_ref().map(|v| par::lee(&v.fuente));
        let (ancho, paso) = if clase == Clase::Dato { (150.0, 92.0) } else { (190.0, 108.0) };
        // De arriba abajo y, si son muchas, en varias columnas, centradas con el dibujo.
        let filas = medidas.len().clamp(1, 8);
        let alto = filas as f32 * paso - 22.0;
        self.recuerda();
        let mut todo = r;
        for (k, m) in medidas.iter().enumerate() {
            let valor = doc.as_ref().and_then(|d| d.medidas.iter().find(|x| x.nombre == *m)).map_or("1".to_string(), |x| x.valor.clone());
            let (col, fila) = (k / filas, k % filas);
            let cols = medidas.len().div_ceil(filas);
            let p = r.min + vec2((cols - col) as f32 * -(ancho + 40.0) - 50.0, (r.height() - alto) / 2.0 + fila as f32 * paso);
            let nombre = self.nombre_libre(m, 0);
            let mut b = Nodo::nuevo(clase, nombre);
            match parte(&valor).filter(|_| clase == Clase::Deslizador) {
                Some((x, u)) => {
                    let entero = u.is_empty() && x.fract() == 0.0;
                    let tope = if entero { (x * 3.0).max(10.0) } else { par::redondo(x * 3.0) };
                    (b.min, b.max) = if x < 0.0 { (tope, 0.0) } else if entero { (1.0f64.min(x), tope) } else { (0.0, tope.max(1e-6)) };
                    b.paso = if entero { 1.0 } else { par::redondo(tope.abs() / 100.0) };
                    (b.valor, b.unidad) = (x, u);
                }
                None => {
                    b.clase = Clase::Dato;
                    b.tex = valor;
                }
            }
            let de = self.nuevo_id();
            let i = crate::modelo::Item { id: de, pos: a2(p), tam: [ancho, 70.0], fijo: false, ficha: None, cosa: Cosa::Nodo(b) };
            todo |= i.rect();
            self.capa_mut().items.push(Arc::new(i));
            if let Some(Cosa::Nodo(n)) = self.muta(id).map(|i| &mut i.cosa) {
                n.entradas.retain(|c| c.puerto != *m);
                n.entradas.push(crate::nodos::Cable { puerto: m.clone(), de });
            }
        }
        // Que se vean las cajas nuevas, aunque la ventana sea pequeña.
        let cam = self.cam();
        if !self.libre.contains_rect(cam.r(todo)) {
            self.encuadra_en(Some(todo), cam.zoom.max(0.04));
        }
    }

    // ------------------------------------------------------------ barra
    pub fn elige_dibujo(&mut self, ctx: &egui::Context) {
        let en = self.sitio_archivo();
        sistema::pide(ctx, &self.cola, Para::Importar(en), &[(l("SVG o HTML", "SVG or HTML"), &["svg", "html", "htm"])], false);
    }
    /// Dibujos de partida, con su aspecto. `Some` con el código del elegido.
    pub fn muestrario(&mut self, ui: &mut Ui) -> Option<&'static str> {
        let t = Tokens::get(ui.ctx());
        let mut o = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            let w = ((ui.available_width() - 12.0) / 3.0).floor();
            for (k, (es, en, s)) in PLANTILLAS.into_iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(w, 104.0), Sense::click());
                ui.painter().rect(r, 8.0, if resp.hovered() { t.hover } else { t.menu }, Stroke::new(1.0, t.border), StrokeKind::Inside);
                let x = self.muestras.entry((k, t.dark)).or_insert_with(|| {
                    let mut n = Nodo::nuevo(Clase::Dibujo, String::new());
                    n.viva = Some(Viva::de(s));
                    let r: Res = crate::nodos::calcula(&mut nucleo::Hoja::new(), 0, &n);
                    let c = Cuadro::nuevo(&r.hecho.unwrap_or_default(), t.text);
                    let img = c.imagen((176.0 * c.aspecto.min(1.0)) as u32 * 2).unwrap_or_else(|| egui::ColorImage::filled([1, 1], Color32::TRANSPARENT));
                    (c.aspecto, ui.ctx().load_texture(format!("muestra{k}"), img, egui::TextureOptions::LINEAR))
                });
                let q = Rect::from_min_max(r.min + vec2(8.0, 8.0), r.max - vec2(8.0, 24.0));
                let a = q.width().min(q.height() * x.0);
                ui.painter().image(x.1.id(), Rect::from_center_size(q.center(), vec2(a, a / x.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                let s2 = l(es, en);
                ui.painter().text(pos2(r.center().x, r.max.y - 13.0), Align2::CENTER_CENTER, s2, theme::regular(11.0), t.text);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, s2));
                if resp.clicked() {
                    o = Some(s);
                }
            }
        });
        o
    }
    pub fn menu_parametrica(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 5.0;
        let t = Tokens::get(ui.ctx());
        ui.label(egui::RichText::new(l("Imagen paramétrica", "Parametric image")).font(theme::medium(13.0)).color(t.text));
        ui.label(egui::RichText::new(l("Un dibujo que toma sus medidas de las cajas y las fórmulas.", "A drawing that takes its measures from boxes and formulas.")).font(theme::regular(11.5)).color(t.text_dim));
        ui.add_space(2.0);
        if let Some(s) = self.muestrario(ui) {
            self.nueva_parametrica(Viva::de(s), None);
            ui.close();
        }
        ui.add_space(2.0);
        if crate::marcos::ficha(ui, "abrir", l("Abrir un SVG o un HTML…", "Open an SVG or HTML…"), l("También vale arrastrarlo o pegar su código", "You can also drop it or paste its code"), false).clicked() {
            self.elige_dibujo(&ui.ctx().clone());
            ui.close();
        }
        if crate::marcos::ficha(ui, "editar", l("Empezar uno nuevo", "Start a new one"), l("Rectángulos, círculos, textos y cotas", "Rectangles, circles, text and dimensions"), false).clicked() {
            let id = self.nueva_parametrica(Viva::de(VACIA), None);
            self.abre_taller(id);
            ui.close();
        }
    }

    // ------------------------------------------------------------ ventana
    pub fn abre_taller(&mut self, id: u64) {
        if self.item(id).is_some_and(|i| matches!(&i.cosa, Cosa::Nodo(n) if n.viva.is_some())) {
            self.cierra_edicion();
            self.sel = vec![id];
            self.taller = Some(Taller { id, ..Taller::default() });
        }
    }
    /// Pinta la ventana en `r`. `false` cuando se cierra.
    pub fn muestra_taller(&mut self, ui: &mut Ui, r: Rect, e: &mut Taller) -> bool {
        let Some(Cosa::Nodo(antes)) = self.item(e.id).map(|i| i.cosa.clone()) else { return false };
        if antes.viva.is_none() {
            return false;
        }
        let t = Tokens::get(ui.ctx());
        let mut n = antes.clone();
        let fondo = self.fondo(t.lienzo);
        ui.painter().rect_filled(r, 0.0, fondo);
        ui.interact(r, Id::unique("taller"), Sense::click_and_drag());
        let barra = Rect::from_min_size(r.min, vec2(r.width(), 42.0));
        ui.painter().rect_filled(barra, 0.0, t.ribbon);
        ui.painter().hline(barra.x_range(), barra.max.y, Stroke::new(1.0, t.border));
        let mut sigue = true;
        ui.scope_builder(egui::UiBuilder::new().max_rect(barra.shrink2(vec2(10.0, 6.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| sigue = self.barra_taller(ui, e, &mut n, &t));
        let mut cuerpo = Rect::from_min_max(pos2(r.min.x, barra.max.y + 1.0), r.max);
        let p = Rect::from_min_max(cuerpo.min, pos2(cuerpo.min.x + PANEL.min(r.width() * 0.45), cuerpo.max.y));
        ui.painter().rect_filled(p, 0.0, t.panel);
        ui.painter().vline(p.max.x, p.y_range(), Stroke::new(1.0, t.border));
        ui.scope_builder(egui::UiBuilder::new().max_rect(p.shrink2(vec2(12.0, 10.0))), |ui| {
            egui::ScrollArea::vertical().id_salt("taller panel").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(ui.available_width() - 4.0);
                self.elemento(ui, e, &mut n, &t);
                ui.add_space(8.0);
                self.medidas(ui, e.id, &mut n, &t);
                if let Some(e) = self.calc.nodos.get(&e.id).and_then(|r| r.error.as_ref()) {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(e).font(theme::regular(12.0)).color(crate::mates::ERROR));
                }
            });
        });
        cuerpo.min.x = p.max.x + 1.0;
        if e.codigo {
            let w = (cuerpo.width() * 0.5).clamp(200.0, 760.0);
            let q = Rect::from_min_max(pos2(cuerpo.max.x - w, cuerpo.min.y), cuerpo.max);
            ui.painter().rect_filled(q, 0.0, t.panel);
            ui.painter().vline(q.min.x, q.y_range(), Stroke::new(1.0, t.border));
            ui.scope_builder(egui::UiBuilder::new().max_rect(q.shrink(6.0)), |ui| codigo(ui, e, &mut n, &t));
            cuerpo.max.x = q.min.x;
        }
        // Un nombre nuevo en el sitio de un número empieza valiendo ese número.
        if let Some((_, valor)) = e.habia.take_if(|h| ui.ctx().memory(|m| m.focused()) != h.0)
            && let Some(v) = &mut n.viva
            && let Some(p) = self.calc.nodos.get(&e.id).and_then(|r| r.puertos.iter().find(|p| p.1 == 0))
        {
            v.fuente = medida(&v.fuente, &par::lee(&v.fuente), &p.0, &valor);
        }
        self.vista_taller(ui, cuerpo.shrink(34.0), e, &n, fondo, &t);
        // Declarar una medida pone un elemento por delante de todos los demás.
        let cuantas = |n: &Nodo| n.viva.as_ref().map_or(0, |v| par::lee(&v.fuente).medidas.len());
        if n != antes && cuantas(&n) == cuantas(&antes) + 1 {
            e.sel = e.sel.map(|k| k + 1);
        }
        // La primera medida le da a la imagen su caja, con las entradas a la vista.
        let vacia = |n: &Nodo| n.viva.as_ref().is_none_or(|v| v.puertos().is_empty());
        let crece = n != antes && n.suelta() && antes.suelta() && vacia(&antes) && !vacia(&n);
        if let Some(v) = n.viva.as_mut().filter(|_| crece) {
            v.solo = false;
        }
        let hay = self.item(e.id).map(|i| i.cosa.clone());
        if n != antes && hay == Some(Cosa::Nodo(antes)) {
            self.recuerda_campo(ui.ctx());
            if let Some(i) = self.muta(e.id) {
                i.cosa = Cosa::Nodo(n);
                if crece {
                    i.tam = [i.tam[0] + 50.0, i.tam[1] + 36.0];
                }
            }
        }
        let escribe = ui.ctx().memory(|m| m.focused().is_some());
        if !escribe && !egui::Popup::is_any_open(ui.ctx()) {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
                if e.sel.is_some() { e.sel = None } else { sigue = false }
            }
            if e.sel.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Delete) || i.consume_key(egui::Modifiers::NONE, Key::Backspace)) {
                self.quita_elemento(e);
            }
        }
        sigue
    }
    fn quita_elemento(&mut self, e: &mut Taller) {
        let Some(k) = e.sel.take() else { return };
        self.recuerda();
        if let Some(Cosa::Nodo(Nodo { viva: Some(v), .. })) = self.muta(e.id).map(|i| &mut i.cosa)
            && let Some(x) = busca(&par::lee(&v.fuente).raiz, &|x| x.k == k)
        {
            v.fuente = cambia(&v.fuente, x.todo.clone(), "");
        }
    }
    fn barra_taller(&mut self, ui: &mut Ui, e: &mut Taller, n: &mut Nodo, t: &Tokens) -> bool {
        let mut sigue = true;
        ui.spacing_mut().item_spacing.x = 3.0;
        for (r, ic, tip) in [(false, "deshacer", l("Deshacer (Ctrl+Z)", "Undo (Ctrl+Z)")), (true, "rehacer", l("Rehacer (Ctrl+Y)", "Redo (Ctrl+Y)"))] {
            let puede = self.puede(r);
            let tecla = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, if r { Key::Y } else { Key::Z }));
            if (ui.add_enabled_ui(puede, |ui| kit::boton(ui, ic, tip, false, 29.0)).inner.clicked() || tecla && puede) && sigue {
                self.deshace(r);
                self.tocado = None;
                match self.item(e.id).map(|i| &i.cosa) {
                    Some(Cosa::Nodo(x)) => *n = x.clone(),
                    _ => sigue = false,
                }
            }
        }
        let separa = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(9.0, 29.0), Sense::hover());
            ui.painter().vline(r.center().x, r.shrink(5.0).y_range(), Stroke::new(1.0, t.border));
        };
        separa(ui);
        if let Some(v) = &mut n.viva {
            let doc = par::lee(&v.fuente);
            let cierra = doc.raiz.cierra;
            if !doc.html && cierra > 0 {
                let m = self.cuadros.get(&e.id).map_or(Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0)), |x| x.cuadro.marco);
                let u = |x: f32| format!("{:.0}", x);
                let (c, z) = (m.center(), m.width().max(m.height()));
                let g = u((z / 160.0).max(1.0));
                let traz = format!("stroke=\"currentColor\" stroke-width=\"{g}\"");
                for (ic, tip, s) in [
                    ("rectangulo", l("Añadir un rectángulo", "Add a rectangle"), format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" {traz}/>", u(c.x - z / 8.0), u(c.y - z / 12.0), u(z / 4.0), u(z / 6.0))),
                    ("circulo", l("Añadir un círculo", "Add a circle"), format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" {traz}/>", u(c.x), u(c.y), u(z / 10.0))),
                    ("linea", l("Añadir una línea", "Add a line"), format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" {traz}/>", u(c.x - z / 6.0), u(c.y), u(c.x + z / 6.0), u(c.y))),
                    ("texto", l("Añadir un texto", "Add text"), format!("<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"currentColor\">{}</text>", u(c.x), u(c.y), u(z / 18.0), l("Texto", "Text"))),
                    ("cota", l("Añadir una cota", "Add a dimension"), format!("<cota x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" letra=\"{}\"/>", u(c.x - z / 6.0), u(c.y), u(c.x + z / 6.0), u(c.y), u(z / 18.0))),
                ] {
                    if kit::boton(ui, ic, tip, false, 29.0).clicked() {
                        // Se numeran en orden: el nuevo es el último de los de dentro.
                        v.fuente = cambia(&v.fuente, cierra..cierra, &format!("  {s}\n"));
                        let d = par::lee(&v.fuente);
                        e.sel = d.raiz.elementos().map(|x| x.k).max();
                        self.tocado = None;
                    }
                }
                separa(ui);
            }
        }
        if kit::boton(ui, "codigo", l("Ver y cambiar el código", "Show and edit the code"), e.codigo, 29.0).clicked() {
            e.codigo = !e.codigo;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if kit::boton(ui, "cerrar", l("Volver a la pizarra (Esc)", "Back to the board (Esc)"), false, 29.0).clicked() {
                sigue = false;
            }
            if kit::boton(ui, "exportar", l("Guardar el SVG con sus medidas", "Save the SVG with its measures"), false, 29.0).clicked()
                && let Some(v) = &n.viva
            {
                let ext = if par::lee(&v.fuente).html || !v.fuente.contains("<svg") { "html" } else { "svg" };
                let hecho = sistema::guarda(&format!("{}.{ext}", l("dibujo", "drawing")), &ext.to_uppercase(), ext, v.fuente.as_bytes());
                if matches!(hecho, sistema::Guardado::Mal) {
                    self.di(ui.ctx(), l("No se ha podido guardar", "Couldn't save"));
                }
            }
        });
        sigue
    }
    /// Propiedades del elemento elegido.
    fn elemento(&mut self, ui: &mut Ui, e: &mut Taller, n: &mut Nodo, t: &Tokens) {
        let Some(v) = &mut n.viva else { return };
        let doc = par::lee(&v.fuente);
        let Some(x) = e.sel.and_then(|k| busca(&doc.raiz, &|x| x.k == k)) else {
            e.sel = None;
            kit::rotulo(ui, l("Partes", "Parts"));
            ui.label(egui::RichText::new(l("Pulsa una parte del dibujo para cambiarla. Donde haya un número puedes escribir una medida o una cuenta, como b o h/2 - 5.", "Click a part of the drawing to change it. Where there's a number you can type a measure or a calculation, such as b or h/2 - 5.")).font(theme::regular(12.0)).color(t.text_dim));
            return;
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(nombre(&x.nombre)).font(theme::medium(14.0)).color(t.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::boton(ui, "borrar", l("Quitar esta parte (Supr)", "Remove this part (Del)"), false, 26.0).clicked() {
                    v.fuente = cambia(&v.fuente, x.todo.clone(), "");
                    e.sel = None;
                    self.tocado = None;
                }
                let padre = busca(&doc.raiz, &|p| p.elementos().any(|q| q.k == x.k)).filter(|p| p.nombre == "g");
                if let Some(p) = padre
                    && kit::boton(ui, "sube", l("Elegir el grupo donde está", "Select the group it's in"), false, 26.0).clicked()
                {
                    e.sel = Some(p.k);
                }
            });
        });
        if e.sel != Some(x.k) {
            return;
        }
        let suyos = campos(&x.nombre);
        let pintura: &[&str] = if matches!(x.nombre.as_str(), "cota" | "image") || doc.html { &[] } else { &PINTURA };
        let otros: Vec<&str> = x.atr.iter().map(|a| a.nombre.as_str()).filter(|a| !suyos.contains(a) && !pintura.contains(a) && !matches!(*a, "for" | "if" | "id" | "xmlns")).collect();
        let mut nuevo = None;
        if let Some((s, r)) = x.hijos.iter().find_map(|h| if let Hijo::T(s, r) = h { Some((s, r)) } else { None }).filter(|_| x.elementos().next().is_none() && !matches!(x.nombre.as_str(), "g" | "rect" | "circle" | "path" | "line")) {
            let mut s = s.clone();
            if kit::fila(ui, l("Texto", "Text"), |ui| kit::campo(ui, ("texto", x.k), &mut s, "", false, 230.0)).changed() {
                nuevo = Some(cambia(&v.fuente, r.clone(), &cifra(&s)));
            }
        }
        for a in suyos.iter().chain(pintura).copied().chain(otros).chain(["for", "if"]) {
            let actual = x.atributo(a).unwrap_or_default();
            let mut s = if numerico(a) || matches!(a, "for" | "if") { sin_llaves(actual).to_string() } else { actual.to_string() };
            let ejemplo = match a {
                "for" => "i in 1..n",
                "if" => "n > 2",
                "fill" => l("negro", "black"),
                "stroke" => l("ninguna", "none"),
                _ => "",
            };
            let pinta = matches!(a, "fill" | "stroke");
            let cambio = kit::fila(ui, if a == "rx" && x.nombre == "rect" { l("Esquinas", "Corners") } else { rotulo(a).unwrap_or(a) }, |ui| {
                let mut toca = false;
                if pinta {
                    // La paleta pone colores fijos; «el de la tinta» sigue al tema claro u oscuro.
                    let c = color_de(&s);
                    if let Some(c) = kit::color(ui, rotulo(a).unwrap_or(a), c, true, true) {
                        s = match c {
                            None => "none".into(),
                            Some(AUTO) => "currentColor".into(),
                            Some(c) => format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]),
                        };
                        toca = true;
                    }
                }
                kit::campo(ui, ("atributo", x.k, a), &mut s, ejemplo, true, if pinta { 194.0 } else { 230.0 }).changed() || toca
            });
            if cambio {
                let valor = if numerico(a) && !s.trim().is_empty() && s.trim().parse::<f64>().is_err() && !s.contains(['{', '%']) { format!("{{{}}}", s.trim()) } else { s };
                if numerico(a)
                    && let Ok(x) = actual.trim().parse::<f64>()
                {
                    let u = if matches!(a, "opacity" | "fill-opacity" | "stroke-opacity") { "" } else { v.unidad.as_str() };
                    e.habia = Some((ui.ctx().memory(|m| m.focused()), format!("{x} {u}").trim().to_string()));
                }
                nuevo = Some(atributo(&v.fuente, x, a, &valor));
            }
        }
        if let Some(f) = nuevo {
            v.fuente = f;
        }
    }
    fn vista_taller(&mut self, ui: &mut Ui, r: Rect, e: &mut Taller, n: &Nodo, fondo: Color32, t: &Tokens) {
        let hecho = self.calc.nodos.get(&e.id).and_then(|r| r.hecho.clone());
        let p = ui.painter().with_clip_rect(r.expand(30.0));
        // Un hueco propio: la imagen de aquí y la de la pizarra no tienen el mismo tamaño.
        let sitio = self.pinta_viva(&p, r, e.id, n, hecho.as_ref(), fondo, false);
        let Some((q, c)) = sitio.zip(self.cuadros.get(&e.id).map(|x| x.cuadro.clone())) else {
            let s = self.calc.nodos.get(&e.id).and_then(|r| r.error.clone()).unwrap_or_default();
            p.text(r.center(), Align2::CENTER_CENTER, s, theme::regular(13.0), t.text_dim);
            return;
        };
        let resp = ui.interact(r.expand(30.0), Id::unique("taller vista"), Sense::click());
        let k = vec2(q.width() / c.marco.width(), q.height() / c.marco.height());
        let a = |x: Rect| Rect::from_min_max(q.min + (x.min - c.marco.min) * k, q.min + (x.max - c.marco.min) * k);
        let doc = n.viva.as_ref().map(|v| par::lee(&v.fuente));
        let de = |s: &str| -> Option<usize> { s.strip_prefix('~').and_then(|s| s.parse().ok()).or_else(|| busca(&doc.as_ref()?.raiz, &|x| x.atributo("id") == Some(s)).map(|x| x.k)) };
        let bajo = resp.hover_pos().and_then(|m| c.parte(c.marco.min + (m - q.min) / k)).map(str::to_string);
        // Los recuadros se ven sobre el papel que tenga.
        let tinta = sobre(AUTO, n.viva.as_ref().and_then(|v| v.papel).map_or(fondo, rgb));
        let mut veces: HashMap<Option<usize>, usize> = HashMap::new();
        for (s, x) in &c.partes {
            let k = de(s);
            let mia = k.is_some() && (k == e.sel || e.sel.is_some_and(|g| doc.as_ref().and_then(|d| busca(&d.raiz, &|x| x.k == g)).is_some_and(|g| busca(g, &|x| Some(x.k) == k).is_some())));
            // De los que se repiten mucho, basta con señalar los primeros.
            let v = veces.entry(k).or_default();
            *v += 1;
            if *v < 400 && (mia || bajo.as_deref() == Some(s)) {
                p.rect_stroke(a(*x).expand(3.0), 2.0, Stroke::new(if mia { 1.6 } else { 1.0 }, if mia { tinta } else { tinta.gamma_multiply(0.6) }), StrokeKind::Outside);
            }
        }
        if bajo.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            ui.ctx().memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
            e.sel = bajo.and_then(|s| de(&s));
        }
    }
}
fn color_de(s: &str) -> Option<crate::modelo::Rgb3> {
    let s = s.trim();
    if s == "currentColor" {
        return Some(AUTO);
    }
    let h = match s {
        "black" => "000000".into(),
        "white" => "ffffff".into(),
        s => s.strip_prefix('#').map(|h| if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() })?,
    };
    if h.len() != 6 {
        return None;
    }
    let x = u32::from_str_radix(&h, 16).ok()?;
    Some([(x >> 16) as u8, (x >> 8) as u8, x as u8])
}
fn codigo(ui: &mut Ui, e: &mut Taller, n: &mut Nodo, t: &Tokens) {
    let Some(v) = &mut n.viva else { return };
    let mut s = v.fuente.to_string();
    egui::ScrollArea::both().id_salt("codigo").auto_shrink([false, false]).show(ui, |ui| {
        let r = ui.add(egui::TextEdit::multiline(&mut s).id_salt(("codigo", e.id)).code_editor().font(theme::mono(12.5)).text_color(t.text).frame(egui::Frame::NONE).desired_width(f32::INFINITY).desired_rows(30));
        if r.changed() && s.len() <= par::LARGO {
            v.fuente = s.as_str().into();
            e.sel = None;
        }
    });
}
impl Nodo {
    /// Sólo se ve el dibujo, sin la caja.
    pub fn suelta(&self) -> bool {
        self.viva.as_ref().is_some_and(|v| v.solo)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_cambia_el_codigo_sin_tocar_lo_demas() {
        let s: Fuente = "<svg>\n  <!-- hola -->\n  <rect x='1'  width=\"5\"/>\n  <g><circle r=\"2\"/></g>\n</svg>".into();
        let d = par::lee(&s);
        let r = busca(&d.raiz, &|x| x.nombre == "rect").unwrap();
        let s2 = atributo(&s, r, "width", "{b < 3}");
        assert!(s2.contains("<rect x='1'  width=\"{b &lt; 3}\"/>"), "{}", &*s2);
        assert_eq!(busca(&par::lee(&s2).raiz, &|x| x.nombre == "rect").unwrap().atributo("width"), Some("{b < 3}"));
        assert!(atributo(&s, r, "width", "").contains("<rect x='1'/>"));
        assert!(atributo(&s, r, "height", "4").contains("width=\"5\" height=\"4\"/>"));
        let g = busca(&d.raiz, &|x| x.nombre == "g").unwrap();
        assert_eq!(&s[g.todo.clone()], "<g><circle r=\"2\"/></g>");
        assert_eq!(&s[d.raiz.cierra..], "</svg>");
        let m = medida(&s, &d, "b", "3 cm");
        assert_eq!(par::lee(&m).medidas[0].valor, "3 cm");
        assert_eq!(par::lee(&medida(&m, &par::lee(&m), "b", "4 m")).medidas[0].valor, "4 m");
    }
    #[test]
    fn las_cajas_conectadas_mandan_en_el_dibujo() {
        let mut z = Pizarra::default();
        let id = z.nueva_parametrica(Viva::de(PLANTILLAS[0].2), Some(pos2(500.0, 0.0)));
        z.calcula();
        let r = &z.calc.nodos[&id];
        assert!(r.error.is_none() && r.puertos.iter().all(|p| p.1 == 3), "{:?}", r.puertos);
        assert!(r.hecho.as_ref().unwrap().xml.contains("width=\"300\" height=\"400\""));
        let p: Vec<String> = r.puertos.iter().map(|p| p.0.clone()).collect();
        z.cajas_de(id, &p, Clase::Deslizador);
        z.calcula();
        assert!(z.calc.nodos[&id].puertos.iter().all(|p| p.1 == 2), "{:?}", z.calc.nodos[&id].puertos);
        let b = z.items().iter().find(|i| matches!(&i.cosa, Cosa::Nodo(n) if n.nombre == "b")).unwrap().id;
        if let Some(Cosa::Nodo(n)) = z.muta(b).map(|i| &mut i.cosa) {
            assert_eq!((n.valor, n.unidad.as_str()), (300.0, "mm"));
            n.valor = 550.0;
        }
        z.calcula();
        let x = &z.calc.nodos[&id].hecho.as_ref().unwrap().xml;
        assert!(x.contains("width=\"550\" height=\"400\"") && x.contains(">550 mm<"), "{x}");
    }
    #[test]
    #[ignore = "mide tiempos"]
    fn un_dibujo_grande_va_deprisa() {
        let s = std::fs::read_to_string(std::env::var("GORDO").unwrap()).unwrap();
        let mut z = Pizarra::default();
        let t = std::time::Instant::now();
        let id = z.nueva_parametrica(Viva::de(&s), Some(Pos2::ZERO));
        z.calcula();
        println!("entra {:?}", t.elapsed());
        let h = z.calc.nodos[&id].hecho.clone().unwrap();
        let t = std::time::Instant::now();
        let c = Cuadro::nuevo(&h, Color32::BLACK);
        println!("compone {:?}", t.elapsed());
        let t = std::time::Instant::now();
        c.imagen(1200).unwrap();
        println!("pinta {:?}", t.elapsed());
        if let Some(Cosa::Nodo(n)) = z.muta(id).map(|i| &mut i.cosa) {
            let v = n.viva.as_mut().unwrap();
            v.fuente = medida(&v.fuente, &par::lee(&v.fuente), "b", "600 mm");
        }
        let t = std::time::Instant::now();
        z.calcula();
        println!("cambia {:?}", t.elapsed());
        let t = std::time::Instant::now();
        z.calcula();
        println!("quieta {:?}", t.elapsed());
    }
    #[test]
    fn se_lee_un_valor_con_unidad() {
        assert_eq!(parte("300 mm"), Some((300.0, "mm".into())));
        assert_eq!(parte("4"), Some((4.0, String::new())));
        assert_eq!(parte("a + 2 m"), None);
    }
}
