//! Ventana de unidades: todas por magnitudes, con conversión a la vista.
use crate::kit;
use crate::mates::{l, visor};
use crate::modelo::Forma;
use crate::theme::{self, Tokens};
use egui::{Rect, Sense, Ui, Vec2, pos2, vec2};
use nucleo::{Hoja, Pide};

pub(crate) const MAGNITUDES: &[(&str, &str, &[(&str, &str, &str)])] = &[
    ("Longitud", "Length", &[("m", "metro", "metre"), ("cm", "centímetro", "centimetre"), ("mm", "milímetro", "millimetre"), ("km", "kilómetro", "kilometre"), ("μm", "micra", "micrometre"), ("nm", "nanómetro", "nanometre"), ("in", "pulgada", "inch"), ("ft", "pie", "foot"), ("yd", "yarda", "yard"), ("mi", "milla", "mile"), ("nmi", "milla náutica", "nautical mile"), ("Å", "ángstrom", "angstrom"), ("ua", "unidad astronómica", "astronomical unit"), ("ly", "año luz", "light year")]),
    ("Superficie", "Area", &[("m^2", "metro cuadrado", "square metre"), ("cm^2", "centímetro cuadrado", "square centimetre"), ("mm^2", "milímetro cuadrado", "square millimetre"), ("km^2", "kilómetro cuadrado", "square kilometre"), ("ha", "hectárea", "hectare"), ("ft^2", "pie cuadrado", "square foot"), ("in^2", "pulgada cuadrada", "square inch")]),
    ("Volumen", "Volume", &[("m^3", "metro cúbico", "cubic metre"), ("L", "litro", "litre"), ("mL", "mililitro", "millilitre"), ("cm^3", "centímetro cúbico", "cubic centimetre"), ("mm^3", "milímetro cúbico", "cubic millimetre"), ("gal", "galón", "gallon"), ("ft^3", "pie cúbico", "cubic foot")]),
    ("Masa", "Mass", &[("kg", "kilogramo", "kilogram"), ("g", "gramo", "gram"), ("mg", "miligramo", "milligram"), ("t", "tonelada", "tonne"), ("lb", "libra", "pound"), ("oz", "onza", "ounce")]),
    ("Tiempo", "Time", &[("s", "segundo", "second"), ("ms", "milisegundo", "millisecond"), ("min", "minuto", "minute"), ("h", "hora", "hour"), ("d", "día", "day"), ("año", "año", "year")]),
    ("Velocidad", "Speed", &[("m/s", "metro por segundo", "metre per second"), ("km/h", "kilómetro por hora", "kilometre per hour"), ("mph", "milla por hora", "mile per hour"), ("nudo", "nudo", "knot"), ("ft/s", "pie por segundo", "foot per second")]),
    ("Fuerza", "Force", &[("N", "newton", "newton"), ("kN", "kilonewton", "kilonewton"), ("MN", "meganewton", "meganewton"), ("kgf", "kilogramo fuerza", "kilogram-force"), ("tf", "tonelada fuerza", "tonne-force"), ("lbf", "libra fuerza", "pound-force"), ("kip", "kip", "kip")]),
    ("Presión y tensión", "Pressure and stress", &[("Pa", "pascal", "pascal"), ("kPa", "kilopascal", "kilopascal"), ("MPa", "megapascal", "megapascal"), ("GPa", "gigapascal", "gigapascal"), ("bar", "bar", "bar"), ("atm", "atmósfera", "atmosphere"), ("mmHg", "milímetro de mercurio", "mm of mercury"), ("psi", "libra por pulgada²", "pound per inch²"), ("ksi", "kip por pulgada²", "kip per inch²")]),
    ("Momento", "Moment", &[("kN·m", "kilonewton metro", "kilonewton metre"), ("N·m", "newton metro", "newton metre"), ("kN·cm", "kilonewton centímetro", "kilonewton centimetre"), ("N·mm", "newton milímetro", "newton millimetre")]),
    ("Carga repartida", "Distributed load", &[("kN/m", "kilonewton por metro", "kilonewton per metre"), ("N/m", "newton por metro", "newton per metre"), ("N/mm", "newton por milímetro", "newton per millimetre"), ("kgf/m", "kilo por metro", "kgf per metre")]),
    ("Peso específico", "Unit weight", &[("kN/m^3", "kilonewton por m³", "kilonewton per m³"), ("N/m^3", "newton por m³", "newton per m³")]),
    ("Densidad", "Density", &[("kg/m^3", "kilogramo por m³", "kilogram per m³"), ("g/cm^3", "gramo por cm³", "gram per cm³"), ("t/m^3", "tonelada por m³", "tonne per m³")]),
    ("Energía", "Energy", &[("J", "julio", "joule"), ("kJ", "kilojulio", "kilojoule"), ("MJ", "megajulio", "megajoule"), ("kWh", "kilovatio hora", "kilowatt hour"), ("cal", "caloría", "calorie"), ("kcal", "kilocaloría", "kilocalorie"), ("eV", "electronvoltio", "electronvolt"), ("BTU", "BTU", "BTU")]),
    ("Potencia", "Power", &[("W", "vatio", "watt"), ("kW", "kilovatio", "kilowatt"), ("MW", "megavatio", "megawatt"), ("CV", "caballo de vapor", "metric horsepower"), ("hp", "caballo inglés", "horsepower")]),
    ("Temperatura", "Temperature", &[("°C", "grado Celsius", "degree Celsius"), ("K", "kelvin", "kelvin"), ("°F", "grado Fahrenheit", "degree Fahrenheit")]),
    ("Ángulo", "Angle", &[("°", "grado", "degree"), ("rad", "radián", "radian"), ("gon", "gonio", "gradian")]),
    ("Frecuencia", "Frequency", &[("Hz", "hercio", "hertz"), ("kHz", "kilohercio", "kilohertz"), ("MHz", "megahercio", "megahertz"), ("rpm", "vuelta por minuto", "turn per minute")]),
    ("Electricidad", "Electricity", &[("V", "voltio", "volt"), ("A", "amperio", "ampere"), ("Ω", "ohmio", "ohm"), ("C", "culombio", "coulomb"), ("F", "faradio", "farad"), ("H", "henrio", "henry"), ("T", "tesla", "tesla"), ("Wb", "wéber", "weber"), ("S", "siemens", "siemens")]),
];

pub(crate) struct Ventana {
    pub abierta: bool,
    magnitud: usize,
    valor: String,
    de: usize,
    busca: String,
    /// Conversiones ya calculadas para lo escrito.
    hecho: (String, Vec<String>),
}
impl Default for Ventana {
    fn default() -> Self {
        Ventana { abierta: false, magnitud: 0, valor: "1".into(), de: 0, busca: String::new(), hecho: (String::new(), vec![]) }
    }
}
/// Lo que se ha pedido desde la ventana.
pub(crate) enum Orden {
    /// Escribir la unidad en la fórmula abierta, o una fórmula nueva con la conversión.
    Escribe(String),
    /// Dar el resultado de lo seleccionado en esta unidad.
    Resultado(String),
}
/// Magnitud a la que pertenece un resultado, por si se quiere cambiar de unidad.
pub(crate) fn compatibles(h: &Hoja, s: &nucleo::Salida) -> Vec<&'static str> {
    let Some(v) = &s.valor else { return vec![] };
    let mut h = h.clone();
    h.pon("vv", v.clone());
    MAGNITUDES
        .iter()
        .find(|m| {
            let u = m.2[0].0;
            let r = h.calcula_con(&[Pide { tex: "vv=".into(), unidad: u.into(), formato: None }]);
            r.first().is_some_and(|r| r.error.is_none() && r.aviso.is_none() && r.tex.contains("\\mathrm") && unidad_en(&r.tex, u))
        })
        .map(|m| m.2.iter().map(|u| u.0).collect())
        .unwrap_or_default()
}
fn unidad_en(tex: &str, u: &str) -> bool {
    let letras = |s: &str| s.chars().filter(|c| c.is_alphanumeric() || *c == '°' || *c == 'Ω').collect::<String>();
    let t = letras(&tex.replace("mathrm", "").replace("cdot", "").replace("frac", ""));
    t.ends_with(&letras(u))
}
impl Ventana {
    /// Pinta la ventana. `hay` dice si hay algo seleccionado cuyo resultado pueda cambiar.
    pub fn muestra(&mut self, ctx: &egui::Context, en: Rect, hay: bool, forma: Forma) -> Option<Orden> {
        if !self.abierta {
            return None;
        }
        let t = Tokens::get(ctx);
        let mut o = None;
        egui::Window::new(l("Unidades", "Units"))
            .id(egui::Id::unique("ventana_unidades"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_pos(en.left_top() + vec2(16.0, 60.0))
            .frame(kit::marco(&t).inner_margin(12))
            .show(ctx, |ui| {
                ui.set_width(470.0);
                o = self.dentro(ui, &t, hay, forma);
            });
        o
    }
    fn dentro(&mut self, ui: &mut Ui, t: &Tokens, hay: bool, forma: Forma) -> Option<Orden> {
        let mut o = None;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(l("Unidades", "Units")).font(theme::medium(14.0)).color(t.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::boton(ui, "cerrar", l("Cerrar", "Close"), false, 24.0).clicked() {
                    self.abierta = false;
                }
            });
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.valor).desired_width(90.0).font(theme::mono(13.5)));
            let us: Vec<&str> = MAGNITUDES[self.magnitud].2.iter().map(|u| u.0).collect();
            self.de = self.de.min(us.len() - 1);
            let ver: Vec<String> = us.iter().map(|u| bonita(u)).collect();
            if let Some(k) = kit::lista(ui, &ver[self.de], 84.0, &ver.iter().map(String::as_str).collect::<Vec<_>>()) {
                self.de = k;
            }
            ui.add(egui::TextEdit::singleline(&mut self.busca).desired_width(ui.available_width()).hint_text(l("Buscar una unidad", "Search units")));
        });
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.set_max_height(330.0);
            ui.vertical(|ui| {
                ui.set_width(142.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                egui::ScrollArea::vertical().id_salt("mag").max_height(330.0).show(ui, |ui| {
                    for (i, m) in MAGNITUDES.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(136.0, 25.0), Sense::click());
                        let sel = i == self.magnitud && self.busca.is_empty();
                        if sel || resp.hovered() {
                            ui.painter().rect_filled(r, 6.0, if sel { t.checked } else { t.hover });
                        }
                        ui.painter().text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, l(m.0, m.1), theme::regular(12.5), if sel { t.text } else { t.text_dim });
                        if resp.clicked() {
                            self.magnitud = i;
                            self.de = 0;
                            self.busca.clear();
                        }
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let q = self.busca.trim().to_lowercase();
                if !q.is_empty() {
                    let sale: Vec<(usize, usize)> = MAGNITUDES.iter().enumerate().flat_map(|(i, m)| m.2.iter().enumerate().filter(|(_, u)| u.0.to_lowercase().starts_with(&q) || l(u.1, u.2).to_lowercase().contains(&q)).map(move |(j, _)| (i, j))).take(12).collect();
                    for (i, j) in sale {
                        let u = MAGNITUDES[i].2[j];
                        if fila(ui, t, u, l(MAGNITUDES[i].0, MAGNITUDES[i].1), false).0 {
                            (self.magnitud, self.de) = (i, j);
                            self.busca.clear();
                        }
                    }
                    return;
                }
                let us = MAGNITUDES[self.magnitud].2;
                let clave = format!("{}|{}|{}|{forma:?}", self.valor, self.magnitud, self.de);
                if self.hecho.0 != clave {
                    let v = if self.valor.trim().is_empty() { "0" } else { self.valor.trim() };
                    let f = if forma.modo == 0 { Forma { dec: 6, ..forma } } else { forma };
                    let p: Vec<Pide> = us.iter().map(|u| Pide { tex: format!("({v}){}=", como_tex(us[self.de].0)), unidad: u.0.into(), formato: Some(f.nucleo()) }).collect();
                    let r = Hoja::new().calcula_con(&p).into_iter().map(|s| if s.error.is_some() || s.aviso.is_some() { "\\text{—}".into() } else { s.tex.trim_start_matches('=').to_string() }).collect();
                    self.hecho = (clave, r);
                }
                egui::ScrollArea::vertical().id_salt("uds").max_height(330.0).show(ui, |ui| {
                    for (k, u) in us.iter().enumerate() {
                        let r = self.hecho.1.get(k).cloned().unwrap_or_default();
                        let (pone, usa) = fila(ui, t, *u, &format!("${r}"), hay);
                        if pone {
                            o = Some(Orden::Escribe(como_tex(u.0)));
                        }
                        if usa {
                            o = Some(Orden::Resultado(u.0.into()));
                        }
                    }
                });
            });
        });
        ui.add_space(6.0);
        ui.label(egui::RichText::new(l("Pulsa una unidad para escribirla. La flecha da en ella el resultado seleccionado.", "Click a unit to type it. The arrow gives the selected result in it.")).font(theme::regular(11.0)).color(t.text_dim));
        o
    }
}
/// Fila de una unidad: (pulsada, usada como unidad del resultado).
fn fila(ui: &mut Ui, t: &Tokens, u: (&'static str, &'static str, &'static str), extra: &str, usar: bool) -> (bool, bool) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(302.0), 27.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    ui.painter().text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, bonita(u.0), theme::medium(12.5), t.text);
    ui.painter().text(pos2(r.min.x + 62.0, r.center().y), egui::Align2::LEFT_CENTER, l(u.1, u.2), theme::regular(11.5), t.text_dim);
    let der = r.max.x - if usar { 32.0 } else { 8.0 };
    if let Some(e) = extra.strip_prefix('$') {
        let b = visor::compone(ui.ctx(), &crate::mates::caja::lee(e), 14.5, t.text, false);
        let s = (110.0 / b.w.max(1.0)).min(1.0);
        visor::pinta(ui.painter(), &b, pos2(der - b.w * s, r.center().y + 4.5), s);
    } else {
        ui.painter().text(pos2(der, r.center().y), egui::Align2::RIGHT_CENTER, extra, theme::regular(11.0), t.text_disabled);
    }
    let mut usa = false;
    if usar {
        let q = Rect::from_center_size(pos2(r.max.x - 15.0, r.center().y), Vec2::splat(22.0));
        let b = ui.interact(q, resp.id.with("usa"), Sense::click());
        if b.hovered() {
            ui.painter().rect_filled(q, 5.0, t.checked);
        }
        crate::iconos::icono(ui.painter(), q.shrink(4.0), "unidades", t.icon);
        usa = b.on_hover_text(l("Dar el resultado en esta unidad", "Give the result in this unit")).clicked();
    }
    (resp.clicked() && !usa, usa)
}
pub(crate) fn bonita(u: &str) -> String {
    u.replace("^2", "²").replace("^3", "³").replace("^4", "⁴")
}
/// Unidad lista para ir tras un número en una fórmula.
pub(crate) fn como_tex(u: &str) -> String {
    match u {
        "°" => "°".into(),
        _ => format!("\\,{}", u.replace('·', "\\cdot ")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn todas_las_unidades_se_convierten() {
        for m in MAGNITUDES {
            for a in m.2 {
                for b in [m.2[0], m.2[m.2.len() - 1]] {
                    let r = Hoja::new().calcula_con(&[Pide { tex: format!("(3){}=", como_tex(a.0)), unidad: b.0.into(), formato: None }]);
                    assert!(r[0].error.is_none() && r[0].aviso.is_none(), "{} → {}: {:?} {:?} {}", a.0, b.0, r[0].error, r[0].aviso, r[0].tex);
                }
            }
        }
    }
    #[test]
    fn unidades_compatibles_con_un_resultado() {
        let mut h = Hoja::new();
        let r = h.calcula("12 cm + 3 m =");
        assert!(compatibles(&h, &r).contains(&"km"));
        let r = h.calcula("3+4=");
        assert!(compatibles(&h, &r).is_empty());
        let r = h.calcula("3 kN*2 m=");
        assert!(compatibles(&h, &r).contains(&"kN·m"));
    }
}
