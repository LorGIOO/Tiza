//! Asistente de fórmulas para escribir sin saber LaTeX: grupos de símbolos y plantillas.
use super::caja::Editor;
use super::compone::{Composicion, Tipo};
use super::cursor::Celdas;
use super::grupos::GRUPOS;
use super::{l, tex, visor};
use crate::theme::{self, Tokens};
use egui::{Rect, Sense, Ui, vec2};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Orden {
    /// Un signo o una pieza con huecos, en LaTeX. Envuelve lo seleccionado.
    Pieza(&'static str),
    Celdas(Celdas),
    Texto(&'static str),
}
impl Orden {
    pub fn aplica(&self, e: &mut Editor) {
        match self {
            Orden::Pieza(t) => e.inserta(t),
            Orden::Celdas(c) => {
                e.celdas(*c);
            }
            Orden::Texto(t) => e.pega(t),
        }
    }
    /// Lo mismo, escrito en LaTeX.
    pub fn tex(&self) -> String {
        match self {
            Orden::Pieza(t) => tex::escribe(&tex::lee(t)),
            Orden::Celdas(Celdas::MasFila) => " \\\\ ".into(),
            Orden::Celdas(Celdas::MasColumna) => " & ".into(),
            Orden::Celdas(_) => String::new(),
            Orden::Texto(t) => (*t).to_string(),
        }
    }
}

/// Dibuja un botón con la propia pieza compuesta como en una fórmula.
fn boton(ui: &mut Ui, b: &Composicion, tam: egui::Vec2, ayuda: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(tam, Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    let s = ((r.width() - 8.0) / b.w.max(1.0)).min((r.height() - 6.0) / (b.asc + b.desc).max(1.0)).min(1.0);
    let o = r.center() - vec2(b.w * s / 2.0, (b.desc - b.asc) * s / 2.0);
    visor::pinta(&ui.painter().with_clip_rect(r.intersect(ui.clip_rect())), b, o, s);
    let n = ayuda.to_string();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &n));
    resp.on_hover_text(ayuda).clicked()
}
fn pieza(ui: &Ui, t: &str) -> Composicion {
    let k = Tokens::get(ui.ctx());
    // Un espacio no se ve: se enseña entre dos rayas.
    if matches!(t, "\\," | "\\:" | "\\;" | "\\!" | "\\quad" | "\\qquad") {
        return visor::compone(ui.ctx(), &tex::lee(&format!("|{t}|")), 14.0, k.text_dim, true);
    }
    // Los índices, colgados de una letra.
    let muestra = if t.starts_with(['^', '_']) { format!("x{t}") } else if t.starts_with("{}_") { format!("{t}x") } else { t.into() };
    visor::compone(ui.ctx(), &tex::lee(&muestra), 16.0, k.text, true)
}

/// Panel del asistente. `grupo` 0 son los cálculos; del 1 en adelante, los de `GRUPOS`.
pub(crate) fn panel(ui: &mut Ui, grupo: &mut usize, en_matriz: bool) -> Option<Orden> {
    let t = Tokens::get(ui.ctx());
    let mut o = None;
    let ancho = ui.available_width();
    ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
    // Pestañas: primero lo que se usa para calcular.
    ui.horizontal_wrapped(|ui| {
        for g in 0..=GRUPOS.len() {
            let (icono, nombre) = g.checked_sub(1).and_then(|i| GRUPOS.get(i)).map_or(("ƒ=", l("Cálculos", "Calculations")), |g| (g.icono, l(g.es, g.en)));
            let sel = *grupo == g;
            let (r, resp) = ui.allocate_exact_size(vec2(36.0, 30.0), Sense::click());
            if sel || resp.hovered() {
                ui.painter().rect_filled(r, 6.0, if sel { t.checked } else { t.hover });
            }
            icono_grupo(ui.painter(), r, icono, if sel { t.accent_text } else { t.icon });
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, nombre));
            if resp.on_hover_text(nombre).clicked() {
                *grupo = g;
            }
        }
    });
    ui.add_space(4.0);
    let elegido = grupo.checked_sub(1).and_then(|i| GRUPOS.get(i));
    let titulo = if *grupo == 0 { l("Cálculos", "Calculations") } else { elegido.map_or("", |g| l(g.es, g.en)) };
    ui.label(egui::RichText::new(titulo).font(theme::semibold(12.0)).color(t.text_dim));
    ui.add_space(2.0);
    if *grupo == 0 {
        o = calculos(ui, ancho).or(o);
    } else if let Some(g) = elegido {
        ui.horizontal_wrapped(|ui| {
            for (t, es, en) in g.piezas {
                // Las piezas con huecos necesitan más sitio que un signo.
                let lado = if g.signos.is_empty() { vec2(54.0, 46.0) } else { vec2(32.0, 32.0) };
                if boton(ui, &pieza(ui, t), lado, l(es, en)) {
                    o = Some(Orden::Pieza(t));
                }
            }
            for t in g.signos.split_whitespace() {
                if boton(ui, &pieza(ui, t), vec2(32.0, 32.0), &tex::nombre(t)) {
                    o = Some(Orden::Pieza(t));
                }
            }
        });
    }
    if en_matriz {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(l("Filas y columnas", "Rows and columns")).font(theme::semibold(12.0)).color(t.text_dim));
        ui.horizontal_wrapped(|ui| {
            for (op, es, en) in [
                (Celdas::MasFila, "+ Fila", "+ Row"),
                (Celdas::MasColumna, "+ Columna", "+ Column"),
                (Celdas::MenosFila, "− Fila", "− Row"),
                (Celdas::MenosColumna, "− Columna", "− Column"),
            ] {
                if ui.button(l(es, en)).clicked() {
                    o = Some(Orden::Celdas(op));
                }
            }
        });
    }
    o
}
fn calculos(ui: &mut Ui, ancho: f32) -> Option<Orden> {
    let t = Tokens::get(ui.ctx());
    let mut o = None;
    let filas: [(&str, &str, &str, &'static str); 24] = [
        ("Variable", "Variable", "a=5", "a = 5"),
        ("Calcular", "Evaluate", "a+1=", " ="),
        ("Función", "Function", "f(x)=x^{2}", "f(x) = x^{2}"),
        ("Simbólico", "Symbolic", "a\\to ", " \\to "),
        ("if / else", "if / else", "\\mathbf{if}\\,\\mathbf{else}", "if x > 0:\n    y = 1\nelse:\n    y = 2\ny"),
        ("En una línea", "One-line if", "a\\,\\mathbf{if}\\,c", "y = 1 if x > 0 else 2"),
        ("Bucle for", "for loop", "\\mathbf{for}\\,i", "s = 0\nfor i in 1..10:\n    s += i\ns"),
        ("Bucle while", "while loop", "\\mathbf{while}", "x = 1\nwhile x < 100:\n    x = 2*x\nx"),
        ("Función def", "def function", "\\mathbf{def}\\,f", "def f(x):\n    if x < 1:\n        return 0\n    return x^2"),
        ("and", "and", "a\\land b", " and "),
        ("or", "or", "a\\lor b", " or "),
        ("not", "not", "\\neg a", " not "),
        ("Resolver", "Solve", "x^{2}=4", "solve(x^{2} - 4 = 0; x) ="),
        ("Sistema", "System", "\\begin{cases}x+y\\\\x-y\\end{cases}", "solve(\\begin{cases} x + y = 3 \\\\ x - y = 1 \\end{cases}; x; y) ="),
        ("Raíz numérica", "Numeric root", "f(x)=0", "root(\\cos x - x; x; 1) ="),
        ("Minimizar", "Minimize", "\\min f", "minimize(x^{2} - 2x; x) ="),
        ("Ec. diferencial", "ODE", "y'=y", "ode(y' = y; y; x; y(0) = 1) ="),
        ("Derivada", "Derivative", "\\frac{d}{dx}", "\\frac{d}{dx}(x^{2}) \\to "),
        ("Integral", "Integral", "\\int_{a}^{b}", "\\int_{0}^{1} x^{2} \\, dx ="),
        ("Suma", "Sum", "\\sum_{i=1}^{n}", "\\sum_{i=1}^{10} i ="),
        ("Límite", "Limit", "\\lim_{x\\to 0}", "\\lim_{x \\to 0} \\frac{\\sin x}{x} \\to "),
        ("Matriz", "Matrix", "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}", "\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}"),
        ("Lista", "List", "\\{1;2;3\\}", "{1; 2; 3}"),
        ("Unidad", "Unit", "3\\,\\mathrm{m}", "\\,m"),
    ];
    let col = 3;
    let w = ((ancho - 2.0 * (col as f32 - 1.0)) / col as f32).floor().max(60.0);
    ui.horizontal_wrapped(|ui| {
        for (es, en, muestra, pone) in filas {
            let n = l(es, en);
            let b = visor::compone(ui.ctx(), &tex::lee(muestra), 14.0, t.text, true);
            let (r, resp) = ui.allocate_exact_size(vec2(w, 54.0), Sense::click());
            ui.painter().rect_filled(r, 7.0, if resp.hovered() { t.hover } else { t.input });
            let zona = Rect::from_min_max(r.min + vec2(5.0, 4.0), r.max - vec2(5.0, 19.0));
            let s = (zona.width() / b.w.max(1.0)).min(zona.height() / (b.asc + b.desc).max(1.0)).min(1.0);
            visor::pinta(ui.painter(), &b, zona.center() - vec2(b.w * s / 2.0, (b.desc - b.asc) * s / 2.0), s);
            ui.painter().text(r.center_bottom() - vec2(0.0, 10.0), egui::Align2::CENTER_CENTER, n, theme::regular(10.5), t.text_dim);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, n));
            if resp.clicked() {
                o = Some(Orden::Texto(pone));
            }
        }
    });
    o
}

/// Iconos de los grupos: símbolos y huecos.
fn icono_grupo(p: &egui::Painter, r: Rect, icono: &str, tinta: egui::Color32) {
    let c = r.center();
    let hueco = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_stroke(Rect::from_center_size(c + vec2(x, y), vec2(w, h)), 0.0, egui::Stroke::new(1.0, tinta.gamma_multiply(0.55)), egui::StrokeKind::Inside);
    };
    let txt = |x: f32, y: f32, s: &str, z: f32| {
        p.text(c + vec2(x, y), egui::Align2::CENTER_CENTER, s, egui::FontId::new(z, visor::familia(Tipo::Mates)), tinta);
    };
    let pluma = egui::Stroke::new(1.1, tinta);
    match icono {
        "▯/√" => {
            hueco(-8.0, -6.0, 5.0, 6.0);
            p.line_segment([c + vec2(-12.0, 0.0), c + vec2(-4.0, 0.0)], pluma);
            hueco(-8.0, 6.0, 5.0, 6.0);
            p.line([(-1.0, 1.0), (1.0, 0.0), (3.0, 7.0), (6.0, -7.0), (13.0, -7.0)].map(|q| c + vec2(q.0, q.1)).to_vec(), pluma);
            hueco(9.0, 1.0, 5.0, 8.0);
        }
        "Σ▯" | "∫▯" => {
            txt(-5.0, 0.0, if icono == "Σ▯" { "∑" } else { "∫" }, 17.0);
            hueco(7.0, 0.0, 6.0, 9.0);
        }
        "⏞▯" => {
            hueco(0.0, 3.0, 12.0, 8.0);
            p.line([(-8.0, -4.0), (-8.0, -7.0), (8.0, -7.0), (8.0, -4.0)].map(|q| c + vec2(q.0, q.1)).to_vec(), pluma);
        }
        "⇄ab" => {
            txt(0.0, 3.0, "→", 17.0);
            hueco(0.0, -6.0, 9.0, 5.0);
        }
        "⟋—" => txt(0.0, 0.0, "H–O", 11.0),
        "▦" => [(-5.0, -5.0), (5.0, -5.0), (-5.0, 5.0), (5.0, 5.0)].iter().for_each(|q| hueco(q.0, q.1, 7.0, 7.0)),
        "(▯)" => {
            txt(-8.0, 0.0, "(", 17.0);
            hueco(0.0, 0.0, 7.0, 10.0);
            txt(8.0, 0.0, ")", 17.0);
        }
        "⋯▯" => {
            txt(0.0, -3.0, "⋯", 14.0);
            p.line([(-7.0, 4.0), (-7.0, 7.0), (7.0, 7.0), (7.0, 4.0)].map(|q| c + vec2(q.0, q.1)).to_vec(), pluma);
        }
        "ä" => {
            hueco(0.0, 3.0, 8.0, 9.0);
            p.circle_filled(c + vec2(-2.5, -6.0), 1.2, tinta);
            p.circle_filled(c + vec2(2.5, -6.0), 1.2, tinta);
        }
        _ => txt(0.0, 0.0, icono, if icono.chars().count() > 1 { 13.0 } else { 17.0 }),
    }
}
