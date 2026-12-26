//! Guardar como SVG, PDF o PNG. Se pinta la capa con el mismo código que en pantalla y sus figuras
//! se pasan a vectores; el texto va como contornos, así que se ve igual en cualquier equipo.
use crate::lienzo::Cam;
use crate::mates::l;
use crate::modelo::Cosa;
use crate::pizarra::Pizarra;
use crate::theme::Tokens;
use egui::epaint::{RectShape, TextShape};
use egui::{Color32, FontFamily, Id, LayerId, Mesh, Order, Pos2, Rect, Shape, Stroke, TextureId, Vec2, pos2, vec2};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect as PRect, Ref};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
enum Ord {
    M(Pos2),
    L(Pos2),
    C(Pos2, Pos2, Pos2),
    Z,
}
pub(crate) struct Imagen {
    pub w: u32,
    pub h: u32,
    /// Rojo, verde, azul y opacidad, sin premultiplicar.
    pub rgba: Vec<u8>,
    /// Archivo original, si ya venía en JPEG.
    pub jpeg: Option<Vec<u8>>,
}
enum Pieza {
    Camino { d: Vec<Ord>, relleno: Option<Color32>, par: bool, borde: Option<(Color32, f32)> },
    Imagen { r: Rect, img: usize },
}
pub(crate) struct Hoja {
    pub tam: Vec2,
    piezas: Vec<Pieza>,
}
#[derive(Default)]
pub(crate) struct Lamina {
    pub hojas: Vec<Hoja>,
    pub imagenes: Vec<Imagen>,
}

/// Qué se exporta: la selección, la capa o todo el documento.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Que {
    Seleccion,
    Capa,
    Todo,
    /// Cada marco de la capa, en una hoja de su tamaño.
    Marcos,
}
/// Nombre que vale para un archivo.
pub(crate) fn limpio(s: &str) -> String {
    s.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '-' } else { c }).collect()
}
impl Pizarra {
    /// Compone lo pedido para exportarlo. Deja la pizarra como estaba.
    pub fn lamina(&mut self, ctx: &egui::Context, que: Que, con_fondo: bool) -> Lamina {
        self.cierra_edicion();
        let (activa, sel) = (self.activa, std::mem::take(&mut self.sel));
        let mut o = Lamina::default();
        let capas: Vec<usize> = if que == Que::Todo { (0..self.capas.len()).collect() } else { vec![activa] };
        for k in capas {
            self.cambia_capa(k);
            self.calcula();
            self.mide(ctx, Tokens::get(ctx).dark);
            let mut marcos: Vec<(u64, Rect)> = self.items().iter().filter(|i| matches!(i.cosa, Cosa::Marco { .. }) && (que == Que::Marcos || que == Que::Seleccion && sel.contains(&i.id))).map(|i| (i.id, i.rect())).collect();
            if !marcos.is_empty() {
                // En el orden en que se leen: por filas y de izquierda a derecha.
                marcos.sort_by(|a, b| if a.1.y_range().intersects(b.1.y_range()) { a.1.min.x.total_cmp(&b.1.min.x) } else { a.1.min.y.total_cmp(&b.1.min.y) });
                for (id, r) in marcos {
                    let ids: Vec<u64> = self.items().iter().filter(|i| i.id != id && self.marco(i).intersects(r) && !(matches!(i.cosa, Cosa::Marco { .. }) && i.rect().contains_rect(r))).map(|i| i.id).collect();
                    let ids: Vec<u64> = ids.into_iter().chain([id]).collect();
                    o.hojas.extend(self.hoja_de(ctx, Some(&ids), Some((id, r)), con_fondo, &mut o.imagenes));
                }
                continue;
            }
            let ids = (que == Que::Seleccion).then_some(sel.as_slice());
            o.hojas.extend(self.hoja_de(ctx, ids, None, con_fondo, &mut o.imagenes));
        }
        self.cambia_capa(activa);
        self.sel = sel;
        self.calcula();
        o
    }
    fn hoja_de(&mut self, ctx: &egui::Context, ids: Option<&[u64]>, marco: Option<(u64, Rect)>, con_fondo: bool, imgs: &mut Vec<Imagen>) -> Option<Hoja> {
        let t = Tokens::get(ctx);
        let items: Vec<_> = self.items().iter().filter(|i| ids.is_none_or(|s| s.contains(&i.id))).cloned().collect();
        let r = items.iter().map(|i| self.marco(i)).reduce(Rect::union)?;
        // Una lámina de PDF sola sale con su tamaño justo; lo demás, con un margen.
        let solo_paginas = items.iter().all(|i| matches!(i.cosa, Cosa::Pagina { .. }));
        let r = marco.map_or_else(|| r.expand(if solo_paginas { 0.0 } else { 24.0 }), |m| m.1);
        let r = Rect::from_min_size(r.min, r.size().min(Vec2::splat(200_000.0)));
        let cam = Cam { zoom: 1.0, origen: r.min.to_vec2(), vista: Rect::from_min_size(Pos2::ZERO, r.size()) };
        let fondo = self.fondo(t.lienzo);
        let capa = LayerId::new(Order::Background, Id::unique("exportar"));
        let mut conv = Conversor { ctx: ctx.clone(), piezas: vec![], glifos: HashMap::new(), imgs };
        let recoge = |este: &mut Pizarra, conv: &mut Conversor<'_>, f: &mut dyn FnMut(&mut Pizarra, &egui::Painter)| {
            let p = egui::Painter::new(ctx.clone(), capa, cam.vista);
            f(este, &p);
            let v: Vec<Shape> = ctx.graphics_mut(|g| {
                let l = g.entry(capa);
                let v = l.all_entries().map(|c| c.shape.clone()).collect();
                let n = l.next_idx().0;
                for k in 0..n {
                    l.reset_shape(egui::layers::ShapeIdx(k));
                }
                v
            });
            v.into_iter().for_each(|s| conv.forma(s));
        };
        if con_fondo {
            let f = self.capa().fondo.clone();
            recoge(self, &mut conv, &mut |_, p| crate::fondo::pinta(p, &cam, cam.vista, &f, t.lienzo));
        }
        let es_marco = |i: &Arc<crate::modelo::Item>| matches!(i.cosa, Cosa::Marco { .. });
        let mut marcos: Vec<_> = items.iter().filter(|i| es_marco(i)).collect();
        marcos.sort_by(|a, b| b.rect().area().total_cmp(&a.rect().area()));
        for i in marcos {
            if marco.is_some_and(|m| m.0 == i.id) {
                if let Cosa::Marco { fondo: Some(c), .. } = &i.cosa {
                    recoge(self, &mut conv, &mut |_, p| {
                        p.rect_filled(cam.vista, 0.0, crate::modelo::rgb(*c));
                    });
                }
            } else {
                recoge(self, &mut conv, &mut |z, p| z.pinta_item(p, &cam, i, &t, fondo, true));
            }
        }
        let paginas = |i: &Arc<crate::modelo::Item>| matches!(i.cosa, Cosa::Pagina { .. });
        for i in items.iter().filter(|i| paginas(i)) {
            let Cosa::Pagina { doc, n, marcas } = &i.cosa else { continue };
            let l = self.docs.get(doc).and_then(|d| crate::pdf::lee(d)).and_then(|p| crate::pdf::dibuja(&p, *n as usize, i.tam[0] * 2.4));
            if let Some(mut l) = l {
                for (m, c) in marcas {
                    let c = crate::lienzo::tinte(*c).to_array();
                    let q = |x: f32, n: usize| ((x.clamp(0.0, 1.0) * n as f32) as usize).min(n);
                    for y in q(m[1], l.h)..q(m[3], l.h) {
                        for px in l.rgba[4 * (y * l.w + q(m[0], l.w))..4 * (y * l.w + q(m[2], l.w))].chunks_exact_mut(4) {
                            px.iter_mut().zip(c).take(3).for_each(|(a, b)| *a = (u16::from(*a) * u16::from(b) / 255) as u8);
                        }
                    }
                }
                conv.piezas.push(Pieza::Imagen { r: cam.r(i.rect()), img: conv.imgs.len() });
                conv.imgs.push(Imagen { w: l.w as u32, h: l.h as u32, rgba: l.rgba, jpeg: None });
            }
        }
        if ids.is_none() || marco.is_some() {
            recoge(self, &mut conv, &mut |z, p| z.pinta_cables(p, &cam, fondo));
        }
        for i in items.iter().filter(|i| !paginas(i) && !es_marco(i)) {
            if let Cosa::Imagen { datos } = &i.cosa {
                if let Some(img) = abre(datos) {
                    conv.piezas.push(Pieza::Imagen { r: cam.r(i.rect()), img: conv.imgs.len() });
                    conv.imgs.push(img);
                }
                continue;
            }
            recoge(self, &mut conv, &mut |z, p| {
                let f = z.fondo_en(i, fondo);
                z.pinta_item(p, &cam, i, &t, f, true);
            });
            // Una imagen paramétrica sale en contornos, no como la imagen que se ve en pantalla.
            if matches!(&i.cosa, Cosa::Nodo(n) if n.viva.is_some())
                && let Some((r, x)) = { let f = self.fondo_en(i, fondo); self.viva_exportada(i.id, cam.r(i.rect()), f, &t) }
            {
                match x {
                    Ok(v) => v.into_iter().for_each(|c| conv.camino(&c)),
                    Err(m) => {
                        conv.piezas.push(Pieza::Imagen { r, img: conv.imgs.len() });
                        conv.imgs.push(Imagen { w: m.size[0] as u32, h: m.size[1] as u32, rgba: m.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect(), jpeg: None });
                    }
                }
            }
        }
        Some(Hoja { tam: r.size(), piezas: conv.piezas })
    }
    /// Pregunta dónde y guarda. El tipo sale de la extensión pedida.
    pub fn exporta(&mut self, ctx: &egui::Context, ext: &str, que: Que, con_fondo: bool) {
        let nombre = if que == Que::Todo { self.nombre.clone() } else { format!("{} - {}", self.nombre, self.capa().nombre) };
        let m = self.lamina(ctx, que, con_fondo);
        let b = match ext {
            "svg" => m.svg().map(String::into_bytes),
            "png" => m.png(2.0),
            _ => m.pdf(),
        };
        let Some(b) = b else {
            self.di(ctx, if m.hojas.is_empty() { l("No hay nada que guardar", "Nothing to save") } else { l("No se ha podido guardar", "Couldn't save") });
            return;
        };
        match crate::sistema::guarda(&format!("{}.{ext}", limpio(&nombre)), &ext.to_uppercase(), ext, &b) {
            crate::sistema::Guardado::Bien(_) => self.di(ctx, l("Guardado", "Saved")),
            crate::sistema::Guardado::Mal => self.di(ctx, l("No se ha podido guardar", "Couldn't save")),
            crate::sistema::Guardado::Cancelado => {}
        }
    }
}
fn abre(datos: &str) -> Option<Imagen> {
    use base64::Engine as _;
    let b = base64::engine::general_purpose::STANDARD.decode(datos.as_bytes()).ok()?;
    let m = image::load_from_memory(&b).ok()?;
    let gris = matches!(m.color(), image::ColorType::L8 | image::ColorType::La8);
    let m = m.to_rgba8();
    let jpeg = (b.starts_with(&[0xFF, 0xD8]) && !gris).then_some(b);
    Some(Imagen { w: m.width(), h: m.height(), rgba: m.into_raw(), jpeg })
}

struct Conversor<'a> {
    ctx: egui::Context,
    piezas: Vec<Pieza>,
    /// Contorno de cada letra ya leída, en unidades del tipo.
    glifos: HashMap<(FontFamily, char), Option<Arc<(Vec<Ord>, f32)>>>,
    imgs: &'a mut Vec<Imagen>,
}
struct Trazador(Vec<Ord>, Pos2);
impl ttf_parser::OutlineBuilder for Trazador {
    fn move_to(&mut self, x: f32, y: f32) {
        self.1 = pos2(x, -y);
        self.0.push(Ord::M(self.1));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.1 = pos2(x, -y);
        self.0.push(Ord::L(self.1));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, c, b) = (self.1, pos2(x1, -y1), pos2(x, -y));
        self.1 = b;
        self.0.push(Ord::C(a + (c - a) * (2.0 / 3.0), b + (c - b) * (2.0 / 3.0), b));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.1 = pos2(x, -y);
        self.0.push(Ord::C(pos2(x1, -y1), pos2(x2, -y2), self.1));
    }
    fn close(&mut self) {
        self.0.push(Ord::Z);
    }
}
fn lineas(v: &[Pos2], cierra: bool) -> Vec<Ord> {
    let mut o: Vec<Ord> = v.iter().enumerate().map(|(i, p)| if i == 0 { Ord::M(*p) } else { Ord::L(*p) }).collect();
    if cierra {
        o.push(Ord::Z);
    }
    o
}
fn elipse(c: Pos2, r: Vec2) -> Vec<Ord> {
    let k = 0.552_284_8;
    let q = |x: f32, y: f32| c + vec2(x * r.x, y * r.y);
    vec![Ord::M(q(1.0, 0.0)), Ord::C(q(1.0, k), q(k, 1.0), q(0.0, 1.0)), Ord::C(q(-k, 1.0), q(-1.0, k), q(-1.0, 0.0)), Ord::C(q(-1.0, -k), q(-k, -1.0), q(0.0, -1.0)), Ord::C(q(k, -1.0), q(1.0, -k), q(1.0, 0.0)), Ord::Z]
}
fn borde(s: &Stroke) -> Option<(Color32, f32)> {
    (s.width > 0.0 && s.color.a() > 0).then_some((s.color, s.width))
}
fn color_de(s: &egui::epaint::PathStroke) -> Option<(Color32, f32)> {
    match &s.color {
        egui::epaint::ColorMode::Solid(c) if s.width > 0.0 && c.a() > 0 => Some((*c, s.width)),
        _ => None,
    }
}
impl Conversor<'_> {
    fn pon(&mut self, d: Vec<Ord>, relleno: Color32, borde: Option<(Color32, f32)>) {
        let relleno = (relleno.a() > 0).then_some(relleno);
        if relleno.is_some() || borde.is_some() {
            self.piezas.push(Pieza::Camino { d, relleno, par: false, borde });
        }
    }
    fn forma(&mut self, s: Shape) {
        match s {
            Shape::Vec(v) => v.into_iter().for_each(|s| self.forma(s)),
            Shape::Circle(c) => self.pon(elipse(c.center, Vec2::splat(c.radius)), c.fill, borde(&c.stroke)),
            Shape::Ellipse(c) => self.pon(elipse(c.center, c.radius), c.fill, borde(&c.stroke)),
            Shape::LineSegment { points, stroke } => self.pon(lineas(&points, false), Color32::TRANSPARENT, borde(&stroke)),
            Shape::Path(p) => {
                let b = color_de(&p.stroke);
                self.pon(lineas(&p.points, p.closed), p.fill, b);
            }
            Shape::Rect(r) => self.rect(&r),
            Shape::Text(t) => self.texto(&t),
            Shape::Mesh(m) => self.malla(&m),
            Shape::QuadraticBezier(q) => {
                let [a, c, b] = q.points;
                let d = vec![Ord::M(a), Ord::C(a + (c - a) * (2.0 / 3.0), b + (c - b) * (2.0 / 3.0), b)];
                self.pon(d, q.fill, color_de(&q.stroke));
            }
            Shape::CubicBezier(q) => self.pon(vec![Ord::M(q.points[0]), Ord::C(q.points[1], q.points[2], q.points[3])], q.fill, color_de(&q.stroke)),
            _ => {}
        }
    }
    fn rect(&mut self, r: &RectShape) {
        if r.brush.is_some() {
            return;
        }
        let e = r.corner_radius;
        let mut q = r.rect;
        // El borde de egui puede ir por dentro o por fuera; aquí va siempre centrado.
        let w = r.stroke.width;
        q = match r.stroke_kind {
            egui::StrokeKind::Inside => q.shrink(w / 2.0),
            egui::StrokeKind::Outside => q.expand(w / 2.0),
            egui::StrokeKind::Middle => q,
        };
        let tope = q.width().min(q.height()) / 2.0;
        let [nw, ne, se, sw] = [e.nw, e.ne, e.se, e.sw].map(|x| f32::from(x).min(tope.max(0.0)));
        let k = 0.447_715_2;
        let mut d = vec![Ord::M(pos2(q.min.x + nw, q.min.y)), Ord::L(pos2(q.max.x - ne, q.min.y))];
        let mut esquina = |r: f32, a: Pos2, c: Pos2, b: Pos2| {
            if r > 0.0 {
                d.push(Ord::C(c + (a - c) * k, c + (b - c) * k, b));
            }
        };
        esquina(ne, pos2(q.max.x - ne, q.min.y), q.right_top(), pos2(q.max.x, q.min.y + ne));
        let mut resto = vec![(se, pos2(q.max.x, q.max.y - se), q.right_bottom(), pos2(q.max.x - se, q.max.y)), (sw, pos2(q.min.x + sw, q.max.y), q.left_bottom(), pos2(q.min.x, q.max.y - sw)), (nw, pos2(q.min.x, q.min.y + nw), q.left_top(), pos2(q.min.x + nw, q.min.y))];
        for (r, a, c, b) in resto.drain(..) {
            d.push(Ord::L(a));
            if r > 0.0 {
                d.push(Ord::C(c + (a - c) * k, c + (b - c) * k, b));
            }
        }
        d.push(Ord::Z);
        self.pon(d, r.fill, borde(&r.stroke));
    }
    fn camino(&mut self, c: &crate::parametrica::Camino) {
        use resvg::tiny_skia::PathSegment as S;
        let q = |p: resvg::tiny_skia::Point| pos2(p.x, p.y);
        let mut d = vec![];
        let mut en = Pos2::ZERO;
        for s in c.d.segments() {
            match s {
                S::MoveTo(p) => {
                    d.push(Ord::M(q(p)));
                    en = q(p);
                }
                S::LineTo(p) => {
                    d.push(Ord::L(q(p)));
                    en = q(p);
                }
                S::QuadTo(a, b) => {
                    let (a, b) = (q(a), q(b));
                    d.push(Ord::C(en + (a - en) * (2.0 / 3.0), b + (a - b) * (2.0 / 3.0), b));
                    en = b;
                }
                S::CubicTo(a, b, p) => {
                    d.push(Ord::C(q(a), q(b), q(p)));
                    en = q(p);
                }
                S::Close => d.push(Ord::Z),
            }
        }
        if c.color.a() > 0 {
            self.piezas.push(Pieza::Camino { d, relleno: Some(c.color), par: c.par, borde: None });
        }
    }
    fn glifo(&mut self, f: &FontFamily, c: char) -> Option<Arc<(Vec<Ord>, f32)>> {
        if let Some(g) = self.glifos.get(&(f.clone(), c)) {
            return g.clone();
        }
        let g = self.ctx.fonts(|x| {
            let d = x.definitions();
            d.families.get(f)?.iter().filter_map(|n| d.font_data.get(n)).find_map(|b| {
                let cara = ttf_parser::Face::parse((*b.font).as_ref(), b.index).ok()?;
                let g = cara.glyph_index(c)?;
                let mut t = Trazador(vec![], Pos2::ZERO);
                cara.outline_glyph(g, &mut t);
                Some(Arc::new((t.0, b.tweak.scale / f32::from(cara.units_per_em()))))
            })
        });
        self.glifos.insert((f.clone(), c), g.clone());
        g
    }
    fn texto(&mut self, t: &TextShape) {
        let rot = egui::emath::Rot2::from_angle(t.angle);
        let galera = t.galley.clone();
        // egui no dice de qué tramo es cada letra: se sigue por su posición en el texto.
        let (mut byte, mut tramo) = (0usize, 0usize);
        for fila in &galera.rows {
            let o = fila.pos.to_vec2();
            // Subrayados y resaltes: egui los deja en la malla de la fila.
            let mut fondos: Vec<(Rect, Color32)> = vec![];
            for g in &fila.row.glyphs {
                while galera.job.sections.get(tramo).is_some_and(|s| byte >= s.byte_range.end.0) {
                    tramo += 1;
                }
                byte += g.chr.len_utf8();
                let Some(s) = galera.job.sections.get(tramo) else { continue };
                let f = &s.format;
                let c = t.override_text_color.unwrap_or(if f.color == Color32::PLACEHOLDER { t.fallback_color } else { f.color });
                let c = if t.opacity_factor < 1.0 { c.gamma_multiply(t.opacity_factor) } else { c };
                let base = o + g.pos.to_vec2();
                let z = f.font_id.size;
                if f.background.a() > 0 {
                    fondos.push((Rect::from_min_max((base + vec2(0.0, -z * 0.95)).to_pos2(), (base + vec2(g.advance_width, z * 0.28)).to_pos2()), f.background));
                }
                let mut rayas = vec![];
                if f.underline.width > 0.0 {
                    rayas.push((z * 0.13, f.underline));
                }
                if f.strikethrough.width > 0.0 {
                    rayas.push((-z * 0.28, f.strikethrough));
                }
                for (r, k) in fondos.drain(..) {
                    let v = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|q| t.pos + rot * q.to_vec2());
                    self.pon(lineas(&v, true), k, None);
                }
                if !g.chr.is_whitespace()
                    && let Some(d) = self.glifo(&f.font_id.family, g.chr)
                {
                    let k = z * d.1;
                    let sesgo = if f.italics { -0.21 } else { 0.0 };
                    let q = |p: Pos2| t.pos + rot * (base + vec2(p.x + p.y * sesgo, p.y) * k);
                    let v = d.0.iter().map(|e| match e { Ord::M(a) => Ord::M(q(*a)), Ord::L(a) => Ord::L(q(*a)), Ord::C(a, b, c) => Ord::C(q(*a), q(*b), q(*c)), Ord::Z => Ord::Z }).collect();
                    self.pon(v, c, None);
                }
                for (y, s) in rayas {
                    let q = [vec2(0.0, y), vec2(g.advance_width, y)].map(|q| t.pos + rot * (base + q));
                    self.pon(lineas(&q, false), Color32::TRANSPARENT, borde(&s));
                }
            }
            if fila.ends_with_newline {
                byte += 1;
            }
        }
    }
    fn malla(&mut self, m: &Mesh) {
        if m.indices.is_empty() {
            return;
        }
        if m.texture_id != TextureId::default() {
            // Sólo la tiza lleva textura propia: las imágenes se tratan aparte.
            self.tiza(m);
            return;
        }
        let v = |i: usize| m.indices.get(i).and_then(|k| m.vertices.get(*k as usize));
        let mut i = 0;
        while i + 2 < m.indices.len() {
            let (Some(a), Some(b), Some(c)) = (v(i), v(i + 1), v(i + 2)) else { break };
            // Dos triángulos con dos vértices en común son un cuadrado de un color.
            if let (Some(d), Some(e), Some(f)) = (v(i + 3), v(i + 4), v(i + 5))
                && [a, b, c, d, e, f].iter().all(|x| x.color == a.color)
                && m.indices[i + 1] == m.indices[i + 4]
                && m.indices[i + 2] == m.indices[i + 3]
            {
                self.pon(lineas(&[a.pos, b.pos, f.pos, c.pos], true), a.color, None);
                i += 6;
                continue;
            }
            // Un abanico alrededor del primer vértice es un polígono: sale de una pieza.
            let centro = m.indices[i];
            let mut pol = vec![b.pos, c.pos];
            let mut j = i + 3;
            while j + 2 < m.indices.len() && m.indices[j] == centro && m.indices[j + 1] == m.indices[j - 1] && v(j + 2).is_some_and(|x| x.color == a.color) {
                if let Some(x) = v(j + 2) {
                    pol.push(x.pos);
                }
                j += 3;
            }
            if j > i + 3 {
                self.pon(lineas(&pol, true), a.color, None);
            } else {
                self.pon(lineas(&[a.pos, b.pos, c.pos], true), a.color, None);
            }
            i = j;
        }
    }
    /// Pasa la cinta de tiza a una imagen con su grano.
    fn tiza(&mut self, m: &Mesh) {
        let r = m.calc_bounds();
        if !r.is_finite() || r.area() <= 0.0 {
            return;
        }
        let k = 3.0f32.min(5000.0 / r.width().max(r.height()));
        let (w, h) = ((r.width() * k).ceil() as usize + 1, (r.height() * k).ceil() as usize + 1);
        let mut px = vec![0.0f32; w * h];
        let mut col = Color32::WHITE;
        for t in m.indices.chunks_exact(3) {
            let Some([a, b, c]) = t.iter().map(|i| m.vertices.get(*i as usize)).collect::<Option<Vec<_>>>().and_then(|v| <[_; 3]>::try_from(v).ok()) else { continue };
            let q = |v: &egui::epaint::Vertex| ((v.pos.x - r.min.x) * k, (v.pos.y - r.min.y) * k);
            let (p0, p1, p2) = (q(a), q(b), q(c));
            let area = (p1.0 - p0.0) * (p2.1 - p0.1) - (p2.0 - p0.0) * (p1.1 - p0.1);
            if area.abs() < 1e-6 {
                continue;
            }
            if a.color.a() > 0 {
                col = a.color;
            }
            let lim = |a: f32, b: f32, c: f32, n: usize| (a.min(b).min(c).floor().max(0.0) as usize, (a.max(b).max(c).ceil().max(0.0) as usize).min(n - 1));
            let ((x0, x1), (y0, y1)) = (lim(p0.0, p1.0, p2.0, w), lim(p0.1, p1.1, p2.1, h));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let u = ((p1.0 - fx) * (p2.1 - fy) - (p2.0 - fx) * (p1.1 - fy)) / area;
                    let v = ((p2.0 - fx) * (p0.1 - fy) - (p0.0 - fx) * (p2.1 - fy)) / area;
                    let s = 1.0 - u - v;
                    if u < 0.0 || v < 0.0 || s < 0.0 {
                        continue;
                    }
                    let tu = a.uv.x * u + b.uv.x * v + c.uv.x * s;
                    let tv = a.uv.y * u + b.uv.y * v + c.uv.y * s;
                    let op = (f32::from(a.color.a()) * u + f32::from(b.color.a()) * v + f32::from(c.color.a()) * s) / 255.0;
                    let g = crate::tiza::muestra(tu, tv) * op;
                    let d = &mut px[y * w + x];
                    *d = d.max(g);
                }
            }
        }
        let [cr, cg, cb, _] = col.to_srgba_unmultiplied();
        let rgba = px.iter().flat_map(|a| [cr, cg, cb, (a.clamp(0.0, 1.0) * 255.0) as u8]).collect();
        self.piezas.push(Pieza::Imagen { r: Rect::from_min_size(r.min, vec2(w as f32, h as f32) / k), img: self.imgs.len() });
        self.imgs.push(Imagen { w: w as u32, h: h as u32, rgba, jpeg: None });
    }
}

fn n(x: f32) -> String {
    let s = format!("{x:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
impl Lamina {
    fn png_de(i: &Imagen) -> Option<Vec<u8>> {
        let mut o = std::io::Cursor::new(vec![]);
        image::RgbaImage::from_raw(i.w, i.h, i.rgba.clone())?.write_to(&mut o, image::ImageFormat::Png).ok()?;
        Some(o.into_inner())
    }
    /// SVG con la primera hoja.
    pub fn svg(&self) -> Option<String> {
        use base64::Engine as _;
        let h = self.hojas.first()?;
        let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">\n", n(h.tam.x), n(h.tam.y));
        for p in &h.piezas {
            match p {
                Pieza::Camino { d, relleno, par, borde } => {
                    o.push_str("<path d=\"");
                    for e in d {
                        let _ = match e {
                            Ord::M(a) => write!(o, "M{} {}", n(a.x), n(a.y)),
                            Ord::L(a) => write!(o, "L{} {}", n(a.x), n(a.y)),
                            Ord::C(a, b, c) => write!(o, "C{} {} {} {} {} {}", n(a.x), n(a.y), n(b.x), n(b.y), n(c.x), n(c.y)),
                            Ord::Z => write!(o, "Z"),
                        };
                    }
                    o.push('"');
                    let mut color = |k: &str, c: Option<Color32>| {
                        let Some(c) = c else {
                            let _ = write!(o, " {k}=\"none\"");
                            return;
                        };
                        let [r, g, b, a] = c.to_srgba_unmultiplied();
                        let _ = write!(o, " {k}=\"#{r:02x}{g:02x}{b:02x}\"");
                        if a < 255 {
                            let _ = write!(o, " {k}-opacity=\"{:.3}\"", f32::from(a) / 255.0);
                        }
                    };
                    color("fill", *relleno);
                    if let Some((c, w)) = borde {
                        color("stroke", Some(*c));
                        let _ = write!(o, " stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"", n(*w));
                    }
                    if *par {
                        o.push_str(" fill-rule=\"evenodd\"");
                    }
                    o.push_str("/>\n");
                }
                Pieza::Imagen { r, img } => {
                    let i = self.imagenes.get(*img)?;
                    let (tipo, b) = match &i.jpeg {
                        Some(j) => ("jpeg", j.clone()),
                        None => ("png", Self::png_de(i)?),
                    };
                    let _ = writeln!(o, "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"data:image/{tipo};base64,{}\"/>", n(r.min.x), n(r.min.y), n(r.width()), n(r.height()), base64::engine::general_purpose::STANDARD.encode(b));
                }
            }
        }
        o.push_str("</svg>\n");
        Some(o)
    }
    /// PDF con una página por hoja.
    pub fn pdf(&self) -> Option<Vec<u8>> {
        if self.hojas.is_empty() {
            return None;
        }
        let mut sig = 2;
        let mut nuevo = || {
            sig += 1;
            Ref::new(sig)
        };
        let (cat, arbol) = (Ref::new(1), Ref::new(2));
        let mut pdf = Pdf::new();
        pdf.catalog(cat).pages(arbol);
        let mut refs = vec![];
        for i in &self.imagenes {
            let (id, mas) = (nuevo(), nuevo());
            let transparente = i.rgba.chunks_exact(4).any(|p| p[3] < 255);
            let comprime = |b: &[u8]| {
                use std::io::Write as _;
                let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
                z.write_all(b).ok()?;
                z.finish().ok()
            };
            let datos = match &i.jpeg {
                Some(j) => j.clone(),
                None => comprime(&i.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect::<Vec<u8>>())?,
            };
            let mut x = pdf.image_xobject(id, &datos);
            x.filter(if i.jpeg.is_some() { Filter::DctDecode } else { Filter::FlateDecode });
            x.width(i.w as i32).height(i.h as i32).bits_per_component(8).interpolate(true);
            x.color_space().device_rgb();
            if transparente {
                x.s_mask(mas);
            }
            x.finish();
            if transparente {
                let a = comprime(&i.rgba.chunks_exact(4).map(|p| p[3]).collect::<Vec<u8>>())?;
                let mut x = pdf.image_xobject(mas, &a);
                x.filter(Filter::FlateDecode);
                x.width(i.w as i32).height(i.h as i32).bits_per_component(8);
                x.color_space().device_gray();
            }
            refs.push(id);
        }
        let mut paginas = vec![];
        for h in &self.hojas {
            // Lo máximo que admite un PDF son 14.400 puntos por lado.
            let k = 0.75f32.min(14_000.0 / h.tam.x.max(h.tam.y));
            let (id, cont) = (nuevo(), nuevo());
            paginas.push(id);
            let mut c = Content::new();
            c.transform([k, 0.0, 0.0, -k, 0.0, h.tam.y * k]);
            c.set_line_cap(pdf_writer::types::LineCapStyle::RoundCap).set_line_join(pdf_writer::types::LineJoinStyle::RoundJoin);
            let mut opacas: Vec<(u8, u8)> = vec![];
            let mut puesta = (255, 255);
            let mut imgs = vec![];
            for p in &h.piezas {
                match p {
                    Pieza::Camino { d, relleno, borde, par } => {
                        let a = (relleno.map_or(255, |c| c.a()), borde.map_or(255, |c| c.0.a()));
                        if a != puesta {
                            puesta = a;
                            let j = opacas.iter().position(|x| *x == a).unwrap_or_else(|| {
                                opacas.push(a);
                                opacas.len() - 1
                            });
                            c.set_parameters(Name(format!("G{j}").as_bytes()));
                        }
                        let f = |c: Color32| {
                            let [r, g, b, _] = c.to_srgba_unmultiplied();
                            [f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0]
                        };
                        if let Some(k) = relleno {
                            let [r, g, b] = f(*k);
                            c.set_fill_rgb(r, g, b);
                        }
                        if let Some((k, w)) = borde {
                            let [r, g, b] = f(*k);
                            c.set_stroke_rgb(r, g, b).set_line_width(*w);
                        }
                        for e in d {
                            match e {
                                Ord::M(a) => c.move_to(a.x, a.y),
                                Ord::L(a) => c.line_to(a.x, a.y),
                                Ord::C(a, b, d) => c.cubic_to(a.x, a.y, b.x, b.y, d.x, d.y),
                                Ord::Z => c.close_path(),
                            };
                        }
                        match (relleno.is_some(), borde.is_some(), *par) {
                            (true, true, false) => c.fill_nonzero_and_stroke(),
                            (true, true, true) => c.fill_even_odd_and_stroke(),
                            (true, false, false) => c.fill_nonzero(),
                            (true, false, true) => c.fill_even_odd(),
                            _ => c.stroke(),
                        };
                    }
                    Pieza::Imagen { r, img } => {
                        if puesta != (255, 255) {
                            puesta = (255, 255);
                            let j = opacas.iter().position(|x| *x == puesta).unwrap_or_else(|| {
                                opacas.push(puesta);
                                opacas.len() - 1
                            });
                            c.set_parameters(Name(format!("G{j}").as_bytes()));
                        }
                        c.save_state();
                        c.transform([r.width(), 0.0, 0.0, -r.height(), r.min.x, r.max.y]);
                        c.x_object(Name(format!("I{img}").as_bytes()));
                        c.restore_state();
                        imgs.push(*img);
                    }
                }
            }
            let crudo = c.finish();
            let z = {
                use std::io::Write as _;
                let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
                z.write_all(crudo.as_slice()).ok()?;
                z.finish().ok()?
            };
            pdf.stream(cont, &z).filter(Filter::FlateDecode);
            let mut pag = pdf.page(id);
            pag.parent(arbol).media_box(PRect::new(0.0, 0.0, h.tam.x * k, h.tam.y * k)).contents(cont);
            let mut rec = pag.resources();
            let mut g = rec.ext_g_states();
            for (j, a) in opacas.iter().enumerate() {
                let mut e = g.insert(Name(format!("G{j}").as_bytes())).start::<pdf_writer::writers::ExtGraphicsState<'_>>();
                e.non_stroking_alpha(f32::from(a.0) / 255.0).stroking_alpha(f32::from(a.1) / 255.0);
            }
            g.finish();
            let mut x = rec.x_objects();
            imgs.sort_unstable();
            imgs.dedup();
            for i in imgs {
                x.pair(Name(format!("I{i}").as_bytes()), *refs.get(i)?);
            }
        }
        pdf.pages(arbol).count(paginas.len() as i32).kids(paginas);
        Some(pdf.finish())
    }
    /// PNG de la primera hoja: se dibuja su propio PDF, así que es idéntico a él.
    pub fn png(&self, escala: f32) -> Option<Vec<u8>> {
        let h = self.hojas.first()?;
        let b = self.pdf()?;
        let pdf = hayro::hayro_syntax::Pdf::new(b).ok()?;
        let l = crate::pdf::dibuja(&pdf, 0, h.tam.x * escala)?;
        Self::png_de(&Imagen { w: l.w as u32, h: l.h as u32, rgba: l.rgba, jpeg: None })
    }
}
