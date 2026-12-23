//! Piezas pequeñas de la interfaz: botones de icono, colores, deslizadores y rótulos.
use crate::iconos::icono;
use crate::mates::l;
use crate::modelo::{AUTO, COLORES, Rgb3, de32, rgb, sobre};
use crate::theme::{self, Tokens};
use egui::{Color32, CursorIcon, Popup, PopupCloseBehavior, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// Botón cuadrado con un icono.
pub(crate) fn boton(ui: &mut Ui, ic: &str, tip: &str, activo: bool, lado: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(lado), Sense::click());
    let vivo = ui.is_enabled();
    if vivo && (activo || resp.hovered()) {
        ui.painter().rect_filled(r, 7.0, if activo { t.checked } else { t.hover });
    }
    let c = if !vivo { t.text_disabled } else if activo { t.accent_text } else { t.icon };
    icono(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat((lado * 0.6).min(20.0))), ic, c);
    let n = tip.to_string();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, vivo, activo, &n));
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
/// Botón de texto sin marco, del ancho pedido (0: el justo).
pub(crate) fn texto(ui: &mut Ui, s: &str, activo: bool, ancho: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let g = ui.painter().layout_no_wrap(s.into(), if activo { theme::medium(12.5) } else { theme::regular(12.5) }, t.text);
    let w = if ancho > 0.0 { ancho } else { g.size().x + 18.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, 27.0), Sense::click());
    if activo || resp.hovered() {
        ui.painter().rect_filled(r, 6.0, if activo { t.checked } else { t.hover });
    }
    let c = if activo || resp.hovered() { t.text } else { t.text_dim };
    ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).galley_with_override_text_color(pos2((r.center().x - g.size().x / 2.0).max(r.min.x + 4.0), r.center().y - g.size().y / 2.0), g, c);
    let n = s.to_string();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, activo, &n));
    resp
}
/// Fila de opciones excluyentes. `true` si ha cambiado.
pub(crate) fn opciones<T: PartialEq + Copy>(ui: &mut Ui, v: &mut T, ops: &[(T, &str)]) -> bool {
    let t = Tokens::get(ui.ctx());
    let antes = *v;
    let ancho = ui.available_width();
    let w = (ancho / ops.len().max(1) as f32).floor();
    let (r, _) = ui.allocate_exact_size(vec2(ancho, 28.0), Sense::hover());
    ui.painter().rect_filled(r, 7.0, t.input);
    ui.painter().rect_stroke(r, 7.0, Stroke::new(1.0, t.border), StrokeKind::Inside);
    for (i, (k, s)) in ops.iter().enumerate() {
        let q = Rect::from_min_size(r.min + vec2(w * i as f32, 0.0), vec2(w, 28.0)).shrink(2.0);
        let resp = ui.interact(q, ui.scope_id().with(("op", i, s)), Sense::click());
        let sel = *v == *k;
        if sel || resp.hovered() {
            ui.painter().rect_filled(q, 5.0, if sel { t.checked } else { t.hover });
        }
        // Lo que no cabe se escribe algo más pequeño antes que cortarlo.
        let largo = ui.painter().layout_no_wrap((*s).into(), theme::regular(12.0), t.text).size().x;
        let z = 12.0 * ((q.width() - 6.0) / largo.max(1.0)).clamp(0.78, 1.0);
        ui.painter().with_clip_rect(q).text(q.center(), egui::Align2::CENTER_CENTER, s, theme::regular(z), if sel { t.text } else { t.text_dim });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, *s));
        if resp.clicked() {
            *v = *k;
        }
    }
    *v != antes
}
/// Casilla para escribir. `sal` la distingue de sus vecinas y fija su identidad: así no pierde el
/// foco cuando por encima aparece o desaparece algo mientras se teclea.
pub(crate) fn campo(ui: &mut Ui, sal: impl std::hash::Hash + std::fmt::Debug, s: &mut String, ejemplo: &str, mono: bool, ancho: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let f = if mono { theme::mono(13.0) } else { theme::regular(13.0) };
    let w = if ancho > 0.0 { ancho } else { ui.available_width() };
    ui.add(egui::TextEdit::singleline(s).id_salt(sal).margin(egui::Margin::symmetric(8, 5)).font(f.clone()).hint_text(egui::RichText::new(ejemplo).font(f).color(t.text_disabled)).desired_width(w.max(24.0)))
}
/// Deslizador de grosores: fino abajo, donde se nota, y con el valor escrito al lado para ponerlo exacto.
pub(crate) fn grosor(ui: &mut Ui, x: &mut f32, min: f32, max: f32) -> bool {
    let antes = *x;
    let mut toca = ui.add_sized(vec2(50.0, 25.0), egui::DragValue::new(x).speed(0.05).range(min..=max).max_decimals(2)).on_hover_text(l("Haz clic para escribir el valor", "Click to type the value")).changed();
    const K: f32 = 2.6;
    let mut u = ((*x - min) / (max - min)).clamp(0.0, 1.0).powf(1.0 / K);
    if desliza(ui, &mut u, 0.0..=1.0, (ui.available_width() - 4.0).clamp(60.0, 110.0)).changed() {
        let v = min + (max - min) * u.powf(K);
        // Pasos redondos: décimas en lo fino, medios y enteros en lo grueso.
        let q = if v < 5.0 { 0.1 } else if v < 20.0 { 0.5 } else { 1.0 };
        *x = ((v / q).round() * q).clamp(min, max);
        toca = true;
    }
    toca && (*x - antes).abs() > 1e-6
}
/// Rótulo de un apartado.
pub(crate) fn rotulo(ui: &mut Ui, s: &str) {
    let t = Tokens::get(ui.ctx());
    ui.add_space(7.0);
    ui.label(egui::RichText::new(s).font(theme::medium(11.5)).color(t.text_dim));
}
/// Nombre a la izquierda y control a la derecha.
pub(crate) fn fila<R>(ui: &mut Ui, s: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.add(egui::Label::new(egui::RichText::new(s).color(t.text_dim)).truncate());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), f).inner
    })
    .inner
}
pub(crate) fn desliza<N: egui::emath::Numeric>(ui: &mut Ui, x: &mut N, r: std::ops::RangeInclusive<N>, w: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let (q, mut resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click_and_drag());
    let (a, b) = (r.start().to_f64(), r.end().to_f64());
    let via = q.shrink2(vec2(6.0, 0.0));
    if let Some(p) = resp.interact_pointer_pos().filter(|_| b > a) {
        let k = f64::from(((p.x - via.min.x) / via.width().max(1.0)).clamp(0.0, 1.0));
        let v = N::from_f64(a + (b - a) * k);
        if v != *x {
            *x = v;
            resp.mark_changed();
        }
    }
    let k = if b > a { ((x.to_f64() - a) / (b - a)).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let (y, u) = (q.center().y, via.min.x + via.width() * k);
    ui.painter().line_segment([pos2(via.min.x, y), pos2(via.max.x, y)], Stroke::new(2.5, t.border_strong));
    ui.painter().line_segment([pos2(via.min.x, y), pos2(u, y)], Stroke::new(2.5, t.text_dim));
    ui.painter().circle_filled(pos2(u, y), if resp.hovered() || resp.dragged() { 6.0 } else { 5.0 }, t.text);
    resp.widget_info(|| egui::WidgetInfo::slider(true, x.to_f64(), ""));
    resp
}
/// Interruptor.
pub(crate) fn interruptor(ui: &mut Ui, v: &mut bool, nombre: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
    let k = ui.ctx().animate_bool_with_time(resp.id, *v, 0.12);
    ui.painter().rect_filled(r, 9.0, t.border_strong.lerp_to_gamma(t.text, k * 0.85));
    ui.painter().circle_filled(pos2(r.min.x + 9.0 + 14.0 * k, r.center().y), 6.5, if t.dark { t.panel.lerp_to_gamma(t.text, 1.0 - k) } else { Color32::WHITE });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *v, nombre));
    if resp.clicked() {
        *v = !*v;
        return true;
    }
    false
}
fn muestra(ui: &Ui, r: Rect, c: Option<Rgb3>, fondo: Color32) {
    let t = Tokens::get(ui.ctx());
    let p = ui.painter();
    match c {
        None => {
            p.rect(r, 5.0, t.input, Stroke::new(1.0, t.border_strong), StrokeKind::Inside);
            p.line_segment([r.left_bottom() + vec2(3.5, -3.5), r.right_top() + vec2(-3.5, 3.5)], Stroke::new(1.2, t.text_dim));
        }
        Some(AUTO) => {
            p.rect(r, 5.0, sobre(AUTO, fondo), Stroke::new(1.0, t.border_strong), StrokeKind::Inside);
            p.text(r.center(), egui::Align2::CENTER_CENTER, "A", theme::medium(10.0), fondo);
        }
        Some(c) => {
            p.rect(r, 5.0, rgb(c), Stroke::new(1.0, t.border_strong), StrokeKind::Inside);
        }
    }
}
/// Muestra de color que abre el selector. `nada` permite quitarlo y `auto` el automático.
pub(crate) fn color(ui: &mut Ui, tip: &str, actual: Option<Rgb3>, nada: bool, auto: bool) -> Option<Option<Rgb3>> {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    muestra(ui, r.shrink(1.0), actual, t.lienzo);
    let resp = resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand);
    let mut o = None;
    Popup::menu(&resp).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(204.0);
        if let Some(c) = selector(ui, actual, nada, auto) {
            o = Some(c);
        }
    });
    o
}
/// Paleta, código hexadecimal y mezclador.
pub(crate) fn selector(ui: &mut Ui, actual: Option<Rgb3>, nada: bool, auto: bool) -> Option<Option<Rgb3>> {
    let t = Tokens::get(ui.ctx());
    let mut o = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        let lista = nada.then_some(None).into_iter().chain(COLORES.iter().filter(|c| auto || **c != AUTO).map(|c| Some(*c)));
        for c in lista {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(25.0), Sense::click());
            muestra(ui, r.shrink(2.5), c, t.lienzo);
            if actual == c {
                ui.painter().rect_stroke(r, 7.0, Stroke::new(1.4, t.text), StrokeKind::Inside);
            }
            let tip = match c {
                None => l("Sin color", "No colour"),
                Some(AUTO) => l("Automático: contrasta con el fondo", "Automatic: contrasts with the background"),
                _ => "",
            };
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            if if tip.is_empty() { resp } else { resp.on_hover_text(tip) }.clicked() {
                o = Some(c);
            }
        }
    });
    let mut c = actual.map_or(t.text, |c| sobre(c, t.lienzo));
    if mezclador(ui, &mut c) {
        o = Some(Some(de32(c)));
    }
    let id = ui.scope_id().with("hex");
    let k = de32(c);
    let mut s = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| format!("#{:02X}{:02X}{:02X}", k[0], k[1], k[2]));
    let e = ui.add(egui::TextEdit::singleline(&mut s).font(theme::mono(12.0)).desired_width(90.0));
    if e.has_focus() {
        let h = s.trim().trim_start_matches('#').to_string();
        if e.changed()
            && h.len() == 6
            && let Ok(x) = u32::from_str_radix(&h, 16)
        {
            o = Some(Some([(x >> 16) as u8, (x >> 8) as u8, x as u8]));
        }
        ui.data_mut(|d| d.insert_temp(id, s));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    o
}
/// Saturación y brillo en un recuadro, y el tono en una barra debajo.
fn mezclador(ui: &mut Ui, c: &mut Color32) -> bool {
    use egui::ecolor::Hsva;
    let id = ui.scope_id().with("mezcla");
    // El tono se recuerda aparte: en los grises y el negro se perdería.
    let mut h = ui.data(|d| d.get_temp::<Hsva>(id)).filter(|h| Color32::from(*h) == *c).unwrap_or_else(|| Hsva::from(*c));
    let an = ui.available_width().min(200.0);
    ui.add_space(3.0);
    let (r, a) = ui.allocate_exact_size(vec2(an, 118.0), Sense::click_and_drag());
    let (b, d) = ui.allocate_exact_size(vec2(an, 12.0), Sense::click_and_drag());
    let mut toca = false;
    if let Some(q) = a.interact_pointer_pos().filter(|_| a.is_pointer_button_down_on() || a.clicked()) {
        h.s = ((q.x - r.min.x) / r.width()).clamp(0.0, 1.0);
        h.v = 1.0 - ((q.y - r.min.y) / r.height()).clamp(0.0, 1.0);
        toca = true;
    }
    if let Some(q) = d.interact_pointer_pos().filter(|_| d.is_pointer_button_down_on() || d.clicked()) {
        h.h = ((q.x - b.min.x) / b.width()).clamp(0.0, 0.999);
        // Desde un gris, mover el tono no cambiaría nada.
        if h.s < 0.05 {
            h.s = 0.6;
            h.v = h.v.max(0.6);
        }
        toca = true;
    }
    let malla = |r: egui::Rect, nx: u32, ny: u32, f: &dyn Fn(f32, f32) -> Color32| {
        let mut m = egui::Mesh::default();
        for j in 0..=ny {
            for i in 0..=nx {
                let (x, y) = (i as f32 / nx as f32, j as f32 / ny as f32);
                m.colored_vertex(r.min + vec2(x * r.width(), y * r.height()), f(x, y));
                if i < nx && j < ny {
                    let k = j * (nx + 1) + i;
                    m.add_triangle(k, k + 1, k + nx + 1);
                    m.add_triangle(k + 1, k + nx + 1, k + nx + 2);
                }
            }
        }
        m
    };
    ui.painter().add(malla(r, 16, 12, &|x, y| Hsva::new(h.h, x, 1.0 - y, 1.0).into()));
    ui.painter().add(malla(b, 36, 1, &|x, _| Hsva::new(x, 0.75, 0.9, 1.0).into()));
    let fin = Color32::from(h);
    let aro = |q: egui::Pos2, z: f32, c: Color32| {
        ui.painter().circle(q, z, c, Stroke::new(2.0, Color32::WHITE));
        ui.painter().circle_stroke(q, z + 1.4, Stroke::new(1.0, Color32::from_black_alpha(130)));
    };
    aro(r.min + vec2(h.s * r.width(), (1.0 - h.v) * r.height()), 5.5, fin);
    aro(egui::pos2(b.min.x + h.h * b.width(), b.center().y), 5.0, Hsva::new(h.h, 0.75, 0.9, 1.0).into());
    if toca {
        *c = fin;
        ui.data_mut(|d| d.insert_temp(id, h));
    }
    ui.add_space(3.0);
    toca
}
/// Paleta a la vista, sin desplegable. La usan la hoja de cálculo y las notas.
pub(crate) fn paleta(ui: &mut Ui, actual: Option<Rgb3>, cs: &[Rgb3]) -> Option<Option<Rgb3>> {
    let t = Tokens::get(ui.ctx());
    let mut o = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        for c in std::iter::once(None).chain(cs.iter().map(|c| Some(*c))) {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(25.0), Sense::click());
            muestra(ui, r.shrink(2.5), c, t.lienzo);
            if actual == c {
                ui.painter().rect_stroke(r, 7.0, Stroke::new(1.4, t.text), StrokeKind::Inside);
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                o = Some(c);
            }
        }
        if let Some(c) = color(ui, l("Otro color", "Another colour"), actual, true, false) {
            o = Some(c);
        }
    });
    o
}
/// Lista desplegable. Devuelve el índice elegido.
pub(crate) fn lista(ui: &mut Ui, actual: &str, ancho: f32, ops: &[&str]) -> Option<usize> {
    let resp = desplegable(ui, actual, ancho);
    let mut o = None;
    Popup::menu(&resp).show(|ui| {
        ui.set_min_width(ancho);
        egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
            for (i, s) in ops.iter().enumerate() {
                if ui.add(egui::Button::selectable(*s == actual, *s).min_size(vec2(ancho, 24.0))).clicked() {
                    o = Some(i);
                    ui.close();
                }
            }
        });
    });
    o
}
/// Caja con un texto y una flecha, para abrir algo debajo.
pub(crate) fn desplegable(ui: &mut Ui, s: &str, ancho: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(ancho, 27.0), Sense::click());
    ui.painter().rect(r, 6.0, if resp.hovered() { t.hover } else { t.input }, Stroke::new(1.0, t.input_border), StrokeKind::Inside);
    ui.painter().with_clip_rect(Rect::from_min_max(r.min, r.max - vec2(20.0, 0.0)).intersect(ui.clip_rect())).text(r.left_center() + vec2(9.0, 0.0), egui::Align2::LEFT_CENTER, s, theme::regular(12.5), t.text);
    icono(ui.painter(), Rect::from_center_size(r.right_center() - vec2(12.0, 0.0), Vec2::splat(13.0)), "baja", t.text_dim);
    let n = s.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &n));
    resp
}
/// Marco de las barras y ventanas que flotan sobre la pizarra.
pub(crate) fn marco(t: &Tokens) -> egui::Frame {
    egui::Frame::NONE.fill(t.menu).corner_radius(11).inner_margin(5).stroke(Stroke::new(1.0, t.border)).shadow(egui::Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_black_alpha(if t.dark { 90 } else { 22 }) })
}
/// Teclas de un atajo, como una tecla dibujada.
pub(crate) fn tecla(ui: &mut Ui, sal: &str, s: &str, activa: bool) -> Response {
    let t = Tokens::get(ui.ctx());
    let g = ui.painter().layout_no_wrap(s.into(), theme::medium(12.0), if activa { t.accent_text } else { t.text });
    let (r, _) = ui.allocate_exact_size(vec2((g.size().x + 16.0).max(34.0), 24.0), Sense::hover());
    let resp = ui.interact(r, ui.scope_id().with(("tecla", sal)), Sense::click());
    ui.painter().rect(r, 5.0, if activa { t.checked } else if resp.hovered() { t.hover } else { t.input }, Stroke::new(1.0, if activa { t.text_dim } else { t.border }), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, t.text);
    let n = format!("{sal}: {s}");
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, activa, &n));
    resp
}
