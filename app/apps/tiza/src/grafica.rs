//! Panel de botones del motor de gráficos, y su pintor en pantalla.
use crate::kit;
use crate::mates::{l, visor};
use crate::theme::{self, Tokens};
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use strix_plot::fig::{Apunte, Capa, Fig, PALETA, Tipo};
use strix_plot::{PlotAnchor, PlotPrim, PlotRendered};

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
/// Pinta un gráfico ya calculado dentro de `r`.
pub(crate) fn pinta(p: &Painter, r: Rect, g: &PlotRendered) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let (sx, sy) = (r.width() / g.size.0 as f32, r.height() / g.size.1 as f32);
    let z = sx.min(sy);
    let at = |(x, y): (f64, f64)| r.min + vec2(x as f32 * sx, y as f32 * sy);
    let st = |s: Option<([u8; 3], f64)>| s.map_or(Stroke::NONE, |(c, w)| Stroke::new((w as f32 * z).max(0.5), rgb(c)));
    let letra = |h: f64, b: bool| {
        let z = (h as f32 * z * 1.18).max(4.0);
        if b { theme::semibold(z) } else { FontId::new(z, theme::regular(z).family) }
    };
    for it in &g.prims {
        match it {
            PlotPrim::Rect { rect: [x, y, w, h], fill, stroke } => {
                p.rect(Rect::from_two_pos(at((*x, *y)), at((x + w, y + h))), 0.0, fill.map_or(Color32::TRANSPARENT, rgb), st(*stroke), StrokeKind::Middle);
            }
            PlotPrim::Dot { at: q, r, fill, stroke } => {
                p.circle(at(*q), *r as f32 * z, rgb(*fill), st(*stroke));
            }
            PlotPrim::Path { pts, stroke, fill, dash, closed } => {
                let mut v: Vec<Pos2> = pts.iter().copied().map(at).collect();
                if let Some(c) = fill
                    && let 3..=4 = v.len()
                {
                    // Sin suavizar: juntos no dejan rendijas, y por muy finos que sean no sacan picos.
                    let mut m = egui::Mesh::default();
                    v.iter().for_each(|q| m.colored_vertex(*q, rgb(*c)));
                    (2..v.len() as u32).for_each(|i| m.add_triangle(0, i - 1, i));
                    p.add(m);
                } else if let Some(c) = fill {
                    p.add(Shape::Path(egui::epaint::PathShape { points: v.clone(), closed: true, fill: rgb(*c), stroke: Stroke::NONE.into() }));
                }
                let s = st(*stroke);
                if s.width > 0.0 {
                    if *closed && let Some(a) = v.first().copied() {
                        v.push(a);
                    }
                    if let Some(d) = dash.first() {
                        let hueco = dash.get(1).unwrap_or(d);
                        p.extend(Shape::dashed_line(&v, s, (*d as f32 * z).max(1.0), (*hueco as f32 * z).max(1.0)));
                    } else if *closed && fill.is_some() && s.width < 1.5 {
                        v.windows(2).for_each(|q| {
                            p.line_segment([q[0], q[1]], s);
                        });
                    } else {
                        p.add(Shape::line(v, s));
                    }
                }
            }
            PlotPrim::Text { at: q, text, height, bold, anchor, color } => {
                let a = match anchor {
                    PlotAnchor::Left => Align2::LEFT_CENTER,
                    PlotAnchor::Right | PlotAnchor::MiddleRight => Align2::RIGHT_CENTER,
                    PlotAnchor::Center => Align2::CENTER_CENTER,
                    PlotAnchor::TopCenter => Align2::CENTER_TOP,
                };
                p.text(at(*q), a, text, letra(*height, *bold), rgb(*color));
            }
            PlotPrim::TextAt { at: q, text, height, angle, color } => {
                let g = p.layout_no_wrap(text.clone(), letra(*height, false), rgb(*color));
                let a = -(*angle as f32).to_radians();
                let m = egui::emath::Rot2::from_angle(a) * (g.size() / 2.0);
                p.add(egui::epaint::TextShape::new(at(*q) - m, g, rgb(*color)).with_angle(a));
            }
        }
    }
}

/// Lee las curvas en la vertical del puntero: un punto y su valor por cada una.
pub(crate) fn rastro(p: &Painter, r: Rect, g: &PlotRendered, q: Pos2, t: &Tokens) {
    let (sx, sy) = (r.width() / g.size.0 as f32, r.height() / g.size.1 as f32);
    let [vx, vy, vw, vh] = g.viewport.map(|x| x as f32);
    let marco = Rect::from_min_size(r.min + vec2(vx * sx, vy * sy), vec2(vw * sx, vh * sy));
    // Un dato que se tiene casi debajo se lee entero.
    let cerca = g.puntos.iter().map(|c| (r.min + vec2(c.0.0 as f32 * sx, c.0.1 as f32 * sy), &c.1)).map(|c| (c.0.distance(q), c)).filter(|c| c.0 < 14.0).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, (o, s))) = cerca {
        let gal = p.layout(s.clone(), theme::regular(12.0), t.text, 260.0);
        let tam = gal.size() + vec2(18.0, 11.0);
        let zona = r.intersect(p.clip_rect());
        let caja = Rect::from_min_size(pos2(if o.x + 14.0 + tam.x > zona.max.x { o.x - 14.0 - tam.x } else { o.x + 14.0 }, (o.y - tam.y - 6.0).max(zona.min.y + 2.0)), tam);
        p.circle_stroke(o, 5.0, Stroke::new(1.6, t.text));
        p.rect(caja, 6.0, t.menu, Stroke::new(1.0, t.border), StrokeKind::Inside);
        p.galley(caja.min + vec2(9.0, 5.5), gal, t.text);
        return;
    }
    if g.curvas.is_empty() || !marco.contains(q) {
        return;
    }
    let escala = |v: f64, a: f64, b: f64, log: bool| if log { (v / a).ln() / (b / a).ln() } else { (v - a) / (b - a) };
    let [x0, x1, y0, y1] = g.range;
    let k = f64::from((q.x - marco.min.x) / marco.width());
    let x = if g.log[0] { x0 * (x1 / x0).powf(k) } else { x0 + (x1 - x0) * k };
    let mut v: Vec<(Color32, f64, Pos2)> = vec![];
    for (c, pts) in &g.curvas {
        let y = pts.windows(2).find_map(|w| {
            let (a, b) = (w[0], w[1]);
            (a.0.min(b.0) <= x && x <= a.0.max(b.0) && a.1.is_finite() && b.1.is_finite()).then(|| if (b.0 - a.0).abs() < 1e-300 { a.1 } else { a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0) })
        });
        if let Some(y) = y {
            let h = marco.max.y - escala(y, y0, y1, g.log[1]) as f32 * marco.height();
            if h >= marco.min.y - 0.5 && h <= marco.max.y + 0.5 {
                v.push((rgb(*c), y, pos2(q.x, h)));
            }
        }
    }
    if v.is_empty() {
        return;
    }
    let corto = |x: f64, d: f64| strix_plot::fig::cifra(if d > 0.0 && d.is_finite() { let e = 10f64.powi(3 - d.log10().floor() as i32); (x * e).round() / e } else { x });
    p.line_segment([pos2(q.x, marco.min.y), pos2(q.x, marco.max.y)], Stroke::new(1.0, t.text_dim.gamma_multiply(0.6)));
    let f = theme::regular(12.0);
    let mut filas = vec![(None, p.layout_no_wrap(if g.fecha { datos::fecha(x) } else { format!("x = {}", corto(x, x1 - x0)) }, f.clone(), t.text_dim))];
    for (c, y, h) in &v {
        p.circle(*h, 4.0, *c, Stroke::new(1.5, t.menu));
        filas.push((Some(*c), p.layout_no_wrap(corto(*y, (y1 - y0).abs()), f.clone(), t.text)));
    }
    let (an, al) = (filas.iter().map(|x| x.1.size().x + if x.0.is_some() { 14.0 } else { 0.0 }).fold(0.0, f32::max) + 18.0, filas.len() as f32 * 17.0 + 11.0);
    let izq = q.x + 14.0 + an > marco.max.x;
    let caja = Rect::from_min_size(pos2(if izq { q.x - 14.0 - an } else { q.x + 14.0 }, (q.y - al - 8.0).max(marco.min.y + 4.0)), vec2(an, al));
    p.rect(caja, 6.0, t.menu, Stroke::new(1.0, t.border), StrokeKind::Inside);
    for (i, (c, g)) in filas.into_iter().enumerate() {
        let y = caja.min.y + 6.0 + 17.0 * i as f32;
        let mut x = caja.min.x + 9.0;
        if let Some(c) = c {
            p.circle_filled(pos2(x + 3.5, y + 8.0), 3.5, c);
            x += 14.0;
        }
        p.galley(pos2(x, y), g, t.text);
    }
}

/// Panel de un gráfico. Recuerda qué serie está abierta.
#[derive(Default)]
pub(crate) struct Panel {
    abre: Option<usize>,
    parte: u8,
    /// Gráfico que se está viendo: con otro, se empieza por su primera serie.
    de: u64,
    /// La primera casilla de la serie abierta toma el teclado en cuanto se dibuja.
    pub foco: bool,
    /// Lo que han pedido sus botones y no puede hacer el panel solo.
    pub pide: Option<Pide>,
    /// Variable que va y viene sola, y si ahora sube.
    anima: Option<(String, bool)>,
    /// Serie con los ajustes de sus filas a la vista.
    filas: bool,
}
pub(crate) enum Pide {
    Archivo,
}
pub(crate) fn nombre(t: Tipo) -> &'static str {
    match t {
        Tipo::Funcion => l("Función", "Function"),
        Tipo::Parametrica => l("Paramétrica", "Parametric"),
        Tipo::Polar => l("Polar", "Polar"),
        Tipo::Implicita => l("Ecuación", "Equation"),
        Tipo::Region => l("Desigualdad", "Inequality"),
        Tipo::Integral => l("Área entre curvas", "Area between curves"),
        Tipo::Tangente => l("Tangente", "Tangent"),
        Tipo::Linea => l("Líneas", "Lines"),
        Tipo::Puntos => l("Puntos", "Points"),
        Tipo::Barras => l("Columnas", "Columns"),
        Tipo::BarrasH => l("Barras", "Bars"),
        Tipo::Area => l("Área", "Area"),
        Tipo::Escalon => l("Escalones", "Steps"),
        Tipo::Tallos => l("Tallos", "Stems"),
        Tipo::Burbujas => l("Burbujas", "Bubbles"),
        Tipo::Tarta => l("Circular", "Pie"),
        Tipo::Histograma => l("Histograma", "Histogram"),
        Tipo::Densidad => l("Densidad", "Density"),
        Tipo::Cajas => l("Cajas", "Box plot"),
        Tipo::Violin => l("Violín", "Violin"),
        Tipo::Superficie => l("Superficie", "Surface"),
        Tipo::Superficie3 => l("Superficie paramétrica", "Parametric surface"),
        Tipo::Curva3 => l("Curva 3D", "3D curve"),
        Tipo::Puntos3 => l("Puntos 3D", "3D points"),
        Tipo::Contorno => l("Niveles", "Contours"),
        Tipo::Calor => l("Mapa de calor", "Heat map"),
        Tipo::Campo => l("Vectores", "Vectors"),
        Tipo::Corriente => l("Corrientes", "Streamlines"),
        Tipo::Pendientes => l("Pendientes", "Slope field"),
        Tipo::Sucesion => l("Sucesión", "Sequence"),
        Tipo::Solucion => l("Ecuación diferencial", "Differential equation"),
        Tipo::Banda => l("Banda", "Band"),
        Tipo::Velas => l("Velas", "Candlestick"),
        Tipo::Cascada => l("Cascada", "Waterfall"),
        Tipo::Acumulada => l("Acumulada", "Cumulative"),
        Tipo::Histo2 => l("Histograma 2D", "2D histogram"),
        Tipo::CalorDatos => l("Calor de datos", "Data heat map"),
        Tipo::SuperficieDatos => l("Superficie de datos", "Data surface"),
        Tipo::Radar => l("Radar", "Radar"),
        Tipo::Implicita3 => l("Ecuación 3D", "3D equation"),
        Tipo::Campo3 => l("Vectores 3D", "3D vectors"),
    }
}
/// Dibujo pequeño de cada tipo de gráfico.
fn dibujo(p: &Painter, r: Rect, t: Tipo, c: Color32) {
    let q = |x: f32, y: f32| pos2(r.min.x + r.width() * x, r.max.y - r.height() * y);
    let s = Stroke::new(1.7, c);
    let cur = |f: &dyn Fn(f32) -> (f32, f32), n: usize| -> Vec<Pos2> { (0..=n).map(|i| f(i as f32 / n as f32)).map(|a| q(a.0, a.1)).collect() };
    let barra = |x: f32, w: f32, h: f32, k: f32| {
        p.rect_filled(Rect::from_two_pos(q(x, 0.05), q(x + w, h)), 1.0, c.gamma_multiply(k));
    };
    use std::f32::consts::TAU;
    match t {
        Tipo::Funcion => {
            p.add(Shape::line(cur(&|u| (u, 0.5 + 0.38 * (u * TAU).sin()), 24), s));
        }
        Tipo::Parametrica => {
            p.add(Shape::line(cur(&|u| (0.5 + 0.45 * (u * TAU).sin(), 0.5 + 0.4 * (2.0 * u * TAU).sin()), 40), s));
        }
        Tipo::Polar => {
            p.add(Shape::line(cur(&|u| { let a = u * TAU; let k = 0.46 * (2.0 * a).cos(); (0.5 + k * a.cos(), 0.5 + k * a.sin()) }, 60), s));
        }
        Tipo::Implicita => {
            p.add(Shape::line(cur(&|u| (0.5 + 0.45 * (u * TAU).cos(), 0.5 + 0.3 * (u * TAU).sin()), 30), s));
        }
        Tipo::Linea | Tipo::Area => {
            let v = [(0.05, 0.2), (0.35, 0.6), (0.6, 0.4), (0.95, 0.9)];
            if t == Tipo::Area {
                for w in v.windows(2) {
                    p.add(Shape::convex_polygon(vec![q(w[0].0, 0.05), q(w[0].0, w[0].1), q(w[1].0, w[1].1), q(w[1].0, 0.05)], c.gamma_multiply(0.35), Stroke::NONE));
                }
            }
            p.add(Shape::line(v.map(|a| q(a.0, a.1)).to_vec(), s));
        }
        Tipo::Puntos => [(0.15, 0.25), (0.3, 0.45), (0.45, 0.35), (0.6, 0.65), (0.78, 0.6), (0.9, 0.88)].iter().for_each(|a| {
            p.circle_filled(q(a.0, a.1), 2.2, c);
        }),
        Tipo::Barras => [(0.08, 0.5), (0.4, 0.9), (0.72, 0.35)].iter().for_each(|a| barra(a.0, 0.22, a.1, 1.0)),
        Tipo::Histograma => [0.2, 0.55, 0.92, 0.6, 0.25].iter().enumerate().for_each(|(i, h)| barra(0.03 + i as f32 * 0.19, 0.18, *h, 0.85)),
        Tipo::Escalon => {
            p.add(Shape::line([(0.05, 0.2), (0.35, 0.2), (0.35, 0.55), (0.65, 0.55), (0.65, 0.88), (0.95, 0.88)].map(|a| q(a.0, a.1)).to_vec(), s));
        }
        Tipo::Cajas => {
            p.line_segment([q(0.5, 0.05), q(0.5, 0.95)], s);
            p.rect(Rect::from_two_pos(q(0.25, 0.3), q(0.75, 0.72)), 1.0, Tokens::get(p.ctx()).input, s, StrokeKind::Middle);
            p.line_segment([q(0.25, 0.55), q(0.75, 0.55)], s);
        }
        Tipo::Superficie => {
            for i in 0..4 {
                let k = i as f32 / 3.0;
                p.add(Shape::line(cur(&|u| (0.05 + 0.65 * u + 0.25 * k, 0.12 + 0.35 * k + 0.4 * (u * TAU / 2.0).sin() * (0.4 + 0.6 * (k * TAU / 2.0).sin())), 14), Stroke::new(1.2, c)));
                p.add(Shape::line(cur(&|u| (0.05 + 0.65 * k + 0.25 * u, 0.12 + 0.35 * u + 0.4 * (k * TAU / 2.0).sin() * (0.4 + 0.6 * (u * TAU / 2.0).sin())), 14), Stroke::new(1.2, c)));
            }
        }
        Tipo::Contorno => [0.46, 0.3, 0.14].iter().for_each(|k| {
            p.add(Shape::line(cur(&|u| (0.5 + k * (u * TAU).cos(), 0.5 + k * 0.8 * (u * TAU + 0.5).sin()), 30), Stroke::new(1.4, c)));
        }),
        Tipo::Calor => (0..16).for_each(|i| {
            let (x, y) = ((i % 4) as f32, (i / 4) as f32);
            let k = 1.0 - ((x - 1.5).powi(2) + (y - 1.5).powi(2)) / 5.5;
            p.rect_filled(Rect::from_two_pos(q(0.04 + x * 0.23, 0.04 + y * 0.23), q(0.27 + x * 0.23, 0.27 + y * 0.23)), 0.0, c.gamma_multiply(k.max(0.12)));
        }),
        Tipo::Campo => (0..6).for_each(|i| {
            let o = q(0.12 + (i % 3) as f32 * 0.32, 0.22 + (i / 3) as f32 * 0.45);
            p.arrow(o, vec2(8.0, -5.0 + i as f32 * 1.6), Stroke::new(1.3, c));
        }),
        Tipo::Region => {
            p.add(Shape::Path(egui::epaint::PathShape { points: cur(&|u| (u, 0.2 + 0.7 * u * u), 14).into_iter().chain([q(1.0, 0.0), q(0.0, 0.0)]).collect(), closed: true, fill: c.gamma_multiply(0.35), stroke: Stroke::NONE.into() }));
            p.add(Shape::line(cur(&|u| (u, 0.2 + 0.7 * u * u), 14), s));
        }
        Tipo::Integral => {
            let f = |u: f32| 0.35 + 0.5 * (u * TAU / 2.0).sin();
            for i in 0..8 {
                let (a, b) = (0.2 + 0.075 * i as f32, 0.275 + 0.075 * i as f32);
                p.add(Shape::convex_polygon(vec![q(a, 0.05), q(a, f(a)), q(b, f(b)), q(b, 0.05)], c.gamma_multiply(0.35), Stroke::NONE));
            }
            p.add(Shape::line(cur(&|u| (u, f(u)), 18), s));
        }
        Tipo::Tangente => {
            p.add(Shape::line(cur(&|u| (u, 0.15 + 0.8 * u * u), 16), Stroke::new(1.2, c.gamma_multiply(0.6))));
            p.line_segment([q(0.2, 0.0), q(1.0, 0.75)], s);
            p.circle_filled(q(0.55, 0.38), 2.4, c);
        }
        Tipo::Tallos => [(0.1, 0.5), (0.36, 0.9), (0.62, 0.6), (0.88, 0.3)].iter().for_each(|a| {
            p.line_segment([q(a.0, 0.05), q(a.0, a.1)], Stroke::new(1.2, c));
            p.circle_filled(q(a.0, a.1), 2.3, c);
        }),
        Tipo::Burbujas => [(0.2, 0.3, 3.0), (0.45, 0.65, 6.0), (0.8, 0.45, 4.4)].iter().for_each(|a| {
            p.circle(q(a.0, a.1), a.2, c.gamma_multiply(0.35), Stroke::new(1.2, c));
        }),
        Tipo::BarrasH => [(0.68, 0.9), (0.38, 0.55), (0.08, 0.75)].iter().for_each(|a| {
            p.rect_filled(Rect::from_two_pos(q(0.05, a.0), q(a.1, a.0 + 0.22)), 1.0, c);
        }),
        Tipo::Tarta => {
            let o = q(0.5, 0.5);
            let k = r.height() * 0.48;
            for (a, b, f) in [(0.0, 0.45, 1.0), (0.45, 0.75, 0.6), (0.75, 1.0, 0.3)] {
                for i in 0..10 {
                    let g = |u: f32| o + egui::Vec2::angled((a + (b - a) * u - 0.25) * TAU) * k;
                    p.add(Shape::convex_polygon(vec![o, g(i as f32 / 10.0), g((i + 1) as f32 / 10.0)], c.gamma_multiply(f), Stroke::NONE));
                }
            }
        }
        Tipo::Densidad => {
            p.add(Shape::line(cur(&|u| (u, 0.08 + 0.8 * (-(u - 0.42) * (u - 0.42) * 22.0).exp()), 24), s));
            p.line_segment([q(0.0, 0.06), q(1.0, 0.06)], Stroke::new(1.0, c.gamma_multiply(0.6)));
        }
        Tipo::Violin => {
            let f = |u: f32| 0.05 + 0.3 * (u * TAU / 2.0).sin() * (0.7 + 0.3 * (u * 9.0).sin());
            for k in [-1.0, 1.0] {
                p.add(Shape::line(cur(&|u| (0.5 + k * f(u), 0.03 + 0.94 * u), 20), s));
            }
            p.circle_filled(q(0.5, 0.5), 2.0, c);
        }
        Tipo::Superficie3 => {
            for i in 0..5 {
                let k = 0.1 + 0.2 * i as f32;
                p.add(Shape::line(cur(&|u| (0.5 + (0.18 + 0.28 * (k - 0.5).abs() * 2.0) * (u * TAU).cos(), k + 0.07 * (u * TAU).sin()), 24), Stroke::new(1.1, c)));
            }
        }
        Tipo::Curva3 => {
            p.add(Shape::line(cur(&|u| (0.5 + 0.4 * (u * TAU * 3.0).cos(), 0.1 + 0.75 * u + 0.09 * (u * TAU * 3.0).sin()), 60), s));
        }
        Tipo::Puntos3 => {
            for (a, b) in [((0.2, 0.25), (0.2, 0.95)), ((0.2, 0.25), (0.95, 0.12)), ((0.2, 0.25), (0.02, 0.02))] {
                p.line_segment([q(a.0, a.1), q(b.0, b.1)], Stroke::new(1.0, c.gamma_multiply(0.6)));
            }
            for (x, y) in [(0.4, 0.5), (0.6, 0.75), (0.7, 0.4), (0.85, 0.62)] {
                p.circle_filled(q(x, y), 2.1, c);
            }
        }
        Tipo::Sucesion => (0..7).for_each(|i| {
            let x = i as f32;
            p.circle_filled(q(0.06 + x * 0.147, 0.12 + 0.78 / (1.0 + x * 0.7)), 2.2, c);
        }),
        Tipo::Solucion => {
            for i in 0..9 {
                let o = q(0.15 + (i % 3) as f32 * 0.35, 0.18 + (i / 3) as f32 * 0.32);
                let d = egui::Vec2::angled(0.5 - (i % 3) as f32 * 0.5) * 3.0;
                p.line_segment([o - d, o + d], Stroke::new(1.0, c.gamma_multiply(0.6)));
            }
            p.add(Shape::line(cur(&|u| (u, 0.12 + 0.8 * u * u * (1.5 - 0.5 * u)), 16), s));
        }
        Tipo::Banda => {
            let (a, b) = (|u: f32| 0.25 + 0.25 * (u * 4.0).sin(), |u: f32| 0.62 + 0.25 * (u * 4.0).sin());
            for i in 0..10 {
                let (u, v) = (i as f32 / 10.0, (i + 1) as f32 / 10.0);
                p.add(Shape::convex_polygon(vec![q(u, a(u)), q(u, b(u)), q(v, b(v)), q(v, a(v))], c.gamma_multiply(0.35), Stroke::NONE));
            }
            p.add(Shape::line(cur(&|u| (u, a(u)), 14), Stroke::new(1.3, c)));
            p.add(Shape::line(cur(&|u| (u, b(u)), 14), Stroke::new(1.3, c)));
        }
        Tipo::Velas => [(0.14, 0.2, 0.55, true), (0.38, 0.4, 0.75, false), (0.62, 0.3, 0.6, true), (0.86, 0.5, 0.88, false)].iter().for_each(|a| {
            p.line_segment([q(a.0, a.1 - 0.15), q(a.0, a.2 + 0.1)], Stroke::new(1.2, c));
            let z = Rect::from_two_pos(q(a.0 - 0.07, a.1), q(a.0 + 0.07, a.2));
            p.rect(z, 0.0, if a.3 { c } else { Tokens::get(p.ctx()).input }, Stroke::new(1.2, c), StrokeKind::Inside);
        }),
        Tipo::Cascada => [(0.04, 0.05, 0.45), (0.28, 0.45, 0.85), (0.52, 0.55, 0.85), (0.76, 0.55, 0.7)].iter().for_each(|a| {
            p.rect_filled(Rect::from_two_pos(q(a.0, a.1), q(a.0 + 0.2, a.2)), 1.0, c);
        }),
        Tipo::Acumulada => {
            p.add(Shape::line(cur(&|u| (u, 0.06 + 0.86 / (1.0 + (-(u - 0.45) * 11.0).exp())), 24), s));
        }
        Tipo::Histo2 | Tipo::CalorDatos => (0..20).for_each(|i| {
            let (x, y) = ((i % 5) as f32, (i / 5) as f32);
            let k = ((i * 7 + 3) % 11) as f32 / 11.0;
            let k = if t == Tipo::Histo2 { 1.1 - (x - 2.0).hypot(y - 1.5) * 0.45 } else { k };
            p.rect_filled(Rect::from_two_pos(q(0.02 + x * 0.195, 0.04 + y * 0.235), q(0.195 + x * 0.195, 0.255 + y * 0.235)), 1.0, c.gamma_multiply(k.clamp(0.1, 1.0)));
        }),
        Tipo::SuperficieDatos => {
            let f = |a: f32, b: f32| q(0.05 + 0.62 * a + 0.28 * b, 0.1 + 0.3 * b + 0.42 * (a * 5.0 + b * 2.0).sin().abs() * 0.9);
            for i in 0..5 {
                let k = i as f32 / 4.0;
                p.add(Shape::line((0..5).map(|j| f(j as f32 / 4.0, k)).collect(), Stroke::new(1.0, c)));
                p.add(Shape::line((0..5).map(|j| f(k, j as f32 / 4.0)).collect(), Stroke::new(1.0, c)));
            }
            for (a, b) in [(0.0, 0.0), (0.5, 0.5), (1.0, 0.25), (0.25, 1.0)] {
                p.circle_filled(f(a, b), 1.9, c);
            }
        }
        Tipo::Radar => {
            let en = |i: usize, k: f32| r.center() + egui::Vec2::angled((i as f32 / 5.0 - 0.25) * TAU) * r.height() * 0.5 * k;
            p.add(Shape::closed_line((0..5).map(|i| en(i, 1.0)).collect(), Stroke::new(1.0, c.gamma_multiply(0.5))));
            p.add(Shape::closed_line((0..5).map(|i| en(i, [0.8, 0.45, 0.9, 0.5, 0.75][i])).collect(), s));
        }
        Tipo::Implicita3 => {
            let k = r.height() * 0.46;
            p.circle_stroke(r.center(), k, s);
            for a in [0.35, 0.8] {
                p.add(Shape::line((0..=20).map(|i| i as f32 / 20.0 * TAU).map(|u| r.center() + vec2(k * u.cos(), k * a * 0.4 * u.sin())).collect(), Stroke::new(1.0, c.gamma_multiply(0.6))));
            }
        }
        Tipo::Campo3 => {
            for (a, b) in [((0.3, 0.3), (0.3, 0.98)), ((0.3, 0.3), (0.98, 0.18)), ((0.3, 0.3), (0.04, 0.04))] {
                p.line_segment([q(a.0, a.1), q(b.0, b.1)], Stroke::new(1.0, c.gamma_multiply(0.6)));
            }
            for (x, y) in [(0.42, 0.42), (0.62, 0.35), (0.5, 0.7), (0.72, 0.62)] {
                p.arrow(q(x, y), vec2(7.0, -5.0), Stroke::new(1.3, c));
            }
        }
        Tipo::Corriente => (0..4).for_each(|i| {
            let k = i as f32 * 0.23;
            p.add(Shape::line(cur(&|u| (u, 0.12 + k + 0.1 * (u * TAU * 0.8 + k * 2.0).sin()), 18), Stroke::new(1.3, c)));
        }),
        Tipo::Pendientes => (0..12).for_each(|i| {
            let o = q(0.12 + (i % 4) as f32 * 0.25, 0.18 + (i / 4) as f32 * 0.32);
            let d = egui::Vec2::angled(-0.9 + i as f32 * 0.17) * 3.6;
            p.line_segment([o - d, o + d], Stroke::new(1.3, c));
        }),
    }
}
/// Rejilla de botones con todos los tipos. Devuelve el elegido.
pub(crate) fn tipos(ui: &mut Ui, actual: Option<Tipo>) -> Option<Tipo> {
    let t = Tokens::get(ui.ctx());
    let mut o = None;
    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
    let w = ((ui.available_width() - 8.5) / 3.0).floor().clamp(48.0, 96.0);
    let grupos: [(&str, &[Tipo]); 5] = [
        (l("Funciones", "Functions"), &[Tipo::Funcion, Tipo::Parametrica, Tipo::Polar, Tipo::Implicita, Tipo::Region, Tipo::Integral, Tipo::Tangente, Tipo::Sucesion, Tipo::Solucion]),
        (l("Datos", "Data"), &[Tipo::Linea, Tipo::Puntos, Tipo::Area, Tipo::Escalon, Tipo::Tallos, Tipo::Burbujas, Tipo::Barras, Tipo::BarrasH, Tipo::Tarta, Tipo::Cascada, Tipo::Radar, Tipo::Banda, Tipo::Velas]),
        (l("Estadística", "Statistics"), &[Tipo::Histograma, Tipo::Densidad, Tipo::Acumulada, Tipo::Cajas, Tipo::Violin, Tipo::Histo2, Tipo::CalorDatos]),
        (l("Campos", "Fields"), &[Tipo::Contorno, Tipo::Calor, Tipo::Campo, Tipo::Corriente, Tipo::Pendientes]),
        (l("Tres dimensiones", "Three dimensions"), &[Tipo::Superficie, Tipo::Superficie3, Tipo::Implicita3, Tipo::Curva3, Tipo::Campo3, Tipo::Puntos3, Tipo::SuperficieDatos]),
    ];
    for (s, v) in grupos {
        kit::rotulo(ui, s);
        ui.horizontal_wrapped(|ui| {
            for k in v.iter().copied() {
                let (r, resp) = ui.allocate_exact_size(vec2(w, 56.0), Sense::click());
                let sel = actual == Some(k);
                if sel || resp.hovered() {
                    ui.painter().rect_filled(r, 7.0, if sel { t.checked } else { t.hover });
                }
                dibujo(ui.painter(), Rect::from_center_size(r.center() - vec2(0.0, 8.0), vec2(34.0, 24.0)), k, if resp.hovered() || sel { t.text } else { t.icon });
                let mut j = egui::text::LayoutJob::simple_singleline(nombre(k).into(), theme::regular(10.5), t.text_dim);
                j.wrap = egui::text::TextWrapping::truncate_at_width(w - 4.0);
                let g = ui.painter().layout_job(j);
                ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.max.y - 16.0), g, t.text_dim);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, nombre(k)));
                if resp.on_hover_text(nombre(k)).clicked() {
                    o = Some(k);
                }
            }
        });
    }
    o
}
/// Número con arrastre.
fn cifra(ui: &mut Ui, v: &mut f64, paso: f64) -> bool {
    ui.add(egui::DragValue::new(v).speed(paso).max_decimals(4)).changed()
}
/// Campo donde se escribe una expresión en LaTeX. Debajo se ve cómo queda.
fn expresion(ui: &mut Ui, s: &mut String, rotulo: &str, ejemplo: &str, foco: &mut bool) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(rotulo).font(theme::regular(11.5)).color(t.text_dim));
    let e = kit::campo(ui, ("campo", rotulo), s, ejemplo, true, 0.0);
    if std::mem::take(foco) {
        e.request_focus();
    }
    if !s.trim().is_empty() {
        let b = crate::formula::linea(ui.ctx(), &crate::formula::arregla(s), 15.0, t.text);
        let k = (ui.available_width() / b.w.max(1.0)).min(1.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), (b.asc + b.desc) * k + 5.0), Sense::hover());
        visor::pinta(ui.painter(), &b, pos2(r.min.x + 2.0, r.min.y + 2.0 + b.asc * k), k);
    }
}
/// Campo de datos: un rango de una hoja o una lista.
fn datos(ui: &mut Ui, s: &mut String, rotulo: &str, ejemplo: &str, hojas: &[String], foco: &mut bool) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(rotulo).font(theme::regular(11.5)).color(t.text_dim));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let w = ui.available_width() - if hojas.is_empty() { 0.0 } else { 28.0 };
        let e = kit::campo(ui, ("campo", rotulo), s, ejemplo, true, w);
        if std::mem::take(foco) {
            e.request_focus();
        }
        if !hojas.is_empty() {
            let b = kit::boton(ui, "hoja", l("Columnas de hojas y archivos", "Columns of sheets and files"), false, 24.0);
            egui::Popup::menu(&b).show(|ui| {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for h in hojas {
                        if kit::texto(ui, h, s == h, 210.0).clicked() {
                            *s = h.clone();
                            ui.close();
                        }
                    }
                });
            });
        }
    });
}
fn casilla(ui: &mut Ui, s: &str, v: &mut bool) {
    kit::fila(ui, s, |ui| kit::interruptor(ui, v, s));
}
impl Panel {
    /// Serie que se está ajustando.
    pub fn abierta(&self) -> usize {
        self.abre.unwrap_or(0)
    }
    pub fn ve_apuntes(&mut self) {
        self.parte = 3;
    }
    /// Hay una variable moviéndose sola.
    pub fn anima(&self) -> bool {
        self.anima.is_some()
    }
    /// Todo lo que se puede cambiar de un gráfico. `true` si algo ha cambiado.
    pub fn muestra(&mut self, ui: &mut Ui, id: u64, f: &mut Fig, errores: &[String], hojas: &[String], libres: &[String]) -> bool {
        let t = Tokens::get(ui.ctx());
        if self.de != id {
            (self.de, self.abre, self.parte) = (id, None, 0);
        }
        let antes = f.clone();
        if f.capas.is_empty() {
            if let Some(k) = tipos(ui, None) {
                *f = Fig { titulo: f.titulo.clone(), ..Fig::de(k) };
                (self.abre, self.foco) = (Some(0), true);
            }
            return *f != antes;
        }
        kit::opciones(ui, &mut self.parte, &[(0, l("Series", "Series")), (1, l("Ejes", "Axes")), (2, l("Aspecto", "Look")), (3, l("Marcas", "Marks"))]);
        ui.add_space(3.0);
        ui.push_id(("fig", id, self.parte), |ui| match self.parte {
            0 => self.series(ui, f, hojas, libres, &t),
            1 => ejes(ui, f),
            3 => apuntes(ui, f, &t),
            _ => aspecto(ui, f, &t),
        });
        // Debajo, para que lo de arriba no salte mientras se escribe algo a medias.
        ui.scope(|ui| {
            for e in errores.iter().filter(|e| !e.is_empty()).take(3) {
                ui.label(egui::RichText::new(e).font(theme::regular(11.5)).color(crate::mates::ERROR));
            }
        });
        *f != antes
    }
    fn series(&mut self, ui: &mut Ui, f: &mut Fig, hojas: &[String], libres: &[String], t: &Tokens) {
        let (mut quita, mut sube, mut prepara) = (None, None, None);
        for (i, c) in f.capas.iter_mut().enumerate() {
            let abierta = self.abre.unwrap_or(0) == i;
            egui::Frame::NONE.fill(if abierta { t.input } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, t.border)).corner_radius(8).inner_margin(7).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let col = c.color.unwrap_or(PALETA[i % PALETA.len()]);
                    if let Some(k) = kit::color(ui, l("Color", "Colour"), Some(col), false, false) {
                        c.color = k;
                    }
                    let s = if c.nombre.is_empty() { nombre(c.tipo) } else { &c.nombre };
                    let w = ui.available_width() - 78.0;
                    if kit::texto(ui, s, false, w.max(40.0)).clicked() {
                        self.abre = Some(if abierta { usize::MAX } else { i });
                    }
                    if kit::boton(ui, "ojo", l("Ver u ocultar", "Show or hide"), !c.visible, 23.0).clicked() {
                        c.visible = !c.visible;
                    }
                    if ui.add_enabled_ui(i > 0, |ui| kit::boton(ui, "sube", l("Subir", "Move up"), false, 23.0)).inner.clicked() {
                        sube = Some(i);
                    }
                    if kit::boton(ui, "borrar", l("Quitar", "Remove"), false, 23.0).clicked() {
                        quita = Some(i);
                    }
                });
                if abierta {
                    ui.push_id(("serie", i), |ui| capa(ui, c, hojas, &mut prepara, t, &mut self.foco, &mut self.pide, &mut self.filas));
                }
            });
            ui.add_space(2.0);
        }
        if let Some(k) = prepara {
            f.prepara(k);
            self.foco = true;
        }
        if let Some(i) = quita {
            f.capas.remove(i);
            self.abre = None;
        }
        if let Some(i) = sube {
            f.capas.swap(i, i - 1);
            self.abre = Some(i - 1);
        }
        let mas = kit::texto(ui, l("Añadir serie", "Add series"), true, ui.available_width());
        let mut nueva = None;
        egui::Popup::menu(&mas).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(270.0);
            egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
                if let Some(k) = tipos(ui, None) {
                    nueva = Some(k);
                    ui.close();
                }
            });
        });
        if let Some(k) = nueva {
            f.capas.push(Capa { tipo: k, ..Capa::default() });
            (self.abre, self.foco) = (Some(f.capas.len() - 1), true);
        }
        // Variables sin valor: cada una con su deslizador.
        for s in libres {
            if f.params.iter().all(|p| p.0 != *s) {
                f.params.push((s.clone(), 1.0, -5.0, 5.0));
            }
        }
        f.params.retain(|p| libres.contains(&p.0));
        if !f.params.is_empty() {
            kit::rotulo(ui, l("Variables", "Variables"));
        }
        if self.anima.as_ref().is_some_and(|a| f.params.iter().all(|p| p.0 != a.0)) {
            self.anima = None;
        }
        for (s, v, a, b) in &mut f.params {
            if let Some((n, sube)) = &mut self.anima && n == s {
                // Va y viene entre sus topes en unos cuatro segundos.
                let d = (*b - *a) * f64::from(ui.input(|i| i.stable_dt).min(0.1)) / 4.0;
                *v += if *sube { d } else { -d };
                if *v >= *b || *v <= *a {
                    *sube = *v <= *a;
                    *v = v.clamp(a.min(*b), b.max(*a));
                }
                ui.ctx().request_repaint();
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let va = self.anima.as_ref().is_some_and(|x| x.0 == *s);
                if kit::boton(ui, if va { "para" } else { "anima" }, if va { l("Parar", "Stop") } else { l("Mover sola", "Animate") }, va, 21.0).clicked() {
                    self.anima = (!va).then(|| (s.clone(), true));
                }
                ui.label(egui::RichText::new(s.as_str()).font(theme::medium(13.0)));
                cifra(ui, v, 0.02);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    cifra(ui, b, 0.1);
                    let r = a.min(*b)..=b.max(*a);
                    let w = (ui.available_width() - 48.0).max(30.0);
                    kit::desliza(ui, v, r, w);
                    cifra(ui, a, 0.1);
                });
            });
        }
    }
}
fn capa(ui: &mut Ui, c: &mut Capa, hojas: &[String], prepara: &mut Option<Tipo>, t: &Tokens, foco: &mut bool, pide: &mut Option<Pide>, filas: &mut bool) {
    let b = kit::desplegable(ui, nombre(c.tipo), ui.available_width());
    egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(270.0);
        egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
            if let Some(k) = tipos(ui, Some(c.tipo)) {
                c.tipo = k;
                *prepara = Some(k);
                ui.close();
            }
        });
    });
    let xy = |ui: &mut Ui, c: &mut Capa, foco: &mut bool| {
        datos(ui, &mut c.a, l("x  (en blanco: 1, 2, 3…)", "x  (blank: 1, 2, 3…)"), "1; 2; 3", hojas, foco);
        datos(ui, &mut c.b, "y", "4; 7; 5", hojas, foco);
    };
    if c.tipo.datos() && kit::texto(ui, l("Conectar Excel, CSV o base de datos…", "Connect Excel, CSV or database…"), false, ui.available_width()).clicked() {
        *pide = Some(Pide::Archivo);
    }
    match c.tipo {
        Tipo::Radar => {
            datos(ui, &mut c.a, l("Nombres", "Names"), l("Coste; Plazo; Calidad", "Cost; Time; Quality"), hojas, foco);
            datos(ui, &mut c.b, l("Valores", "Values"), "4; 3; 5", hojas, foco);
        }
        Tipo::Banda => {
            datos(ui, &mut c.a, l("x  (en blanco: 1, 2, 3…)", "x  (blank: 1, 2, 3…)"), "1; 2; 3", hojas, foco);
            datos(ui, &mut c.b, l("Límite inferior", "Lower limit"), "2; 3; 3", hojas, foco);
            datos(ui, &mut c.c, l("Límite superior", "Upper limit"), "5; 6; 8", hojas, foco);
        }
        Tipo::Velas => {
            datos(ui, &mut c.a, l("Fecha o x", "Date or x"), "", hojas, foco);
            datos(ui, &mut c.b, l("Apertura", "Open"), "", hojas, foco);
            datos(ui, &mut c.c, l("Máximo", "High"), "", hojas, foco);
            datos(ui, &mut c.d, l("Mínimo", "Low"), "", hojas, foco);
            datos(ui, &mut c.e, l("Cierre", "Close"), "", hojas, foco);
        }
        Tipo::CalorDatos | Tipo::SuperficieDatos => {
            datos(ui, &mut c.a, "x", "1; 1; 2; 2", hojas, foco);
            datos(ui, &mut c.b, "y", "1; 2; 1; 2", hojas, foco);
            datos(ui, &mut c.c, "z", "3; 5; 4; 8", hojas, foco);
        }
        Tipo::Campo3 => {
            expresion(ui, &mut c.a, "P(x, y, z)", "-y", foco);
            expresion(ui, &mut c.b, "Q(x, y, z)", "x", foco);
            expresion(ui, &mut c.c, "R(x, y, z)", "\\frac{z}{2}", foco);
        }
        Tipo::Tarta => {
            datos(ui, &mut c.a, l("Nombres", "Names"), l("Norte; Sur; Este", "North; South; East"), hojas, foco);
            datos(ui, &mut c.b, l("Valores", "Values"), "12; 30; 8", hojas, foco);
            kit::fila(ui, l("Hueco central", "Centre hole"), |ui| kit::desliza(ui, &mut c.relleno, 0.0..=0.8, 110.0));
        }
        Tipo::Burbujas => {
            xy(ui, c, foco);
            datos(ui, &mut c.c, l("Tamaño", "Size"), "1; 4; 2", hojas, foco);
        }
        Tipo::Puntos3 => {
            datos(ui, &mut c.a, "x", "1; 2; 3", hojas, foco);
            datos(ui, &mut c.b, "y", "4; 7; 5", hojas, foco);
            datos(ui, &mut c.c, "z", "2; 3; 1", hojas, foco);
        }
        k if k.una() => {
            datos(ui, &mut c.a, l("Datos", "Data"), "2; 3; 3; 5; 8", hojas, foco);
            if matches!(k, Tipo::Cajas | Tipo::Violin) {
                ui.label(egui::RichText::new(l("Varios grupos: {1;2;3}; {4;5;6}", "Several groups: {1;2;3}; {4;5;6}")).font(theme::regular(11.0)).color(t.text_dim));
            }
        }
        k if k.datos() => xy(ui, c, foco),
        Tipo::Parametrica => {
            expresion(ui, &mut c.a, "x(t)", "\\cos t", foco);
            expresion(ui, &mut c.b, "y(t)", "\\sin 2t", foco);
        }
        Tipo::Curva3 => {
            expresion(ui, &mut c.a, "x(t)", "\\cos t", foco);
            expresion(ui, &mut c.b, "y(t)", "\\sin t", foco);
            expresion(ui, &mut c.c, "z(t)", "\\frac{t}{4}", foco);
        }
        Tipo::Superficie3 => {
            expresion(ui, &mut c.a, "x(u, v)", "(2+\\cos v)\\cos u", foco);
            expresion(ui, &mut c.b, "y(u, v)", "(2+\\cos v)\\sin u", foco);
            expresion(ui, &mut c.c, "z(u, v)", "\\sin v", foco);
        }
        Tipo::Campo | Tipo::Corriente => {
            expresion(ui, &mut c.a, "P(x, y)", "-y", foco);
            expresion(ui, &mut c.b, "Q(x, y)", "x", foco);
        }
        Tipo::Integral => {
            expresion(ui, &mut c.a, "f(x)", "4-x^2", foco);
            expresion(ui, &mut c.b, l("g(x)  (en blanco: el eje)", "g(x)  (blank: the axis)"), "x", foco);
        }
        k => {
            let (s, h) = match k {
                Tipo::Polar => ("r(θ)", "2\\cos(3\\theta)"),
                Tipo::Implicita => (l("Ecuación", "Equation"), "x^2+y^2=9"),
                Tipo::Region => (l("Desigualdad", "Inequality"), "y < x^2"),
                Tipo::Pendientes | Tipo::Solucion => ("dy/dx", "x-y"),
                Tipo::Sucesion => (l("Término general a(n)", "General term a(n)"), "\\frac{n+1}{n}"),
                Tipo::Implicita3 => (l("Ecuación", "Equation"), "x^2+y^2-z^2=1"),
                Tipo::Funcion | Tipo::Tangente => ("f(x)", "\\frac{x^2}{4}-1"),
                _ => ("f(x, y)", "\\sin x\\cdot\\cos y"),
            };
            expresion(ui, &mut c.a, s, h, foco);
        }
    }
    match c.tipo {
        Tipo::Integral => {
            kit::fila(ui, l("Entre", "Between"), |ui| {
                cifra(ui, &mut c.p[1], 0.05);
                ui.label("–");
                cifra(ui, &mut c.p[0], 0.05);
            });
        }
        Tipo::Superficie3 => {
            kit::fila(ui, l("Recorrido de v", "Range of v"), |ui| {
                cifra(ui, &mut c.p[1], 0.05);
                ui.label("–");
                cifra(ui, &mut c.p[0], 0.05);
            });
        }
        Tipo::Solucion => {
            kit::fila(ui, l("Pasa por (x, y)", "Through (x, y)"), |ui| {
                cifra(ui, &mut c.p[1], 0.05);
                cifra(ui, &mut c.p[0], 0.05);
            });
        }
        Tipo::Tangente => {
            kit::fila(ui, l("En x =", "At x ="), |ui| cifra(ui, &mut c.p[0], 0.05));
        }
        Tipo::Funcion => casilla(ui, l("Ceros, extremos y cortes", "Zeros, extrema and crossings"), &mut c.notables),
        _ => {}
    }
    let nivel = match c.tipo {
        Tipo::Histograma | Tipo::Histo2 => Some(l("Clases  (0: automático)", "Bins  (0: automatic)")),
        Tipo::Contorno => Some(l("Líneas de nivel  (0: automático)", "Contour lines  (0: automatic)")),
        k if k.tres() && !matches!(k, Tipo::Curva3 | Tipo::Puntos3) => Some(l("Detalle  (0: automático)", "Detail  (0: automatic)")),
        _ => None,
    };
    if let Some(s) = nivel {
        kit::fila(ui, s, |ui| ui.add(egui::DragValue::new(&mut c.detalle).range(0..=200).speed(0.2)));
    }
    if matches!(c.tipo, Tipo::Superficie | Tipo::Superficie3 | Tipo::SuperficieDatos | Tipo::Implicita3) {
        kit::opciones(ui, &mut c.malla, &[(0, l("Con malla", "Mesh")), (1, l("Lisa", "Smooth")), (2, l("Sólo malla", "Wire"))]);
    }
    if c.tipo.datos() {
        let n = [!c.filtro.trim().is_empty(), !c.grupo.trim().is_empty(), c.resumen > 0, c.cada > 0, c.ordena, c.suaviza > 1].iter().filter(|x| **x).count();
        let s = l("Filtrar, agrupar y resumir", "Filter, group and summarise");
        if kit::texto(ui, &if n > 0 { format!("{s}  ({n})") } else { s.to_string() }, *filas, ui.available_width()).clicked() {
            *filas = !*filas;
        }
        if *filas {
            ui.label(egui::RichText::new(l("Sólo las filas con", "Only the rows with")).font(theme::regular(11.5)).color(t.text_dim));
            kit::campo(ui, "filtro", &mut c.filtro, l("Zona = Norte y Ventas > 100", "Zone = North and Sales > 100"), false, 0.0);
            datos(ui, &mut c.grupo, l("Una serie por cada valor de", "One series per value of"), "", hojas, &mut false);
            if !c.tipo.una() {
                kit::fila(ui, l("Misma x", "Same x"), |ui| {
                    let v = [l("Todas las filas", "Every row"), l("Suma", "Sum"), l("Media", "Mean"), l("Cuenta", "Count"), l("Mínimo", "Minimum"), l("Máximo", "Maximum"), l("Mediana", "Median")];
                    if let Some(i) = kit::lista(ui, v.get(usize::from(c.resumen)).copied().unwrap_or(""), 126.0, &v) {
                        c.resumen = i as u8;
                    }
                });
                kit::fila(ui, l("Juntar fechas por", "Group dates by"), |ui| {
                    let v = [l("No", "No"), l("Día", "Day"), l("Semana", "Week"), l("Mes", "Month"), l("Año", "Year")];
                    if let Some(i) = kit::lista(ui, v.get(usize::from(c.cada)).copied().unwrap_or(""), 126.0, &v) {
                        c.cada = i as u8;
                    }
                });
                casilla(ui, l("Ordenar por x", "Sort by x"), &mut c.ordena);
            }
            kit::fila(ui, l("Media móvil", "Moving average"), |ui| ui.add(egui::DragValue::new(&mut c.suaviza).range(0..=10_000).speed(0.2)));
        }
    }
    if c.tipo.datos() && !c.tipo.tres() && !matches!(c.tipo, Tipo::Tarta | Tipo::Radar | Tipo::BarrasH | Tipo::Histo2 | Tipo::CalorDatos) {
        casilla(ui, l("Medir en el eje derecho", "Use the right axis"), &mut c.eje2);
    }
    let puntos = matches!(c.tipo, Tipo::Linea | Tipo::Puntos | Tipo::Area | Tipo::Escalon | Tipo::Tallos);
    if puntos {
        kit::fila(ui, l("Ajuste", "Fit"), |ui| {
            let v = [l("Ninguno", "None"), l("Recta", "Line"), l("Grado 2", "Degree 2"), l("Grado 3", "Degree 3"), l("Grado 4", "Degree 4"), l("Exponencial", "Exponential"), l("Logarítmico", "Logarithmic"), l("Potencial", "Power")];
            let k = if c.regresion == 0 && c.ajuste { 1 } else { c.regresion };
            if let Some(i) = kit::lista(ui, v.get(usize::from(k)).copied().unwrap_or(""), 118.0, &v) {
                c.regresion = i as u8;
                c.ajuste = false;
            }
        });
        datos(ui, &mut c.error, l("Error ±  (un valor o una columna)", "Error ±  (a value or a column)"), "0.2", hojas, foco);
    }
    if puntos || matches!(c.tipo, Tipo::Barras | Tipo::BarrasH | Tipo::Cascada | Tipo::Histo2 | Tipo::CalorDatos) {
        casilla(ui, l("Escribir los valores", "Show the values"), &mut c.valores);
    }
    ui.label(egui::RichText::new(l("Nombre en la leyenda", "Name in the legend")).font(theme::regular(11.5)).color(t.text_dim));
    kit::campo(ui, "nombre", &mut c.nombre, "", false, 0.0);
    if !matches!(c.tipo, Tipo::Barras | Tipo::BarrasH | Tipo::Histograma | Tipo::Tarta | Tipo::Calor | Tipo::Superficie | Tipo::Superficie3 | Tipo::Burbujas | Tipo::Cascada | Tipo::Histo2 | Tipo::CalorDatos | Tipo::SuperficieDatos | Tipo::Implicita3) {
        kit::fila(ui, l("Grosor", "Width"), |ui| kit::desliza(ui, &mut c.grosor, 0.1..=3.0, 110.0));
        if !matches!(c.tipo, Tipo::Puntos | Tipo::Puntos3 | Tipo::Tallos | Tipo::Cajas | Tipo::Violin | Tipo::Campo | Tipo::Curva3 | Tipo::Contorno | Tipo::Pendientes | Tipo::Campo3 | Tipo::Velas | Tipo::Sucesion) {
            kit::opciones(ui, &mut c.trazo, &[(0, l("Continuo", "Solid")), (1, l("Trazos", "Dashed")), (2, l("Puntos", "Dotted"))]);
        }
    }
    if matches!(c.tipo, Tipo::Area | Tipo::Densidad | Tipo::Violin | Tipo::Burbujas | Tipo::Region | Tipo::Integral | Tipo::Banda | Tipo::Radar) {
        kit::fila(ui, l("Relleno", "Fill"), |ui| kit::desliza(ui, &mut c.relleno, 0.0..=1.0, 110.0));
    }
    if puntos {
        kit::opciones(ui, &mut c.marca, &[(0, l("Sin", "None")), (1, "●"), (2, "■"), (3, "▲"), (4, "×")]);
    }
}
fn ejes(ui: &mut Ui, f: &mut Fig) {
    let t = Tokens::get(ui.ctx());
    let tres = f.tridi();
    ui.label(egui::RichText::new(l("Título", "Title")).font(theme::regular(11.5)).color(t.text_dim));
    kit::campo(ui, "titulo", &mut f.titulo, "", false, 0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let n = if tres { 3 } else { 2 };
        let w = (ui.available_width() - 4.0 * (n - 1) as f32) / n as f32;
        for (e, h) in f.ejes.iter_mut().zip(["x", "y", "z"]).take(n) {
            kit::campo(ui, ("eje", h), e, h, false, w);
        }
    });
    for k in 0..2 {
        let (v, auto) = if k == 0 { (&mut f.x, &mut f.auto_x) } else { (&mut f.y, &mut f.auto_y) };
        kit::rotulo(ui, if k == 0 { l("Eje x", "x axis") } else { l("Eje y", "y axis") });
        ui.horizontal(|ui| {
            let paso = ((v[1] - v[0]).abs() / 200.0).max(1e-4);
            let mut toca = cifra(ui, &mut v[0], paso);
            ui.label("–");
            toca |= cifra(ui, &mut v[1], paso);
            if toca {
                *auto = false;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::texto(ui, "auto", *auto, 40.0).clicked() {
                    *auto = !*auto;
                }
                if !tres && kit::texto(ui, "log", f.log[k], 34.0).clicked() {
                    f.log[k] = !f.log[k];
                }
            });
        });
    }
    if tres {
        kit::rotulo(ui, l("Eje z", "z axis"));
        ui.horizontal(|ui| {
            let paso = ((f.z[1] - f.z[0]).abs() / 200.0).max(1e-4);
            let toca = cifra(ui, &mut f.z[0], paso);
            ui.label("–");
            if toca | cifra(ui, &mut f.z[1], paso) {
                f.auto_z = false;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::texto(ui, "auto", f.auto_z, 40.0).clicked() {
                    f.auto_z = !f.auto_z;
                }
            });
        });
    }
    kit::fila(ui, l("Números cada  (0: auto)", "Tick step  (0: auto)"), |ui| {
        for k in (0..if tres { 3 } else { 2 }).rev() {
            ui.add(egui::DragValue::new(&mut f.paso[k]).range(0.0..=1e9).speed(0.05).max_decimals(4)).on_hover_text(["x", "y", "z"][k]);
        }
    });
    if f.capas.iter().any(|c| c.eje2) {
        ui.label(egui::RichText::new(l("Rótulo del eje derecho", "Right axis label")).font(theme::regular(11.5)).color(t.text_dim));
        kit::campo(ui, "eje derecho", &mut f.eje_d, "", false, 0.0);
    }
    if f.capas.iter().any(|c| matches!(c.tipo, Tipo::Parametrica | Tipo::Polar | Tipo::Curva3 | Tipo::Superficie3)) {
        kit::fila(ui, l("Recorrido de t, θ o u", "Range of t, θ or u"), |ui| {
            cifra(ui, &mut f.t[1], 0.05);
            ui.label("–");
            cifra(ui, &mut f.t[0], 0.05);
        });
    }
    if tres {
        kit::fila(ui, l("Giro", "Turn"), |ui| kit::desliza(ui, &mut f.giro[0], 0.0..=360.0, 130.0));
        kit::fila(ui, l("Altura", "Tilt"), |ui| kit::desliza(ui, &mut f.giro[1], -89.0..=90.0, 130.0));
        kit::fila(ui, l("Aumento", "Zoom"), |ui| kit::desliza(ui, &mut f.zoom3, 0.3..=5.0, 130.0));
        return;
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 16.0) / 3.0;
        for (s, k) in [(l("Acercar", "Zoom in"), 1.25), (l("Alejar", "Zoom out"), 0.8)] {
            if kit::texto(ui, s, false, w).clicked() {
                f.acerca(k);
            }
        }
        if kit::texto(ui, l("Ajustar", "Fit"), false, w).clicked() {
            (f.auto_x, f.auto_y) = (true, true);
        }
    });
    casilla(ui, l("Múltiplos de π en x", "Multiples of π on x"), &mut f.pi);
    casilla(ui, l("Misma escala en x e y", "Equal scale"), &mut f.iguales);
    casilla(ui, l("Ocultar los números", "Hide the numbers"), &mut f.sin_numeros);
    ui.label(egui::RichText::new(l("Nombres en el eje x", "Names on the x axis")).font(theme::regular(11.5)).color(t.text_dim));
    kit::campo(ui, "rotulos", &mut f.rotulos, l("Ene; Feb; Mar", "Jan; Feb; Mar"), false, 0.0);
}
/// Rótulos y rectas de referencia puestos a mano.
fn apuntes(ui: &mut Ui, f: &mut Fig, t: &Tokens) {
    let mut quita = None;
    for (i, a) in f.apuntes.iter_mut().enumerate() {
        ui.push_id(("apunte", i), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(k) = kit::color(ui, l("Color", "Colour"), a.color, false, true) {
                    a.color = k.filter(|c| *c != crate::modelo::AUTO);
                }
                kit::campo(ui, "texto", &mut a.texto, [l("Rótulo", "Label"), l("Recta vertical", "Vertical line"), l("Recta horizontal", "Horizontal line")][usize::from(a.clase.min(2))], false, ui.available_width() - 27.0);
                if kit::boton(ui, "borrar", l("Quitar", "Remove"), false, 23.0).clicked() {
                    quita = Some(i);
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_space(27.0);
                for (s, v, si) in [("x", &mut a.x, a.clase != 2), ("y", &mut a.y, a.clase != 1)] {
                    if si {
                        ui.label(egui::RichText::new(s).font(theme::regular(12.0)).color(t.text_dim));
                        cifra(ui, v, 0.02);
                    }
                }
            });
        });
        ui.add_space(3.0);
    }
    if let Some(i) = quita {
        f.apuntes.remove(i);
    }
    let centro = [(f.x[0] + f.x[1]) / 2.0, (f.y[0] + f.y[1]) / 2.0];
    for (k, s) in [l("Añadir un rótulo", "Add a label"), l("Añadir una recta vertical", "Add a vertical line"), l("Añadir una recta horizontal", "Add a horizontal line")].into_iter().enumerate() {
        if kit::texto(ui, s, false, ui.available_width()).clicked() {
            f.apuntes.push(Apunte { clase: k as u8, x: centro[0], y: centro[1], ..Apunte::default() });
        }
    }
    ui.label(egui::RichText::new(l("Con el gráfico en grande también se ponen con un clic.", "With the plot open full size, a click places them.")).font(theme::regular(11.5)).color(t.text_dim));
}
fn aspecto(ui: &mut Ui, f: &mut Fig, t: &Tokens) {
    if !f.tridi() {
        kit::opciones(ui, &mut f.estilo, &[(0, l("Caja", "Box")), (1, l("En L", "L-shaped")), (2, l("En el origen", "Through 0"))]);
    }
    casilla(ui, l("Rejilla", "Grid"), &mut f.rejilla);
    if f.rejilla && !f.tridi() {
        casilla(ui, l("Rejilla fina", "Minor grid"), &mut f.menor);
        casilla(ui, l("Rejilla polar", "Polar grid"), &mut f.polar);
    }
    if f.capas.iter().filter(|c| matches!(c.tipo, Tipo::Barras | Tipo::BarrasH)).count() > 1 {
        casilla(ui, l("Apilar las barras", "Stack the bars"), &mut f.apila);
    }
    kit::fila(ui, l("Leyenda", "Legend"), |ui| {
        let v = [l("Sin leyenda", "None"), l("Arriba, derecha", "Top right"), l("Arriba, izquierda", "Top left"), l("Abajo, derecha", "Bottom right"), l("Abajo, izquierda", "Bottom left"), l("Donde quepa", "Best place")];
        if let Some(k) = kit::lista(ui, v.get(usize::from(f.leyenda)).copied().unwrap_or(""), 134.0, &v) {
            f.leyenda = k as u8;
        }
    });
    kit::fila(ui, l("Tamaño de letra", "Font size"), |ui| kit::desliza(ui, &mut f.letra, 1.8..=6.0, 110.0));
    kit::rotulo(ui, l("Colores", "Colours"));
    for (s, c) in [(l("Fondo", "Background"), &mut f.fondo), (l("Ejes", "Axes"), &mut f.color_ejes), (l("Texto", "Text"), &mut f.color_texto), (l("Rejilla", "Grid"), &mut f.color_rejilla)] {
        if let Some(k) = kit::fila(ui, s, |ui| kit::color(ui, s, *c, true, false)) {
            *c = k;
        }
    }
    if f.capas.iter().any(|c| matches!(c.tipo, Tipo::Superficie | Tipo::Superficie3 | Tipo::Puntos3 | Tipo::Contorno | Tipo::Calor | Tipo::Campo | Tipo::Histo2 | Tipo::CalorDatos | Tipo::SuperficieDatos | Tipo::Implicita3 | Tipo::Campo3)) {
        kit::rotulo(ui, l("Escala de color", "Colour scale"));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let w = (ui.available_width() - 15.0) / 4.0;
            for k in 0..4u8 {
                let (r, resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::click());
                for j in 0..12 {
                    let q = w / 12.0;
                    ui.painter().rect_filled(Rect::from_min_size(pos2(r.min.x + j as f32 * q, r.min.y), vec2(q + 0.5, 20.0)), 0.0, rgb(strix_plot::fig::mapa(k, f64::from(j) / 11.0)));
                }
                if f.mapa == k {
                    ui.painter().rect_stroke(r, 2.0, Stroke::new(1.6, t.text), StrokeKind::Outside);
                }
                if resp.clicked() {
                    f.mapa = k;
                }
            }
        });
    }
}
