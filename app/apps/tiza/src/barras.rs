//! Barra de la ventana con las capas, herramientas, panel de propiedades y menús.
use crate::exporta::Que;
use crate::fondo;
use crate::iconos::{FORMAS, icono};
use crate::importa::Luego;
use crate::instrumentos::{Compas, Regla};
use crate::kit;
use crate::mates::l;
use crate::modelo::{AUTO, CM, Cosa, Forma, MODOS, NOTAS, Tinta, rgb, v};
use crate::nodos::{CLASES, Clase};
use crate::pizarra::{Edicion, Modo, Pizarra};
use crate::theme::{self, Tokens};
use egui::{Align, Align2, Color32, CursorIcon, Id, Key, Layout, Order, Popup, PopupCloseBehavior, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, ViewportCommand, pos2, vec2};

/// Alto de la barra de la ventana.
pub(crate) const ALTO: f32 = 40.0;
/// Ancho del panel de propiedades.
pub(crate) const PANEL: f32 = 268.0;
const LADO: f32 = 34.0;
/// `renombra` guarda este número cuando lo que cambia es el nombre de la pizarra.
const NOMBRE: usize = usize::MAX;

/// Línea de un menú: icono, texto y atajo.
fn entrada(ui: &mut Ui, ic: &str, s: &str, atajo: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(200.0), 28.0), Sense::click());
    let vivo = ui.is_enabled();
    if vivo && resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    let c = if vivo { t.text } else { t.text_disabled };
    if !ic.is_empty() {
        icono(ui.painter(), Rect::from_center_size(r.left_center() + vec2(15.0, 0.0), Vec2::splat(16.0)), ic, if vivo { t.icon } else { t.text_disabled });
    }
    ui.painter().text(r.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, s, theme::regular(13.0), c);
    ui.painter().text(r.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, atajo, theme::regular(11.5), t.text_dim);
    let n = s.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, vivo, &n));
    if resp.clicked() {
        ui.close();
        return true;
    }
    false
}
/// Línea de menú que abre otro.
fn entrada_menu(ui: &mut Ui, ic: &str, s: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(200.0), 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    icono(ui.painter(), Rect::from_center_size(r.left_center() + vec2(15.0, 0.0), Vec2::splat(16.0)), ic, t.icon);
    ui.painter().text(r.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, s, theme::regular(13.0), t.text);
    icono(ui.painter(), Rect::from_center_size(r.right_center() - vec2(12.0, 0.0), Vec2::splat(14.0)), "derecha", t.text_dim);
    let n = s.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &n));
    resp
}
fn raya(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, t.border));
}
fn separa(ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(9.0, LADO), Sense::hover());
    ui.painter().vline(r.center().x, r.center().y - 9.0..=r.center().y + 9.0, Stroke::new(1.0, t.border_strong));
}
fn menu<R>(resp: &Response, ancho: f32, f: impl FnOnce(&mut Ui) -> R) {
    Popup::menu(resp).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(ancho);
        ui.spacing_mut().item_spacing.y = 1.0;
        f(ui)
    });
}
/// Tamaños de letra de la lista.
const CUERPOS: [&str; 16] = ["8", "10", "12", "14", "16", "18", "20", "24", "28", "32", "40", "48", "60", "72", "96", "144"];

impl Pizarra {
    pub fn panel_visible(&self) -> bool {
        self.panel_abierto() && self.hoja.is_none() && !self.solo_mira()
    }
    /// En una pantalla estrecha el panel taparía casi todo: allí empieza cerrado y va por su cuenta.
    pub fn estrecha(&self) -> bool {
        self.vista.width() < 760.0
    }
    pub fn panel_abierto(&self) -> bool {
        if self.estrecha() { self.panel_estrecho } else { self.ajustes.panel }
    }
    /// Lo que la propia app abre al poner algo no cuenta en pantallas estrechas.
    pub fn pon_panel(&mut self, si: bool) {
        if self.estrecha() { self.panel_estrecho = si } else { self.ajustes.panel = si }
    }

    // ------------------------------------------------------------ barra de la ventana
    pub fn titulo(&mut self, ui: &mut Ui, t: &Tokens) {
        let ctx = ui.ctx().clone();
        let todo = ui.max_rect();
        let r = Rect::from_min_size(todo.min, vec2(todo.width(), ALTO));
        let maxi = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        // La barra entera mueve la ventana; lo que se ponga encima se queda con sus clics.
        let barra = ui.interact(r, Id::unique("barra"), Sense::click_and_drag());
        if barra.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if barra.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maxi));
        }
        ui.painter().rect_filled(r, 0.0, t.ribbon);
        ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, t.border));
        // A la derecha, los botones de la ventana y los que valen para todo.
        let mut der = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Center)).id_salt("derecha"));
        der.spacing_mut().item_spacing.x = 0.0;
        let propios = [(0, "cerrar"), (1, if maxi { "restaura" } else { "maximiza" }), (2, "minimiza")];
        // En el navegador y en el móvil la ventana no es de la app.
        for (k, ic) in propios.into_iter().filter(|_| crate::sistema::VENTANA) {
            let (q, resp) = der.allocate_exact_size(vec2(44.0, ALTO - 1.0), Sense::click());
            if resp.hovered() {
                der.painter().rect_filled(q, 0.0, if k == 0 { Color32::from_rgb(196, 58, 48) } else { t.hover });
            }
            icono(der.painter(), Rect::from_center_size(q.center(), Vec2::splat(14.0)), ic, if k == 0 && resp.hovered() { Color32::WHITE } else { t.icon });
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, [l("Cerrar", "Close"), l("Maximizar", "Maximise"), l("Minimizar", "Minimise")][k]));
            if resp.clicked() {
                match k {
                    0 => {
                        self.cierra_edicion();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    1 => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maxi)),
                    _ => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                }
            }
        }
        der.add_space(8.0);
        der.spacing_mut().item_spacing.x = 2.0;
        self.boton_sesion(&mut der, t);
        let mira = self.solo_mira();
        if self.hoja.is_none() && !mira {
            if kit::boton(&mut der, "ajustes", &self.con_atajo(l("Panel de propiedades", "Properties panel"), "panel"), self.panel_abierto(), 28.0).clicked() {
                self.pon_panel(!self.panel_abierto());
            }
            if kit::boton(&mut der, "unidades", &self.con_atajo(l("Unidades y conversiones", "Units and conversions"), "unidades"), self.unidades.abierta, 28.0).clicked() {
                self.unidades.abierta = !self.unidades.abierta;
            }
            for (rehace, ic, s) in [(true, "rehacer", self.con_atajo(l("Rehacer", "Redo"), "rehace")), (false, "deshacer", self.con_atajo(l("Deshacer", "Undo"), "deshace"))] {
                if der.add_enabled_ui(self.puede(rehace), |ui| kit::boton(ui, ic, &s, false, 28.0)).inner.clicked() {
                    self.cierra_edicion();
                    self.deshace(rehace);
                }
            }
        }
        let tope = der.min_rect().min.x - 40.0;
        let q = Rect::from_min_max(r.min, pos2((tope + if self.estrecha() { 34.0 } else { 0.0 }).max(r.min.x + 110.0), r.max.y));
        let mut izq = ui.new_child(UiBuilder::new().max_rect(q).layout(Layout::left_to_right(Align::Center)).id_salt("izquierda"));
        izq.set_clip_rect(q);
        izq.spacing_mut().item_spacing.x = 2.0;
        izq.add_space(6.0);
        let b = kit::boton(&mut izq, "logo", l("Menú", "Menu"), false, 30.0);
        menu(&b, 268.0, |ui| self.menu_principal(ui));
        self.pestana(&mut izq, NOMBRE, t);
        let (s, _) = izq.allocate_exact_size(vec2(11.0, 20.0), Sense::hover());
        izq.painter().vline(s.center().x, s.y_range(), Stroke::new(1.0, t.border_strong));
        let libre = izq.available_width();
        egui::ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).max_width(libre).id_salt("capas").show(&mut izq, |ui| {
            for k in 0..self.capas.len() {
                if k < self.capas.len() {
                    self.pestana(ui, k, t);
                }
            }
            if self.hoja.is_none() && !mira && kit::boton(ui, "mas", &self.con_atajo(l("Capa nueva", "New layer"), "capa"), false, 26.0).clicked() {
                self.nueva_capa();
            }
        });
        self.bordes(ui, todo, maxi);
    }
    /// Una capa en la barra, o el nombre de la pizarra.
    fn pestana(&mut self, ui: &mut Ui, k: usize, t: &Tokens) {
        let doc = k == NOMBRE;
        let nombre = if doc { self.nombre.clone() } else { self.capas.get(k).map(|c| c.nombre.clone()).unwrap_or_default() };
        if let Some((n, s, primero)) = &mut self.renombra
            && *n == k
        {
            let e = ui.add(egui::TextEdit::singleline(s).font(theme::regular(13.0)).desired_width(130.0).margin(egui::Margin::symmetric(8, 4)));
            if std::mem::take(primero) {
                e.request_focus();
                let mut st = egui::TextEdit::load_state(ui.ctx(), e.id).unwrap_or_default();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(s.chars().count()))));
                st.store(ui.ctx(), e.id);
            }
            if e.lost_focus() {
                let s = s.trim().chars().take(80).collect::<String>();
                self.renombra = None;
                if !s.is_empty() && s != nombre && !ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.recuerda();
                    if doc {
                        self.nombre = s;
                        self.sucio = true;
                    } else if let Some(c) = self.capas.get_mut(k) {
                        c.nombre = s;
                    }
                }
            }
            return;
        }
        let activa = k == self.activa;
        let color = if doc || activa { t.text } else { t.text_dim };
        let mut corto: String = nombre.chars().take(28).collect();
        if corto.len() < nombre.len() {
            corto.push('…');
        }
        let g = ui.painter().layout_no_wrap(corto, if doc || activa { theme::medium(13.0) } else { theme::regular(13.0) }, color);
        let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 28.0), Sense::click());
        if activa && !doc || resp.hovered() {
            ui.painter().rect_filled(r, 7.0, if activa && !doc { t.checked } else { t.hover });
        }
        ui.painter().galley(r.center() - g.size() / 2.0, g, color);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, activa, &nombre));
        if resp.double_clicked() && !self.solo_mira() {
            self.renombra = Some((k, nombre, true));
        } else if resp.clicked() && !doc && self.hoja.is_none() {
            self.suelta_vista();
            self.cambia_capa(k);
        }
        if self.solo_mira() {
            return;
        }
        if doc {
            resp.on_hover_text(l("Doble clic para cambiar el nombre", "Double-click to rename"));
            return;
        }
        resp.context_menu(|ui| {
            ui.set_width(210.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            if entrada(ui, "editar", l("Cambiar nombre", "Rename"), "") {
                self.renombra = Some((k, self.capas[k].nombre.clone(), true));
            }
            if entrada(ui, "duplicar", l("Duplicar", "Duplicate"), "") {
                self.duplica_capa(k);
            }
            ui.add_enabled_ui(k > 0, |ui| {
                if entrada(ui, "izq", l("Mover a la izquierda", "Move left"), "") {
                    self.mueve_capa(k, -1);
                }
            });
            ui.add_enabled_ui(k + 1 < self.capas.len(), |ui| {
                if entrada(ui, "der", l("Mover a la derecha", "Move right"), "") {
                    self.mueve_capa(k, 1);
                }
            });
            ui.add_enabled_ui(self.capas.len() > 1, |ui| {
                if entrada(ui, "borrar", l("Eliminar", "Delete"), "") {
                    self.borra_capa(k);
                }
            });
        });
    }
    /// Bordes de la ventana, que se redimensiona a mano porque no lleva marco del sistema.
    fn bordes(&self, ui: &Ui, r: Rect, maxi: bool) {
        use egui::viewport::ResizeDirection as D;
        if maxi {
            return;
        }
        let g = 5.0;
        let e = 12.0;
        let (a, b) = (r.min, r.max);
        let q = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
        for (k, (z, d, c)) in [
            (q(a.x + e, a.y, b.x - e, a.y + g - 1.0), D::North, CursorIcon::ResizeVertical),
            (q(a.x + e, b.y - g, b.x - e, b.y), D::South, CursorIcon::ResizeVertical),
            (q(a.x, a.y + e, a.x + g, b.y - e), D::West, CursorIcon::ResizeHorizontal),
            (q(b.x - g, a.y + e, b.x, b.y - e), D::East, CursorIcon::ResizeHorizontal),
            (q(a.x, a.y, a.x + e, a.y + g), D::NorthWest, CursorIcon::ResizeNwSe),
            (q(b.x - e, a.y, b.x, a.y + g), D::NorthEast, CursorIcon::ResizeNeSw),
            (q(a.x, b.y - e, a.x + e, b.y), D::SouthWest, CursorIcon::ResizeNeSw),
            (q(b.x - e, b.y - e, b.x, b.y), D::SouthEast, CursorIcon::ResizeNwSe),
        ]
        .into_iter()
        .enumerate()
        {
            let resp = ui.interact(z, Id::unique(("borde", k)), Sense::drag()).on_hover_cursor(c);
            if resp.drag_started() {
                ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(d));
            }
        }
        ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, Tokens::get(ui.ctx()).border_strong), StrokeKind::Inside);
    }
    fn menu_principal(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mira = self.solo_mira();
        // En la pizarra de otro no se abre nada: sustituiría la de todos.
        let suya = self.invitado();
        if !suya && entrada(ui, "nota", l("Pizarra nueva", "New whiteboard"), "") {
            self.antes_de(&ctx, Luego::Nueva);
        }
        if !suya && entrada(ui, "abrir", l("Abrir…", "Open…"), &self.atajo("abre")) {
            self.antes_de(&ctx, Luego::Abre);
        }
        let rec: Vec<_> = self.ajustes.recientes.iter().filter(|p| !suya && self.ruta.as_ref() != Some(p)).take(4).cloned().collect();
        for p in rec {
            let n: String = p.file_stem().map(|s| s.to_string_lossy().chars().take(30).collect()).unwrap_or_default();
            if entrada(ui, "", &n, "") {
                self.antes_de(&ctx, Luego::Ruta(p));
            }
        }
        if entrada(ui, "guardar", l("Guardar", "Save"), &self.atajo("guarda")) {
            self.guarda(&ctx, false);
        }
        if entrada(ui, "", l("Guardar como…", "Save as…"), &self.atajo("guarda_como")) {
            self.guarda(&ctx, true);
        }
        raya(ui);
        if !mira && entrada(ui, "clip", l("Importar PDF, imagen o datos…", "Import PDF, image or data…"), &self.atajo("importa")) {
            self.elige_archivo(&ctx);
        }
        if !mira && entrada(ui, "documento", l("Adjuntar un documento…", "Attach a document…"), "") {
            self.elige_documento(&ctx);
        }
        let b = entrada_menu(ui, "exportar", l("Exportar", "Export"));
        Popup::menu(&b).align(egui::RectAlign::RIGHT_START).show(|ui| {
            ui.set_width(270.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            let hay = self.items().iter().any(|i| matches!(i.cosa, Cosa::Marco { .. }));
            for (s, e, q, si) in [
                (l("Todas las capas en PDF…", "Every layer as PDF…"), "pdf", Que::Todo, true),
                (l("Los marcos en PDF, uno por página…", "Frames as PDF, one per page…"), "pdf", Que::Marcos, hay),
                (l("Esta capa en PDF…", "This layer as PDF…"), "pdf", Que::Capa, true),
                (l("Esta capa en SVG…", "This layer as SVG…"), "svg", Que::Capa, true),
                (l("Esta capa en PNG…", "This layer as PNG…"), "png", Que::Capa, true),
            ] {
                if si && entrada(ui, "", s, "") {
                    self.exporta(&ctx, e, q, true);
                }
            }
        });
        raya(ui);
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            kit::opciones(ui, &mut self.ajustes.oscuro, &[(true, l("Oscuro", "Dark")), (false, l("Claro", "Light"))]);
        });
        ui.add_space(4.0);
        if kit::opciones(ui, &mut self.ajustes.ingles, &[(false, "Español"), (true, "English")]) && self.ajustes.coma == 0 && self.ajustes.miles > 1 {
            self.ajustes.miles = if self.ajustes.ingles { 3 } else { 2 };
        }
        ui.add_space(4.0);
        // El mismo signo no puede separar a la vez los decimales y los miles.
        let a = &mut self.ajustes;
        let mut coma = if a.coma == 0 { !a.ingles } else { a.coma == 1 };
        kit::rotulo(ui, l("Decimales", "Decimal separator"));
        if kit::opciones(ui, &mut coma, &[(true, "3,14"), (false, "3.14")]) {
            a.coma = if coma { 1 } else { 2 };
            a.miles = match a.miles { 2 | 3 => if coma { 2 } else { 3 }, k => k };
        }
        kit::rotulo(ui, l("Miles", "Thousands separator"));
        kit::opciones(ui, &mut a.miles, &[(0, "1234567"), (1, "1 234 567"), if coma { (2, "1.234.567") } else { (3, "1,234,567") }]);
        ui.add_space(6.0);
        kit::fila(ui, l("Alinear con los demás al mover", "Snap to other items"), |ui| kit::interruptor(ui, &mut self.ajustes.encaja, "encaja"));
        kit::fila(ui, l("Vista previa al escribir LaTeX", "Preview while typing LaTeX"), |ui| kit::interruptor(ui, &mut self.ajustes.previa, "previa"));
        if self.ajustes.con_lapiz {
            kit::fila(ui, l("Dibujar también con el dedo", "Draw with a finger too"), |ui| kit::interruptor(ui, &mut self.ajustes.dedo, "dedo"));
        }
        kit::fila(ui, l("Escribir las fórmulas montadas", "Type formulas laid out"), |ui| kit::interruptor(ui, &mut self.ajustes.visual, "visual"));
        if entrada(ui, "info", l("Atajos de teclado…", "Keyboard shortcuts…"), &self.atajo("ayuda")) {
            self.ayuda = true;
        }
        if entrada(ui, "", l("Créditos y licencias…", "Credits and licences…"), "") {
            ctx.open_url(egui::OpenUrl::new_tab("https://github.com/LorGIOO/Tiza/blob/main/CREDITOS.txt"));
        }
    }
    // ------------------------------------------------------------ herramientas
    pub fn barras(&mut self, ui: &mut Ui, t: &Tokens) {
        let ctx = ui.ctx().clone();
        let zona = Rect::from_min_max(self.vista.min, pos2(self.vista.max.x - if self.panel_visible() && !self.estrecha() { PANEL + 14.0 } else { 0.0 }, self.vista.max.y));
        egui::Area::new(Id::unique("herramientas")).order(Order::Middle).pivot(Align2::CENTER_BOTTOM).fixed_pos(zona.center_bottom() - vec2(0.0, 12.0)).constrain_to(self.vista).show(&ctx, |ui| {
            kit::marco(t).inner_margin(4).show(ui, |ui| {
                let mut barra = |ui: &mut Ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    if self.solo_mira() { self.menu_mira(ui) } else { self.herramientas(ui, t) }
                };
                // Si no cabe entera, se desliza con el dedo.
                if zona.width() < 760.0 {
                    egui::ScrollArea::horizontal().max_width(zona.width() - 26.0).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(barra));
                } else {
                    ui.horizontal(&mut barra);
                }
            })
        });
        // Aumento.
        egui::Area::new(Id::unique("aumento")).order(Order::Middle).fixed_pos(pos2(zona.min.x + 12.0, zona.max.y - 12.0)).pivot(Align2::LEFT_BOTTOM).show(&ctx, |ui| {
            if zona.width() < 1010.0 {
                return;
            }
            kit::marco(t).inner_margin(3).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let c = self.libre.center();
                    if kit::boton(ui, "menos", &self.con_atajo(l("Alejar", "Zoom out"), "aleja"), false, 26.0).clicked() {
                        self.acerca(1.0 / 1.2, c);
                    }
                    let z = format!("{:.0} %", self.capa().zoom * 100.0);
                    if kit::texto(ui, &z, false, 50.0).on_hover_text(&self.con_atajo(l("Tamaño real", "Actual size"), "real")).clicked() {
                        self.acerca(1.0 / self.capa().zoom, c);
                    }
                    if kit::boton(ui, "mas", &self.con_atajo(l("Acercar", "Zoom in"), "acerca"), false, 26.0).clicked() {
                        self.acerca(1.2, c);
                    }
                    if kit::boton(ui, "encuadrar", &self.con_atajo(l("Ver todo", "Fit everything"), "encuadra"), false, 26.0).clicked() {
                        self.encuadra();
                    }
                });
            });
        });
        if self.panel_visible() {
            let r = Rect::from_min_max(pos2(self.vista.max.x - PANEL - 12.0, self.vista.min.y + 12.0), self.vista.max - vec2(12.0, if self.estrecha() { 74.0 } else { 12.0 }));
            egui::Area::new(Id::unique("propiedades")).order(Order::Middle).fixed_pos(r.min).show(&ctx, |ui| {
                kit::marco(t).inner_margin(12).show(ui, |ui| {
                    ui.set_width(PANEL - 26.0);
                    // El panel crece con lo que enseña, no con lo que medía antes.
                    ui.set_max_height(r.height() - 24.0);
                    egui::ScrollArea::vertical().max_height(r.height() - 26.0).auto_shrink([false, true]).show(ui, |ui| {
                        ui.set_width(PANEL - 36.0);
                        self.propiedades(ui, t);
                    });
                });
            });
        }
        let hay = matches!(self.edicion, Some(Edicion::Mate { .. })) || self.sel.iter().any(|i| self.item(*i).is_some_and(|i| matches!(i.cosa, Cosa::Mate(_) | Cosa::Nodo(_))));
        match self.unidades.muestra(&ctx, self.libre, hay, self.ajustes.forma) {
            Some(crate::unidades::Orden::Escribe(s)) => {
                if let Some(Edicion::Mate { id, ed, .. }) = &mut self.edicion {
                    ed.mete(&ctx, Self::id_formula(*id), &s);
                } else {
                    let p = self.cruz.unwrap_or_else(|| self.cam().de(self.libre.center()));
                    self.nueva_mate(p, &s);
                }
            }
            Some(crate::unidades::Orden::Resultado(u)) => self.pon_unidad(&u),
            None => {}
        }
        self.muestra_ayuda(&ctx, t);
        self.avisa(ui, t);
    }
    /// Mensaje breve al pie de la ventana.
    pub fn avisa(&mut self, ui: &Ui, t: &Tokens) {
        let (ctx, zona) = (ui.ctx().clone(), self.vista);
        let ahora = ctx.input(|i| i.time);
        if let Some((s, hasta)) = &mut self.aviso {
            if *hasta == f64::MAX {
                *hasta = ahora + 3.5;
            }
            if ahora < *hasta {
                egui::Area::new(Id::unique("aviso")).order(Order::Foreground).interactable(false).pivot(Align2::CENTER_BOTTOM).fixed_pos(zona.center_bottom() - vec2(0.0, 70.0)).show(&ctx, |ui| {
                    kit::marco(t).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| ui.label(s.as_str()));
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            } else {
                self.aviso = None;
            }
        }
    }
    pub fn elige(&mut self, m: Modo) {
        self.cierra_edicion();
        self.cruz = None;
        self.modo = if self.modo == m { Modo::Elige } else { m };
        if !matches!(self.modo, Modo::Elige) {
            self.sel.clear();
        }
    }
    fn herramientas(&mut self, ui: &mut Ui, t: &Tokens) {
        let ctx = ui.ctx().clone();
        // El selector y, en su flecha, las demás formas de elegir y ordenar.
        let mio = |m: Modo| match m {
            Modo::Mano => Some(("mano", "mano", l("Mover la vista", "Pan"))),
            Modo::Lazo => Some(("lazo", "lazo", l("Seleccionar rodeando", "Lasso select"))),
            Modo::Marco => Some(("marco", "marco", l("Marco", "Frame"))),
            Modo::Elige => Some(("elige", "elige", l("Seleccionar y escribir", "Select and type"))),
            _ => None,
        };
        let (ic, id, s) = mio(self.modo).unwrap_or(("elige", "elige", l("Seleccionar y escribir", "Select and type")));
        if kit::boton(ui, ic, &self.con_atajo(s, id), mio(self.modo).is_some(), LADO).clicked() {
            self.elige(Modo::Elige);
            self.modo = Modo::Elige;
        }
        let (r, b) = ui.allocate_exact_size(vec2(15.0, LADO), Sense::click());
        if b.hovered() {
            ui.painter().rect_filled(r, 5.0, t.hover);
        }
        icono(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(13.0)), "baja", t.icon);
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, l("Más formas de elegir", "More selection tools")));
        menu(&b, 262.0, |ui| {
            for m in [Modo::Elige, Modo::Mano, Modo::Lazo, Modo::Marco] {
                if let Some((ic, id, s)) = mio(m)
                    && entrada(ui, ic, s, &self.atajo(id))
                {
                    self.modo = if m == Modo::Elige { Modo::Mano } else { Modo::Elige };
                    self.accion(&ctx, id);
                }
            }
            raya(ui);
            if entrada(ui, "", l("Seleccionar todo", "Select all"), &self.atajo("todo")) {
                self.accion(&ctx, "todo");
            }
            let hay = self.sel.len() > 1;
            ui.add_enabled_ui(!self.sel.is_empty(), |ui| {
                if entrada(ui, "marco", l("Meter en un marco", "Wrap in a frame"), &self.atajo("enmarca")) {
                    self.enmarca();
                }
            });
            ui.add_enabled_ui(hay, |ui| {
                if entrada(ui, "cuadricula", l("Ordenar en cuadrícula", "Tidy up in a grid"), &self.atajo("cuadricula")) {
                    self.cuadricula();
                }
            });
            if hay {
                raya(ui);
                self.panel_alinear(ui);
            }
        });
        separa(ui);
        let mut quita = None;
        for k in 0..self.ajustes.lapices.len() {
            let (ti, c, _) = self.ajustes.lapices[k];
            let act = self.modo == Modo::Lapiz(k);
            let resp = pluma(ui, ti, c, act, t);
            let resp = resp.on_hover_text(if k < 5 { self.con_atajo(nombre_tinta(ti), ["lapiz1", "lapiz2", "lapiz3", "lapiz4", "lapiz5"][k]) } else { nombre_tinta(ti).to_string() });
            if resp.clicked() && !act {
                self.elige(Modo::Lapiz(k));
            }
            let id = resp.id.with("lapiz");
            Popup::from_toggle_button_response(&resp).id(id).open_memory(if resp.clicked() && act || resp.secondary_clicked() { Some(egui::SetOpenCommand::Toggle) } else { None }).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_width(222.0);
                let n = &mut self.ajustes.lapices[k];
                kit::opciones(ui, &mut n.0, &[(Tinta::Pluma, l("Pluma", "Pen")), (Tinta::Marcador, l("Marcador", "Marker")), (Tinta::Tiza, l("Tiza", "Chalk")), (Tinta::Flecha, l("Flecha", "Arrow"))]);
                ui.add_space(6.0);
                kit::fila(ui, l("Grosor", "Width"), |ui| {
                    kit::grosor(ui, &mut n.2, 0.2, 80.0);
                });
                if n.0 == Tinta::Marcador {
                    kit::rotulo(ui, l("Cómo marca", "How it marks"));
                    kit::opciones(ui, &mut self.ajustes.subraya, &[(0, l("Texto", "Text")), (1, l("Recto", "Straight")), (2, l("Libre", "Freehand"))]);
                    ui.add_space(6.0);
                }
                let n = &mut self.ajustes.lapices[k];
                if let Some(Some(c)) = kit::selector(ui, Some(c), false, true) {
                    n.1 = c;
                }
                raya(ui);
                if self.ajustes.lapices.len() < 9 && entrada(ui, "duplicar", l("Otro como este", "Another like this"), "") {
                    let n = self.ajustes.lapices[k];
                    self.ajustes.lapices.insert(k + 1, n);
                }
                if self.ajustes.lapices.len() > 1 && entrada(ui, "borrar", l("Quitar", "Remove"), "") {
                    quita = Some(k);
                }
            });
        }
        if let Some(k) = quita {
            self.ajustes.lapices.remove(k);
            self.modo = Modo::Elige;
        }
        let b = kit::boton(ui, "goma", &self.con_atajo(l("Goma: otro clic para ajustarla", "Eraser: click again to adjust"), "goma"), self.modo == Modo::Goma, LADO);
        let ya = self.modo == Modo::Goma;
        if b.clicked() && !ya {
            self.elige(Modo::Goma);
        }
        Popup::from_toggle_button_response(&b).id(b.id.with("goma")).open_memory((b.clicked() && ya).then_some(egui::SetOpenCommand::Toggle)).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(220.0);
            kit::opciones(ui, &mut self.ajustes.goma_entera, &[(false, l("Sólo lo tocado", "Only what's touched")), (true, l("Trazo entero", "Whole stroke"))]);
            ui.add_space(6.0);
            kit::fila(ui, l("Tamaño", "Size"), |ui| kit::desliza(ui, &mut self.ajustes.goma, 3.0..=60.0, 120.0));
        });
        if kit::boton(ui, "laser", &self.con_atajo(l("Puntero láser", "Laser pointer"), "laser"), self.modo == Modo::Laser, LADO).clicked() {
            self.elige(Modo::Laser);
        }
        let b = kit::boton(ui, "compas", l("Regla y compás", "Ruler and compass"), self.regla.is_some() || self.compas.is_some(), LADO);
        menu(&b, 220.0, |ui| self.menu_instrumentos(ui, t));
        separa(ui);
        for (m, ic, s) in [(Modo::Mate, "mate", l("Fórmula", "Formula")), (Modo::Texto, "texto", l("Texto", "Text")), (Modo::Nota, "nota", l("Nota", "Sticky note"))] {
            if kit::boton(ui, ic, &self.con_atajo(s, ic), self.modo == m, LADO).clicked() {
                self.elige(m);
            }
        }
        let b = kit::boton(ui, "forma", l("Formas", "Shapes"), matches!(self.modo, Modo::Forma(_)), LADO);
        menu(&b, 184.0, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                for f in 0..FORMAS.len() as u8 {
                    let (r, resp) = ui.allocate_exact_size(vec2(42.0, 36.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 6.0, t.hover);
                    }
                    crate::iconos::forma(ui.painter(), f, r.shrink2(vec2(9.0, 8.0)), None, Stroke::new(1.4, t.icon));
                    if resp.clicked() {
                        self.elige(Modo::Forma(f));
                        ui.close();
                    }
                }
            });
        });
        if kit::boton(ui, "foto", l("Sacar el código de una imagen", "Get the code from an image"), self.foto.is_some(), LADO).clicked() {
            self.abre_foto(&ctx, None, None);
        }
        let b = kit::boton(ui, "conecta", &self.con_atajo(l("Conector", "Connector"), "conecta"), self.modo == Modo::Conecta, LADO);
        if b.clicked() {
            self.elige(Modo::Conecta);
        }
        separa(ui);
        let b = kit::boton(ui, "nodos", l("Cajas de cálculo", "Calculation boxes"), matches!(self.modo, Modo::Nodo(_)), LADO);
        menu(&b, 300.0, |ui| {
            for c in CLASES {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 6.0, t.hover);
                }
                icono(ui.painter(), Rect::from_center_size(r.left_center() + vec2(18.0, 0.0), Vec2::splat(18.0)), c.icono(), t.icon);
                ui.painter().text(r.min + vec2(38.0, 12.0), Align2::LEFT_CENTER, c.nombre(), theme::medium(13.0), t.text);
                ui.painter().text(r.min + vec2(38.0, 28.0), Align2::LEFT_CENTER, c.ayuda(), theme::regular(11.5), t.text_dim);
                if resp.clicked() {
                    self.elige(Modo::Nodo(c));
                    ui.close();
                }
            }
        });
        let b = kit::boton(ui, "parametrica", l("Imagen paramétrica", "Parametric image"), false, LADO);
        menu(&b, 340.0, |ui| self.menu_parametrica(ui));
        if kit::boton(ui, "hoja", &self.con_atajo(l("Hoja de cálculo", "Spreadsheet"), "hoja"), false, LADO).clicked() {
            self.nueva_hoja();
        }
        if kit::boton(ui, "grafica", &self.con_atajo(l("Gráfico", "Plot"), "grafica"), false, LADO).clicked() {
            self.nuevo_grafico();
        }
        let b = kit::boton(ui, "clip", l("Archivos", "Files"), false, LADO);
        menu(&b, 300.0, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            if crate::marcos::ficha(ui, "pdf", l("Importar y ver", "Import and show"), l("PDF, imágenes, SVG, HTML, Excel, CSV o .db", "PDF, images, SVG, HTML, Excel, CSV or .db"), false).clicked() {
                self.elige_archivo(&ctx);
                ui.close();
            }
            if crate::marcos::ficha(ui, "documento", l("Adjuntar como tarjeta", "Attach as a card"), l("Cualquier archivo, sin enseñar su contenido", "Any file, without showing its content"), false).clicked() {
                self.elige_documento(&ctx);
                ui.close();
            }
        });
    }
    fn menu_instrumentos(&mut self, ui: &mut Ui, t: &Tokens) {
        let c = self.cam().de(self.libre.center());
        for (k, s) in [l("Regla", "Ruler"), l("Escuadra (45°)", "Set square (45°)"), l("Cartabón (30° y 60°)", "Set square (30° and 60°)"), l("Transportador", "Protractor")].into_iter().enumerate() {
            let activa = self.regla.as_ref().is_some_and(|r| r.clase == k as u8);
            if entrada(ui, if k == 0 { "regla" } else if k == 3 { "transportador" } else { "escuadra" }, s, if activa { "✓" } else { "" }) {
                self.regla = if activa { None } else { Some(Regla::nueva(k as u8, c)) };
                self.a_lapiz();
            }
        }
        if entrada(ui, "compas", l("Compás", "Compass"), if self.compas.is_some() { "✓" } else { "" }) {
            self.compas = if self.compas.is_some() { None } else { Some(Compas::nuevo(c)) };
        }
        raya(ui);
        ui.add_space(2.0);
        for s in [
            l("Arrastra la regla para moverla y sus extremos para girarla. El lápiz se pega al borde.", "Drag the ruler to move it, and its ends to rotate it. The pen sticks to its edge."),
            l("Del compás: la aguja lo mueve, la cabeza lo abre y la mina dibuja el arco.", "On the compass, the needle moves it, the head opens it and the lead draws the arc."),
        ] {
            ui.label(egui::RichText::new(s).font(theme::regular(11.5)).color(t.text_dim));
            ui.add_space(3.0);
        }
    }
    fn a_lapiz(&mut self) {
        if !matches!(self.modo, Modo::Lapiz(_)) && self.regla.is_some() {
            self.elige(Modo::Lapiz(0));
        }
    }

    // ------------------------------------------------------------ propiedades
    fn propiedades(&mut self, ui: &mut Ui, t: &Tokens) {
        ui.spacing_mut().item_spacing.y = 5.0;
        if let Some(Edicion::Mate { id, ed, .. }) = &self.edicion {
            let (id, en_matriz) = (*id, ed.visual.as_ref().is_some_and(|e| e.en_matriz()));
            if let Some(o) = crate::mates::asistente::panel(ui, &mut self.grupo, en_matriz)
                && let Some(Edicion::Mate { ed, .. }) = &mut self.edicion
            {
                ed.orden(ui.ctx(), Self::id_formula(id), &o);
            }
            self.panel_citar(ui);
            return;
        }
        if let Some(c) = &mut self.compas {
            cabeza(ui, l("Compás", "Compass"), t);
            let mut r = c.r / CM;
            if kit::fila(ui, l("Radio (cm)", "Radius (cm)"), |ui| ui.add(egui::DragValue::new(&mut r).speed(0.02).range(0.05..=500.0).max_decimals(2)).changed()) {
                c.r = r * CM;
            }
            let c = c.clone();
            if kit::texto(ui, l("Dibujar el círculo completo", "Draw the full circle"), true, ui.available_width()).clicked() {
                let v = c.puntos(0.0, std::f32::consts::TAU, 1.5);
                self.pon_trazo(&v);
            }
            raya(ui);
        }
        if let Some(r) = &mut self.regla {
            let mut g = (-r.a.to_degrees()).rem_euclid(360.0);
            if kit::fila(ui, l("Giro de la regla (°)", "Ruler angle (°)"), |ui| ui.add(egui::DragValue::new(&mut g).speed(0.5).max_decimals(1)).changed()) {
                r.a = -g.to_radians();
            }
            raya(ui);
        }
        if let Some(Edicion::Texto { id, .. }) = &self.edicion {
            self.sel = vec![*id];
        }
        if self.modo == Modo::Marco {
            self.panel_marcos(ui, t);
        } else if self.sel.is_empty() {
            self.panel_capa(ui, t);
        } else {
            self.panel_seleccion(ui, t);
        }
    }
    /// Sin nada elegido: fondo de la capa y formato de los números.
    fn panel_capa(&mut self, ui: &mut Ui, t: &Tokens) {
        cabeza(ui, l("Fondo", "Background"), t);
        let mut f = self.capa().fondo.clone();
        let antes = f.clone();
        let lado = ((ui.available_width() - 3.0 * 6.0) / 4.0).floor();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            for (es, en, d, c, ln, paso) in fondo::HECHOS {
                let n = fondo::Fondo { dibujo: d, color: c, linea: ln, paso, fuerza: 0.5 };
                if muestra_fondo(ui, &n, lado, f.dibujo == d && f.color == c, t).on_hover_text(l(es, en)).clicked() {
                    f = n;
                }
            }
        });
        kit::rotulo(ui, l("Dibujo", "Pattern"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
            for (k, (es, en)) in fondo::DIBUJOS.iter().enumerate() {
                let n = fondo::Fondo { dibujo: k as u8, fuerza: 1.0, paso: if k == 4 { 1.0 } else { 3.0 }, color: f.color, linea: f.linea };
                if muestra_fondo(ui, &n, lado, f.dibujo == k as u8, t).on_hover_text(l(es, en)).clicked() {
                    if (f.dibujo == 4) != (k == 4) {
                        f.paso = if k == 4 { 1.0 } else { 5.0 };
                    }
                    f.dibujo = k as u8;
                }
            }
        });
        kit::fila(ui, l("Color", "Colour"), |ui| {
            if let Some(c) = kit::color(ui, l("Color del fondo", "Background colour"), f.color, true, false) {
                f.color = c;
            }
        });
        if f.dibujo > 0 {
            kit::fila(ui, l("Líneas", "Lines"), |ui| {
                if let Some(c) = kit::color(ui, l("Color de las líneas", "Line colour"), f.linea, true, false) {
                    f.linea = c;
                }
            });
            kit::fila(ui, l("Separación (mm)", "Spacing (mm)"), |ui| ui.add(egui::DragValue::new(&mut f.paso).speed(0.1).range(0.5..=100.0).max_decimals(1)));
            kit::fila(ui, l("Intensidad", "Strength"), |ui| kit::desliza(ui, &mut f.fuerza, 0.05..=1.0, 110.0));
        }
        if f != antes {
            self.recuerda();
            self.capa_mut().fondo = f;
        }
        raya(ui);
        cabeza(ui, l("Resultados", "Results"), t);
        let mut n = self.ajustes.forma;
        if formato(ui, &mut n) {
            self.ajustes.forma = n;
        }
    }
    fn panel_seleccion(&mut self, ui: &mut Ui, t: &Tokens) {
        let Some(i) = self.sel.first().and_then(|i| self.item(*i)).cloned() else { return };
        let varios = self.sel.len() > 1;
        let nombre = if varios { format!("{} {}", self.sel.len(), l("objetos", "items")) } else { nombre_cosa(&i.cosa).to_string() };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(nombre).font(theme::semibold(14.0)).color(t.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if kit::boton(ui, "borrar", l("Eliminar  (Supr)", "Delete  (Del)"), false, 26.0).clicked() {
                    self.edicion = None;
                    let s = self.sel.clone();
                    self.borra(&s);
                }
                if kit::boton(ui, "duplicar", &self.con_atajo(l("Duplicar", "Duplicate"), "duplica"), false, 26.0).clicked() {
                    self.copia();
                    let v = self.copiado.clone();
                    self.duplica(v, vec2(24.0, 24.0));
                }
                if kit::boton(ui, if i.fijo { "soltar" } else { "fijar" }, if i.fijo { l("Soltar", "Unlock") } else { l("Fijar en su sitio", "Lock in place") }, i.fijo, 26.0).clicked() {
                    self.cambia(|x| x.fijo = !i.fijo);
                }
                if kit::boton(ui, "detras", l("Enviar al fondo", "Send to back"), false, 26.0).clicked() {
                    self.ordena(false);
                }
                if kit::boton(ui, "delante", l("Traer al frente", "Bring to front"), false, 26.0).clicked() {
                    self.ordena(true);
                }
            });
        });
        if self.sel.is_empty() {
            return;
        }
        self.panel_alinear(ui);
        if self.sel.iter().any(|i| self.rico(*i).is_some()) {
            self.panel_texto(ui, t);
        }
        self.panel_citar(ui);
        let mismo = i.clone();
        match i.cosa {
            Cosa::Trazo { tinta, color, grosor, .. } => {
                let mut k = tinta;
                if kit::opciones(ui, &mut k, &[(Tinta::Pluma, l("Pluma", "Pen")), (Tinta::Marcador, l("Marcador", "Marker")), (Tinta::Tiza, l("Tiza", "Chalk")), (Tinta::Flecha, l("Flecha", "Arrow"))]) {
                    self.cambia(|x| if let Cosa::Trazo { tinta, .. } = &mut x.cosa { *tinta = k });
                }
                self.fila_color(ui, l("Color", "Colour"), Some(color), false, |x, c| if let (Cosa::Trazo { color, .. }, Some(c)) = (&mut x.cosa, c) { *color = c });
                self.fila_grosor(ui, grosor, |x, g| if let Cosa::Trazo { grosor, .. } = &mut x.cosa { *grosor = g });
                if tinta == Tinta::Flecha {
                    self.fila_altura(ui);
                }
            }
            Cosa::Forma { forma, relleno, borde, grosor, .. } => {
                self.fila_color(ui, l("Relleno", "Fill"), relleno, true, |x, c| if let Cosa::Forma { relleno, .. } = &mut x.cosa { *relleno = c });
                self.fila_color(ui, l("Borde", "Border"), Some(borde), false, |x, c| if let (Cosa::Forma { borde, .. }, Some(c)) = (&mut x.cosa, c) { *borde = c });
                self.fila_grosor(ui, grosor, |x, g| if let Cosa::Forma { grosor, .. } = &mut x.cosa { *grosor = g });
                let mut n = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(3.0);
                    for f in 0..FORMAS.len() as u8 {
                        let (r, resp) = ui.allocate_exact_size(vec2(35.0, 30.0), Sense::click());
                        if f == forma || resp.hovered() {
                            ui.painter().rect_filled(r, 6.0, if f == forma { t.checked } else { t.hover });
                        }
                        crate::iconos::forma(ui.painter(), f, r.shrink2(vec2(8.0, 7.0)), None, Stroke::new(1.3, t.icon));
                        if resp.clicked() {
                            n = Some(f);
                        }
                    }
                });
                if let Some(n) = n {
                    self.cambia(|x| if let Cosa::Forma { forma, .. } = &mut x.cosa { *forma = n });
                }
                self.fila_tamano(ui, v(i.tam));
            }
            Cosa::Marco { nombre, fondo } => {
                if !varios {
                    self.panel_marco(ui, i.id, &nombre, v(i.tam), t);
                }
                self.fila_color(ui, l("Relleno", "Fill"), fondo, true, |x, c| if let Cosa::Marco { fondo, .. } = &mut x.cosa { *fondo = c });
            }
            Cosa::Documento { nombre, peso, .. } if !varios => self.panel_documento(ui, i.id, &nombre, peso, t),
            Cosa::Pagina { .. } if varios => {
                kit::rotulo(ui, l("Colocar las páginas", "Arrange the pages"));
                let n = self.sel.len();
                if self.elige_reparto(ui, n) {
                    self.recoloca();
                }
            }
            Cosa::Nota { color, .. } => {
                kit::rotulo(ui, l("Color de la nota", "Note colour"));
                if let Some(Some(c)) = kit::paleta(ui, Some(color), &NOTAS) {
                    self.color_nota = c;
                    self.cambia(|x| if let Cosa::Nota { color, .. } = &mut x.cosa { *color = c });
                }
            }
            Cosa::Conector { tipo, puntas, color, grosor, ref pasos, .. } => {
                let doblado = !pasos.is_empty();
                let mut k = tipo;
                if kit::opciones(ui, &mut k, &[(0, l("Recto", "Straight")), (1, l("Codo", "Elbow")), (2, l("Curvo", "Curved"))]) {
                    self.tipo_conector = k;
                    self.cambia(|x| if let Cosa::Conector { tipo, .. } = &mut x.cosa { *tipo = k });
                }
                let mut p = puntas;
                if kit::opciones(ui, &mut p, &[([false, false], l("Línea", "Line")), ([false, true], l("Flecha", "Arrow")), ([true, true], l("Doble", "Double"))]) {
                    self.cambia(|x| if let Cosa::Conector { puntas, .. } = &mut x.cosa { *puntas = p });
                }
                self.fila_color(ui, l("Color", "Colour"), Some(color), false, |x, c| if let (Cosa::Conector { color, .. }, Some(c)) = (&mut x.cosa, c) { *color = c });
                self.fila_grosor(ui, grosor, |x, g| if let Cosa::Conector { grosor, .. } = &mut x.cosa { *grosor = g });
                self.fila_altura(ui);
                if doblado && kit::texto(ui, l("Quitarle la forma", "Reset shape"), false, ui.available_width()).clicked() {
                    self.cambia(|x| if let Cosa::Conector { pasos, .. } = &mut x.cosa { pasos.clear() });
                }
            }
            Cosa::Mate(f) => {
                self.fila_color(ui, l("Color", "Colour"), Some(f.color), false, |x, c| if let (Cosa::Mate(f), Some(c)) = (&mut x.cosa, c) { f.color = c });
                self.fila_color(ui, l("Color del resultado", "Result colour"), f.color_res, true, |x, c| if let Cosa::Mate(f) = &mut x.cosa { f.color_res = c });
                let mut z = f.cuerpo;
                if kit::fila(ui, l("Tamaño", "Size"), |ui| ui.add(egui::DragValue::new(&mut z).speed(0.2).range(6.0..=300.0).max_decimals(0)).changed()) {
                    self.cambia(|x| if let Cosa::Mate(f) = &mut x.cosa { f.cuerpo = z });
                }
                raya(ui);
                let mut k = f.resultado.map_or(0, |r| if r { 1 } else { 2 });
                kit::rotulo(ui, l("Enseñar el resultado", "Show the result"));
                if kit::opciones(ui, &mut k, &[(0, l("Con =", "With =")), (1, l("Siempre", "Always")), (2, l("Nunca", "Never"))]) {
                    self.cambia(|x| if let Cosa::Mate(f) = &mut x.cosa { f.resultado = [None, Some(true), Some(false)][k] });
                }
                let mut p = f.pasos;
                if kit::fila(ui, l("Pasos intermedios", "Intermediate steps"), |ui| kit::interruptor(ui, &mut p, "pasos")) {
                    self.empuja = Some(i.id);
                    self.cambia(|x| if let Cosa::Mate(f) = &mut x.cosa { f.pasos = p });
                }
                self.panel_resultado(ui, i.id, f.unidad, f.forma);
            }
            Cosa::Nodo(n) => self.panel_nodo(ui, i.id, n, t),
            Cosa::Grafica { mut fig } => {
                if kit::texto(ui, l("Abrir en grande", "Open full size"), true, ui.available_width()).clicked() {
                    self.edita(i.id);
                }
                ui.add_space(2.0);
                let antes = fig.clone();
                let solo = self.panel_figura(ui, i.id, &mut fig);
                if fig != antes {
                    if !solo {
                        self.recuerda();
                    }
                    if let Some(Cosa::Grafica { fig: f }) = self.muta(i.id).map(|i| &mut i.cosa) {
                        *f = fig;
                    }
                }
                ui.label(egui::RichText::new(l("Alt y arrastrar: gira o desplaza el gráfico", "Alt-drag to turn or pan the plot")).font(theme::regular(11.5)).color(t.text_dim));
            }
            Cosa::Hoja { .. } => {
                if kit::texto(ui, l("Abrir la hoja", "Open the sheet"), true, ui.available_width()).clicked() {
                    self.edita(i.id);
                }
            }
            Cosa::Imagen { .. } | Cosa::Pagina { .. } | Cosa::Documento { .. } => {
                self.fila_tamano(ui, v(i.tam));
                if !matches!(i.cosa, Cosa::Documento { .. }) && kit::texto(ui, l("Sacar el código LaTeX", "Get the LaTeX code"), false, ui.available_width()).clicked() {
                    let ctx = ui.ctx().clone();
                    self.foto_de(&ctx, i.id);
                }
            }
            Cosa::Texto { ancho, .. } => {
                let mut k = ancho.is_some();
                if kit::fila(ui, l("Ancho fijo", "Fixed width"), |ui| kit::interruptor(ui, &mut k, "ancho")) {
                    self.cambia(|x| {
                        let w = x.tam[0].max(120.0);
                        if let Cosa::Texto { ancho, .. } = &mut x.cosa {
                            *ancho = k.then_some(w);
                        }
                    });
                }
                if let Some(mut a) = ancho
                    && kit::fila(ui, l("Ancho", "Width"), |ui| ui.add(egui::DragValue::new(&mut a).speed(2.0).range(40.0..=5000.0).max_decimals(0)).changed())
                {
                    self.cambia(|x| if let Cosa::Texto { ancho, .. } = &mut x.cosa { *ancho = Some(a) });
                }
            }
        }
        if !varios {
            self.panel_ficha(ui, &mismo, t);
        }
        raya(ui);
        kit::fila(ui, l("Exportar", "Export"), |ui| {
            let ctx = ui.ctx().clone();
            for (s, e) in [("PNG", "png"), ("PDF", "pdf"), ("SVG", "svg")] {
                if kit::texto(ui, s, false, 0.0).clicked() {
                    self.exporta(&ctx, e, Que::Seleccion, false);
                }
            }
        });
    }
    /// Columnas con números de las hojas: «Hoja1!A1:A9».
    pub fn rangos(&self) -> Vec<String> {
        self.hojas().into_iter().filter_map(|(n, id)| Some(crate::hoja::columnas(self.calc.celdas.get(&id)?).into_iter().map(|r| format!("{n}!{r}")).collect::<Vec<_>>())).flatten().chain(self.columnas_datos()).collect()
    }
    pub fn cambia(&mut self, mut f: impl FnMut(&mut crate::modelo::Item)) {
        self.recuerda();
        for id in self.sel.clone() {
            if let Some(i) = self.muta(id) {
                f(i);
            }
        }
    }
    pub fn ordena(&mut self, delante: bool) {
        self.recuerda();
        let s = self.sel.clone();
        let c = self.capa_mut();
        let (mut a, b): (Vec<_>, Vec<_>) = c.items.drain(..).partition(|i| s.contains(&i.id) != delante);
        a.extend(b);
        c.items = a;
    }
    /// Por delante o por detrás de lo demás.
    fn fila_altura(&mut self, ui: &mut Ui) {
        let mut k = self.altura();
        if kit::opciones(ui, &mut k, &[(Some(true), l("Por delante", "In front")), (Some(false), l("Por detrás", "Behind"))]) && let Some(d) = k {
            self.ordena(d);
        }
    }
    fn fila_color(&mut self, ui: &mut Ui, s: &str, c: Option<crate::modelo::Rgb3>, nada: bool, f: impl Fn(&mut crate::modelo::Item, Option<crate::modelo::Rgb3>)) {
        if let Some(c) = kit::fila(ui, s, |ui| kit::color(ui, s, c, nada, true)) {
            self.cambia(|x| f(x, c));
        }
    }
    fn fila_grosor(&mut self, ui: &mut Ui, g: f32, f: impl Fn(&mut crate::modelo::Item, f32)) {
        let mut g = g;
        let ch = kit::fila(ui, l("Grosor", "Width"), |ui| kit::grosor(ui, &mut g, 0.0, 80.0));
        if ch {
            self.cambia(|x| f(x, g));
        }
    }
    fn fila_tamano(&mut self, ui: &mut Ui, t: Vec2) {
        let mut c = t / CM;
        let ch = kit::fila(ui, l("Tamaño (cm)", "Size (cm)"), |ui| {
            let b = ui.add(egui::DragValue::new(&mut c.y).speed(0.02).range(0.1..=2000.0).max_decimals(2)).changed();
            ui.label("×");
            ui.add(egui::DragValue::new(&mut c.x).speed(0.02).range(0.1..=2000.0).max_decimals(2)).changed() || b
        });
        if ch {
            self.cambia(|x| x.tam = [c.x * CM, c.y * CM]);
        }
    }
    /// Tipo, tamaño y estilo de letra, como en un procesador de textos.
    fn panel_texto(&mut self, ui: &mut Ui, t: &Tokens) {
        let Some(a) = self.letra_actual() else { return };
        let b = kit::desplegable(ui, &a.tipo, ui.available_width());
        Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(PANEL - 40.0);
            let id = ui.scope_id().with("busca");
            let mut s = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
            let e = kit::campo(ui, "busca letra", &mut s, l("Buscar tipo de letra", "Search fonts"), false, 0.0);
            if b.clicked() {
                s.clear();
                e.request_focus();
            }
            let k = s.to_lowercase();
            ui.data_mut(|d| d.insert_temp(id, s));
            let v: Vec<String> = crate::texto::nombres().into_iter().filter(|n| n.to_lowercase().contains(&k)).collect();
            egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show_rows(ui, 26.0, v.len(), |ui, q| {
                for n in v.get(q).unwrap_or_default() {
                    // Cada nombre se enseña con su propia letra.
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                    if *n == a.tipo || resp.hovered() {
                        ui.painter().rect_filled(r, 5.0, if *n == a.tipo { t.checked } else { t.hover });
                    }
                    let f = crate::texto::familia(ui.ctx(), n, false, false).0;
                    ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).text(r.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, n, egui::FontId::new(14.0, f), t.text);
                    if resp.clicked() {
                        self.formatea(&|l| l.tipo = n.clone());
                        ui.close();
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut z = a.cuerpo;
            if ui.add_sized(vec2(48.0, 27.0), egui::DragValue::new(&mut z).speed(0.3).range(3.0..=600.0).max_decimals(0)).changed() {
                self.formatea(&|l| l.cuerpo = z);
            }
            let b = kit::boton(ui, "baja", l("Tamaños", "Sizes"), false, 22.0);
            Popup::menu(&b).show(|ui| {
                ui.set_width(64.0);
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for s in CUERPOS {
                        if kit::texto(ui, s, false, 56.0).clicked() {
                            let z = s.parse().unwrap_or(20.0);
                            self.formatea(&|l| l.cuerpo = z);
                            ui.close();
                        }
                    }
                });
            });
            ui.add_space(4.0);
            for (s, on, tip, f) in [
                ("N", a.negrita, l("Negrita  (Ctrl+B)", "Bold  (Ctrl+B)"), 0),
                ("K", a.cursiva, l("Cursiva  (Ctrl+I)", "Italic  (Ctrl+I)"), 1),
                ("S", a.subrayado, l("Subrayado  (Ctrl+U)", "Underline  (Ctrl+U)"), 2),
                ("T", a.tachado, l("Tachado", "Strikethrough"), 3),
            ] {
                if letra(ui, l(s, ["B", "I", "U", "S"][f]), on, f, t).on_hover_text(tip).clicked() {
                    self.formatea(&|l| match f {
                        0 => l.negrita = !on,
                        1 => l.cursiva = !on,
                        2 => l.subrayado = !on,
                        _ => l.tachado = !on,
                    });
                }
            }
        });
        let Some(id) = self.sel.iter().copied().find(|i| self.rico(*i).is_some()) else { return };
        let (ali, inter) = self.rico(id).map_or((0, 1.2), |r| (r.alinea, r.interlinea));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (k, ic, tip) in [(0, "izq", l("A la izquierda", "Left")), (1, "centro", l("Centrado", "Centre")), (2, "der", l("A la derecha", "Right")), (3, "justifica", l("Justificado", "Justified"))] {
                if kit::boton(ui, ic, tip, ali == k, 27.0).clicked() {
                    self.recuerda();
                    for i in self.sel.clone() {
                        if let Some(r) = self.rico_mut(i) {
                            r.alinea = k;
                        }
                        // Sin un ancho no hay márgenes a los que llegar.
                        if k == 3
                            && let Some(i) = self.muta(i)
                            && let Cosa::Texto { ancho: a @ None, .. } = &mut i.cosa
                        {
                            *a = Some((i.tam[0] - 6.0).clamp(320.0, 520.0));
                        }
                    }
                }
            }
            ui.add_space(4.0);
            for (k, s, tip) in [(1, "x²", l("Superíndice", "Superscript")), (-1, "x₂", l("Subíndice", "Subscript"))] {
                if kit::texto(ui, s, a.sube == k, 27.0).on_hover_text(tip).clicked() {
                    self.formatea(&|l| l.sube = if a.sube == k { 0 } else { k });
                }
            }
            ui.add_space(4.0);
            for (ic, tip, ini) in [("lista", l("Lista", "Bulleted list"), false), ("numerada", l("Lista numerada", "Numbered list"), true)] {
                if kit::boton(ui, ic, tip, false, 27.0).clicked() {
                    self.vinetas(id, ini);
                }
            }
        });
        if let Some(Some(c)) = kit::fila(ui, l("Color del texto", "Text colour"), |ui| kit::color(ui, l("Color del texto", "Text colour"), Some(a.color), false, true)) {
            self.formatea(&|l| l.color = c);
        }
        if let Some(c) = kit::fila(ui, l("Resaltado", "Highlight"), |ui| kit::color(ui, l("Resaltado", "Highlight"), a.resalte, true, false)) {
            self.formatea(&|l| l.resalte = c);
        }
        let mut k = inter;
        if kit::fila(ui, l("Interlineado", "Line spacing"), |ui| ui.add(egui::DragValue::new(&mut k).speed(0.01).range(0.7..=4.0).max_decimals(2)).changed()) {
            self.recuerda();
            for i in self.sel.clone() {
                if let Some(r) = self.rico_mut(i) {
                    r.interlinea = k;
                }
            }
        }
        raya(ui);
    }
    /// Pone o quita viñetas o números delante de cada línea.
    fn vinetas(&mut self, id: u64, numera: bool) {
        self.recuerda();
        let Some(r) = self.rico_mut(id) else { return };
        let limpia = |s: &str| {
            let q = s.trim_start_matches("• ");
            let n = q.chars().take_while(char::is_ascii_digit).count();
            if n > 0 && q[n..].starts_with(". ") { q[n + 2..].to_string() } else { q.to_string() }
        };
        let con = r.texto.lines().next().is_some_and(|s| if numera { s.starts_with("1. ") } else { s.starts_with("• ") });
        let v: Vec<String> = r.texto.split('\n').enumerate().map(|(k, s)| if con { limpia(s) } else if numera { format!("{}. {}", k + 1, limpia(s)) } else { format!("• {}", limpia(s)) }).collect();
        // Línea a línea, para que cada una conserve su formato.
        let viejas: Vec<String> = r.texto.split('\n').map(Into::into).collect();
        for k in 0..v.len() {
            let antes = r.texto.clone();
            r.texto = v[..=k].iter().chain(&viejas[k + 1..]).map(String::as_str).collect::<Vec<_>>().join("\n");
            r.sigue(&antes, None);
        }
    }
    /// Unidad, decimales y formato del resultado.
    fn panel_resultado(&mut self, ui: &mut Ui, id: u64, unidad: String, forma: Option<Forma>) {
        let salida = self.calc.salidas.get(&id).cloned();
        let v = salida.map(|s| crate::unidades::compatibles(&self.calc.ambito, &s)).unwrap_or_default();
        kit::fila(ui, l("Unidad", "Unit"), |ui| self.elige_unidad(ui, id, &unidad, &v));
        let mut f = self.forma_de(forma);
        if formato(ui, &mut f) {
            self.cambia(|x| match &mut x.cosa {
                Cosa::Mate(m) => m.forma = Some(f),
                Cosa::Nodo(n) => n.forma = Some(f),
                _ => {}
            });
        }
        if forma.is_some() && kit::texto(ui, l("Usar el formato general", "Use the default format"), false, ui.available_width()).clicked() {
            self.cambia(|x| match &mut x.cosa {
                Cosa::Mate(m) => m.forma = None,
                Cosa::Nodo(n) => n.forma = None,
                _ => {}
            });
        }
    }
    fn elige_unidad(&mut self, ui: &mut Ui, id: u64, unidad: &str, v: &[&str]) {
        let k = ui.scope_id().with(("unidad", id));
        let mut s = ui.data(|d| d.get_temp::<String>(k)).unwrap_or_else(|| unidad.to_string());
        let b = kit::boton(ui, "baja", l("Unidades posibles", "Matching units"), false, 24.0);
        let mut pon = None;
        Popup::menu(&b).show(|ui| {
            ui.set_width(130.0);
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                if kit::texto(ui, l("Automática", "Automatic"), unidad.is_empty(), 118.0).clicked() {
                    pon = Some(String::new());
                    ui.close();
                }
                for u in v {
                    if kit::texto(ui, &crate::unidades::bonita(u), unidad == *u, 118.0).clicked() {
                        pon = Some((*u).into());
                        ui.close();
                    }
                }
            });
        });
        let e = kit::campo(ui, ("unidad", id), &mut s, l("Automática", "Automatic"), false, 112.0);
        if e.has_focus() {
            ui.data_mut(|d| d.insert_temp(k, s));
        } else if e.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(k));
            if s.trim() != unidad {
                pon = Some(s.trim().into());
            }
        }
        if let Some(u) = pon {
            self.pon_unidad(&u);
        }
    }
    fn panel_nodo(&mut self, ui: &mut Ui, id: u64, n: crate::nodos::Nodo, t: &Tokens) {
        if n.viva.is_some() {
            self.panel_viva(ui, id, t);
            return;
        }
        let mut m = n.clone();
        if n.clase.da() {
            let k = ui.scope_id().with(("nombre", id));
            let mut s = ui.data(|d| d.get_temp::<String>(k)).unwrap_or_else(|| n.nombre.clone());
            let e = kit::fila(ui, l("Variable", "Variable"), |ui| kit::campo(ui, ("variable", id), &mut s, "", true, 126.0));
            if e.has_focus() {
                ui.data_mut(|d| d.insert_temp(k, s));
            } else if e.lost_focus() {
                ui.data_mut(|d| d.remove::<String>(k));
                let s = s.trim().to_string();
                if s != n.nombre && self.calc.ambito.nombre(&s).is_some() {
                    m.nombre = self.nombre_libre(&s, id);
                }
            }
        }
        if n.clase.escribe() && kit::texto(ui, l("Editar la fórmula", "Edit the formula"), true, ui.available_width()).clicked() {
            self.edita(id);
            return;
        }
        if n.clase == Clase::Deslizador {
            kit::opciones(ui, &mut m.entero, &[(false, l("Con decimales", "Decimals")), (true, l("Sólo enteros", "Integers only"))]);
            let ancho = (n.max - n.min).abs().max(1e-9);
            let dec = if m.entero { 0 } else { 9 };
            for (s, x, p) in [(l("Valor", "Value"), &mut m.valor, ancho / 200.0), (l("Mínimo", "Minimum"), &mut m.min, ancho / 100.0), (l("Máximo", "Maximum"), &mut m.max, ancho / 100.0), (l("Paso", "Step"), &mut m.paso, ancho / 1000.0)] {
                // Hasta terminar de escribir no se cambia: «25» pasa antes por «2».
                let e = kit::fila(ui, s, |ui| ui.add_sized(vec2(112.0, 26.0), egui::DragValue::new(x).speed(if dec == 0 { p.max(0.05) } else { p }).max_decimals(dec).update_while_editing(false)));
                if s == l("Paso", "Step") {
                    e.on_hover_text(l("De cuánto en cuánto cambia. Con 0 se mueve sin saltos.", "How much it changes each time. With 0 it moves smoothly."));
                }
            }
            if m.entero && !n.entero {
                (m.min, m.max, m.paso) = (m.min.round(), m.max.round(), m.paso.round().max(1.0));
            }
            m.sana();
            if (m.min, m.max, m.paso, m.valor, m.entero) != (n.min, n.max, n.paso, n.valor, n.entero) {
                m.desliza(m.valor);
            }
            kit::fila(ui, l("Unidad", "Unit"), |ui| kit::campo(ui, ("unidad fija", id), &mut m.unidad, l("Ninguna", "None"), false, 112.0));
            kit::rotulo(ui, l("Carril", "Track"));
            kit::opciones(ui, &mut m.log, &[(false, l("Lineal", "Linear")), (true, l("Logarítmico", "Logarithmic"))]);
            if m.log && !m.decadas() {
                ui.label(egui::RichText::new(l("Para ser logarítmico, el mínimo y el máximo tienen que ser mayores que cero.", "To be logarithmic, the minimum and maximum must be greater than zero.")).font(theme::regular(12.0)).color(t.text_dim));
            }
            kit::fila(ui, l("Largo", "Length"), |ui| ui.add_sized(vec2(64.0, 26.0), egui::DragValue::new(&mut m.largo).speed(1.0).range(60.0..=1000.0).max_decimals(0)));
            kit::fila(ui, l("Enseñar mínimo y máximo", "Show minimum and maximum"), |ui| kit::interruptor(ui, &mut m.extremos, "extremos"));
            kit::rotulo(ui, l("Valor escrito", "Written value"));
            let mut f = self.forma_de(n.forma);
            if formato(ui, &mut f) {
                m.forma = Some(f);
            }
            if n.forma.is_some() && kit::texto(ui, l("Usar el formato general", "Use the default format"), false, ui.available_width()).clicked() {
                m.forma = None;
            }
            kit::rotulo(ui, l("Caja", "Box"));
        }
        if n.clase == Clase::Comprueba {
            for (k, s, e) in [(0, l("Si cumple", "If it passes"), l("Cumple", "Passes")), (1, l("Si no", "If not"), l("No cumple", "Fails"))] {
                kit::fila(ui, s, |ui| kit::campo(ui, ("dice", id, k), &mut m.dice[k], e, false, 126.0));
            }
        }
        if n.clase == Clase::Selector {
            let mut quita = None;
            for (k, o) in m.opciones.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    kit::campo(ui, ("opcion", id, k), &mut o[0], l("Nombre", "Name"), false, 94.0);
                    kit::campo(ui, ("valor", id, k), &mut o[1], l("Valor", "Value"), true, 96.0);
                    if kit::boton(ui, "cerrar", l("Quitar esta opción", "Remove this option"), false, 20.0).clicked() {
                        quita = Some(k);
                    }
                });
            }
            if let Some(k) = quita {
                m.opciones.remove(k);
            }
            if kit::texto(ui, l("Añadir opción", "Add option"), false, ui.available_width()).clicked() {
                m.opciones.push([String::new(), String::new()]);
            }
            m.elegida = m.elegida.min(m.opciones.len().saturating_sub(1));
        }
        if let Some(f) = &mut m.fig {
            let e = self.grabados.get(&id).map(|g| g.1.errors.clone()).unwrap_or_default();
            let h = self.rangos();
            let s = crate::pizarra::con_latex(f).sueltas(self.calc.nodos.get(&id).and_then(|r| r.ambito.as_ref()).unwrap_or(&self.calc.ambito));
            self.panel.muestra(ui, id, f, &e, &h, &s);
            if let Some(crate::grafica::Pide::Archivo) = self.panel.pide.take() {
                self.pide_datos(ui.ctx(), id);
            }
        }
        kit::fila(ui, l("Título", "Title"), |ui| kit::campo(ui, ("titulo", id), &mut m.titulo, n.clase.nombre(), false, 126.0));
        kit::fila(ui, l("Color de la caja", "Box colour"), |ui| {
            if let Some(c) = kit::color(ui, l("Color de la caja", "Box colour"), n.color, true, false) {
                m.color = c;
            }
        });
        let numero = n.clase.da() && n.clase != Clase::Deslizador || n.clase == Clase::Resultado;
        if numero && n.clase != Clase::Selector {
            kit::fila(ui, l("Pasos intermedios", "Intermediate steps"), |ui| kit::interruptor(ui, &mut m.pasos, "pasos"));
        }
        if m != n {
            self.recuerda();
            if let Some(Cosa::Nodo(x)) = self.muta(id).map(|i| &mut i.cosa) {
                *x = m;
            }
        }
        if numero {
            self.panel_resultado(ui, id, n.unidad, n.forma);
        }
        if let Some(e) = self.calc.nodos.get(&id).and_then(|r| r.error.as_ref()) {
            ui.label(egui::RichText::new(e).font(theme::regular(12.0)).color(crate::mates::ERROR));
        }
        let _ = t;
    }
    /// Menú del campo donde se escribe una fórmula.
    pub fn menu_formula(&mut self, ui: &mut Ui, id: u64, visual: &mut bool) {
        kit::opciones(ui, visual, &[(false, "LaTeX"), (true, l("Montada", "Laid out"))]);
        ui.add_space(4.0);
        let Some((unidad, forma, pasos)) = self.item(id).and_then(|i| match &i.cosa {
            Cosa::Mate(f) => Some((f.unidad.clone(), f.forma, f.pasos)),
            Cosa::Nodo(n) => Some((n.unidad.clone(), n.forma, n.pasos)),
            _ => None,
        }) else {
            return;
        };
        let sel = std::mem::replace(&mut self.sel, vec![id]);
        let mut p = pasos;
        if kit::fila(ui, l("Pasos intermedios", "Intermediate steps"), |ui| kit::interruptor(ui, &mut p, "pasos")) {
            self.cambia(|x| match &mut x.cosa {
                Cosa::Mate(f) => f.pasos = p,
                Cosa::Nodo(n) => n.pasos = p,
                _ => {}
            });
        }
        self.panel_resultado(ui, id, unidad, forma);
        self.sel = sel;
    }
    pub fn menu_contexto(&mut self, resp: &Response) {
        if resp.secondary_clicked() {
            let m = resp.interact_pointer_pos().map(|q| self.cam().de(q));
            self.cierra_edicion();
            match m.and_then(|m| self.bajo(m)) {
                Some(id) if !self.sel.contains(&id) => self.sel = vec![id],
                Some(_) => {}
                None => {
                    self.sel.clear();
                    self.cruz = m;
                }
            }
        }
        resp.context_menu(|ui| {
            ui.set_width(230.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            let ctx = ui.ctx().clone();
            if self.sel.is_empty() {
                if entrada(ui, "mate", l("Fórmula aquí", "Formula here"), "")
                    && let Some(c) = self.cruz
                {
                    self.nueva_mate(c, "");
                }
                if entrada(ui, "texto", l("Texto aquí", "Text here"), "\"")
                    && let Some(c) = self.cruz
                {
                    self.nuevo_texto(c);
                }
                raya(ui);
                if entrada(ui, "clip", l("Importar un archivo…", "Import a file…"), &self.atajo("importa")) {
                    self.elige_archivo(&ctx);
                }
                if entrada(ui, "documento", l("Adjuntar un documento…", "Attach a document…"), "") {
                    self.elige_documento(&ctx);
                }
                if entrada(ui, "encuadrar", l("Ver todo", "Fit everything"), &self.atajo("encuadra")) {
                    self.encuadra();
                }
                if entrada(ui, "fondo", l("Cambiar el fondo", "Change background"), "") {
                    self.pon_panel(true);
                }
                return;
            }
            let i = self.sel.first().and_then(|i| self.item(*i)).cloned();
            if self.sel.len() == 1
                && let Some(i) = &i
                && !matches!(i.cosa, Cosa::Trazo { .. } | Cosa::Imagen { .. } | Cosa::Pagina { .. } | Cosa::Conector { .. })
                && entrada(ui, "editar", l("Editar", "Edit"), l("Intro", "Enter"))
            {
                self.edita(i.id);
            }
            if self.sel.len() == 1
                && let Some(i) = i.as_ref().filter(|i| matches!(i.cosa, Cosa::Imagen { .. } | Cosa::Pagina { .. }))
                && entrada(ui, "foto", l("Sacar el código LaTeX", "Get the LaTeX code"), "")
            {
                self.foto_de(&ctx, i.id);
            }
            if let Some(Cosa::Mate(f)) = i.as_ref().map(|i| &i.cosa) {
                let p = !f.pasos;
                if entrada(ui, "pasos", if p { l("Ver los pasos", "Show steps") } else { l("Ocultar los pasos", "Hide steps") }, "") {
                    self.empuja = i.as_ref().map(|i| i.id);
                    self.cambia(|x| if let Cosa::Mate(f) = &mut x.cosa { f.pasos = p });
                }
                if entrada(ui, "", l("Copiar en LaTeX", "Copy as LaTeX"), "") {
                    let r = i.as_ref().and_then(|i| self.calc.salidas.get(&i.id)).filter(|s| s.error.is_none() && !s.tex.is_empty());
                    ctx.copy_text(r.map_or_else(|| f.tex.clone(), |s| format!("{} = {}", crate::formula::sin_igual(&f.tex, s), s.tex)));
                }
            }
            if let Some(Cosa::Documento { .. }) = i.as_ref().map(|i| &i.cosa)
                && entrada(ui, "guardar", l("Guardar una copia…", "Save a copy…"), "")
                && let Some(id) = i.as_ref().map(|i| i.id)
            {
                self.saca_documento(&ctx, id);
            }
            let marco = matches!(i.as_ref().map(|i| &i.cosa), Some(Cosa::Marco { .. }));
            for (s, e) in [(l("Exportar en PDF…", "Export as PDF…"), "pdf"), (l("Exportar en PNG…", "Export as PNG…"), "png")] {
                if entrada(ui, if e == "pdf" { "exportar" } else { "" }, s, "") {
                    self.exporta(&ctx, e, Que::Seleccion, true);
                }
            }
            raya(ui);
            if entrada(ui, "duplicar", l("Duplicar", "Duplicate"), &self.atajo("duplica")) {
                self.accion(&ctx, "duplica");
            }
            if !marco && entrada(ui, "marco", l("Meter en un marco", "Wrap in a frame"), &self.atajo("enmarca")) {
                self.enmarca();
            }
            if entrada(ui, "delante", l("Traer al frente", "Bring to front"), &self.atajo("delante")) {
                self.ordena(true);
            }
            if entrada(ui, "detras", l("Enviar al fondo", "Send to back"), &self.atajo("detras")) {
                self.ordena(false);
            }
            let fijo = i.as_ref().is_some_and(|i| i.fijo);
            if entrada(ui, if fijo { "soltar" } else { "fijar" }, if fijo { l("Soltar", "Unlock") } else { l("Fijar en su sitio", "Lock in place") }, &self.atajo("fija")) {
                self.cambia(|x| x.fijo = !fijo);
            }
            raya(ui);
            if entrada(ui, "borrar", if marco { l("Quitar el marco", "Remove the frame") } else { l("Eliminar", "Delete") }, l("Supr", "Del")) {
                let s = self.sel.clone();
                self.borra(&s);
            }
            if marco && entrada(ui, "", l("Eliminar con lo que tiene dentro", "Delete with its contents"), "") {
                let s = self.con_contenido(&self.sel);
                self.borra(&s);
            }
        });
    }
}

fn cabeza(ui: &mut Ui, s: &str, t: &Tokens) {
    ui.label(egui::RichText::new(s).font(theme::semibold(14.0)).color(t.text));
}
fn nombre_tinta(t: Tinta) -> &'static str {
    match t {
        Tinta::Pluma => l("Pluma: otro clic para cambiarla", "Pen: click again to change it"),
        Tinta::Marcador => l("Marcador: otro clic para cambiarlo", "Marker: click again to change it"),
        Tinta::Tiza => l("Tiza: otro clic para cambiarla", "Chalk: click again to change it"),
        Tinta::Flecha => l("Flecha a mano: otro clic para cambiarla", "Freehand arrow: click again to change it"),
    }
}
fn nombre_cosa(c: &Cosa) -> &'static str {
    match c {
        Cosa::Trazo { .. } => l("Trazo", "Stroke"),
        Cosa::Nota { .. } => l("Nota", "Note"),
        Cosa::Texto { .. } => l("Texto", "Text"),
        Cosa::Forma { .. } => l("Forma", "Shape"),
        Cosa::Conector { .. } => l("Conector", "Connector"),
        Cosa::Mate(_) => l("Fórmula", "Formula"),
        Cosa::Imagen { .. } => l("Imagen", "Image"),
        Cosa::Pagina { .. } => l("Página", "Page"),
        Cosa::Hoja { .. } => l("Hoja", "Sheet"),
        Cosa::Grafica { .. } => l("Gráfico", "Plot"),
        Cosa::Nodo(n) if n.viva.is_some() => l("Dibujo", "Drawing"),
        Cosa::Nodo(n) => n.clase.nombre(),
        Cosa::Marco { .. } => l("Marco", "Frame"),
        Cosa::Documento { .. } => l("Documento", "Document"),
    }
}
/// Lápiz de la barra, con su color en la punta.
fn pluma(ui: &mut Ui, ti: Tinta, c: crate::modelo::Rgb3, act: bool, t: &Tokens) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(30.0, LADO), Sense::click());
    if act || resp.hovered() {
        ui.painter().rect_filled(r, 7.0, if act { t.checked } else { t.hover });
    }
    let ic = match ti {
        Tinta::Pluma => "lapiz",
        Tinta::Marcador => "marcador",
        Tinta::Tiza => "tiza",
        Tinta::Flecha => "flecha",
    };
    icono(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 3.0), Vec2::splat(19.0)), ic, if act { t.accent_text } else { t.icon });
    let q = Rect::from_center_size(pos2(r.center().x, r.max.y - 5.0), vec2(15.0, 3.0));
    ui.painter().rect_filled(q, 1.5, if c == AUTO { t.text } else { rgb(c) });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, act, nombre_tinta(ti)));
    resp
}
/// Botón de negrita, cursiva, subrayado o tachado, dibujado con su propio efecto.
fn letra(ui: &mut Ui, s: &str, on: bool, k: usize, t: &Tokens) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(27.0), Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(r, 6.0, if on { t.checked } else { t.hover });
    }
    let c = if on { t.accent_text } else { t.icon };
    let raya = Stroke::new(1.2, c);
    let f = egui::TextFormat { font_id: if k == 0 { theme::semibold(14.0) } else { theme::regular(14.0) }, color: c, italics: k == 1, underline: if k == 2 { raya } else { Stroke::NONE }, strikethrough: if k == 3 { raya } else { Stroke::NONE }, ..Default::default() };
    let g = ui.painter().layout_job(egui::text::LayoutJob::single_section(s.into(), f));
    ui.painter().galley(r.center() - g.size() / 2.0, g, c);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, s));
    resp
}
fn muestra_fondo(ui: &mut Ui, f: &fondo::Fondo, w: f32, act: bool, t: &Tokens) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 36.0), Sense::click());
    let q = r.shrink(2.0);
    let p = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
    p.rect_filled(q, 0.0, f.base(t.lienzo));
    let cam = crate::lienzo::Cam { zoom: 1.0, origen: Vec2::ZERO, vista: q };
    fondo::pinta(&p, &cam, q, f, t.lienzo);
    ui.painter().rect_stroke(r, 3.0, if act { Stroke::new(1.6, t.text) } else { Stroke::new(1.0, if resp.hovered() { t.text_dim } else { t.border_strong }) }, StrokeKind::Inside);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
/// Decimales y tipo de salida. `true` si cambia.
fn formato(ui: &mut Ui, f: &mut Forma) -> bool {
    let antes = *f;
    kit::fila(ui, l("Formato", "Format"), |ui| {
        let n = |m: &(nucleo::Modo, &'static str, &'static str, &'static str)| l(m.1, m.2);
        let v: Vec<String> = MODOS.iter().map(|m| format!("{}   {}", n(m), if crate::i18n::coma() { m.3.to_string() } else { m.3.replace(',', ".") })).collect();
        let v: Vec<&str> = v.iter().map(String::as_str).collect();
        if let Some(k) = kit::lista(ui, MODOS.get(usize::from(f.modo)).map_or("", n), 134.0, &v) {
            f.modo = k as u8;
        }
    });
    if !matches!(f.modo, 4..=6 | 8 | 9) {
        kit::fila(ui, l("Decimales", "Decimals"), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if kit::boton(ui, "mas", "", false, 24.0).clicked() {
                f.dec = (f.dec + 1).min(15);
            }
            ui.add_sized(vec2(24.0, 24.0), egui::Label::new(f.dec.to_string()));
            if kit::boton(ui, "menos", "", false, 24.0).clicked() {
                f.dec = f.dec.saturating_sub(1);
            }
        });
        kit::fila(ui, l("Mantener los ceros", "Keep trailing zeros"), |ui| kit::interruptor(ui, &mut f.fijos, "ceros"));
    }
    *f != antes
}
