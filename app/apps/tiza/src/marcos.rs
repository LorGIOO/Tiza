//! Marcos: zonas con nombre y tamaño fijo que llevan consigo lo que tienen dentro. Y las órdenes
//! de alinear, repartir y ordenar.
use crate::kit;
use crate::mates::l;
use crate::modelo::{CM, Cosa, Item};
use crate::pizarra::Pizarra;
use crate::theme::{self, Tokens};
use egui::{Rect, Sense, Ui, Vec2, pos2, vec2};

/// Nombre, ancho y alto en puntos de la pizarra.
type Medida = (&'static str, f32, f32);
const fn mm(x: f32) -> f32 {
    x * CM / 10.0
}
pub(crate) const MEDIDAS: &[(&str, &str, &[Medida])] = &[
    (
        "Papel",
        "Paper",
        &[
            ("A0", mm(841.0), mm(1189.0)),
            ("A1", mm(594.0), mm(841.0)),
            ("A2", mm(420.0), mm(594.0)),
            ("A3", mm(297.0), mm(420.0)),
            ("A4", mm(210.0), mm(297.0)),
            ("A5", mm(148.0), mm(210.0)),
            ("A6", mm(105.0), mm(148.0)),
            ("B4", mm(250.0), mm(353.0)),
            ("B5", mm(176.0), mm(250.0)),
            ("Letter", 816.0, 1056.0),
            ("Legal", 816.0, 1344.0),
            ("Tabloid", 1056.0, 1632.0),
        ],
    ),
    ("Pantalla", "Screen", &[("1920 × 1080", 1920.0, 1080.0), ("2560 × 1440", 2560.0, 1440.0), ("3840 × 2160", 3840.0, 2160.0), ("1440 × 900", 1440.0, 900.0), ("1366 × 768", 1366.0, 768.0), ("1280 × 720", 1280.0, 720.0), ("1024 × 768", 1024.0, 768.0)]),
    ("Tableta y móvil", "Tablet and phone", &[("1024 × 1366", 1024.0, 1366.0), ("820 × 1180", 820.0, 1180.0), ("768 × 1024", 768.0, 1024.0), ("430 × 932", 430.0, 932.0), ("412 × 915", 412.0, 915.0), ("390 × 844", 390.0, 844.0)]),
    ("Publicar", "Social", &[("1080 × 1080", 1080.0, 1080.0), ("1080 × 1350", 1080.0, 1350.0), ("1080 × 1920", 1080.0, 1920.0), ("1280 × 720", 1280.0, 720.0)]),
];
/// Alto del nombre del marco, en pantalla.
pub(crate) const ROTULO: f32 = 20.0;

/// Lista de medidas en fichas. Devuelve la elegida.
fn medidas(ui: &mut Ui, tumbado: &mut bool, actual: Option<Vec2>, t: &Tokens) -> Option<(String, Vec2)> {
    let mut o = None;
    for (es, en, v) in MEDIDAS {
        kit::rotulo(ui, l(es, en));
        let papel = v[0].0 == "A0";
        if papel {
            kit::opciones(ui, tumbado, &[(false, l("Vertical", "Portrait")), (true, l("Horizontal", "Landscape"))]);
        }
        let col = if papel { 4 } else { 2 };
        let w = ((ui.available_width() - 4.0 * (col - 1) as f32) / col as f32).floor();
        for f in v.chunks(col) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (n, a, b) in f {
                    let e = if papel && *tumbado { vec2(*b, *a) } else { vec2(*a, *b) };
                    let nombre = if papel { (*n).to_string() } else { format!("{} × {}", e.x, e.y) };
                    let suya = actual.is_some_and(|c| (c - e).length() < 1.0 || (c - vec2(e.y, e.x)).length() < 1.0);
                    let r = kit::texto(ui, &nombre, suya, w);
                    if !suya {
                        ui.painter().rect_stroke(r.rect, 6.0, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
                    }
                    let r = r.on_hover_text(if papel { format!("{:.0} × {:.0} mm", e.x / CM * 10.0, e.y / CM * 10.0) } else { (*n).to_string() });
                    if r.clicked() {
                        o = Some((nombre, e));
                    }
                }
            });
        }
    }
    o
}
impl Pizarra {
    pub fn nuevo_marco(&mut self, r: Rect, nombre: Option<String>) -> u64 {
        let n = nombre.unwrap_or_else(|| l("Marco", "Frame").into());
        let hay = |s: &str| self.items().iter().any(|i| matches!(&i.cosa, Cosa::Marco { nombre, .. } if nombre == s));
        let nombre = (1..).map(|k| if k == 1 { n.clone() } else { format!("{n} {k}") }).find(|s| !hay(s)).unwrap_or_default();
        let id = self.agrega(r, Cosa::Marco { nombre, fondo: None });
        self.sel = vec![id];
        self.modo = crate::pizarra::Modo::Elige;
        id
    }
    /// Pone un marco vacío de una medida en un hueco libre a la derecha de los que haya.
    fn marco_de(&mut self, nombre: String, tam: Vec2) {
        let otros: Vec<Rect> = self.items().iter().filter(|i| matches!(i.cosa, Cosa::Marco { .. })).map(|i| i.rect()).collect();
        let mut p = self.cam().de(self.libre.center()) - tam / 2.0;
        while let Some(o) = otros.iter().find(|o| o.intersects(Rect::from_min_size(p, tam))) {
            p = pos2(o.max.x + 60.0, o.min.y);
        }
        let r = Rect::from_min_size(p, tam);
        self.nuevo_marco(r, Some(nombre));
        self.encuadra_en(Some(r.expand(30.0)), 1.0);
    }
    /// Objetos que van con un marco: los que tienen el centro dentro y los de los marcos interiores.
    pub fn de_marco(&self, id: u64) -> Vec<u64> {
        let Some(r) = self.item(id).filter(|i| matches!(i.cosa, Cosa::Marco { .. })).map(Item::rect) else { return vec![] };
        self.items()
            .iter()
            .filter(|i| {
                i.id != id
                    && match &i.cosa {
                        // Un marco más grande que él no puede ir dentro.
                        Cosa::Marco { .. } => r.contains_rect(i.rect()) && (r != i.rect() || i.id > id),
                        _ => r.contains(self.marco(i).center()),
                    }
            })
            .map(|i| i.id)
            .collect()
    }
    /// Los pedidos y lo que llevan dentro los marcos, sin repetir y en el orden de la capa.
    pub fn con_contenido(&self, ids: &[u64]) -> Vec<u64> {
        let mut s: std::collections::HashSet<u64> = ids.iter().copied().collect();
        for id in ids {
            s.extend(self.de_marco(*id));
        }
        self.items().iter().map(|i| i.id).filter(|i| s.contains(i)).collect()
    }
    /// Mueve un objeto, con lo que lleve dentro si es un marco.
    pub fn mueve(&mut self, id: u64, d: Vec2) {
        let v = self.con_contenido(&[id]);
        self.mueve_ids(&v, d);
    }
    pub fn mueve_ids(&mut self, ids: &[u64], d: Vec2) {
        for id in ids {
            if let Some(i) = self.muta(*id) {
                i.pos = [i.pos[0] + d.x, i.pos[1] + d.y];
                if let Cosa::Conector { a, b, .. } = &mut i.cosa {
                    for e in [a, b] {
                        e.p = [e.p[0] + d.x, e.p[1] + d.y];
                    }
                }
            }
        }
    }
    /// Rodea la selección con un marco.
    pub fn enmarca(&mut self) {
        if let Some(c) = self.caja_sel() {
            self.nuevo_marco(c.expand(24.0), None);
        }
    }

    // ------------------------------------------------------------ alinear
    /// Lo que se alinea: los elegidos que no están fijos ni van ya dentro de otro elegido.
    fn alineables(&self) -> Vec<(u64, Rect)> {
        let dentro: Vec<u64> = self.sel.iter().flat_map(|i| self.de_marco(*i)).collect();
        self.items().iter().filter(|i| self.sel.contains(&i.id) && !i.fijo && !dentro.contains(&i.id) && !matches!(i.cosa, Cosa::Conector { .. })).map(|i| (i.id, i.rect())).collect()
    }
    /// Con un solo objeto se alinea respecto al marco que lo contiene.
    pub fn marco_que_lo_tiene(&self, id: u64) -> Option<Rect> {
        self.items().iter().filter(|m| m.id != id && matches!(m.cosa, Cosa::Marco { .. }) && self.de_marco(m.id).contains(&id)).map(|m| m.rect()).min_by(|a, b| a.area().total_cmp(&b.area()))
    }
    pub fn alinea(&mut self, como: &str) {
        let v = self.alineables();
        let c = match v.as_slice() {
            [] => return,
            [(id, _)] => match self.marco_que_lo_tiene(*id) {
                Some(r) => r,
                None => return,
            },
            _ => v.iter().map(|x| x.1).reduce(Rect::union).unwrap_or(Rect::ZERO),
        };
        self.recuerda();
        for (id, r) in v {
            let d = match como {
                "al_izq" => vec2(c.min.x - r.min.x, 0.0),
                "al_der" => vec2(c.max.x - r.max.x, 0.0),
                "al_centro" => vec2(c.center().x - r.center().x, 0.0),
                "al_arriba" => vec2(0.0, c.min.y - r.min.y),
                "al_abajo" => vec2(0.0, c.max.y - r.max.y),
                _ => vec2(0.0, c.center().y - r.center().y),
            };
            self.mueve(id, d);
        }
    }
    /// Separa por igual a lo largo de un eje (0 horizontal, 1 vertical). Con `hueco`, a esa distancia justa.
    pub fn reparte(&mut self, eje: usize, hueco: Option<f32>) {
        let mut v = self.alineables();
        if v.len() < if hueco.is_some() { 2 } else { 3 } {
            return;
        }
        v.sort_by(|a, b| a.1.min[eje].total_cmp(&b.1.min[eje]));
        let c = v.iter().map(|x| x.1).reduce(Rect::union).unwrap_or(Rect::ZERO);
        let ocupa: f32 = v.iter().map(|x| x.1.size()[eje]).sum();
        let h = hueco.unwrap_or((c.size()[eje] - ocupa) / (v.len() - 1) as f32);
        let mut p = c.min[eje];
        self.recuerda();
        for (id, r) in v {
            let mut d = Vec2::ZERO;
            d[eje] = p - r.min[eje];
            self.mueve(id, d);
            p += r.size()[eje] + h;
        }
    }
    /// Separación entre los elegidos a lo largo de un eje, si es la misma para todos.
    fn hueco(&self, eje: usize) -> Option<f32> {
        let mut v = self.alineables();
        v.sort_by(|a, b| a.1.min[eje].total_cmp(&b.1.min[eje]));
        let h: Vec<f32> = v.windows(2).map(|w| w[1].1.min[eje] - w[0].1.max[eje]).collect();
        h.first().copied().filter(|a| h.iter().all(|b| (a - b).abs() < 0.6))
    }
    /// Coloca los elegidos en filas y columnas, según cómo estén ya más o menos puestos.
    pub fn cuadricula(&mut self) {
        let mut v = self.alineables();
        if v.len() < 2 {
            return;
        }
        let c = v.iter().map(|x| x.1).reduce(Rect::union).unwrap_or(Rect::ZERO);
        v.sort_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y));
        let mut filas: Vec<Vec<(u64, Rect)>> = vec![];
        for x in v {
            match filas.last_mut() {
                Some(f) if f.iter().any(|o| x.1.center().y < o.1.max.y && x.1.min.y < o.1.center().y + o.1.height() * 0.25) => f.push(x),
                _ => filas.push(vec![x]),
            }
        }
        filas.iter_mut().for_each(|f| f.sort_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x)));
        let n = filas.iter().map(Vec::len).max().unwrap_or(1);
        let ancho: Vec<f32> = (0..n).map(|k| filas.iter().filter_map(|f| f.get(k)).map(|x| x.1.width()).fold(0.0, f32::max)).collect();
        self.recuerda();
        let (mut y, h) = (c.min.y, 24.0);
        for f in filas {
            let mut x = c.min.x;
            let alto = f.iter().map(|x| x.1.height()).fold(0.0, f32::max);
            for (k, (id, r)) in f.into_iter().enumerate() {
                self.mueve(id, pos2(x, y) - r.min);
                x += ancho[k] + h;
            }
            y += alto + h;
        }
    }

    // ------------------------------------------------------------ panel
    /// Fila de botones de alinear y campos de separación.
    pub fn panel_alinear(&mut self, ui: &mut Ui) {
        let v = self.alineables();
        let solo = v.len() == 1 && self.marco_que_lo_tiene(v[0].0).is_some();
        if v.len() < 2 && !solo {
            return;
        }
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let w = (ui.available_width() / 6.0).floor().min(38.0);
            for (id, s) in [("al_izq", l("Alinear a la izquierda", "Align left")), ("al_centro", l("Centrar en horizontal", "Align centre")), ("al_der", l("Alinear a la derecha", "Align right")), ("al_arriba", l("Alinear arriba", "Align top")), ("al_medio", l("Centrar en vertical", "Align middle")), ("al_abajo", l("Alinear abajo", "Align bottom"))] {
                let s = self.con_atajo(s, id);
                if kit::boton(ui, id, &s, false, w).clicked() {
                    self.accion(&ctx, id);
                }
            }
        });
        if v.len() < 2 {
            return;
        }
        for (eje, id, s, s2) in [(0, "reparte_x", l("Separación horizontal", "Horizontal gap"), l("Repartir a lo ancho por igual", "Distribute across evenly")), (1, "reparte_y", l("Separación vertical", "Vertical gap"), l("Repartir a lo alto por igual", "Distribute down evenly"))] {
            kit::fila(ui, s, |ui| {
                let tip = self.con_atajo(s2, id);
                if ui.add_enabled_ui(v.len() > 2, |ui| kit::boton(ui, id, &tip, false, 28.0)).inner.clicked() {
                    self.accion(&ctx, id);
                }
                // «Varios» mientras no sea la misma: al escribir un número todos la toman.
                let actual = self.hueco(eje);
                let mut x = actual.unwrap_or(0.0);
                let e = ui.add_sized(vec2(64.0, 26.0), egui::DragValue::new(&mut x).speed(1.0).range(-4000.0..=20_000.0).max_decimals(1).custom_formatter(move |x, _| if actual.is_some() { crate::numero((x * 10.0).round() / 10.0) } else { l("Varios", "Mixed").into() }));
                if e.changed() {
                    self.reparte(eje, Some(x));
                }
            });
        }
        let s = self.con_atajo(l("Coloca en filas y columnas lo que ya está más o menos así", "Lines up in rows and columns what already roughly is"), "cuadricula");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (ui.available_width() - 4.0) / 2.0;
            if kit::texto(ui, l("Cuadrícula", "Tidy grid"), false, w).on_hover_text(s).clicked() {
                self.cuadricula();
            }
            let s = self.con_atajo(l("Rodea la selección con un marco", "Wraps the selection in a frame"), "enmarca");
            if kit::texto(ui, l("Enmarcar", "Frame it"), false, w).on_hover_text(s).clicked() {
                self.enmarca();
            }
        });
    }
    /// Con la herramienta de marco: medidas hechas o a mano en la pizarra.
    pub fn panel_marcos(&mut self, ui: &mut Ui, t: &Tokens) {
        ui.label(egui::RichText::new(l("Marco", "Frame")).font(theme::semibold(14.0)).color(t.text));
        ui.label(egui::RichText::new(l("Elige una medida o arrastra en la pizarra. Lo que quede dentro se mueve con él.", "Pick a size or drag on the board. Whatever is inside moves with it.")).font(theme::regular(11.5)).color(t.text_dim));
        if let Some((n, e)) = medidas(ui, &mut self.ajustes.tumbado, None, t) {
            self.marco_de(n, e);
        }
    }
    /// Un marco elegido.
    pub fn panel_marco(&mut self, ui: &mut Ui, id: u64, nombre: &str, tam: Vec2, t: &Tokens) {
        let mut s = nombre.to_string();
        let e = kit::campo(ui, ("marco", id), &mut s, l("Nombre", "Name"), false, 0.0);
        if std::mem::take(&mut self.foco_nombre) {
            e.request_focus();
        }
        if e.changed() {
            self.recuerda();
            if let Some(Cosa::Marco { nombre, .. }) = self.muta(id).map(|i| &mut i.cosa) {
                *nombre = s.chars().take(80).collect();
            }
        }
        let pon = |z: &mut Pizarra, e: Vec2| {
            z.recuerda();
            if let Some(i) = z.muta(id) {
                i.tam = [e.x, e.y];
            }
        };
        let mut q = tam;
        kit::fila(ui, l("Ancho × alto", "Width × height"), |ui| {
            let mut c = kit::boton(ui, "girar", l("Cambiar entre vertical y horizontal", "Swap portrait and landscape"), false, 26.0).clicked().then(|| q = vec2(q.y, q.x)).is_some();
            for k in [1, 0] {
                c |= ui.add_sized(vec2(54.0, 26.0), egui::DragValue::new(&mut q[k]).speed(1.0).range(20.0..=100_000.0).max_decimals(0)).changed();
            }
            if c {
                pon(self, q);
            }
        });
        ui.label(egui::RichText::new(format!("{} × {} cm", crate::numero(f64::from((tam.x / CM * 10.0).round() / 10.0)), crate::numero(f64::from((tam.y / CM * 10.0).round() / 10.0)))).font(theme::regular(11.5)).color(t.text_dim));
        let b = kit::desplegable(ui, l("Otra medida…", "Another size…"), ui.available_width());
        egui::Popup::menu(&b).show(|ui| {
            ui.set_width(250.0);
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                if let Some((n, e)) = medidas(ui, &mut self.ajustes.tumbado, Some(tam), t) {
                    pon(self, e);
                    if let Some(Cosa::Marco { nombre, .. }) = self.muta(id).map(|i| &mut i.cosa) {
                        *nombre = n;
                    }
                    ui.close();
                }
            });
        });
    }
}
impl Pizarra {
    /// Color sobre el que se ve un objeto: el del marco relleno que lo contiene o el de la pizarra.
    pub fn fondo_en(&self, i: &Item, base: egui::Color32) -> egui::Color32 {
        let c = i.rect().center();
        let m = self.items().iter().filter(|m| m.id != i.id && matches!(m.cosa, Cosa::Marco { fondo: Some(_), .. }) && m.rect().contains(c)).min_by(|a, b| a.rect().area().total_cmp(&b.rect().area()));
        if let Some(Cosa::Marco { fondo: Some(c), .. }) = m.map(|m| &m.cosa) { crate::modelo::rgb(*c) } else { base }
    }
}
/// Rectángulo del nombre de un marco que ocupa `r` en la pantalla.
pub(crate) fn rotulo(r: Rect) -> Rect {
    Rect::from_min_max(r.min - vec2(0.0, ROTULO), pos2(r.max.x.min(r.min.x + 260.0), r.min.y))
}
/// Tarjeta de un documento adjunto: su tipo, su nombre y su tamaño, sin abrirlo.
pub(crate) fn tarjeta(p: &egui::Painter, r: Rect, nombre: &str, peso: u64, z: f32, t: &Tokens, clara: bool) {
    p.rect_filled(r.translate(vec2(0.0, 2.0 * z)).expand(1.0 * z), 9.0 * z, egui::Color32::from_black_alpha(if clara { 18 } else { 70 }));
    p.rect(r, 8.0 * z, t.menu, egui::Stroke::new(1.0, t.border_strong), egui::StrokeKind::Inside);
    let (n, ext) = nombre.rsplit_once('.').filter(|x| x.1.len() <= 5).unwrap_or((nombre, ""));
    // Una hoja con la esquina doblada y la extensión escrita.
    let h = (r.height() - 20.0 * z).clamp(16.0 * z, 60.0 * z);
    let q = Rect::from_min_size(pos2(r.min.x + 12.0 * z, r.center().y - h / 2.0), vec2(h * 0.78, h));
    let d = h * 0.24;
    let st = egui::Stroke::new((1.3 * z).max(0.8), t.icon);
    p.add(egui::Shape::closed_line(vec![q.min, pos2(q.max.x - d, q.min.y), pos2(q.max.x, q.min.y + d), q.max, q.left_bottom()], st));
    p.add(egui::Shape::line(vec![pos2(q.max.x - d, q.min.y), pos2(q.max.x - d, q.min.y + d), pos2(q.max.x, q.min.y + d)], st));
    let e: String = ext.to_uppercase().chars().take(4).collect();
    p.text(q.center() + vec2(0.0, h * 0.16), egui::Align2::CENTER_CENTER, e, theme::semibold((h * 0.24).max(1.0)), t.text);
    let x = q.max.x + 11.0 * z;
    let ancho = (r.max.x - x - 10.0 * z).max(1.0);
    let mut j = egui::text::LayoutJob::simple(n.into(), theme::medium(14.0 * z), t.text, ancho);
    j.wrap.max_rows = if r.height() > 58.0 * z { 2 } else { 1 };
    j.wrap.break_anywhere = true;
    let g = p.layout_job(j);
    let pie = if peso > 0 { bytes(peso) } else { String::new() };
    let alto = g.size().y + 16.0 * z;
    p.galley(pos2(x, r.center().y - alto / 2.0), g, t.text);
    p.text(pos2(x, r.center().y + alto / 2.0), egui::Align2::LEFT_BOTTOM, pie, theme::regular(11.5 * z), t.text_dim);
}
pub(crate) fn bytes(n: u64) -> String {
    let (x, u) = if n >= 1 << 20 { (n as f64 / f64::from(1 << 20), "MB") } else if n >= 1 << 10 { (n as f64 / 1024.0, "KB") } else { (n as f64, "B") };
    format!("{} {u}", crate::numero((x * 10.0).round() / 10.0))
}
/// Recuadro de una acción grande: icono y texto.
pub(crate) fn ficha(ui: &mut Ui, ic: &str, titulo: &str, pie: &str, sel: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    ui.painter().rect(r, 8.0, if sel { t.checked } else if resp.hovered() { t.hover } else { t.menu }, egui::Stroke::new(1.0, if sel { t.text_dim } else { t.border }), egui::StrokeKind::Inside);
    crate::iconos::icono(ui.painter(), Rect::from_center_size(r.left_center() + vec2(23.0, 0.0), Vec2::splat(20.0)), ic, t.icon);
    ui.painter().text(r.min + vec2(46.0, 15.0), egui::Align2::LEFT_CENTER, titulo, theme::medium(13.0), t.text);
    ui.painter().text(r.min + vec2(46.0, 32.0), egui::Align2::LEFT_CENTER, pie, theme::regular(11.5), t.text_dim);
    let n = titulo.to_string();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, &n));
    resp
}
#[cfg(test)]
mod pruebas {
    use super::*;
    use egui::Pos2;
    fn caja(z: &mut Pizarra, x: f32, y: f32, w: f32, h: f32) -> u64 {
        z.agrega(Rect::from_min_size(pos2(x, y), vec2(w, h)), Cosa::Nota { texto: crate::modelo::Rico::de("", Default::default()), color: [1, 2, 3] })
    }
    fn en(z: &Pizarra, id: u64) -> Pos2 {
        z.item(id).unwrap().rect().min
    }
    #[test]
    fn el_marco_lleva_lo_de_dentro() {
        let mut z = Pizarra::default();
        let m = z.nuevo_marco(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0)), None);
        let (a, b) = (caja(&mut z, 10.0, 10.0, 50.0, 50.0), caja(&mut z, 500.0, 10.0, 50.0, 50.0));
        z.mueve(m, vec2(100.0, 5.0));
        assert_eq!((en(&z, m), en(&z, a), en(&z, b)), (pos2(100.0, 5.0), pos2(110.0, 15.0), pos2(500.0, 10.0)));
        // Uno solo se alinea con su marco.
        z.sel = vec![a];
        z.alinea("al_der");
        assert_eq!(en(&z, a), pos2(450.0, 15.0));
        assert_eq!(z.con_contenido(&[m]), vec![m, a]);
    }
    #[test]
    fn alinea_reparte_y_ordena() {
        let mut z = Pizarra::default();
        let v = [caja(&mut z, 0.0, 0.0, 10.0, 10.0), caja(&mut z, 50.0, 7.0, 20.0, 10.0), caja(&mut z, 100.0, 3.0, 10.0, 10.0)];
        z.sel = v.to_vec();
        z.alinea("al_arriba");
        assert!(v.iter().all(|i| en(&z, *i).y == 0.0));
        z.reparte(0, None);
        assert_eq!(en(&z, v[1]).x, 45.0);
        assert_eq!(z.hueco(0), Some(35.0));
        z.reparte(0, Some(5.0));
        assert_eq!(v.map(|i| en(&z, i).x), [0.0, 15.0, 40.0]);
        let abajo = caja(&mut z, 2.0, 60.0, 30.0, 10.0);
        z.sel.push(abajo);
        z.cuadricula();
        assert_eq!((en(&z, abajo), en(&z, v[1])), (pos2(0.0, 34.0), pos2(54.0, 0.0)));
    }
}
