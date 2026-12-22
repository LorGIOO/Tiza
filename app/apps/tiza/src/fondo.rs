//! Fondos de la pizarra: dibujo, separación y colores.
use crate::lienzo::Cam;
use crate::modelo::{CM, Rgb3, clara, rgb};
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Fondo {
    pub dibujo: u8,
    /// Color de fondo; sin él, el del tema.
    pub color: Option<Rgb3>,
    /// Color de las líneas; sin él, uno discreto.
    pub linea: Option<Rgb3>,
    /// Separación en milímetros.
    pub paso: f32,
    /// Intensidad de las líneas, de 0 a 1.
    pub fuerza: f32,
}
impl Default for Fondo {
    fn default() -> Self {
        Fondo { dibujo: 1, color: None, linea: None, paso: 5.0, fuerza: 0.5 }
    }
}
pub(crate) const DIBUJOS: [(&str, &str); 14] = [
    ("Liso", "Plain"),
    ("Puntos", "Dots"),
    ("Cuadrícula", "Grid"),
    ("Rayas", "Lines"),
    ("Milimetrado", "Millimetre"),
    ("Isométrico", "Isometric"),
    ("Puntos isométricos", "Isometric dots"),
    ("Hexágonos", "Hexagons"),
    ("Cruces", "Crosses"),
    ("Cuaderno", "Notebook"),
    ("Pentagramas", "Music staves"),
    ("Ejes", "Axes"),
    ("Ladrillo", "Bricks"),
    ("Polar", "Polar"),
];
/// Combinaciones listas para usar: (nombre es, en, fondo).
pub(crate) const HECHOS: [(&str, &str, u8, Option<Rgb3>, Option<Rgb3>, f32); 8] = [
    ("Oscuro", "Dark", 1, Some([25, 25, 25]), None, 5.0),
    ("Papel", "Paper", 0, Some([250, 249, 246]), None, 5.0),
    ("Pizarra verde", "Green chalkboard", 0, Some([37, 58, 49]), None, 10.0),
    ("Pizarra negra", "Black chalkboard", 0, Some([34, 36, 37]), None, 10.0),
    ("Cuaderno", "Notebook", 9, Some([251, 250, 245]), Some([176, 190, 204]), 8.0),
    ("Milimetrado", "Graph paper", 4, Some([252, 250, 244]), Some([214, 150, 110]), 1.0),
    ("Plano", "Blueprint", 2, Some([33, 56, 84]), Some([178, 198, 220]), 10.0),
    ("Kraft", "Kraft", 1, Some([201, 178, 146]), Some([110, 88, 62]), 5.0),
];
impl Fondo {
    pub fn sana(mut self) -> Fondo {
        self.paso = if self.paso.is_finite() { self.paso.clamp(0.5, 200.0) } else { 5.0 };
        self.fuerza = if self.fuerza.is_finite() { self.fuerza.clamp(0.0, 1.0) } else { 0.5 };
        self
    }
    pub fn base(&self, tema: Color32) -> Color32 {
        self.color.map_or(tema, rgb)
    }
}
/// Pinta el fondo sobre `area` (en pantalla). Sin límite: las líneas nacen del origen del mundo.
pub(crate) fn pinta(p: &Painter, cam: &Cam, area: Rect, f: &Fondo, tema: Color32) {
    let base = f.base(tema);
    p.rect_filled(area, 0.0, base);
    if f.dibujo == 0 || f.fuerza <= 0.0 {
        return;
    }
    let tinta = f.linea.map_or_else(|| if clara(base) { Color32::from_rgb(70, 68, 62) } else { Color32::from_rgb(222, 220, 214) }, rgb);
    let c = |k: f32| tinta.gamma_multiply((f.fuerza * k).clamp(0.0, 1.0));
    let mut paso = (f.paso / 10.0 * CM * cam.zoom).max(0.02);
    // De lejos se dibuja una de cada varias líneas, para que no se empasten.
    let minimo = if f.dibujo == 4 { 4.0 } else { 9.0 };
    let factor = if f.dibujo == 4 { 5.0 } else { 2.0 };
    let mut salto = 1.0;
    while paso < minimo {
        paso *= factor;
        salto *= factor;
    }
    let o = cam.a(Pos2::ZERO);
    let rango = |o: f32, a: f32, b: f32, paso: f32| {
        let i = ((a - o) / paso).floor() as i64;
        let j = (((b - o) / paso).ceil() as i64).min(i + 4000);
        i..=j
    };
    let filas = || rango(o.y, area.min.y, area.max.y, paso);
    let cols = || rango(o.x, area.min.x, area.max.x, paso);
    let h = |y: f32, s: Stroke| p.hline(area.x_range(), y, s);
    let vl = |x: f32, s: Stroke| p.vline(x, area.y_range(), s);
    let fina = |k: f32| Stroke::new(1.0, c(k));
    let mut m = Mesh::default();
    match f.dibujo {
        1 => {
            let r = (cam.zoom * 1.6).clamp(1.2, 3.0);
            for j in filas() {
                for i in cols() {
                    m.add_colored_rect(Rect::from_center_size(o + vec2(i as f32, j as f32) * paso, Vec2::splat(r)), c(0.75));
                }
            }
        }
        2 => {
            filas().for_each(|j| { h(o.y + j as f32 * paso, fina(0.32)); });
            cols().for_each(|i| { vl(o.x + i as f32 * paso, fina(0.32)); });
        }
        3 | 9 => {
            filas().for_each(|j| { h(o.y + j as f32 * paso, fina(0.42)); });
            if f.dibujo == 9 {
                vl(o.x, Stroke::new(1.3, Color32::from_rgb(206, 104, 96).gamma_multiply(0.4 + f.fuerza * 0.6)));
            }
        }
        4 => {
            let k = |i: i64| if i % 10 == 0 { 0.62 } else if i % 5 == 0 { 0.4 } else { 0.2 };
            filas().for_each(|j| { h(o.y + j as f32 * paso, fina(k(j))); });
            cols().for_each(|i| { vl(o.x + i as f32 * paso, fina(k(i))); });
        }
        5 | 6 => {
            let (dx, dy) = (paso * 0.866_025_4, paso);
            if f.dibujo == 5 {
                rango(o.x, area.min.x, area.max.x, dx).for_each(|i| { vl(o.x + i as f32 * dx, fina(0.3)); });
                let alto = area.width() * 0.577_350_26;
                for s in [1.0, -1.0f32] {
                    // Rectas a ±30°.
                    let (a, b) = (area.min.y - alto - dy, area.max.y + alto + dy);
                    let y0 = |x: f32, y: f32| y - s * (x - o.x) * 0.577_350_26;
                    for j in rango(o.y, a.min(y0(area.min.x, a)), b.max(y0(area.max.x, b)), dy) {
                        let y = |x: f32| o.y + j as f32 * dy + s * (x - o.x) * 0.577_350_26;
                        let (ya, yb) = (y(area.min.x), y(area.max.x));
                        if ya.max(yb) >= area.min.y && ya.min(yb) <= area.max.y {
                            p.line_segment([pos2(area.min.x, ya), pos2(area.max.x, yb)], fina(0.3));
                        }
                    }
                }
            } else {
                for i in rango(o.x, area.min.x, area.max.x, dx) {
                    let d = if i % 2 == 0 { 0.0 } else { dy / 2.0 };
                    for j in rango(o.y + d, area.min.y, area.max.y, dy) {
                        m.add_colored_rect(Rect::from_center_size(pos2(o.x + i as f32 * dx, o.y + d + j as f32 * dy), Vec2::splat(1.9)), c(0.75));
                    }
                }
            }
        }
        7 => {
            let r = paso;
            let (dx, dy) = (r * 1.5, r * 1.732_050_8);
            for i in rango(o.x, area.min.x - r, area.max.x + r, dx) {
                let d = if i % 2 == 0 { 0.0 } else { dy / 2.0 };
                for j in rango(o.y + d, area.min.y - r, area.max.y + r, dy) {
                    let q = pos2(o.x + i as f32 * dx, o.y + d + j as f32 * dy);
                    let e = |k: f32| q + Vec2::angled(k * std::f32::consts::FRAC_PI_3) * r;
                    p.add(Shape::line(vec![e(0.0), e(1.0), e(2.0), e(3.0)], fina(0.36)));
                }
            }
        }
        8 => {
            let k = (paso * 0.16).clamp(1.5, 6.0);
            for j in filas() {
                for i in cols() {
                    let q = o + vec2(i as f32, j as f32) * paso;
                    m.add_colored_rect(Rect::from_center_size(q, vec2(2.0 * k, 1.0)), c(0.6));
                    m.add_colored_rect(Rect::from_center_size(q, vec2(1.0, 2.0 * k)), c(0.6));
                }
            }
        }
        10 => {
            // Cinco líneas y un hueco del doble.
            let g = paso * 9.0;
            for j in rango(o.y, area.min.y - g, area.max.y, g) {
                (0..5).for_each(|k| { h(o.y + j as f32 * g + k as f32 * paso, fina(0.5)); });
            }
        }
        11 => {
            filas().for_each(|j| { h(o.y + j as f32 * paso, fina(0.18)); });
            cols().for_each(|i| { vl(o.x + i as f32 * paso, fina(0.18)); });
            h(o.y, Stroke::new(1.6, c(1.0)));
            vl(o.x, Stroke::new(1.6, c(1.0)));
            let cada = if paso < 34.0 { 5 } else { 1 };
            let z = crate::theme::regular(10.5);
            let rot = |i: i64| crate::numero(i as f64 * f64::from(salto));
            for i in cols().filter(|i| i % cada == 0 && *i != 0) {
                p.text(pos2(o.x + i as f32 * paso, o.y + 4.0), egui::Align2::CENTER_TOP, rot(i), z.clone(), c(1.0));
            }
            for j in filas().filter(|i| i % cada == 0 && *i != 0) {
                p.text(pos2(o.x - 5.0, o.y + j as f32 * paso), egui::Align2::RIGHT_CENTER, rot(-j), z.clone(), c(1.0));
            }
        }
        12 => {
            for j in filas() {
                let y = o.y + j as f32 * paso;
                h(y, fina(0.32));
                let d = if j % 2 == 0 { 0.0 } else { paso };
                for i in rango(o.x + d, area.min.x, area.max.x, paso * 2.0) {
                    let x = o.x + d + i as f32 * paso * 2.0;
                    p.line_segment([pos2(x, y), pos2(x, y + paso)], fina(0.32));
                }
            }
        }
        _ => {
            let lejos = [area.left_top(), area.right_top(), area.left_bottom(), area.right_bottom()].iter().map(|q| q.distance(o)).fold(0.0, f32::max);
            let cerca = area.distance_to_pos(o);
            for k in ((cerca / paso) as i64).max(1)..=((lejos / paso) as i64).min((cerca / paso) as i64 + 900) {
                p.circle_stroke(o, k as f32 * paso, fina(if k % 5 == 0 { 0.5 } else { 0.24 }));
            }
            for k in 0..24 {
                p.line_segment([o, o + Vec2::angled(k as f32 * std::f32::consts::TAU / 24.0) * lejos], fina(if k % 6 == 0 { 0.5 } else { 0.24 }));
            }
        }
    }
    if !m.is_empty() {
        p.add(Shape::mesh(m));
    }
}
