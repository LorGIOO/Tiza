//! Ventana grande de un gráfico: moverlo, acercarlo, girarlo, medirlo, verlo de otras maneras y
//! elegir los datos que enseña.
use crate::grafica;
use crate::kit;
use crate::mates::l;
use crate::modelo::Cosa;
use crate::pizarra::Pizarra;
use crate::sistema::{self, Para};
use crate::theme::{self, Tokens};
use egui::{Align2, CursorIcon, Id, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use strix_plot::PlotRendered;
use strix_plot::fig::{Apunte, Capa, Fig, Tipo};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Util {
    #[default]
    Mueve,
    Zoom,
    Mide,
    Rotulo,
    Vertical,
    Horizontal,
}
/// Qué ejes toca un gesto: los dos, sólo x o sólo y.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ejes {
    Dos,
    X,
    Y,
}
#[derive(Default)]
pub(crate) struct Estudio {
    pub id: u64,
    util: Util,
    /// Se ven las filas de los archivos conectados.
    pub datos: bool,
    /// Tabla que se está viendo.
    pub fuente: Option<(String, usize)>,
    sin_panel: bool,
    inicio: Option<(Pos2, Ejes2)>,
    /// Última medida, en partes del marco, y los límites con los que se tomó.
    medida: Option<([f64; 2], [f64; 2], [f64; 4])>,
    /// Última vez que se movió la rueda, para que todo un giro sea un solo paso atrás.
    rueda: f64,
    /// Miniaturas de «Ver como», con la figura de la que salieron.
    minis: Option<(String, Vec<(Tipo, std::sync::Arc<PlotRendered>)>)>,
}
type Ejes2 = Option<Ejes>;
const PANEL: f32 = 306.0;

impl Pizarra {
    pub fn abre_estudio(&mut self, id: u64) {
        if self.item(id).is_some_and(|i| matches!(i.cosa, Cosa::Grafica { .. })) {
            self.cierra_edicion();
            self.sel = vec![id];
            self.estudio = Some(Estudio { id, ..Estudio::default() });
        }
    }
    /// Pinta la ventana en `r`. `false` cuando se cierra.
    pub fn muestra_estudio(&mut self, ui: &mut Ui, r: Rect, e: &mut Estudio) -> bool {
        let Some(Cosa::Grafica { fig }) = self.item(e.id).map(|i| i.cosa.clone()) else { return false };
        let t = Tokens::get(ui.ctx());
        let id = Id::unique("estudio");
        let mut f = fig.clone();
        let fondo = self.fondo(t.lienzo);
        ui.painter().rect_filled(r, 0.0, fondo);
        ui.interact(r, id.with("fondo"), Sense::click_and_drag());
        let barra = Rect::from_min_size(r.min, vec2(r.width(), 42.0));
        ui.painter().rect_filled(barra, 0.0, t.ribbon);
        ui.painter().hline(barra.x_range(), barra.max.y, Stroke::new(1.0, t.border));
        let mut sigue = true;
        let mut recuerda = true;
        ui.scope_builder(egui::UiBuilder::new().max_rect(barra.shrink2(vec2(10.0, 6.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| sigue = self.barra_estudio(ui, e, &mut f, &t));
        let mut cuerpo = Rect::from_min_max(pos2(r.min.x, barra.max.y + 1.0), r.max);
        if !e.sin_panel {
            let p = Rect::from_min_max(cuerpo.min, pos2(cuerpo.min.x + PANEL.min(r.width() * 0.45), cuerpo.max.y));
            ui.painter().rect_filled(p, 0.0, t.panel);
            ui.painter().vline(p.max.x, p.y_range(), Stroke::new(1.0, t.border));
            ui.scope_builder(egui::UiBuilder::new().max_rect(p.shrink2(vec2(12.0, 10.0))), |ui| {
                egui::ScrollArea::vertical().id_salt("estudio panel").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width() - 4.0);
                    recuerda = !self.panel_figura(ui, e.id, &mut f);
                });
            });
            cuerpo.min.x = p.max.x + 1.0;
        }
        if e.datos {
            let h = (cuerpo.height() * 0.36).clamp(120.0, 300.0);
            let q = Rect::from_min_max(pos2(cuerpo.min.x, cuerpo.max.y - h), cuerpo.max);
            ui.painter().rect_filled(q, 0.0, t.panel);
            ui.painter().hline(q.x_range(), q.min.y, Stroke::new(1.0, t.border));
            ui.scope_builder(egui::UiBuilder::new().max_rect(q.shrink2(vec2(10.0, 8.0))), |ui| self.tabla_datos(ui, e, &mut f, &t));
            cuerpo.max.y = q.min.y;
        }
        let gesto = self.lienzo_estudio(ui, cuerpo.shrink(10.0), e, &mut f, &t);
        if f != fig {
            if recuerda && !gesto {
                self.recuerda();
            }
            if let Some(Cosa::Grafica { fig }) = self.muta(e.id).map(|i| &mut i.cosa) {
                *fig = f;
            }
        }
        let escribe = ui.ctx().memory(|m| m.focused().is_some());
        if !escribe && !egui::Popup::is_any_open(ui.ctx()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            if e.util == Util::Mueve { sigue = false } else { e.util = Util::Mueve }
        }
        sigue
    }
    /// Panel de un gráfico con lo que piden sus botones. `true` si el cambio no debe poder deshacerse
    /// por separado, como cada fotograma de una animación.
    pub fn panel_figura(&mut self, ui: &mut Ui, id: u64, f: &mut Fig) -> bool {
        let errores = self.grabados.get(&id).map(|g| g.1.errors.clone()).unwrap_or_default();
        let (h, s) = (self.rangos(), crate::pizarra::con_latex(f).sueltas(&self.calc.ambito));
        self.panel.muestra(ui, id, f, &errores, &h, &s);
        if let Some(grafica::Pide::Archivo) = self.panel.pide.take() {
            self.pide_datos(ui.ctx(), id);
        }
        self.panel.anima()
    }
    pub fn pide_datos(&mut self, ctx: &egui::Context, id: u64) {
        sistema::pide(ctx, &self.cola, Para::Datos(id), &[(l("Datos", "Data"), &datos::EXTENSIONES), (l("Todos los archivos", "All files"), &["*"])], false);
    }
    fn barra_estudio(&mut self, ui: &mut Ui, e: &mut Estudio, f: &mut Fig, t: &Tokens) -> bool {
        let mut sigue = true;
        let tres = f.tridi();
        ui.spacing_mut().item_spacing.x = 3.0;
        if kit::boton(ui, "ajustes", l("Ver u ocultar el panel", "Show or hide the panel"), !e.sin_panel, 29.0).clicked() {
            e.sin_panel = !e.sin_panel;
        }
        if kit::boton(ui, "hoja", l("Ver los datos", "Show the data"), e.datos, 29.0).clicked() {
            e.datos = !e.datos;
        }
        separa(ui, t);
        for (r, ic, tip) in [(false, "deshacer", l("Deshacer (Ctrl+Z)", "Undo (Ctrl+Z)")), (true, "rehacer", l("Rehacer (Ctrl+Y)", "Redo (Ctrl+Y)"))] {
            let puede = self.puede(r);
            let tecla = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, if r { Key::Y } else { Key::Z }));
            if (ui.add_enabled_ui(puede, |ui| kit::boton(ui, ic, tip, false, 29.0)).inner.clicked() || tecla && puede) && sigue {
                self.deshace(r);
                if let Some(Cosa::Grafica { fig }) = self.item(e.id).map(|i| &i.cosa) {
                    *f = fig.clone();
                } else {
                    sigue = false;
                }
            }
        }
        separa(ui, t);
        let utiles: &[(Util, &str, &str)] = if tres {
            &[(Util::Mueve, "girar", l("Girar", "Turn"))]
        } else {
            &[
                (Util::Mueve, "mano", l("Mover: arrastra el gráfico o uno de sus ejes; la rueda acerca", "Pan: drag the plot or one of its axes; the wheel zooms")),
                (Util::Zoom, "lupa", l("Ampliar una zona", "Zoom to a box")),
                (Util::Mide, "regla", l("Medir entre dos puntos", "Measure between two points")),
                (Util::Rotulo, "rotulo", l("Rotular un punto", "Label a point")),
                (Util::Vertical, "recta_v", l("Recta vertical de referencia", "Vertical reference line")),
                (Util::Horizontal, "recta_h", l("Recta horizontal de referencia", "Horizontal reference line")),
            ]
        };
        if tres {
            e.util = Util::Mueve;
        }
        for (u, ic, tip) in utiles {
            if kit::boton(ui, ic, tip, e.util == *u, 29.0).clicked() {
                e.util = if e.util == *u { Util::Mueve } else { *u };
            }
        }
        separa(ui, t);
        if kit::boton(ui, "mas", l("Acercar", "Zoom in"), false, 29.0).clicked() {
            self.fija_vista(e.id, f);
            if tres { f.zoom3 *= 1.25 } else { f.acerca(1.25) }
        }
        if kit::boton(ui, "menos", l("Alejar", "Zoom out"), false, 29.0).clicked() {
            self.fija_vista(e.id, f);
            if tres { f.zoom3 *= 0.8 } else { f.acerca(0.8) }
        }
        if kit::boton(ui, "encuadrar", l("Encajar todo", "Fit all"), false, 29.0).clicked() {
            encaja(f);
        }
        if tres {
            separa(ui, t);
            for (s, g) in [(l("Perspectiva", "Perspective"), [35.0, 28.0]), (l("Planta", "Top"), [0.0, 90.0]), (l("Alzado", "Front"), [0.0, 0.0]), (l("Perfil", "Side"), [90.0, 0.0])] {
                if kit::texto(ui, s, f.giro == g, 0.0).clicked() {
                    f.giro = g;
                }
            }
        }
        separa(ui, t);
        self.ver_como(ui, e, f, t);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if kit::boton(ui, "cerrar", l("Volver a la pizarra (Esc)", "Back to the board (Esc)"), false, 29.0).clicked() {
                sigue = false;
            }
            let b = kit::boton(ui, "exportar", l("Exportar el gráfico", "Export the plot"), false, 29.0);
            egui::Popup::menu(&b).show(|ui| {
                for (s, x) in [("PNG", "png"), ("SVG", "svg"), ("PDF", "pdf")] {
                    if kit::texto(ui, s, false, 120.0).clicked() {
                        self.sel = vec![e.id];
                        self.exporta(&ui.ctx().clone(), x, crate::exporta::Que::Seleccion, true);
                        ui.close();
                    }
                }
                if kit::texto(ui, "CSV", false, 120.0).on_hover_text(l("Los puntos que se ven", "The points on view")).clicked() {
                    self.saca_puntos(ui.ctx(), e.id, f);
                    ui.close();
                }
            });
        });
        sigue
    }
    /// Los puntos de las curvas y los datos dibujados, para llevarlos a otro programa.
    fn saca_puntos(&mut self, ctx: &egui::Context, id: u64, f: &Fig) {
        use std::fmt::Write as _;
        let Some(g) = self.grabados.get(&id).map(|g| g.1.clone()) else { return };
        let mut o = String::from("serie,x,y\n");
        for (k, (_, v)) in g.curvas.iter().enumerate() {
            for p in v.iter().filter(|p| p.1.is_finite()) {
                let _ = writeln!(o, "{},{},{}", k + 1, p.0, p.1);
            }
        }
        let n = if f.titulo.trim().is_empty() { l("grafico", "plot").to_string() } else { crate::exporta::limpio(&f.titulo) };
        if let sistema::Guardado::Mal = sistema::guarda(&n, "CSV", "csv", o.as_bytes()) {
            self.di(ctx, l("No se ha podido guardar", "Couldn't save"));
        }
    }
    /// Otras formas de ver los mismos datos, con una miniatura de cada una.
    fn ver_como(&mut self, ui: &mut Ui, e: &mut Estudio, f: &mut Fig, t: &Tokens) {
        let Some(actual) = f.capas.iter().find(|c| c.visible).map(|c| c.tipo).filter(|k| !k.parecidos().is_empty()) else { return };
        let b = kit::desplegable(ui, l("Ver como", "View as"), 104.0);
        egui::Popup::menu(&b).show(|ui| {
            ui.set_width(452.0);
            let clave = format!("{f:?}{}", self.tablas.version);
            if e.minis.as_ref().is_none_or(|m| m.0 != clave) {
                let v = actual.parecidos().iter().filter(|k| **k != actual).map(|k| {
                    let mut g = como(f, *k);
                    (g.titulo, g.ejes, g.sin_numeros, g.leyenda, g.rapido, g.letra) = (String::new(), Default::default(), true, 0, true, 2.2);
                    (*k, self.dibuja_fig(u64::MAX, &g, vec2(300.0, 200.0), t.menu))
                });
                e.minis = Some((clave, v.collect()));
            }
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            egui::ScrollArea::vertical().max_height(470.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (k, g) in e.minis.iter().flat_map(|m| &m.1) {
                        let (r, resp) = ui.allocate_exact_size(vec2(143.0, 116.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, 7.0, t.hover);
                        }
                        grafica::pinta(ui.painter(), Rect::from_min_size(r.min + vec2(4.0, 4.0), vec2(135.0, 90.0)), g);
                        ui.painter().text(pos2(r.center().x, r.max.y - 11.0), Align2::CENTER_CENTER, grafica::nombre(*k), theme::regular(11.5), t.text_dim);
                        if resp.clicked() {
                            *f = como(f, *k);
                            ui.close();
                        }
                    }
                });
            });
        });
    }
    /// Pasa los ejes automáticos a los límites que se están viendo.
    fn fija_vista(&self, id: u64, f: &mut Fig) {
        let Some([a, b, c, d]) = self.grabados.get(&id).map(|g| g.1.range).filter(|r| r[1] > r[0] && r[3] > r[2]) else { return };
        if !f.tridi() && (f.auto_x || f.auto_y || f.iguales) {
            (f.x, f.y) = ([a, b], [c, d]);
            (f.auto_x, f.auto_y) = (false, false);
        }
    }
    /// El gráfico y todo lo que se hace con el ratón en él. `true` si el gesto ya tiene su paso atrás.
    fn lienzo_estudio(&mut self, ui: &mut Ui, r: Rect, e: &mut Estudio, f: &mut Fig, t: &Tokens) -> bool {
        if r.width() < 60.0 || r.height() < 60.0 {
            return false;
        }
        let resp = ui.interact(r, Id::unique("estudio lienzo"), Sense::click_and_drag());
        let tres = f.tridi();
        let fondo = self.fondo(t.lienzo);
        let mut g = f.clone();
        g.rapido = tres && resp.dragged();
        let g = self.dibuja_fig(e.id, &g, r.size(), fondo);
        grafica::pinta(ui.painter(), r, &g);
        if f.capas.is_empty() || g.viewport[2] <= 0.0 {
            return false;
        }
        let k = r.width() / g.size.0 as f32;
        let marco = Rect::from_min_size(r.min + vec2(g.viewport[0] as f32, g.viewport[1] as f32) * k, vec2(g.viewport[2] as f32, g.viewport[3] as f32) * k);
        let frac = |p: Pos2| [f64::from((p.x - marco.min.x) / marco.width()), f64::from((marco.max.y - p.y) / marco.height())];
        let [x0, x1, y0, y1] = g.range;
        let en = |p: Pos2| {
            let q = frac(p);
            let v = |a: f64, b: f64, k: f64, log: bool| if log && a > 0.0 { a * (b / a).powf(k) } else { a + (b - a) * k };
            (v(x0, x1, q[0], g.log[0]), v(y0, y1, q[1], g.log[1]))
        };
        let zona = |p: Pos2| if marco.contains(p) { Ejes::Dos } else if p.y > marco.max.y && p.x > marco.min.x { Ejes::X } else if p.x < marco.min.x { Ejes::Y } else { Ejes::Dos };
        let circular = f.capas.iter().any(|c| c.visible && matches!(c.tipo, Tipo::Tarta | Tipo::Radar));
        let raton = resp.hover_pos().or(resp.interact_pointer_pos());
        let mut gesto = false;
        // La rueda acerca el punto que está debajo; sobre un eje, sólo ese eje.
        if let Some(p) = raton.filter(|_| resp.contains_pointer() && !circular) {
            let (z, s, md, ahora) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta(), i.modifiers, i.time));
            let paso = f64::from(z) * (f64::from(s.y + s.x) * 0.0028).exp();
            if (paso - 1.0).abs() > 1e-6 {
                if ahora - e.rueda > 0.7 {
                    self.recuerda();
                }
                e.rueda = ahora;
                gesto = true;
                if tres {
                    f.zoom3 = (f.zoom3 * paso).clamp(0.3, 12.0);
                } else {
                    self.fija_vista(e.id, f);
                    let que = if md.shift { Ejes::X } else if md.alt { Ejes::Y } else { zona(p) };
                    f.acerca_en([if que == Ejes::Y { 1.0 } else { paso }, if que == Ejes::X { 1.0 } else { paso }], frac(p));
                    if que != Ejes::Dos {
                        f.iguales = false;
                    }
                }
            }
        }
        if circular {
            grafica::rastro(ui.painter(), r, &g, raton.unwrap_or_default(), t);
            return gesto;
        }
        let md = ui.input(|i| i.modifiers);
        if resp.drag_started() && let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            self.recuerda();
            if !tres && matches!(e.util, Util::Mueve) {
                self.fija_vista(e.id, f);
            }
            e.inicio = Some((p, Some(zona(p))));
            gesto = true;
        }
        if resp.dragged() {
            gesto = true;
            let d = resp.drag_delta();
            if tres {
                f.giro = [(f.giro[0] - f64::from(d.x) * 0.45).rem_euclid(360.0), (f.giro[1] + f64::from(d.y) * 0.35).clamp(-89.0, 90.0)];
            } else if e.util == Util::Mueve {
                match e.inicio.and_then(|i| i.1) {
                    Some(Ejes::X) => {
                        f.acerca_en([(f64::from(d.x) * 0.006).exp(), 1.0], [0.5, 0.5]);
                        f.iguales = false;
                    }
                    Some(Ejes::Y) => {
                        f.acerca_en([1.0, (-f64::from(d.y) * 0.006).exp()], [0.5, 0.5]);
                        f.iguales = false;
                    }
                    _ => {
                        let q = [if md.alt { 0.0 } else { -f64::from(d.x / marco.width()) }, if md.shift { 0.0 } else { f64::from(d.y / marco.height()) }];
                        f.desplaza(q);
                    }
                }
            }
        }
        let p = ui.painter().with_clip_rect(marco.expand(1.0));
        if let (Some((a, _)), Some(b), true) = (e.inicio, raton, resp.dragged() || resp.drag_stopped()) {
            let b = marco.clamp(b);
            let q = Rect::from_two_pos(a, b);
            match e.util {
                Util::Zoom => {
                    p.rect(q, 0.0, t.text.gamma_multiply(0.07), Stroke::new(1.0, t.text), StrokeKind::Inside);
                    if resp.drag_stopped() && q.width() > 6.0 && q.height() > 6.0 {
                        let (u, v) = (en(q.left_bottom()), en(q.right_top()));
                        (f.x, f.y, f.auto_x, f.auto_y, f.iguales) = ([u.0, v.0], [u.1, v.1], false, false, false);
                    }
                }
                Util::Mide => {
                    mide(&p, a, b, en(a), en(b), &g, t);
                    e.medida = Some((frac(a), frac(b), g.range));
                }
                _ => {}
            }
        } else if let (Some((a, b, v)), Util::Mide) = (e.medida, e.util) {
            let en_px = |q: [f64; 2]| pos2(marco.min.x + q[0] as f32 * marco.width(), marco.max.y - q[1] as f32 * marco.height());
            if v == g.range {
                mide(&p, en_px(a), en_px(b), en(en_px(a)), en(en_px(b)), &g, t);
            }
        }
        if resp.drag_stopped() {
            e.inicio = None;
        }
        if resp.double_clicked() && e.util == Util::Mueve {
            encaja(f);
        } else if resp.clicked()
            && let Some(q) = resp.interact_pointer_pos().filter(|q| marco.contains(*q))
        {
            let v = en(q);
            let (dx, dy) = ((x1 - x0) / f64::from(marco.width()), (y1 - y0) / f64::from(marco.height()));
            // Un número tan redondo como permite el píxel.
            let red = |v: f64, d: f64| {
                let e = 10f64.powf(-(d.abs() * 2.0).log10().floor());
                if e.is_finite() && e > 0.0 { (v * e).round() / e } else { v }
            };
            // Cerca de un dato, el dato.
            let dato = g.puntos.iter().map(|c| (r.min + vec2(c.0.0 as f32, c.0.1 as f32) * k, c)).map(|c| (c.0.distance(q), c)).filter(|c| c.0 < 12.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| en(c.1.0));
            let (x, y) = dato.unwrap_or((red(v.0, dx), red(v.1, dy)));
            let clase = match e.util {
                Util::Rotulo => Some(0),
                Util::Vertical => Some(1),
                Util::Horizontal => Some(2),
                _ => None,
            };
            if let Some(clase) = clase {
                let c = |x: f64| strix_plot::fig::cifra(x);
                let texto = match clase {
                    0 => format!("({}; {})", c(x), c(y)),
                    1 => c(x),
                    _ => c(y),
                };
                f.apuntes.push(Apunte { clase, x, y, texto, color: None });
                self.panel.ve_apuntes();
                e.util = Util::Mueve;
            }
        }
        if let Some(q) = raton {
            ui.ctx().set_cursor_icon(match (e.util, zona(q)) {
                _ if tres => if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab },
                (Util::Mueve, Ejes::X) => CursorIcon::ResizeHorizontal,
                (Util::Mueve, Ejes::Y) => CursorIcon::ResizeVertical,
                (Util::Mueve, _) => if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::Default },
                _ => CursorIcon::Crosshair,
            });
            if !resp.dragged() && !tres && !egui::Popup::is_any_open(ui.ctx()) {
                grafica::rastro(ui.painter(), r, &g, q, t);
            }
        }
        gesto
    }
    /// Filas de los archivos conectados, con sus columnas listas para llevarlas a un eje.
    fn tabla_datos(&mut self, ui: &mut Ui, e: &mut Estudio, f: &mut Fig, t: &Tokens) {
        let ctx = ui.ctx().clone();
        let fuentes: Vec<String> = self.fuentes.keys().cloned().collect();
        if e.fuente.as_ref().is_none_or(|x| !self.fuentes.contains_key(&x.0)) {
            e.fuente = fuentes.first().map(|n| (n.clone(), 0));
        }
        let mut quita = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if let Some((n, k)) = &mut e.fuente {
                let b = kit::desplegable(ui, n, 170.0);
                egui::Popup::menu(&b).show(|ui| {
                    for x in &fuentes {
                        if kit::texto(ui, x, x == n, 200.0).clicked() {
                            (*n, *k) = (x.clone(), 0);
                            ui.close();
                        }
                    }
                });
                if let Some(v) = self.tablas_de(n).filter(|v| v.len() > 1) {
                    let b = kit::desplegable(ui, v.get(*k).map_or("", |t| t.nombre.as_str()), 150.0);
                    egui::Popup::menu(&b).show(|ui| {
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for (i, x) in v.iter().enumerate() {
                                if kit::texto(ui, &x.nombre, i == *k, 200.0).clicked() {
                                    *k = i;
                                    ui.close();
                                }
                            }
                        });
                    });
                }
            }
            if kit::texto(ui, l("Conectar un archivo…", "Connect a file…"), fuentes.is_empty(), 0.0).on_hover_text(l("Excel, CSV, texto, OpenDocument o SQLite", "Excel, CSV, text, OpenDocument or SQLite")).clicked() {
                self.pide_datos(&ctx, e.id);
            }
            if let Some((n, k)) = e.fuente.clone() {
                if kit::texto(ui, l("Pasar a una hoja", "Copy to a sheet"), false, 0.0).clicked() && self.a_hoja(&n, k) {
                    self.sel = vec![e.id];
                    self.di(&ctx, l("La hoja está en la pizarra", "The sheet is on the board"));
                }
                if kit::boton(ui, "borrar", l("Desconectar el archivo", "Disconnect the file"), false, 26.0).clicked() {
                    quita = Some(n.clone());
                }
                if let Some(v) = self.tablas_de(&n) && let Some(x) = v.get(k) {
                    ui.label(egui::RichText::new(format!("{} {} · {} {}", x.filas, l("filas", "rows"), x.cols.len(), l("columnas", "columns"))).font(theme::regular(11.5)).color(t.text_dim));
                }
            }
        });
        if let Some(n) = quita {
            self.desconecta(&n);
            return;
        }
        let Some((n, k)) = e.fuente.clone() else {
            ui.centered_and_justified(|ui| ui.label(egui::RichText::new(l("Conecta un Excel, un CSV, un texto o una base de datos SQLite para representar sus columnas.", "Connect an Excel, CSV, text or SQLite file to plot its columns.")).font(theme::regular(13.0)).color(t.text_dim)));
            return;
        };
        if self.falta(&n) {
            ui.label(egui::RichText::new(l("Estos datos no viajan dentro de la pizarra porque ocupan demasiado: vuelve a conectar el archivo.", "These data are too large to travel inside the board: connect the file again.")).font(theme::regular(12.5)).color(t.text_dim));
            return;
        }
        let Some(v) = self.tablas_de(&n) else { return };
        let Some(tabla) = v.get(k) else { return };
        let cita = Self::cita(&n, &v, k);
        let abierta = self.panel.abierta().min(f.capas.len().saturating_sub(1));
        let anchos: Vec<f32> = tabla.cols.iter().map(|c| (c.nombre.chars().count() as f32 * 7.6 + 26.0).clamp(if c.fecha { 112.0 } else { 84.0 }, 190.0)).collect();
        let total: f32 = anchos.iter().sum::<f32>() + 52.0;
        egui::ScrollArea::horizontal().id_salt(("datos", &cita)).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(total.max(ui.available_width()));
            let (cab, _) = ui.allocate_exact_size(vec2(total, 26.0), Sense::hover());
            let mut x = cab.min.x + 52.0;
            for (c, w) in tabla.cols.iter().zip(&anchos) {
                let q = Rect::from_min_size(pos2(x, cab.min.y), vec2(*w, 26.0));
                x += w;
                let resp = ui.interact(q.shrink(1.0), Id::unique(("columna", &cita, &c.nombre)), Sense::click());
                let r = format!("{cita}!{}", c.nombre);
                let papel = f.capas.get(abierta).and_then(|a| [("x", &a.a), ("y", &a.b), ("z", &a.c)].into_iter().find(|p| *p.1 == r).map(|p| p.0));
                if resp.hovered() || papel.is_some() {
                    ui.painter().rect_filled(q.shrink(1.0), 5.0, if resp.hovered() { t.hover } else { t.checked });
                }
                let p = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
                p.text(pos2(q.min.x + 7.0, q.center().y), Align2::LEFT_CENTER, &c.nombre, theme::medium(12.0), t.text);
                if let Some(s) = papel {
                    p.text(pos2(q.max.x - 8.0, q.center().y), Align2::RIGHT_CENTER, s, theme::semibold(12.0), t.text_dim);
                }
                egui::Popup::menu(&resp).show(|ui| {
                    let mut pon = None;
                    for (i, s) in [l("Llevar a x", "Use as x"), l("Llevar a y", "Use as y"), l("Añadir como otra serie", "Add as another series"), l("Llevar a z o al tamaño", "Use as z or size"), l("Una serie por cada valor", "One series per value")].into_iter().enumerate() {
                        if kit::texto(ui, s, false, 200.0).clicked() {
                            pon = Some(i);
                            ui.close();
                        }
                    }
                    if let Some(i) = pon {
                        lleva(f, abierta, i, &r, &c.nombre, c.numerica() || c.fecha);
                    }
                });
                resp.on_hover_text_at_pointer(Self::resumen_columna(c));
            }
            ui.painter().hline(cab.x_range(), cab.max.y, Stroke::new(1.0, t.border));
            egui::ScrollArea::vertical().id_salt("filas").auto_shrink([false, false]).show_rows(ui, 21.0, tabla.filas, |ui, filas| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for i in filas {
                    let (q, _) = ui.allocate_exact_size(vec2(total, 21.0), Sense::hover());
                    if i % 2 == 1 {
                        ui.painter().rect_filled(q, 0.0, t.text.gamma_multiply(0.025));
                    }
                    ui.painter().text(pos2(q.min.x + 42.0, q.center().y), Align2::RIGHT_CENTER, i + 1, theme::regular(11.0), t.text_disabled);
                    let mut x = q.min.x + 52.0;
                    for (c, w) in tabla.cols.iter().zip(&anchos) {
                        let z = Rect::from_min_size(pos2(x, q.min.y), vec2(*w - 6.0, 21.0));
                        x += w;
                        if !ui.clip_rect().intersects(z) {
                            continue;
                        }
                        let p = ui.painter().with_clip_rect(z.intersect(ui.clip_rect()));
                        let v = c.v.get(i).copied().unwrap_or(f64::NAN);
                        if c.numerica() {
                            p.text(pos2(z.max.x, z.center().y), Align2::RIGHT_CENTER, if v.is_finite() { strix_plot::fig::separa(&(v + 0.0).to_string()) } else { String::new() }, theme::regular(12.0), t.text);
                        } else {
                            p.text(pos2(z.min.x + 7.0, z.center().y), Align2::LEFT_CENTER, c.escrito(i).chars().take(60).collect::<String>(), theme::regular(12.0), t.text);
                        }
                    }
                }
            });
        });
    }
}
fn separa(ui: &mut Ui, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 29.0), Sense::hover());
    ui.painter().vline(r.center().x, r.shrink(5.0).y_range(), Stroke::new(1.0, t.border));
}
fn encaja(f: &mut Fig) {
    if f.tridi() {
        f.zoom3 = 1.0;
        return;
    }
    let mut n = Fig::default();
    match f.capas.iter().find(|c| c.visible) {
        // Lo que se dibuja entre unos ejes vuelve a los suyos.
        Some(c) if !c.tipo.datos() => {
            n.prepara(c.tipo);
            (f.x, f.y, f.auto_x, f.auto_y) = (n.x, n.y, true, n.auto_y);
        }
        _ => (f.auto_x, f.auto_y) = (true, true),
    }
}
/// La misma figura con sus capas de otro tipo.
fn como(f: &Fig, k: Tipo) -> Fig {
    let mut g = f.clone();
    for c in &mut g.capas {
        if c.tipo == k || !c.tipo.parecidos().contains(&k) {
            continue;
        }
        match (c.tipo.una(), k.una()) {
            (false, true) => c.a = std::mem::take(&mut c.b),
            (true, false) => c.b = std::mem::take(&mut c.a),
            _ => {}
        }
        if c.tipo == Tipo::Puntos && k == Tipo::Linea {
            c.ordena = true;
        }
        c.tipo = k;
    }
    let n = g.capas.iter().filter(|c| c.tipo.datos() && c.tipo.una()).count();
    // Varias cajas van juntas en los mismos ejes.
    if n > 1 && matches!(k, Tipo::Cajas | Tipo::Violin) {
        let v: Vec<String> = g.capas.iter().filter(|c| c.tipo == k).map(|c| c.a.clone()).collect();
        if let Some(i) = g.capas.iter().position(|c| c.tipo == k) {
            g.capas[i].a = v.join("; ");
            let mut j = 0;
            g.capas.retain(|c| {
                j += 1;
                c.tipo != k || j - 1 == i
            });
        }
    }
    if g.tridi() != f.tridi() || k.una() || f.capas.iter().any(|c| c.tipo.una()) {
        (g.auto_x, g.auto_y, g.auto_z) = (true, true, true);
    }
    if !k.datos() && matches!(k, Tipo::Contorno | Tipo::Calor) {
        g.auto_y = false;
    }
    g
}
/// Lleva una columna a un papel de la serie `i`.
fn lleva(f: &mut Fig, i: usize, papel: usize, r: &str, nombre: &str, numero: bool) {
    if f.capas.is_empty() {
        *f = Fig::de(Tipo::Linea);
    }
    let Some(c) = f.capas.get_mut(i) else { return };
    if !c.tipo.datos() {
        c.tipo = if numero { Tipo::Linea } else { Tipo::Barras };
        (c.a, c.b, c.c) = Default::default();
    }
    match papel {
        0 if c.tipo.una() => c.a = r.into(),
        0 => {
            c.a = r.into();
            f.ejes[0] = nombre.into();
        }
        1 if c.tipo.una() => c.a = r.into(),
        1 => {
            c.b = r.into();
            if f.capas.len() == 1 {
                f.ejes[1] = nombre.into();
            }
        }
        2 => {
            let n = Capa { b: r.into(), nombre: String::new(), color: None, ..c.clone() };
            let n = if n.tipo.una() { Capa { a: r.into(), b: String::new(), ..n } } else { n };
            f.ejes[1].clear();
            f.capas.push(n);
        }
        3 => {
            c.c = r.into();
            if !matches!(c.tipo, Tipo::Burbujas | Tipo::Puntos3 | Tipo::CalorDatos | Tipo::SuperficieDatos | Tipo::Banda) {
                c.tipo = Tipo::Burbujas;
            }
        }
        _ => c.grupo = r.into(),
    }
}
fn mide(p: &egui::Painter, a: Pos2, b: Pos2, u: (f64, f64), v: (f64, f64), g: &PlotRendered, t: &Tokens) {
    let s = Stroke::new(1.4, t.text);
    p.extend(egui::Shape::dashed_line(&[a, pos2(b.x, a.y), b], Stroke::new(1.0, t.text_dim), 4.0, 3.0));
    p.line_segment([a, b], s);
    p.circle_filled(a, 3.0, t.text);
    p.circle_filled(b, 3.0, t.text);
    let c = |x: f64| strix_plot::fig::cifra(format!("{x:.4e}").parse().unwrap_or(x));
    let (dx, dy) = (v.0 - u.0, v.1 - u.1);
    let x = if g.fecha { format!("{} {}", c(dx), l("días", "days")) } else { c(dx) };
    let s = format!("Δx = {x}\nΔy = {}\nm = {}\nd = {}", c(dy), if dx == 0.0 { "∞".into() } else { c(dy / dx) }, c(dx.hypot(dy)));
    let gal = p.layout(s, theme::regular(12.0), t.text, 220.0);
    let o = b + vec2(14.0, 14.0);
    let q = p.clip_rect();
    let o = pos2(o.x.min(q.max.x - gal.size().x - 18.0), o.y.min(q.max.y - gal.size().y - 14.0));
    let caja = Rect::from_min_size(o, gal.size() + vec2(16.0, 12.0));
    p.rect(caja, 6.0, t.menu, Stroke::new(1.0, t.border), StrokeKind::Inside);
    p.galley(o + vec2(8.0, 6.0), gal, t.text);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cambiar_de_vista_conserva_los_datos() {
        let mut f = Fig::de(Tipo::Linea);
        (f.capas[0].a, f.capas[0].b) = ("t!x".into(), "t!y".into());
        let h = como(&f, Tipo::Histograma);
        assert_eq!((h.capas[0].a.as_str(), h.capas[0].b.as_str()), ("t!y", ""));
        assert_eq!(como(&h, Tipo::Barras).capas[0].b, "t!y");
        f.capas.push(Capa { b: "t!z".into(), ..f.capas[0].clone() });
        let c = como(&f, Tipo::Cajas);
        assert_eq!((c.capas.len(), c.capas[0].a.as_str()), (1, "t!y; t!z"));
        let mut v = Fig::default();
        lleva(&mut v, 0, 1, "t!y", "y", true);
        lleva(&mut v, 0, 2, "t!z", "z", true);
        assert_eq!((v.capas.len(), v.capas[1].b.as_str()), (2, "t!z"));
    }
    #[test]
    fn la_rueda_deja_quieto_lo_que_hay_debajo() {
        let mut f = Fig { x: [0.0, 10.0], y: [1.0, 100.0], log: [false, true], ..Fig::default() };
        f.acerca_en([2.0, 2.0], [0.3, 0.5]);
        assert_eq!(f.x, [1.5, 6.5]);
        assert!((f.y[0] * f.y[1] - 100.0).abs() < 1e-9 && f.y[1] < 40.0);
    }
}
