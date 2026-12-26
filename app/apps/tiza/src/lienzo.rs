//! El lienzo: pintar, ratón, teclado y edición en el sitio.
use crate::formula::Fin;
use crate::hoja::{self, Libro};
use crate::iconos::{self, contorno, icono};
use crate::instrumentos::Parte;
use crate::mates::ERROR;
use crate::mates::{l, visor};
use crate::flechas::{Tira, es_flecha};
use crate::modelo::{AUTO, CM, CUERPO, Cosa, Extremo, Forma, Item, Letra, Rico, Tinta, a2, clara, rgb, sobre, v};
use crate::nodos;
use crate::pizarra::{Edicion, Modo, Pizarra};
use crate::theme::{self, Tokens};
use crate::tiza::{self, punta};
use egui::{Align2, Color32, Event, EventFilter, Id, Key, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use std::collections::BTreeMap;
use std::sync::Arc;
use strix_plot::fig::Fig;

/// Desde dónde y con qué aumento se mira la pizarra.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cam {
    pub zoom: f32,
    pub origen: Vec2,
    pub vista: Rect,
}
impl Cam {
    /// De la pizarra a la pantalla.
    pub fn a(&self, p: Pos2) -> Pos2 {
        self.vista.min + (p.to_vec2() - self.origen) * self.zoom
    }
    pub fn de(&self, p: Pos2) -> Pos2 {
        ((p - self.vista.min) / self.zoom + self.origen).to_pos2()
    }
    pub fn r(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.a(r.min), self.a(r.max))
    }
}
#[derive(Clone, Debug, Default)]
pub(crate) enum Gesto {
    #[default]
    Nada,
    Pan,
    Mueve,
    Marco(Pos2),
    Tamano { id: u64, esquina: u8, antes: Rect },
    Traza(Vec<Pos2>),
    Lazo(Vec<Pos2>),
    /// Subraya el texto de un objeto desde una letra hasta otra.
    Subraya { id: u64, de: usize, a: usize },
    Crea(Pos2),
    Une(Extremo),
    Punta { id: u64, fin: bool },
    /// Da forma a una flecha.
    Dobla { id: u64, tira: Tira },
    Regla { gira: bool },
    /// Trazo pegado al borde de la regla: punto y dirección de la recta.
    TrazaRecta { o: Pos2, d: Vec2, pts: Vec<Pos2> },
    Compas(Parte),
    Gira3 { id: u64 },
    /// Mueve los ejes de un gráfico plano.
    Ejes { id: u64 },
    /// Cable desde la salida de una caja.
    Cable { de: u64 },
    Pista { id: u64 },
}

pub(crate) fn dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let t = if d.length_sq() < 1e-9 { 0.0 } else { ((p - a).dot(d) / d.length_sq()).clamp(0.0, 1.0) };
    p.distance(a + d * t)
}
pub(crate) fn cerca_de(p: Pos2, v: &[Pos2], r: f32) -> bool {
    v.len() == 1 && p.distance(v[0]) < r || v.windows(2).any(|w| dist(p, w[0], w[1]) < r)
}
pub(crate) fn dentro(p: Pos2, v: &[Pos2]) -> bool {
    let mut o = false;
    let mut j = v.len().saturating_sub(1);
    for i in 0..v.len() {
        if (v[i].y > p.y) != (v[j].y > p.y) && p.x < (v[j].x - v[i].x) * (p.y - v[i].y) / (v[j].y - v[i].y) + v[i].x {
            o = !o;
        }
        j = i;
    }
    o
}
pub(crate) fn lados(r: Rect) -> [Pos2; 4] {
    [r.center_top(), r.right_center(), r.center_bottom(), r.left_center()]
}
/// Quita los puntos que no aportan forma.
fn aligera(v: &[Pos2], tol: f32) -> Vec<Pos2> {
    if v.is_empty() {
        return vec![];
    }
    let mut queda = vec![false; v.len()];
    let mut pila = vec![(0, v.len() - 1)];
    while let Some((a, b)) = pila.pop() {
        queda[a] = true;
        queda[b] = true;
        if b <= a + 1 {
            continue;
        }
        let (mut m, mut k) = (0.0, a);
        for i in a + 1..b {
            let d = dist(v[i], v[a], v[b]);
            if d > m {
                (m, k) = (d, i);
            }
        }
        if m > tol {
            pila.push((a, k));
            pila.push((k, b));
        }
    }
    v.iter().zip(queda).filter(|x| x.1).map(|x| *x.0).collect()
}
/// Trozos de un trazo que quedan fuera del círculo de la goma. `None` si no lo toca.
fn recorta(v: &[Pos2], c: &[Pos2], r: f32) -> Option<Vec<Vec<Pos2>>> {
    let fuera = |q: Pos2| c.iter().all(|c| c.distance(q) > r);
    let mut densos = vec![];
    for w in v.windows(2) {
        let n = ((w[0].distance(w[1]) / (r * 0.3).max(0.2)).ceil() as usize).clamp(1, 4000);
        densos.extend((0..n).map(|k| w[0] + (w[1] - w[0]) * (k as f32 / n as f32)));
    }
    densos.extend(v.last());
    if densos.iter().all(|q| fuera(*q)) {
        return None;
    }
    Some(densos.split(|q| !fuera(*q)).filter(|t| t.len() > 1).map(|t| aligera(t, 0.05)).collect())
}
pub(crate) fn sentido(lado: u8) -> Vec2 {
    [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)][usize::from(lado) % 4]
}
fn guia_pos(v: f32, otros: &[f32], tol: f32) -> Option<(f32, f32)> {
    otros.iter().map(|o| (o - v, *o)).filter(|d| d.0.abs() < tol).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}
/// Hueco para el texto dentro de una nota o una forma.
fn hueco(i: &Item, r: Rect, z: f32) -> Rect {
    match &i.cosa {
        Cosa::Nota { .. } => r.shrink(11.0 * z),
        Cosa::Forma { .. } => Rect::from_center_size(r.center(), r.size() * 0.76),
        _ => Rect::from_min_size(r.min + vec2(3.0, 2.0) * z, r.size()),
    }
}
/// Color sobre el que va el texto de un objeto.
fn detras(i: &Item, fondo: Color32) -> Color32 {
    match &i.cosa {
        Cosa::Nota { color, .. } => rgb(*color),
        Cosa::Forma { relleno: Some(c), .. } => rgb(*c),
        _ => fondo,
    }
}

/// Nadie más tiene el teclado: ni un panel ni una ventana.
fn sin_foco(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_none_or(|f| f == Id::unique("lienzo"))
}
impl Pizarra {
    fn toca(&self, i: &Item, m: Pos2, tol: f32) -> bool {
        match &i.cosa {
            Cosa::Trazo { pts, grosor, .. } => {
                let q = m - v(i.pos);
                i.rect().expand(tol + grosor).contains(m) && cerca_de(q, &pts.iter().map(|p| v(*p).to_pos2()).collect::<Vec<_>>(), tol + grosor / 2.0)
            }
            Cosa::Conector { a, b, tipo, pasos, .. } => cerca_de(m, &self.trazado(a, b, *tipo, pasos), tol),
            Cosa::Forma { forma, relleno, texto, .. } => {
                let c = contorno(*forma, i.rect());
                // Una forma hueca y sin texto sólo se coge por el borde: deja usar lo que hay dentro.
                (relleno.is_some() || !texto.texto.is_empty() || self.sel.contains(&i.id)) && dentro(m, &c) || c.iter().zip(c.iter().cycle().skip(1)).any(|(a, b)| dist(m, *a, *b) < tol)
            }
            // Un marco se coge por el nombre o por el borde: dentro se trabaja como si no estuviera.
            Cosa::Marco { .. } => {
                let r = i.rect();
                let n = Rect::from_min_max(r.min - vec2(0.0, crate::marcos::ROTULO / self.capa().zoom), pos2(r.max.x, r.min.y));
                n.contains(m) || r.expand(tol).contains(m) && !r.shrink(tol).contains(m)
            }
            _ => i.rect().expand(tol * 0.5).contains(m),
        }
    }
    pub fn bajo(&self, m: Pos2) -> Option<u64> {
        let tol = 6.0 / self.capa().zoom;
        let bajo = |f: &dyn Fn(&Item) -> bool| self.items().iter().rev().find(|i| f(i) && self.toca(i, m, tol)).map(|i| i.id);
        // Una lámina fijada no estorba para coger lo que se pone encima.
        let marco = |i: &Item| matches!(i.cosa, Cosa::Marco { .. });
        bajo(&|i| !i.fijo && !marco(i)).or_else(|| bajo(&|i| !i.fijo)).or_else(|| bajo(&|i| i.fijo))
    }
    /// Objeto al que se puede enganchar un conector en `m`, con el lado más cercano.
    fn enganche(&self, m: Pos2) -> Option<Extremo> {
        let i = self
            .items()
            .iter()
            .rev()
            .find(|i| !matches!(i.cosa, Cosa::Conector { .. } | Cosa::Trazo { .. } | Cosa::Pagina { .. } | Cosa::Marco { .. }) && i.rect().expand(12.0 / self.capa().zoom).contains(m))?;
        let l = lados(i.rect());
        let k = (0..4).min_by(|a, b| l[*a].distance(m).total_cmp(&l[*b].distance(m)))?;
        Some(Extremo { id: Some(i.id), lado: k as u8, p: a2(l[k]) })
    }
    pub fn caja_sel(&self) -> Option<Rect> {
        self.items().iter().filter(|i| self.sel.contains(&i.id)).map(|i| self.marco(i)).reduce(Rect::union)
    }

    // ------------------------------------------------------------ pintar
    /// Pinta un objeto con la cámara dada. Lo usan la pantalla y la exportación.
    pub fn pinta_item(&mut self, p: &Painter, cam: &Cam, i: &Item, t: &Tokens, fondo: Color32, exporta: bool) {
        let z = cam.zoom;
        let r = cam.r(self.marco(i));
        if !r.expand(40.0 + 40.0 * z).intersects(cam.vista) {
            return;
        }
        let escribiendo = !exporta && matches!(&self.edicion, Some(Edicion::Texto { id, .. }) if *id == i.id);
        match &i.cosa {
            Cosa::Trazo { pts, tinta: Tinta::Marcador, color, grosor } => {
                let q: Vec<Pos2> = pts.iter().map(|q| v(*q).to_pos2()).collect();
                let c = tiza::de_marcador(sobre(*color, fondo), clara(fondo));
                tiza::marcador(p, &q, *grosor, cam.a(v(i.pos).to_pos2()).to_vec2(), z, c, exporta);
            }
            Cosa::Trazo { pts, tinta, color, grosor } => {
                let q: Vec<Pos2> = pts.iter().map(|q| cam.a((v(i.pos) + v(*q)).to_pos2())).collect();
                tiza::trazo(p, &q, *tinta, sobre(*color, fondo), grosor * z, z);
            }
            Cosa::Nota { color, .. } => {
                p.rect_filled(r.translate(vec2(0.0, 3.0 * z)).expand(1.0 * z), 5.0 * z, Color32::from_black_alpha(if clara(fondo) { 22 } else { 70 }));
                p.rect_filled(r, 3.0 * z, rgb(*color));
            }
            Cosa::Forma { forma, relleno, borde, grosor, .. } => {
                iconos::forma(p, *forma, r, relleno.map(rgb), Stroke::new((grosor * z).max(if *grosor > 0.0 { 0.7 } else { 0.0 }), sobre(*borde, fondo)));
            }
            Cosa::Conector { a, b, tipo, puntas, color, grosor, pasos } => {
                let v: Vec<Pos2> = self.trazado(a, b, *tipo, pasos).into_iter().map(|q| cam.a(q)).collect();
                pinta_conector(p, v, *puntas, sobre(*color, fondo), grosor * z);
            }
            Cosa::Mate(f) => {
                if !matches!(&self.edicion, Some(Edicion::Mate { id, .. }) if *id == i.id)
                    && let Some(d) = self.dibujos.get(&i.id)
                {
                    if f.vacia() {
                        if !exporta {
                            p.rect_filled(r.expand(2.0 * z), 0.0, sobre(AUTO, fondo).gamma_multiply(0.08));
                            visor::pinta(p, &d.b, r.min + vec2(0.0, d.b.asc * z), z);
                        }
                        return;
                    }
                    visor::pinta(p, &d.b, r.min + vec2(0.0, d.b.asc * z), z);
                    if exporta {
                        return;
                    }
                    // A medio rellenar no es un error: los huecos ya lo dicen.
                    let huecos = f.tex.replace(' ', "").contains("{}");
                    if huecos && d.error.is_some() {
                    } else if let Some(e) = &d.error {
                        p.circle_filled(r.left_center() - vec2(9.0, 0.0), 2.6, ERROR);
                        p.text(r.left_bottom() + vec2(0.0, 3.0 * z), Align2::LEFT_TOP, e, theme::regular((11.0 * z).max(7.0)), ERROR);
                    } else if let Some(a) = self.calc.salidas.get(&i.id).and_then(|s| s.aviso.as_ref()).filter(|_| f.resuelve() && self.sel.contains(&i.id)) {
                        p.text(r.left_bottom() + vec2(0.0, 6.0), Align2::LEFT_TOP, a, theme::regular(11.0), t.orange);
                    }
                }
            }
            Cosa::Imagen { datos } => {
                let tex = self.texturas.entry(i.id).or_insert_with(|| {
                    use base64::Engine as _;
                    let img = base64::engine::general_purpose::STANDARD
                        .decode(datos.as_bytes())
                        .ok()
                        .and_then(|b| image::load_from_memory(&b).ok())
                        .map(|m| if m.width().max(m.height()) > 4096 { m.thumbnail(4096, 4096) } else { m }.to_rgba8());
                    let img = img.map_or_else(|| egui::ColorImage::filled([2, 2], Color32::GRAY), |m| egui::ColorImage::from_rgba_unmultiplied([m.width() as usize, m.height() as usize], &m));
                    p.ctx().load_texture(format!("img{}", i.id), img, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
                });
                p.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            }
            Cosa::Pagina { doc, n, marcas } => {
                p.rect_filled(r.translate(vec2(0.0, 2.0)).expand(1.0), 0.0, Color32::from_black_alpha(40));
                p.rect_filled(r, 0.0, Color32::WHITE);
                if !exporta {
                    let ppp = p.ctx().pixels_per_point();
                    let lista = self.docs.get(doc).cloned();
                    if let Some(tex) = lista.and_then(|d| self.paginas.textura(p.ctx(), doc, &d, *n, i.tam[0], z * ppp)) {
                        p.image(tex, r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                    } else {
                        p.text(r.center(), Align2::CENTER_CENTER, format!("{}", n + 1), theme::regular(22.0 * z), Color32::from_gray(170));
                    }
                }
                if !exporta {
                    let t = self.docs.get(doc).cloned().and_then(|d| self.paginas.textura(p.ctx(), doc, &d, *n, i.tam[0], z * p.ctx().pixels_per_point()));
                    pinta_marcas(p, r, marcas, t);
                }
            }
            Cosa::Hoja { libro } => {
                p.rect_filled(r.translate(vec2(0.0, 2.5 * z)).expand(1.0 * z), 7.0 * z, Color32::from_black_alpha(if clara(fondo) { 20 } else { 70 }));
                let vacio = BTreeMap::new();
                hoja::miniatura(p, r, libro, self.calc.celdas.get(&i.id).unwrap_or(&vacio), self.ajustes.forma.dec, z, t);
            }
            Cosa::Grafica { fig } => {
                if fig.capas.iter().all(|c| c.a.trim().is_empty() && c.b.trim().is_empty()) {
                    p.rect(r, 6.0 * z, t.menu, Stroke::new(1.0, t.border), StrokeKind::Inside);
                    icono(p, Rect::from_center_size(r.center() - vec2(0.0, 14.0 * z), Vec2::splat(40.0 * z)), "grafica", t.text_dim);
                    p.text(r.center() + vec2(0.0, 24.0 * z), Align2::CENTER_CENTER, l("Elige el gráfico en el panel", "Choose the plot in the panel"), theme::regular(12.0 * z), t.text_dim);
                } else {
                    // Sin fondo propio, el gráfico se dibuja directamente sobre la pizarra.
                    let base = fig.fondo.map_or(fondo, rgb);
                    let g = self.dibuja_fig(i.id, fig, v(i.tam), base);
                    crate::grafica::pinta(p, r, &g);
                    if !exporta {
                        self.lee_curva(p, r, &g, t);
                    }
                }
            }
            Cosa::Nodo(n) => {
                let editando = !exporta && matches!(&self.edicion, Some(Edicion::Mate { id, .. }) if *id == i.id);
                // La caja se ensancha mientras se escribe en ella: el campo no se sale.
                let r = match self.campo.filter(|_| editando) {
                    Some(c) => Rect::from_min_max(r.min, r.max.max(c.max + Vec2::splat(8.0) * z * n.escala)),
                    None => r,
                };
                if let Some(d) = self.cajas.get(&i.id) {
                    let f = d.fig.map(|f| Rect::from_min_max(r.min + f.min.to_vec2() * z, r.min + f.max.to_vec2() * z));
                    if let (Some(q), true) = (f, n.viva.is_some()) {
                        let mal = d.error.clone().filter(|_| !exporta);
                        // Sin la caja, sus entradas sólo se enseñan al elegirla.
                        let caja = !n.suelta() || !n.viva.as_ref().is_some_and(|_| d.puertos.is_empty()) && !exporta && self.sel.contains(&i.id);
                        if caja {
                            nodos::pinta(p, r, d, n, self.calc.nodos.get(&i.id), z, t, editando);
                        }
                        let h = self.calc.nodos.get(&i.id).and_then(|r| r.hecho.clone());
                        let base = if n.suelta() && !caja { fondo } else { nodos::cuerpo(n, t) };
                        if self.pinta_viva(p, q, i.id, n, h.as_ref(), base, exporta).is_none() && !exporta {
                            self.pinta_vacia(p, q, i.id, base, l("Doble clic para dibujar", "Double-click to draw"));
                        }
                        if let Some(e) = mal.filter(|_| !caja) {
                            p.text(r.left_bottom() + vec2(2.0, 4.0) * z, Align2::LEFT_TOP, e, theme::regular((11.0 * z).max(6.0)), nodos::rojo(t));
                        }
                        return;
                    }
                    nodos::pinta(p, r, d, n, self.calc.nodos.get(&i.id), z, t, editando);
                    if let (Some(f), Some(fig)) = (d.fig, &n.fig) {
                        let q = Rect::from_min_max(r.min + f.min.to_vec2() * z, r.min + f.max.to_vec2() * z);
                        let g = self.dibuja_fig(i.id, fig, f.size(), nodos::cuerpo(n, t));
                        crate::grafica::pinta(p, q, &g);
                        if !exporta {
                            self.lee_curva(p, q, &g, t);
                        }
                    }
                }
            }
            Cosa::Marco { nombre, fondo: f } => {
                if let Some(c) = f {
                    p.rect_filled(r, 0.0, rgb(*c));
                }
                let mio = !exporta && self.sel.contains(&i.id);
                let c = sobre(AUTO, fondo);
                p.rect_stroke(r, 0.0, Stroke::new(1.0, c.gamma_multiply(if mio { 0.8 } else { 0.3 })), StrokeKind::Inside);
                let q = crate::marcos::rotulo(r);
                if r.width() > 26.0 {
                    p.with_clip_rect(q.intersect(p.clip_rect())).text(q.left_center() - vec2(0.0, 1.0), Align2::LEFT_CENTER, nombre, theme::medium(12.0), c.gamma_multiply(if mio { 0.95 } else { 0.6 }));
                }
            }
            Cosa::Documento { nombre, peso, .. } => crate::marcos::tarjeta(p, r, nombre, *peso, z, t, clara(fondo)),
            Cosa::Texto { texto, .. } if texto.texto.is_empty() && !exporta && !escribiendo => {
                let c = sobre(AUTO, fondo);
                let g = self.galera(p.ctx(), i, texto, l("Escribe aquí", "Type here"), r.size(), z, fondo);
                p.rect_filled(r, 0.0, c.gamma_multiply(0.08));
                p.galley_with_override_text_color(pos2(r.min.x + 3.0 * z + (r.width() - 6.0 * z) * texto.lado(), r.min.y + 2.0 * z), g, c.gamma_multiply(0.6));
            }
            Cosa::Texto { .. } => {}
        }
        if !escribiendo
            && let Cosa::Nota { texto, .. } | Cosa::Texto { texto, .. } | Cosa::Forma { texto, .. } = &i.cosa
            && !texto.texto.is_empty()
        {
            let q = hueco(i, r, z);
            let cita = self.citas_texto(texto);
            let texto = cita.as_ref().unwrap_or(texto);
            let g = self.galera(p.ctx(), i, texto, &texto.texto, q.size(), z, detras(i, fondo));
            let y = if matches!(i.cosa, Cosa::Texto { .. }) { q.min.y } else { q.center().y - g.size().y / 2.0 };
            let ancho = if matches!(i.cosa, Cosa::Texto { .. }) { r.width() - 6.0 * z } else { q.width() };
            p.galley(pos2(q.min.x + ancho * texto.lado(), y), g, Color32::BLACK);
        }
        // Número y descripción debajo; los de una fórmula van con ella.
        if let Some(f) = i.ficha.as_ref().filter(|_| !matches!(i.cosa, Cosa::Mate(_))) {
            let nota = Some(f.nota.trim()).filter(|s| f.ver && !s.is_empty());
            let s: Vec<&str> = self.citas.numeros.get(&i.id).map(String::as_str).into_iter().chain(nota).collect();
            if !s.is_empty() {
                p.text(r.center_bottom() + vec2(0.0, 7.0 * z), Align2::CENTER_TOP, s.join(".  "), theme::regular(13.0 * z), sobre(AUTO, fondo).gamma_multiply(0.75));
            }
        }
        if !exporta && i.fijo && self.sel.contains(&i.id) {
            icono(p, Rect::from_center_size(r.right_top() + vec2(10.0, -10.0), Vec2::splat(15.0)), "fijar", t.text);
        }
    }
    /// Texto compuesto para un objeto con aumento `z`; en notas y formas se encoge hasta caber.
    fn galera(&self, ctx: &egui::Context, i: &Item, r: &Rico, s: &str, hueco: Vec2, z: f32, fondo: Color32) -> Arc<egui::Galley> {
        let (k, ancho) = match &i.cosa {
            Cosa::Texto { ancho, .. } => (z, ancho.map_or(f32::INFINITY, |a| a * z)),
            _ => (crate::texto::cabe(ctx, r, hueco / z) * z, hueco.x),
        };
        let j = crate::texto::compone(ctx, r, s, k, ancho, fondo);
        ctx.fonts_mut(|f| f.layout_job(j))
    }
    /// Pinta los cables entre las cajas dadas.
    pub fn pinta_cables(&self, p: &Painter, cam: &Cam, fondo: Color32) {
        let c = sobre(AUTO, fondo).gamma_multiply(0.55);
        for i in self.items() {
            let Cosa::Nodo(n) = &i.cosa else { continue };
            // Un dibujo sin su caja no enseña de dónde vienen sus medidas hasta que se elige.
            if n.suelta() && !self.sel.contains(&i.id) {
                continue;
            }
            for k in &n.entradas {
                if let Some((a, b)) = self.cable(i, k) {
                    let viva = self.sel.contains(&i.id) || self.sel.contains(&k.de);
                    nodos::pinta_cable(p, cam.a(a), cam.a(b), cam.zoom, if viva { sobre(AUTO, fondo).gamma_multiply(0.9) } else { c }, viva);
                }
            }
        }
    }
    fn cable(&self, i: &Item, c: &nodos::Cable) -> Option<(Pos2, Pos2)> {
        let de = self.item(c.de)?;
        let a = nodos::salida(de.rect(), self.cajas.get(&c.de)?.salida?);
        let y = self.cajas.get(&i.id)?.puertos.iter().find(|p| p.0 == c.puerto)?.1;
        Some((a, nodos::entrada(i.rect(), y)))
    }
    fn pinta_seleccion(&self, p: &Painter, cam: &Cam, t: &Tokens, fondo: Color32) {
        let c1 = sobre(AUTO, fondo).gamma_multiply(0.75);
        for i in self.items().iter().filter(|i| self.sel.contains(&i.id)) {
            if let Cosa::Conector { a, b, .. } = &i.cosa {
                for e in [a, b] {
                    p.circle(cam.a(self.punto(e)), 5.0, t.menu, Stroke::new(1.6, c1));
                }
            } else if self.sel.len() > 1 {
                p.rect_stroke(cam.r(i.rect()).expand(2.0), 2.0, Stroke::new(1.0, c1.gamma_multiply(0.5)), StrokeKind::Outside);
            }
        }
        let Some(c) = self.caja_sel() else { return };
        let uno = if let [id] = self.sel.as_slice() { self.item(*id) } else { None };
        if matches!(self.edicion, Some(Edicion::Mate { .. })) {
            return;
        }
        if let Some(i) = uno.filter(|i| es_flecha(i)) {
            // Llenos, los puntos por los que pasa; huecos y pequeños, donde se le puede dar forma.
            if !i.fijo {
                for (q, k) in self.tiradores(i) {
                    let fijo = matches!(k, Tira::Vertice(_) | Tira::Mano(0.0 | 1.0));
                    p.circle(cam.a(q), if fijo { 5.0 } else { 4.0 }, if fijo { c1 } else { t.menu }, Stroke::new(1.3, c1));
                }
            }
            return;
        }
        let r = cam.r(c).expand(4.0);
        p.rect_stroke(r, 4.0, Stroke::new(1.0, c1), StrokeKind::Middle);
        if let Some(i) = uno.filter(|i| !i.fijo && self.edicion.is_none()) {
            if self.escalable(i) {
                for q in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
                    p.rect(Rect::from_center_size(q, Vec2::splat(8.0)), 2.0, t.menu, Stroke::new(1.2, c1), StrokeKind::Middle);
                }
            }
            if con_asas(i) && matches!(self.gesto, Gesto::Nada) {
                for (k, q) in lados(r).into_iter().enumerate() {
                    p.circle_filled(q + sentido(k as u8) * 15.0, 3.2, c1.gamma_multiply(0.6));
                }
            }
        }
    }
    fn escalable(&self, i: &Item) -> bool {
        !matches!(&i.cosa, Cosa::Conector { .. })
    }
    pub fn pinta(&mut self, ui: &Ui, t: &Tokens) {
        let p = ui.painter().with_clip_rect(self.vista);
        let cam = self.cam();
        let fondo = self.fondo(t.lienzo);
        crate::fondo::pinta(&p, &cam, self.vista, &self.capa().fondo, t.lienzo);
        let tapados = self.tapados();
        let v: Vec<Arc<Item>> = self.items().iter().filter(|i| !tapados.contains(&i.id)).cloned().collect();
        let relleno = v.iter().any(|i| matches!(i.cosa, Cosa::Marco { fondo: Some(_), .. }));
        // Los marcos, debajo de todo y los grandes antes que los que llevan dentro.
        let mut marcos: Vec<&Arc<Item>> = v.iter().filter(|i| matches!(i.cosa, Cosa::Marco { .. })).collect();
        marcos.sort_by(|a, b| b.rect().area().total_cmp(&a.rect().area()));
        for i in marcos {
            self.pinta_item(&p, &cam, i, t, fondo, false);
        }
        // Las páginas van siempre detrás de lo que se escribe encima.
        for i in v.iter().filter(|i| matches!(i.cosa, Cosa::Pagina { .. })) {
            self.pinta_item(&p, &cam, i, t, fondo, false);
        }
        self.pinta_cables(&p, &cam, fondo);
        for i in v.iter().filter(|i| !matches!(i.cosa, Cosa::Pagina { .. } | Cosa::Marco { .. })) {
            let f = if relleno { self.fondo_en(i, fondo) } else { fondo };
            self.pinta_item(&p, &cam, i, t, f, false);
        }
        let f = if let ([id], true) = (self.sel.as_slice(), relleno) { self.item(*id).map_or(fondo, |i| self.fondo_en(i, fondo)) } else { fondo };
        self.pinta_seleccion(&p, &cam, t, f);
        let guia = sobre(AUTO, fondo);
        for g in &self.guias {
            p.extend(Shape::dashed_line(&g.map(|q| cam.a(q)), Stroke::new(1.0, guia.gamma_multiply(0.5)), 4.0, 4.0));
        }
        if let Some(c) = self.cruz.filter(|_| self.edicion.is_none()) {
            let c = cam.a(c);
            let s = Stroke::new(1.3, guia.gamma_multiply(0.7));
            p.line_segment([c - vec2(6.0, 0.0), c + vec2(6.0, 0.0)], s);
            p.line_segment([c - vec2(0.0, 6.0), c + vec2(0.0, 6.0)], s);
        }
        let raya = Stroke::new(1.1, guia.gamma_multiply(0.8));
        match &self.gesto {
            Gesto::Marco(a) => {
                p.rect(cam.r(Rect::from_two_pos(*a, self.ultimo)), 2.0, guia.gamma_multiply(0.07), raya, StrokeKind::Middle);
            }
            Gesto::Lazo(v) => {
                let v: Vec<Pos2> = v.iter().map(|q| cam.a(*q)).collect();
                p.extend(Shape::dashed_line(&v, raya, 5.0, 4.0));
            }
            Gesto::Traza(v) | Gesto::TrazaRecta { pts: v, .. } => {
                if let Modo::Lapiz(k) = self.modo
                    && let Some((ti, c, w)) = self.ajustes.lapices.get(k).copied()
                {
                    if ti == Tinta::Marcador {
                        let c = tiza::de_marcador(sobre(c, fondo), clara(fondo));
                        tiza::marcador(&p, v, w, cam.a(Pos2::ZERO).to_vec2(), cam.zoom, c, false);
                    }
                    let v: Vec<Pos2> = v.iter().map(|q| cam.a(*q)).collect();
                    if ti != Tinta::Marcador {
                        tiza::trazo(&p, &v, ti, sobre(c, fondo), w * cam.zoom, cam.zoom);
                    }
                    if let (Gesto::TrazaRecta { pts, .. }, [a, .., b]) = (&self.gesto, v.as_slice())
                        && pts.len() > 1
                    {
                        let cm = pts[0].distance(pts[pts.len() - 1]) / CM;
                        etiqueta(&p, *a + (*b - *a) / 2.0 - vec2(0.0, 22.0), &format!("{} cm", crate::numero(f64::from((cm * 100.0).round() / 100.0))), t);
                    }
                }
            }
            Gesto::Subraya { id, de, a } if self.movido => {
                let (id, de, a) = (*id, *de, *a);
                let c = tiza::de_marcador(sobre(self.tinta_actual().1, fondo), true);
                for r in self.renglones_de(ui.ctx(), id, de, a) {
                    p.rect_filled(cam.r(r), 2.5 * cam.zoom, c);
                }
            }
            Gesto::Crea(a) if self.modo == Modo::Marco => {
                let r = Rect::from_two_pos(*a, self.ultimo);
                p.rect_stroke(cam.r(r), 0.0, raya, StrokeKind::Middle);
                etiqueta(&p, cam.r(r).center_bottom() + vec2(0.0, 16.0), &format!("{:.0} × {:.0}", r.width(), r.height()), t);
            }
            Gesto::Crea(a) => {
                if let Modo::Forma(f) = self.modo {
                    let r = Rect::from_two_pos(*a, self.ultimo);
                    iconos::forma(&p, f, cam.r(r), None, raya);
                    let n = |x: f32| crate::numero(f64::from((x / CM * 100.0).round() / 100.0));
                    etiqueta(&p, cam.r(r).center_bottom() + vec2(0.0, 16.0), &format!("{} × {} cm", n(r.width()), n(r.height())), t);
                }
            }
            Gesto::Une(a) => {
                let b = self.enganche(self.ultimo).filter(|b| b.id != a.id).unwrap_or(Extremo { id: None, lado: 0, p: a2(self.ultimo) });
                let v = self.trazado(a, &b, self.tipo_conector, &[]).into_iter().map(|q| cam.a(q)).collect();
                pinta_conector(&p, v, [false, true], guia, 1.8 * cam.zoom);
            }
            Gesto::Cable { de } => {
                if let (Some(i), Some(y)) = (self.item(*de), self.cajas.get(de).and_then(|d| d.salida)) {
                    nodos::pinta_cable(&p, cam.a(nodos::salida(i.rect(), y)), cam.a(self.ultimo), cam.zoom, guia, true);
                }
                if let Some((id, k)) = self.entrada_en(self.ultimo)
                    && let (Some(i), Some(q)) = (self.item(id), self.cajas.get(&id).and_then(|d| d.puertos.get(k)))
                {
                    p.circle_stroke(cam.a(nodos::entrada(i.rect(), q.1)), 9.0, Stroke::new(1.6, guia));
                }
            }
            _ => {}
        }
        // Puntos de enganche mientras se tira un conector.
        if matches!(self.modo, Modo::Conecta) || matches!(self.gesto, Gesto::Une(_) | Gesto::Punta { .. }) {
            let m = if matches!(self.gesto, Gesto::Nada) { ui.input(|i| i.pointer.hover_pos()).map(|q| cam.de(q)) } else { Some(self.ultimo) };
            if let Some(e) = m.and_then(|m| self.enganche(m))
                && let Some(i) = e.id.and_then(|i| self.item(i))
            {
                for (k, q) in lados(cam.r(i.rect())).into_iter().enumerate() {
                    p.circle(q, if k == usize::from(e.lado) { 5.5 } else { 3.5 }, if k == usize::from(e.lado) { guia } else { t.menu }, raya);
                }
            }
        }
        let lapiz = self.tinta_actual();
        if let Some(c) = &self.compas {
            if let Some((d, g)) = c.arco.filter(|a| a.1.abs() > 1e-3) {
                let v: Vec<Pos2> = c.puntos(d, g, cam.zoom).iter().map(|q| cam.a(*q)).collect();
                if lapiz.0 == Tinta::Marcador {
                    let v = c.puntos(d, g, cam.zoom);
                    tiza::marcador(&p, &v, lapiz.2, cam.a(Pos2::ZERO).to_vec2(), cam.zoom, tiza::de_marcador(sobre(lapiz.1, fondo), clara(fondo)), false);
                } else {
                    tiza::trazo(&p, &v, lapiz.0, sobre(lapiz.1, fondo), lapiz.2 * cam.zoom, cam.zoom);
                }
            }
            c.pinta(&p, &cam, t, sobre(lapiz.1, fondo));
        }
        if let Some(r) = &self.regla {
            r.pinta(&p, &cam, t);
        }
        // Láser: se apaga solo.
        let ahora = ui.input(|i| i.time);
        self.laser.retain(|q| ahora - q.1 < 1.1);
        for w in self.laser.windows(2) {
            if w[1].1 - w[0].1 > 0.2 {
                continue;
            }
            let k = (1.0 - (ahora - w[1].1) as f32 / 1.1).clamp(0.0, 1.0);
            let s = [cam.a(w[0].0), cam.a(w[1].0)];
            p.line_segment(s, Stroke::new(9.0 * k, Color32::from_rgb(230, 80, 66).gamma_multiply(0.25 * k)));
            p.line_segment(s, Stroke::new(3.5 * k, Color32::from_rgb(230, 80, 66).gamma_multiply(k)));
        }
        if !self.laser.is_empty() {
            ui.ctx().request_repaint();
        }
        if self.modo == Modo::Goma
            && let Some(q) = ui.input(|i| i.pointer.hover_pos()).filter(|q| self.libre_en(ui.ctx(), *q))
        {
            p.circle(q, self.ajustes.goma, guia.gamma_multiply(0.08), Stroke::new(1.1, guia.gamma_multiply(0.7)));
        }
        if self.items().is_empty() && self.edicion.is_none() && matches!(self.gesto, Gesto::Nada) && self.cruz.is_none() && self.modo == Modo::Elige {
            let c = self.libre.center() - vec2(0.0, 30.0);
            let (dice, sigue) = if crate::sistema::tactil() {
                (l("Toca dos veces donde quieras y escribe", "Double-tap anywhere and type"), l("Las fórmulas van en LaTeX. Si acaban en =, se calculan.", "Formulas are LaTeX. If they end in =, they are calculated."))
            } else {
                (
                    l("Haz clic donde quieras y escribe", "Click anywhere and type"),
                    l("Las fórmulas van en LaTeX. Si acaban en =, se calculan. Para un texto, empieza con comillas.", "Formulas are LaTeX. If they end in =, they are calculated. For plain text, start with a quote."),
                )
            };
            p.text(c, Align2::CENTER_CENTER, dice, theme::medium(16.0), guia.gamma_multiply(0.6));
            let mut j = egui::text::LayoutJob::simple(sigue.into(), theme::regular(12.5), guia.gamma_multiply(0.42), self.libre.width() - 48.0);
            j.halign = egui::Align::Center;
            let g = p.layout_job(j);
            p.galley(c + vec2(0.0, 18.0), g, guia);
        }
    }
    /// El lápiz con el que se dibuja ahora mismo (también con la regla y el compás).
    pub fn tinta_actual(&self) -> (crate::modelo::Tinta, crate::modelo::Rgb3, f32) {
        let k = if let Modo::Lapiz(k) = self.modo { k } else { 0 };
        self.ajustes.lapices.get(k).copied().unwrap_or((crate::modelo::Tinta::Pluma, AUTO, 2.4))
    }

    // ------------------------------------------------------------ ratón
    /// El puntero está sobre la pizarra y no sobre una barra.
    fn libre_en(&self, ctx: &egui::Context, q: Pos2) -> bool {
        self.vista.contains(q) && ctx.layer_id_at(q).is_none_or(|l| l.order == egui::Order::Background)
    }
    fn raton(&mut self, ui: &Ui, resp: &egui::Response) {
        let ctx = ui.ctx();
        let (hover, pos, abajo, pulsa, suelta, medio, espacio, md) = ctx.input(|i| {
            (i.pointer.hover_pos(), i.pointer.latest_pos().or(i.pointer.interact_pos()), i.pointer.primary_down(), i.pointer.primary_pressed(), i.pointer.primary_released(), i.pointer.middle_down(), i.key_down(Key::Space), i.modifiers)
        });
        let encima = resp.contains_pointer();
        let escribe = self.edicion.is_some();
        // Con dos dedos se mueve y se acerca la vista, sea cual sea la herramienta.
        if let Some(t) = ctx.multi_touch() {
            if self.vista.contains(t.center_pos) {
                self.gesto = Gesto::Nada;
                self.guias.clear();
                self.suelta_vista();
                let zoom = self.capa().zoom;
                self.capa_mut().origen -= t.translation_delta / zoom;
                self.acerca(t.zoom_delta, t.center_pos);
                ctx.request_repaint();
            }
            return;
        }
        if encima && let Some(q) = hover {
            let (z, s) = ctx.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
            if (z - 1.0).abs() > 1e-4 || s != Vec2::ZERO {
                self.suelta_vista();
            }
            if (z - 1.0).abs() > 1e-4 {
                self.acerca(z, q);
            } else if s != Vec2::ZERO {
                // La rueda acerca y aleja; con Mayús o de lado, desplaza.
                if s.x.abs() > 0.0 || md.shift {
                    let zoom = self.capa().zoom;
                    self.capa_mut().origen -= vec2(if s.x == 0.0 { s.y } else { s.x }, if s.x == 0.0 { 0.0 } else { s.y }) / zoom;
                } else {
                    self.acerca((s.y * 0.0022).exp(), q);
                }
            }
        }
        let Some(q) = pos else { return };
        let cam = self.cam();
        let m = cam.de(q);
        if medio && encima || matches!(self.gesto, Gesto::Pan) {
            let d = ctx.input(|i| i.pointer.delta());
            if d != Vec2::ZERO {
                self.suelta_vista();
            }
            self.capa_mut().origen -= d / cam.zoom;
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        // El marco, el asa y el menú del campo abierto son del campo, no de la pizarra.
        let en_campo = self.campo.is_some_and(|r| r.contains(q));
        // Dos clics: editar.
        if !en_campo && resp.double_clicked() && matches!(self.modo, Modo::Elige) {
            self.gesto = Gesto::Nada;
            match self.bajo(m) {
                Some(id) => {
                    self.edita(id);
                    self.apunta = Some(q);
                }
                // En un hueco, una fórmula: con pantalla táctil es lo que saca el teclado.
                None => {
                    self.nueva_mate(m, "");
                }
            }
            return;
        }
        if pulsa && encima && !en_campo {
            self.inicio = m;
            self.ultimo = m;
            self.movido = false;
            self.guias.clear();
            let con = crate::sistema::puntero();
            if con == crate::sistema::Puntero::Lapiz {
                self.ajustes.con_lapiz = true;
            }
            let palma = con == crate::sistema::Puntero::Dedo && self.ajustes.con_lapiz && !self.ajustes.dedo && matches!(self.modo, Modo::Lapiz(_) | Modo::Goma | Modo::Laser);
            if espacio && !escribe || self.modo == Modo::Mano || palma {
                self.gesto = Gesto::Pan;
            } else {
                self.pulsa(m, q, md);
            }
            if self.edicion.is_none() {
                ctx.memory_mut(|x| x.request_focus(resp.id));
            }
        } else if abajo && !matches!(self.gesto, Gesto::Nada) {
            if m.distance(self.inicio) * cam.zoom > 3.0 {
                self.movido = true;
            }
            self.arrastra(ctx, m, md);
        }
        if suelta && !matches!(self.gesto, Gesto::Nada) {
            self.suelta(m, md);
            ctx.request_repaint();
        }
        if !abajo {
            self.gesto = Gesto::Nada;
            self.guias.clear();
        }
        self.ultimo = m;
        if encima && !abajo {
            use egui::CursorIcon as I;
            let en_texto = matches!(self.modo, Modo::Lapiz(_)) && self.letra_en(m).is_some();
            let i = match self.modo {
                _ if self.compas.as_ref().is_some_and(|c| c.parte(&cam, q).is_some()) => I::Grab,
                Modo::Mano => I::Grab,
                Modo::Lapiz(_) if en_texto => I::Text,
                Modo::Lapiz(_) | Modo::Laser | Modo::Forma(_) | Modo::Conecta | Modo::Lazo | Modo::Marco => I::Crosshair,
                Modo::Goma => I::None,
                Modo::Texto | Modo::Mate => I::Text,
                Modo::Elige => match self.asa(q) {
                    Some(0 | 2) => I::ResizeNwSe,
                    Some(1 | 3) => I::ResizeNeSw,
                    Some(_) => I::Crosshair,
                    None if self.salida_en(m).is_some() || self.entrada_en(m).is_some() => I::Crosshair,
                    None if self.tirador_en(q).is_some() => I::Grab,
                    None if self.bajo(m).is_some() => I::Move,
                    None => I::Default,
                },
                _ => I::Copy,
            };
            ctx.set_cursor_icon(if espacio && !escribe { I::Grab } else { i });
        }
    }
    /// Caja cuya salida está en `m`.
    fn salida_en(&self, m: Pos2) -> Option<u64> {
        let tol = 9.0 / self.capa().zoom.min(1.6);
        self.items().iter().rev().find(|i| self.cajas.get(&i.id).and_then(|d| d.salida).is_some_and(|y| nodos::salida(i.rect(), y).distance(m) < tol)).map(|i| i.id)
    }
    /// Entrada de una caja en `m`: la más cercana, o la primera libre si se suelta sobre el cuerpo.
    fn entrada_en(&self, m: Pos2) -> Option<(u64, usize)> {
        let tol = 11.0 / self.capa().zoom.min(1.6);
        for i in self.items().iter().rev() {
            let Some(d) = self.cajas.get(&i.id) else { continue };
            let k = d.puertos.iter().enumerate().map(|(k, p)| (k, nodos::entrada(i.rect(), p.1).distance(m))).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, x)) = k
                && x < tol
            {
                return Some((i.id, k));
            }
            if matches!(self.gesto, Gesto::Cable { .. }) && i.rect().contains(m) {
                return d.puertos.iter().position(|p| p.2 != 2).or(k.map(|k| k.0)).map(|k| (i.id, k));
            }
        }
        None
    }
    /// Asa de la selección bajo el puntero: 0–3 esquinas, 4–7 salidas de conector, 8–9 puntas.
    fn asa(&self, q: Pos2) -> Option<u8> {
        let [id] = self.sel.as_slice() else { return None };
        let i = self.item(*id).filter(|i| !i.fijo)?;
        let cam = self.cam();
        if let Cosa::Conector { a, b, .. } = &i.cosa {
            return [a, b].iter().position(|e| cam.a(self.punto(e)).distance(q) < 9.0).map(|k| 8 + k as u8);
        }
        if self.edicion.is_some() {
            return None;
        }
        if es_flecha(i) {
            return None;
        }
        let r = cam.r(i.rect()).expand(4.0);
        if self.escalable(i)
            && let Some(k) = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].iter().position(|e| e.distance(q) < 9.0)
        {
            return Some(k as u8);
        }
        if !con_asas(i) {
            return None;
        }
        lados(r).iter().enumerate().position(|(k, e)| (*e + sentido(k as u8) * 15.0).distance(q) < 9.0).map(|k| 4 + k as u8)
    }
    /// Punto de la flecha elegida que hay bajo el ratón.
    fn tirador_en(&self, q: Pos2) -> Option<(u64, Tira)> {
        let [id] = self.sel.as_slice() else { return None };
        let i = self.item(*id).filter(|i| !i.fijo && es_flecha(i))?;
        let cam = self.cam();
        self.tiradores(i).into_iter().map(|(p, k)| (cam.a(p).distance(q), k)).filter(|x| x.0 < 9.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (*id, x.1))
    }
    fn pulsa(&mut self, m: Pos2, q: Pos2, md: egui::Modifiers) {
        let cam = self.cam();
        if let Some(c) = &mut self.compas
            && let Some(p) = c.parte(&cam, q)
        {
            if p == Parte::Mina {
                c.arco = Some((c.a, 0.0));
            }
            self.gesto = Gesto::Compas(p);
            return;
        }
        let lapiz = matches!(self.modo, Modo::Lapiz(_));
        if let Some(r) = &self.regla {
            // Con el lápiz, cerca del borde se dibuja la recta; por dentro se mueve o se gira.
            if lapiz && let Some((o, d)) = r.borde(&cam, q) {
                self.cierra_edicion();
                self.gesto = Gesto::TrazaRecta { o, d, pts: vec![o + d * (m - o).dot(d)] };
                return;
            }
            if r.dentro(&cam, q) {
                self.gesto = Gesto::Regla { gira: r.gira(&cam, q) };
                return;
            }
        }
        // Dentro del texto que se escribe, el clic es del propio texto.
        if let Some(Edicion::Texto { id, .. }) = &self.edicion
            && self.item(*id).is_some_and(|i| i.rect().expand(6.0 / cam.zoom).contains(m))
        {
            return;
        }
        let habia = self.edicion.is_some();
        self.cierra_edicion();
        match self.modo {
            Modo::Elige => {
                self.pulsa_elige(m, q, md);
                if habia && matches!(self.gesto, Gesto::Marco(_)) {
                    self.cruz = None;
                }
            }
            Modo::Lapiz(_) => self.gesto = self.letra_en(m).map_or(Gesto::Traza(vec![m]), |(id, k)| Gesto::Subraya { id, de: k, a: k }),
            Modo::Laser => self.gesto = Gesto::Traza(vec![]),
            Modo::Goma => {
                self.recuerda();
                self.gesto = Gesto::Traza(vec![]);
                self.borra_en(m);
            }
            Modo::Lazo => self.gesto = Gesto::Lazo(vec![m]),
            Modo::Forma(_) | Modo::Marco => self.gesto = Gesto::Crea(m),
            Modo::Conecta => self.gesto = Gesto::Une(self.enganche(m).unwrap_or(Extremo { id: None, lado: 0, p: a2(m) })),
            Modo::Nota => {
                let mut texto = Rico::de("", Letra { cuerpo: 20.0, color: AUTO, resalte: None, ..self.ajustes.letra.clone() });
                texto.alinea = 1;
                let color = self.color_nota;
                let id = self.agrega(Rect::from_center_size(m, Vec2::splat(170.0)), Cosa::Nota { texto, color });
                self.modo = Modo::Elige;
                self.edita(id);
            }
            Modo::Texto => {
                self.nuevo_texto(m);
                self.modo = Modo::Elige;
            }
            Modo::Mate => {
                self.nueva_mate(m, "");
                self.modo = Modo::Elige;
            }
            Modo::Nodo(c) => {
                self.modo = Modo::Elige;
                if c == nodos::Clase::Dibujo {
                    let id = self.nueva_parametrica(crate::parametrica::Viva::de(crate::parametrica::VACIA), Some(m - vec2(10.0, 12.0)));
                    self.abre_taller(id);
                    return;
                }
                let id = self.nuevo_nodo(m - vec2(10.0, 12.0), c);
                self.edita(id);
                self.panel.foco = c == nodos::Clase::Grafica;
            }
            Modo::Mano => {}
        }
    }
    fn pulsa_elige(&mut self, m: Pos2, q: Pos2, md: egui::Modifiers) {
        // Cajas: salidas, entradas y controles antes que mover.
        if let Some(de) = self.salida_en(m) {
            self.gesto = Gesto::Cable { de };
            return;
        }
        if let Some((id, k)) = self.entrada_en(m)
            && let Some(p) = self.cajas.get(&id).and_then(|d| d.puertos.get(k)).map(|p| p.0.clone())
        {
            // Tirar de una entrada ya conectada suelta el cable.
            let de = if let Some(Cosa::Nodo(n)) = self.item(id).map(|i| &i.cosa) { n.entradas.iter().find(|c| c.puerto == p).map(|c| c.de) } else { None };
            if let Some(de) = de {
                self.recuerda();
                if let Some(Cosa::Nodo(n)) = self.muta(id).map(|i| &mut i.cosa) {
                    n.entradas.retain(|c| c.puerto != p);
                }
                self.gesto = Gesto::Cable { de };
                return;
            }
        }
        if let (Some(k), Some(id)) = (self.asa(q), self.sel.first().copied()) {
            self.base = self.item(id).cloned().into_iter().collect();
            self.gesto = match k {
                0..=3 => Gesto::Tamano { id, esquina: k, antes: self.item(id).map_or(Rect::ZERO, Item::rect) },
                4..=7 => Gesto::Une(Extremo { id: Some(id), lado: k - 4, p: a2(m) }),
                _ => Gesto::Punta { id, fin: k == 9 },
            };
            return;
        }
        if let Some((id, tira)) = self.tirador_en(q) {
            self.base = self.item(id).cloned().into_iter().collect();
            self.gesto = Gesto::Dobla { id, tira };
            return;
        }
        let Some(id) = self.bajo(m) else {
            if !md.shift {
                self.sel.clear();
            }
            self.gesto = Gesto::Marco(m);
            return;
        };
        self.cruz = None;
        self.repetido = self.sel == [id];
        if let Some(d) = self.cajas.get(&id)
            && let Some(o) = self.item(id).map(|i| i.rect().min)
        {
            let w = (m - o).to_pos2();
            if d.pista.is_some_and(|r| r.expand2(vec2(8.0, 6.0)).contains(w)) {
                self.recuerda();
                self.sel = vec![id];
                self.gesto = Gesto::Pista { id };
                self.mueve_pista(id, m);
                return;
            }
            if let Some(k) = d.opciones.iter().position(|r| r.contains(w)) {
                self.recuerda();
                self.sel = vec![id];
                if let Some(Cosa::Nodo(n)) = self.muta(id).map(|i| &mut i.cosa) {
                    n.elegida = k;
                }
                return;
            }
        }
        // Un gráfico ya elegido se gira o se desplaza por dentro arrastrando con Alt.
        if md.alt
            && self.sel.contains(&id)
            && let Some(Cosa::Grafica { fig }) = self.item(id).map(|i| &i.cosa)
        {
            let tres = fig.tridi();
            self.recuerda();
            if !tres && let Some(i) = self.item(id).cloned() {
                self.fija_ejes(&i);
            }
            self.gesto = if tres { Gesto::Gira3 { id } } else { Gesto::Ejes { id } };
            return;
        }
        if md.shift {
            if let Some(k) = self.sel.iter().position(|s| *s == id) {
                self.sel.remove(k);
            } else {
                self.sel.push(id);
            }
        } else if !self.sel.contains(&id) {
            self.sel = vec![id];
        }
        // Un conector enganchado no se puede llevar a otro sitio: arrastrarlo lo dobla.
        if self.sel == [id]
            && let Some(i) = self.item(id).filter(|i| !i.fijo && matches!(&i.cosa, Cosa::Conector { a, b, .. } if a.id.is_some() || b.id.is_some()))
            && let Some(tira) = self.tira_en(i, m)
        {
            self.base = vec![i.clone()];
            self.gesto = Gesto::Dobla { id, tira };
            return;
        }
        // Con un marco va todo lo que tiene dentro, también lo que está fijo.
        let sueltos: Vec<u64> = self.sel.iter().copied().filter(|s| self.item(*s).is_some_and(|i| !i.fijo)).collect();
        let van = self.con_contenido(&sueltos);
        self.base = self.items().iter().filter(|i| van.contains(&i.id)).map(|i| (**i).clone()).collect();
        self.gesto = if self.base.is_empty() { Gesto::Marco(m) } else { Gesto::Mueve };
    }
    fn lee_curva(&self, p: &Painter, r: Rect, g: &strix_plot::PlotRendered, t: &Tokens) {
        if matches!(self.gesto, Gesto::Nada)
            && let Some(q) = p.ctx().input(|i| i.pointer.hover_pos()).filter(|q| r.contains(*q) && self.libre_en(p.ctx(), *q))
        {
            crate::grafica::rastro(p, r, g, q, t);
        }
    }
    /// Pasa los ejes automáticos de un gráfico a los límites que se están viendo.
    pub fn fija_ejes(&mut self, i: &Item) {
        let Cosa::Grafica { fig } = &i.cosa else { return };
        let g = self.dibuja_fig(i.id, fig, v(i.tam), Color32::BLACK);
        let [a, b, c, d] = g.range;
        if b > a && d > c && let Some(Cosa::Grafica { fig }) = self.muta(i.id).map(|i| &mut i.cosa) {
            (fig.x, fig.y) = ([a, b], [c, d]);
            (fig.auto_x, fig.auto_y) = (false, false);
        }
    }
    fn mueve_pista(&mut self, id: u64, m: Pos2) {
        let Some(r) = self.cajas.get(&id).and_then(|d| d.pista) else { return };
        let Some(i) = self.muta(id) else { return };
        let k = f64::from((m.x - i.pos[0] - r.min.x) / r.width()).clamp(0.0, 1.0);
        if let Cosa::Nodo(n) = &mut i.cosa {
            n.desliza(n.en(k));
        }
    }
    // ------------------------------------------------------------ subrayar texto
    /// Galera de un texto de la pizarra a tamaño natural y dónde empieza.
    fn galera_de(&self, ctx: &egui::Context, i: &Item) -> Option<(Arc<egui::Galley>, Pos2)> {
        let texto = self.rico(i.id).filter(|t| !t.texto.is_empty())?;
        let q = hueco(i, i.rect(), 1.0);
        let g = self.galera(ctx, i, texto, &texto.texto, q.size(), 1.0, Color32::BLACK);
        let suelto = matches!(i.cosa, Cosa::Texto { .. });
        let y = if suelto { q.min.y } else { q.center().y - g.size().y / 2.0 };
        let ancho = if suelto { i.tam[0] - 6.0 } else { q.width() };
        // La galera se coloca por su lado de alineación; aquí interesa la esquina.
        Some((g, pos2(q.min.x + ancho * texto.lado(), y)))
    }
    /// Texto bajo el marcador, si subraya texto y lo hay.
    fn letra_en(&mut self, m: Pos2) -> Option<(u64, usize)> {
        if self.ajustes.subraya != 0 || self.tinta_actual().0 != Tinta::Marcador {
            return None;
        }
        let i = self.items().iter().rev().find(|i| matches!(i.cosa, Cosa::Pagina { .. } | Cosa::Texto { .. } | Cosa::Nota { .. } | Cosa::Forma { .. }) && i.rect().contains(m))?.clone();
        if let Cosa::Pagina { doc, n, .. } = &i.cosa {
            let d = self.docs.get(doc)?.clone();
            let v = self.paginas.letras(doc, &d, *n);
            let q = ((m - i.rect().min) / i.rect().size()).to_pos2();
            return v.iter().position(|l| l.r.expand2(l.r.size() * vec2(0.45, 0.12)).contains(q)).map(|k| (i.id, k));
        }
        // Encima de un texto de la pizarra siempre se subraya.
        self.rico(i.id).filter(|t| !t.texto.is_empty()).map(|_| (i.id, usize::MAX))
    }
    fn letra_cerca(&mut self, ctx: &egui::Context, id: u64, m: Pos2) -> Option<usize> {
        let i = self.item(id)?.clone();
        if let Cosa::Pagina { doc, n, .. } = &i.cosa {
            let d = self.docs.get(doc)?.clone();
            let v = self.paginas.letras(doc, &d, *n);
            let e = i.rect().size();
            let q = (m - i.rect().min) / e;
            // El renglón más cercano pesa más que la letra más cercana.
            let lejos = |l: &crate::pdf::LetraPdf| {
                let d = vec2((l.r.min.x - q.x).max(q.x - l.r.max.x).max(0.0), (l.r.min.y - q.y).max(q.y - l.r.max.y).max(0.0)) * e;
                d.x + d.y * 6.0
            };
            return v.iter().enumerate().min_by(|a, b| lejos(a.1).total_cmp(&lejos(b.1))).map(|x| x.0);
        }
        let (g, o) = self.galera_de(ctx, &i)?;
        let q = m - o;
        Some(g.cursor_from_pos(vec2(q.x, q.y.clamp(1.0, (g.size().y - 1.0).max(1.0)))).index.0)
    }
    /// Rectángulos, en la pizarra, de las letras de `a` a `b` de un objeto.
    pub fn renglones_de(&mut self, ctx: &egui::Context, id: u64, a: usize, b: usize) -> Vec<Rect> {
        let Some(i) = self.item(id).cloned() else { return vec![] };
        if let Cosa::Pagina { doc, n, .. } = &i.cosa {
            let Some(d) = self.docs.get(doc).cloned() else { return vec![] };
            let (o, e) = (i.rect().min, i.rect().size());
            return crate::pdf::renglones(&self.paginas.letras(doc, &d, *n), a, b).into_iter().map(|r| Rect::from_min_max(o + r.min.to_vec2() * e, o + r.max.to_vec2() * e)).collect();
        }
        let Some((g, o)) = self.galera_de(ctx, &i) else { return vec![] };
        let (a, b) = (a.min(b), a.max(b));
        let mut n = 0;
        let mut v = vec![];
        for f in &g.rows {
            let largo = f.row.glyphs.len();
            let (x, y) = (a.clamp(n, n + largo) - n, b.clamp(n, n + largo) - n);
            if y > x {
                let s = &f.row.glyphs[x..y];
                let (p, q) = (&s[0], &s[s.len() - 1]);
                v.push(Rect::from_min_max(pos2(p.pos.x, 0.0), pos2(q.pos.x + q.advance_width, f.row.size.y)).translate(o.to_vec2() + f.pos.to_vec2()));
            }
            n += largo + usize::from(f.ends_with_newline);
        }
        v
    }
    /// Subraya con el color del marcador; si ya lo estaba con ese color, lo quita.
    fn subraya(&mut self, id: u64, a: usize, b: usize) {
        let c = self.tinta_actual().1;
        let Some(i) = self.item(id).cloned() else { return };
        self.recuerda();
        if let Cosa::Pagina { doc, n, .. } = &i.cosa {
            let Some(d) = self.docs.get(doc).cloned() else { return };
            let v = crate::pdf::renglones(&self.paginas.letras(doc, &d, *n), a, b);
            if let Some(Cosa::Pagina { marcas, .. }) = self.muta(id).map(|i| &mut i.cosa) {
                for r in v {
                    let n = Rect::from_min_max(pos2(r.min.x, r.min.y), pos2(r.max.x, r.max.y));
                    let de = |m: &[f32; 4]| Rect::from_min_max(pos2(m[0], m[1]), pos2(m[2], m[3]));
                    let mismo = |m: &([f32; 4], crate::modelo::Rgb3)| de(&m.0).intersects(n) && (de(&m.0).center().y - n.center().y).abs() < n.height() * 0.4;
                    if marcas.iter().any(|m| m.1 == c && de(&m.0).expand(1e-4).contains_rect(n)) {
                        marcas.retain(|m| !mismo(m));
                        continue;
                    }
                    // En el mismo renglón no se pasa dos veces: se junta con lo que hubiera.
                    let u = marcas.iter().filter(|m| m.1 == c && mismo(m)).fold(n, |u, m| u.union(de(&m.0)));
                    marcas.retain(|m| !mismo(m));
                    marcas.push(([u.min.x, u.min.y, u.max.x, u.max.y], c));
                }
            }
        } else if let Some(t) = self.rico_mut(id) {
            let (a, b) = (a.min(b), a.max(b));
            let ya = (a..b).all(|k| t.letra(k).resalte == Some(c));
            t.aplica(a, b, &|l| l.resalte = (!ya).then_some(c));
        }
    }
    fn borra_en(&mut self, m: Pos2) {
        let z = self.capa().zoom;
        // El subrayado de un PDF se quita al pasar la goma, sin tocar la página.
        let con: Vec<u64> = self.items().iter().filter(|i| matches!(&i.cosa, Cosa::Pagina { marcas, .. } if !marcas.is_empty()) && i.rect().contains(m)).map(|i| i.id).collect();
        for id in con {
            let Some(o) = self.item(id).map(Item::rect) else { continue };
            let q = (m - o.min) / o.size();
            let toca = |m: &([f32; 4], crate::modelo::Rgb3)| (m.0[0]..=m.0[2]).contains(&q.x) && (m.0[1]..=m.0[3]).contains(&q.y);
            if matches!(self.item(id).map(|i| &i.cosa), Some(Cosa::Pagina { marcas, .. }) if marcas.iter().any(toca))
                && let Some(Cosa::Pagina { marcas, .. }) = self.muta(id).map(|i| &mut i.cosa)
            {
                marcas.retain(|m| !toca(m));
            }
        }
        let (a, r) = (self.ultimo, self.ajustes.goma / z);
        let n = ((m.distance(a) / (r * 0.5)).ceil() as usize).clamp(1, 400);
        let q: Vec<Pos2> = (0..=n).map(|k| a + (m - a) * (k as f32 / n as f32)).collect();
        let tocados: Vec<Arc<Item>> = self.items().iter().filter(|i| !i.fijo && matches!(i.cosa, Cosa::Trazo { .. }) && q.iter().any(|p| self.toca(i, *p, r))).cloned().collect();
        for i in tocados {
            let Cosa::Trazo { pts, tinta, color, grosor } = &i.cosa else { continue };
            let Some(k) = self.items().iter().position(|x| x.id == i.id) else { continue };
            let mut trozos = vec![];
            if !self.ajustes.goma_entera {
                let v0: Vec<Pos2> = pts.iter().map(|p| (v(i.pos) + v(*p)).to_pos2()).collect();
                let suave = if v0.len() > 2 { tiza::suave(&v0) } else { v0 };
                match recorta(&suave, &q, r + grosor * 0.3) {
                    Some(t) => trozos = t,
                    None if suave.len() > 1 => continue,
                    None => {}
                }
            }
            self.capa_mut().items.remove(k);
            self.sel.retain(|s| *s != i.id);
            for (j, t) in trozos.into_iter().enumerate() {
                let Some(r) = t.iter().map(|q| Rect::from_min_max(*q, *q)).reduce(Rect::union) else { continue };
                let id = self.nuevo_id();
                let pts = t.iter().map(|q| a2((*q - r.min).to_pos2())).collect();
                let n = Item { id, pos: a2(r.min), tam: [r.width(), r.height()], fijo: false, ficha: None, cosa: Cosa::Trazo { pts, tinta: *tinta, color: *color, grosor: *grosor } };
                self.capa_mut().items.insert(k + j, Arc::new(n));
            }
        }
    }
    fn arrastra(&mut self, ctx: &egui::Context, m: Pos2, md: egui::Modifiers) {
        let d = m - self.inicio;
        let zoom = self.capa().zoom;
        match std::mem::take(&mut self.gesto) {
            Gesto::Mueve => {
                if self.movido && !self.base.is_empty() {
                    if self.item(self.base[0].id).is_some_and(|i| *i == self.base[0]) {
                        self.recuerda();
                        if md.alt && self.guias.is_empty() {
                            // Alt deja una copia en el sitio.
                            let (b, s) = (self.base.clone(), self.sel.clone());
                            self.duplica(b, Vec2::ZERO);
                            self.sel = s;
                        }
                    }
                    let d = self.encaje(d, md.command);
                    for b in self.base.clone() {
                        if let Some(i) = self.muta(b.id) {
                            i.pos = [b.pos[0] + d.x, b.pos[1] + d.y];
                            if let (Cosa::Conector { a, b: z, .. }, Cosa::Conector { a: a0, b: z0, .. }) = (&mut i.cosa, &b.cosa) {
                                a.p = [a0.p[0] + d.x, a0.p[1] + d.y];
                                z.p = [z0.p[0] + d.x, z0.p[1] + d.y];
                            }
                        }
                    }
                }
                self.gesto = Gesto::Mueve;
            }
            Gesto::Tamano { id, esquina, antes } => {
                if self.movido {
                    if self.item(id).is_some_and(|i| self.base.first() == Some(i)) {
                        self.recuerda();
                    }
                    self.redimensiona(id, esquina, antes, m, md.shift);
                }
                self.gesto = Gesto::Tamano { id, esquina, antes };
            }
            Gesto::Traza(mut v) => {
                match self.modo {
                    Modo::Laser => self.laser.push((m, ctx.input(|i| i.time))),
                    Modo::Goma => self.borra_en(m),
                    _ => {
                        let recto = self.tinta_actual().0 == Tinta::Marcador && self.ajustes.subraya == 1;
                        if (md.shift || recto) && let Some(a) = v.first().copied() {
                            // Una recta, que se endereza cuando casi es horizontal o vertical.
                            let d = m - a;
                            let b = if d.y.abs() < d.x.abs() * 0.07 { pos2(m.x, a.y) } else if d.x.abs() < d.y.abs() * 0.07 { pos2(a.x, m.y) } else { m };
                            v = vec![a, b];
                        } else if v.last().is_none_or(|a| a.distance(m) * zoom > 1.2) {
                            v.push(m);
                        }
                    }
                }
                self.gesto = Gesto::Traza(v);
            }
            Gesto::TrazaRecta { o, d, mut pts } => {
                pts.truncate(1);
                pts.push(o + d * (m - o).dot(d));
                self.gesto = Gesto::TrazaRecta { o, d, pts };
            }
            Gesto::Subraya { id, de, a } => {
                let a = self.letra_cerca(ctx, id, m).unwrap_or(a);
                let de = if de == usize::MAX { self.letra_cerca(ctx, id, self.inicio).unwrap_or(a) } else { de };
                self.gesto = Gesto::Subraya { id, de, a };
            }
            Gesto::Lazo(mut v) => {
                if v.last().is_none_or(|a| a.distance(m) * zoom > 3.0) {
                    v.push(m);
                }
                self.gesto = Gesto::Lazo(v);
            }
            Gesto::Punta { id, fin } => {
                if self.movido {
                    if self.item(id).is_some_and(|i| self.base.first() == Some(i)) {
                        self.recuerda();
                    }
                    let e = self.enganche(m).unwrap_or(Extremo { id: None, lado: 0, p: a2(m) });
                    if let Some(Cosa::Conector { a, b, .. }) = self.muta(id).map(|i| &mut i.cosa) {
                        let otro = if fin { a.id } else { b.id };
                        if e.id.is_none() || e.id != otro {
                            *(if fin { b } else { a }) = e;
                        }
                    }
                }
                self.gesto = Gesto::Punta { id, fin };
            }
            Gesto::Dobla { id, tira } => self.dobla_gesto(id, tira, m),
            Gesto::Regla { gira } => {
                if let Some(r) = &mut self.regla {
                    if gira {
                        let (u, w) = (self.ultimo - r.c, m - r.c);
                        r.a += w.angle() - u.angle();
                        if md.shift {
                            let k = std::f32::consts::PI / 12.0;
                            r.a = (((m - r.c).angle() - (self.inicio - r.c).angle()) / k).round() * k;
                        }
                    } else {
                        r.c += m - self.ultimo;
                    }
                }
                self.gesto = Gesto::Regla { gira };
            }
            Gesto::Compas(p) => {
                if let Some(c) = &mut self.compas {
                    c.arrastra(p, self.ultimo, m, md.shift);
                }
                self.gesto = Gesto::Compas(p);
            }
            Gesto::Gira3 { id } => {
                let d = (m - self.ultimo) * zoom;
                if let Some(Cosa::Grafica { fig }) = self.muta(id).map(|i| &mut i.cosa) {
                    fig.giro = [(fig.giro[0] - f64::from(d.x) * 0.5).rem_euclid(360.0), (fig.giro[1] + f64::from(d.y) * 0.4).clamp(0.0, 90.0)];
                }
                self.gesto = Gesto::Gira3 { id };
            }
            Gesto::Ejes { id } => {
                let d = m - self.ultimo;
                if let Some(i) = self.muta(id) {
                    let t = i.tam;
                    if let Cosa::Grafica { fig } = &mut i.cosa {
                        fig.desplaza([-f64::from(d.x / t[0].max(1.0)), f64::from(d.y / t[1].max(1.0))]);
                    }
                }
                self.gesto = Gesto::Ejes { id };
            }
            Gesto::Pista { id } => {
                self.mueve_pista(id, m);
                self.gesto = Gesto::Pista { id };
            }
            g => self.gesto = g,
        }
    }
    /// Desplazamiento ajustado a los bordes y centros de los demás objetos.
    fn encaje(&mut self, d: Vec2, libre: bool) -> Vec2 {
        self.guias.clear();
        if !self.ajustes.encaja || libre {
            return d;
        }
        let cam = self.cam();
        let caja = self.base.iter().filter(|i| self.sel.contains(&i.id) && !matches!(i.cosa, Cosa::Conector { .. } | Cosa::Trazo { .. })).map(Item::rect).reduce(Rect::union);
        let Some(r) = caja.map(|r| r.translate(d)) else { return d };
        let vis = Rect::from_min_max(cam.de(self.vista.min), cam.de(self.vista.max));
        let otros: Vec<Rect> = self
            .items()
            .iter()
            .filter(|i| self.base.iter().all(|b| b.id != i.id) && !matches!(i.cosa, Cosa::Conector { .. } | Cosa::Trazo { .. }))
            .map(|i| i.rect())
            .filter(|o| vis.intersects(*o))
            .collect();
        let tol = 5.0 / cam.zoom;
        let mejor = |mios: [f32; 3], suyos: Vec<f32>| mios.iter().filter_map(|v| guia_pos(*v, &suyos, tol)).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
        let gx = mejor([r.min.x, r.center().x, r.max.x], otros.iter().flat_map(|o| [o.min.x, o.center().x, o.max.x]).collect());
        let gy = mejor([r.min.y, r.center().y, r.max.y], otros.iter().flat_map(|o| [o.min.y, o.center().y, o.max.y]).collect());
        if let Some((_, x)) = gx {
            self.guias.push([pos2(x, vis.min.y), pos2(x, vis.max.y)]);
        }
        if let Some((_, y)) = gy {
            self.guias.push([pos2(vis.min.x, y), pos2(vis.max.x, y)]);
        }
        d + vec2(gx.map_or(0.0, |g| g.0), gy.map_or(0.0, |g| g.0))
    }
    fn redimensiona(&mut self, id: u64, esquina: u8, antes: Rect, m: Pos2, may: bool) {
        let fijo = [antes.right_bottom(), antes.left_bottom(), antes.left_top(), antes.right_top()][usize::from(esquina) % 4];
        let sx = if matches!(esquina, 0 | 3) { -1.0 } else { 1.0 };
        let sy = if esquina < 2 { -1.0 } else { 1.0 };
        let mut t = vec2((m.x - fijo.x) * sx, (m.y - fijo.y) * sy).max(Vec2::splat(12.0));
        let Some(base) = self.base.first().cloned() else { return };
        let libre = matches!(base.cosa, Cosa::Forma { .. } | Cosa::Nota { .. } | Cosa::Hoja { .. } | Cosa::Grafica { .. } | Cosa::Nodo(_) | Cosa::Trazo { .. } | Cosa::Marco { .. } | Cosa::Documento { .. });
        let caja = matches!(&base.cosa, Cosa::Nodo(n) if !n.clase.libre());
        let suelta = matches!(&base.cosa, Cosa::Nodo(n) if n.suelta());
        if !libre || may || caja || suelta {
            let k = (t.x / antes.width().max(1.0)).max(t.y / antes.height().max(1.0)).clamp(0.05, 40.0);
            t = antes.size() * k;
        }
        if matches!(base.cosa, Cosa::Hoja { .. } | Cosa::Grafica { .. } | Cosa::Nodo(_)) && !caja && !suelta {
            t = t.max(vec2(140.0, 90.0));
        }
        if matches!(base.cosa, Cosa::Documento { .. }) {
            t = t.max(vec2(110.0, 44.0));
        }
        let k = t / antes.size().max(Vec2::splat(1.0));
        let Some(i) = self.muta(id) else { return };
        i.pos = a2(pos2(if sx < 0.0 { fijo.x - t.x } else { fijo.x }, if sy < 0.0 { fijo.y - t.y } else { fijo.y }));
        i.tam = [t.x, t.y];
        match (&mut i.cosa, &base.cosa) {
            (Cosa::Trazo { pts, .. }, Cosa::Trazo { pts: q, .. }) => *pts = q.iter().map(|p| [p[0] * k.x, p[1] * k.y]).collect(),
            (Cosa::Nodo(n), Cosa::Nodo(c)) if caja => n.escala = (c.escala * k.x).clamp(0.2, 20.0),
            (Cosa::Mate(f), Cosa::Mate(c)) => f.cuerpo = (c.cuerpo * k.x).clamp(4.0, 400.0),
            (Cosa::Texto { texto, ancho }, Cosa::Texto { texto: c, ancho: a }) => {
                for (x, y) in texto.tramos.iter_mut().zip(&c.tramos) {
                    x.1.cuerpo = (y.1.cuerpo * k.x).clamp(3.0, 600.0);
                }
                *ancho = a.map(|a| a * k.x);
            }
            _ => {}
        }
        // La fórmula se vuelve a medir desde su esquina: que no salte de renglón.
        if matches!(base.cosa, Cosa::Mate(_)) {
            self.dibujos.remove(&id);
        }
    }
    fn suelta(&mut self, m: Pos2, md: egui::Modifiers) {
        let zoom = self.capa().zoom;
        match std::mem::take(&mut self.gesto) {
            Gesto::Marco(a) => {
                if self.movido {
                    let r = Rect::from_two_pos(a, m);
                    let v: Vec<u64> = self.items().iter().filter(|i| !i.fijo && (r.contains_rect(self.marco(i)) || r.intersects(self.marco(i)) && !matches!(i.cosa, Cosa::Conector { .. } | Cosa::Marco { .. }))).map(|i| i.id).collect();
                    if !md.shift {
                        self.sel.clear();
                    }
                    for i in v {
                        if !self.sel.contains(&i) {
                            self.sel.push(i);
                        }
                    }
                    self.cruz = None;
                } else {
                    // Clic en lo vacío: ahí se escribirá.
                    self.cruz = Some(m);
                }
            }
            Gesto::Lazo(z) => {
                self.sel = self
                    .items()
                    .iter()
                    .filter(|i| match &i.cosa {
                        Cosa::Trazo { pts, .. } => pts.iter().filter(|q| dentro((v(i.pos) + v(**q)).to_pos2(), &z)).count() * 2 > pts.len(),
                        Cosa::Marco { .. } => !i.fijo && [i.rect().min, i.rect().right_top(), i.rect().max, i.rect().left_bottom()].iter().all(|q| dentro(*q, &z)),
                        _ => !i.fijo && dentro(self.marco(i).center(), &z),
                    })
                    .map(|i| i.id)
                    .collect();
                self.modo = Modo::Elige;
            }
            Gesto::Traza(v) | Gesto::TrazaRecta { pts: v, .. } => {
                if matches!(self.modo, Modo::Lapiz(_)) {
                    let id = self.pon_trazo(&aligera(&v, 0.35 / zoom));
                    if self.sesion.is_some() {
                        self.acabados.push((v, id));
                    }
                }
            }
            Gesto::Subraya { id, de, a } if self.movido => self.subraya(id, de, a),
            Gesto::Compas(Parte::Mina) => {
                if let Some(c) = &mut self.compas
                    && let Some((d, g)) = c.arco.take()
                    && g.abs() > 0.01
                {
                    let v = c.puntos(d, g, zoom.max(1.0));
                    self.pon_trazo(&aligera(&v, 0.02));
                }
            }
            Gesto::Crea(a) if self.modo == Modo::Marco => {
                let mut r = Rect::from_two_pos(a, m);
                if md.shift {
                    r = Rect::from_min_size(r.min, Vec2::splat(r.width().max(r.height())));
                }
                if self.movido && r.width().min(r.height()) >= 20.0 {
                    self.nuevo_marco(r, None);
                }
            }
            Gesto::Crea(a) => {
                if let Modo::Forma(f) = self.modo {
                    let mut r = if self.movido { Rect::from_two_pos(a, m) } else { Rect::from_center_size(a, vec2(150.0, 100.0)) };
                    if md.shift && self.movido {
                        let k = r.width().max(r.height());
                        r = Rect::from_min_size(r.min, Vec2::splat(k));
                    }
                    if r.width().min(r.height()) >= 4.0 {
                        let mut texto = Rico::de("", Letra { cuerpo: 18.0, resalte: None, ..self.ajustes.letra.clone() });
                        texto.alinea = 1;
                        let id = self.agrega(r, Cosa::Forma { forma: f, texto, relleno: None, borde: AUTO, grosor: 1.8 });
                        self.sel = vec![id];
                    }
                    self.modo = Modo::Elige;
                    // Queda lista para escribir dentro.
                    if let Some(id) = self.sel.first().copied() {
                        self.edita(id);
                    }
                }
            }
            Gesto::Une(a) => {
                if self.movido {
                    let b = self.enganche(m).filter(|b| b.id != a.id).unwrap_or(Extremo { id: None, lado: 0, p: a2(m) });
                    let r = Rect::from_two_pos(self.punto(&a), m);
                    let t = self.tipo_conector;
                    let id = self.agrega(r, Cosa::Conector { a, b, tipo: t, puntas: [false, true], color: AUTO, grosor: 1.8, pasos: vec![] });
                    self.sel = vec![id];
                    self.modo = Modo::Elige;
                }
            }
            Gesto::Dobla { id, .. } if self.movido => self.limpia_pasos(id),
            Gesto::Mueve if !self.movido && !md.shift => {
                // En un recuadro vacío se entra de un clic, y en uno ya elegido también: el cursor queda donde se pulsa.
                if let [id] = self.sel.as_slice()
                    && let id = *id
                    && self.item(id).is_some_and(|i| match &i.cosa {
                        Cosa::Mate(f) => self.repetido || f.vacia(),
                        Cosa::Texto { texto, .. } | Cosa::Nota { texto, .. } | Cosa::Forma { texto, .. } => self.repetido || texto.texto.trim().is_empty() && matches!(i.cosa, Cosa::Texto { .. }),
                        Cosa::Nodo(n) => self.repetido && n.clase.escribe(),
                        _ => false,
                    })
                {
                    self.edita(id);
                    self.apunta = Some(self.cam().a(m));
                }
            }
            Gesto::Cable { de } => {
                self.gesto = Gesto::Cable { de };
                let en = self.entrada_en(m);
                self.gesto = Gesto::Nada;
                if let Some((id, k)) = en
                    && let Some(p) = self.cajas.get(&id).and_then(|d| d.puertos.get(k)).map(|p| p.0.clone())
                {
                    if !self.cablea(de, id, &p) {
                        self.aviso = Some((l("Ese cable cerraría un círculo: una caja no puede depender de sí misma", "That wire would close a loop: a box can't depend on itself").into(), f64::MAX));
                    }
                } else if self.movido && self.bajo(m).is_none() {
                    // Soltado en lo vacío: una caja de resultado ya conectada.
                    let id = self.nuevo_nodo(m, nodos::Clase::Resultado);
                    self.cablea(de, id, "x");
                }
            }
            _ => {}
        }
    }
    /// Un trazo a medio hacer.
    pub fn pinta_trazo(p: &Painter, cam: &Cam, v: &[Pos2], (tinta, color, grosor): (Tinta, crate::modelo::Rgb3, f32), fondo: Color32) {
        if tinta == Tinta::Marcador {
            tiza::marcador(p, v, grosor, cam.a(Pos2::ZERO).to_vec2(), cam.zoom, tiza::de_marcador(sobre(color, fondo), clara(fondo)), false);
        } else {
            let v: Vec<Pos2> = v.iter().map(|q| cam.a(*q)).collect();
            tiza::trazo(p, &v, tinta, sobre(color, fondo), grosor * cam.zoom, cam.zoom);
        }
    }
    pub fn pon_trazo(&mut self, v: &[Pos2]) -> Option<u64> {
        let (tinta, color, grosor) = self.tinta_actual();
        let r = v.iter().map(|q| Rect::from_min_max(*q, *q)).reduce(Rect::union)?;
        let pts = v.iter().map(|q| a2((*q - r.min).to_pos2())).collect();
        Some(self.agrega(r, Cosa::Trazo { pts, tinta, color, grosor }))
    }

    // ------------------------------------------------------------ teclado
    fn teclado(&mut self, ui: &Ui, id: Id, imagen: &mut Option<Vec<u8>>) {
        let ctx = ui.ctx();
        // Con una pregunta delante, el teclado es suyo.
        if self.pregunta.is_some() || self.pdf_nuevo.is_some() || self.foto.is_some() || self.atajo_nuevo.is_some() {
            return;
        }
        let foco = ctx.memory(|m| m.focused());
        self.atiende_atajos(ctx, self.edicion.is_some() || foco.is_some() && foco != Some(id));
        if self.edicion.is_some() {
            return;
        }
        let foco = ctx.memory(|m| m.focused());
        if foco.is_none() {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        ctx.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
        if foco.is_some() && foco != Some(id) {
            return;
        }
        if let Some(b) = imagen.take() {
            let c = self.cruz.unwrap_or_else(|| self.cam().de(self.libre.center()));
            self.imagen(&b, c);
        }
        for e in ctx.input(|i| i.events.clone()) {
            match &e {
                Event::Text(s) if !s.trim().is_empty() => {
                    // En una pantalla lenta pueden llegar varias letras a la vez.
                    let s: &String = &ctx.input(|i| i.events.iter().filter_map(|e| if let Event::Text(s) = e { Some(s.as_str()) } else { None }).collect());
                    let p = self.cruz.unwrap_or_else(|| {
                        let q = self.libre.center() - vec2(self.libre.width() * 0.3, 60.0);
                        self.cam().de(q)
                    });
                    if s.starts_with('"') {
                        self.nuevo_texto(p);
                    } else if let Some(ed) = {
                        self.nueva_mate(p, "");
                        if let Some(Edicion::Mate { ed, .. }) = &mut self.edicion { Some(ed) } else { None }
                    } {
                        // Lo ya tecleado entra en la fórmula nueva.
                        match &mut ed.visual {
                            Some(v) => s.chars().for_each(|c| v.teclea(c)),
                            None => *ed = crate::formula::Escribe::de(s, false),
                        }
                    }
                    // Ya está puesto: que no lo escriba otra vez el campo nuevo.
                    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Text(_))));
                    break;
                }
                Event::Copy | Event::Cut if !self.sel.is_empty() => {
                    self.copia();
                    ctx.copy_text(self.texto_copiado());
                    if matches!(e, Event::Cut) {
                        let s = self.sel.clone();
                        self.borra(&s);
                    }
                }
                Event::Paste(s) => self.pega(s),
                Event::Key { key, pressed: true, modifiers: m, .. } => self.tecla(ctx, *key, *m),
                _ => {}
            }
        }
    }
    fn tecla(&mut self, ctx: &egui::Context, k: Key, m: egui::Modifiers) {
        let paso = if m.shift { 10.0 } else { 1.0 };
        let flecha = match k {
            Key::ArrowLeft => Some(vec2(-1.0, 0.0)),
            Key::ArrowRight => Some(vec2(1.0, 0.0)),
            Key::ArrowUp => Some(vec2(0.0, -1.0)),
            Key::ArrowDown => Some(vec2(0.0, 1.0)),
            _ => None,
        };
        if let Some(d) = flecha {
            if let Some(c) = &mut self.cruz {
                *c += d * 12.0;
            } else if !self.sel.is_empty() {
                self.recuerda();
                let sueltos: Vec<u64> = self.sel.iter().copied().filter(|s| self.item(*s).is_some_and(|i| !i.fijo)).collect();
                let van = self.con_contenido(&sueltos);
                self.mueve_ids(&van, d * paso);
            }
            return;
        }
        match k {
            Key::Delete | Key::Backspace => {
                let s = self.sel.clone();
                self.borra(&s);
            }
            Key::Escape => {
                if self.modo == Modo::Elige && self.sel.is_empty() && self.cruz.is_none() {
                    self.regla = None;
                    self.compas = None;
                }
                self.modo = Modo::Elige;
                self.sel.clear();
                self.cruz = None;
            }
            Key::Enter => {
                if let [id] = self.sel.as_slice() {
                    let id = *id;
                    self.edita(id);
                } else if let Some(c) = &mut self.cruz {
                    c.y += CUERPO * 1.6;
                }
            }
            Key::Z if m.command && m.shift => self.deshace(true),
            _ => ctx.request_repaint(),
        }
    }

    // ------------------------------------------------------------ edición en el sitio
    pub fn id_formula(id: u64) -> Id {
        Id::unique(("formula", id))
    }
    fn edita_mate(&mut self, ui: &mut Ui) {
        let cam = self.cam();
        let Some(Edicion::Mate { id, ed, .. }) = &mut self.edicion else { return };
        let id = *id;
        let Some(i) = self.capas.get(self.activa).and_then(|c| c.items.iter().find(|i| i.id == id)).cloned() else {
            self.edicion = None;
            return;
        };
        // El campo crece y mengua con la fórmula o la caja en la que está.
        let k = cam.zoom
            * match &i.cosa {
                Cosa::Nodo(n) => n.escala,
                Cosa::Mate(f) => f.cuerpo / CUERPO,
                _ => 1.0,
            };
        let en = cam.a(i.rect().min) + if matches!(i.cosa, Cosa::Nodo(_)) { vec2(4.0, 24.0) } else { vec2(-22.0, -10.0) } * k;
        let apunta = self.apunta.take();
        let previa = self.ajustes.previa;
        // Mientras esté abierto, el teclado es suyo si no lo tiene otro campo.
        if sin_foco(ui.ctx()) {
            ed.enfoca();
        }
        let area = egui::Area::new(Id::unique("campo_formula")).order(egui::Order::Middle).fixed_pos(en).constrain(false).show(ui.ctx(), |ui| ed.muestra(ui, Self::id_formula(id), en, k, previa, apunta));
        // Las barras quedan siempre por encima del campo.
        for b in ["propiedades", "aumento", "herramientas"] {
            ui.ctx().move_to_top(egui::LayerId::new(egui::Order::Middle, Id::unique(b)));
        }
        let h = area.inner;
        self.campo = Some(h.marco);
        if let Some(b) = h.menu {
            let mut visual = ed.visual.is_some();
            let antes = visual;
            egui::Popup::menu(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_width(230.0);
                self.menu_formula(ui, id, &mut visual);
            });
            if visual != antes
                && let Some(Edicion::Mate { ed, .. }) = &mut self.edicion
            {
                ed.cambia_modo();
                self.ajustes.visual = ed.visual.is_some();
            }
        }
        if h.mueve != Vec2::ZERO
            && let Some(i) = self.muta(id)
        {
            i.pos[0] += h.mueve.x / cam.zoom;
            i.pos[1] += h.mueve.y / cam.zoom;
        }
        match h.fin {
            Fin::Sigue => {}
            Fin::Acepta | Fin::Sale => {
                self.cierra_edicion();
                self.sel.clear();
                if let Some(i) = self.item(id) {
                    if h.fin == Fin::Sale || matches!(i.cosa, Cosa::Nodo(_)) || matches!(&i.cosa, Cosa::Mate(f) if f.vacia()) {
                        self.sel = vec![id];
                    } else {
                        self.cruz = Some(i.rect().min);
                        self.baja_cruz = Some(id);
                    }
                }
            }
        }
    }
    fn edita_texto(&mut self, ui: &mut Ui, t: &Tokens) {
        let Some(Edicion::Texto { id, foco, proxima, .. }) = &mut self.edicion else { return };
        let (id, primero, con) = (*id, std::mem::take(foco) || sin_foco(ui.ctx()), proxima.clone());
        let Some(i) = self.item(id).cloned() else {
            self.edicion = None;
            return;
        };
        let Some(rico) = self.rico(id).cloned() else { return };
        let cam = self.cam();
        let z = cam.zoom;
        let r = cam.r(i.rect());
        let fondo = detras(&i, self.fondo(t.lienzo));
        let q = hueco(&i, r, z);
        let suelto = matches!(i.cosa, Cosa::Texto { .. });
        let tid = Id::unique(("texto", id));
        let g = self.galera(ui.ctx(), &i, &rico, if rico.texto.is_empty() { " " } else { &rico.texto }, q.size(), z, fondo);
        let caja = if suelto {
            Rect::from_min_size(q.min, vec2((r.width() - 6.0 * z).max(if rico.lado() == 0.0 { 170.0 * z } else { 8.0 }), g.size().y))
        } else {
            Rect::from_center_size(q.center(), vec2(q.width(), g.size().y))
        };
        if suelto {
            // Un recuadro con sitio desde el principio, aunque aún no haya nada escrito.
            let p = ui.painter().with_clip_rect(self.vista);
            let vacio = rico.texto.is_empty();
            let guia = l("Escribe aquí", "Type here");
            let letra = rico.letra(0);
            let g = p.layout_no_wrap(guia.into(), theme::regular((letra.cuerpo * z).clamp(1.0, 400.0)), t.text_disabled);
            let ancho = if rico.lado() == 0.0 || vacio { r.width().max(if vacio { g.size().x + 16.0 * z } else { 0.0 }).max(180.0 * z) } else { r.width() };
            let m = Rect::from_min_size(r.min, vec2(ancho, r.height().max(caja.height()))).expand2(vec2(11.0, 8.0) * z);
            p.add(egui::Shadow { offset: [0, 3], blur: 14, spread: 0, color: Color32::from_black_alpha(if t.dark { 70 } else { 18 }) }.as_shape(m, 9.0 * z));
            p.rect(m, 9.0 * z, fondo.lerp_to_gamma(t.menu, 0.85), Stroke::new(1.5, t.text_dim), StrokeKind::Outside);
            let (toma, asa) = crate::formula::asa(ui, m.left_top() + vec2(0.0, 6.0) * z, z, tid, t);
            self.campo = Some(m.union(asa));
            if toma != Vec2::ZERO
                && let Some(i) = self.muta(id)
            {
                i.pos = [i.pos[0] + toma.x / z, i.pos[1] + toma.y / z];
            }
            if vacio {
                p.galley(pos2(caja.min.x + 2.0, caja.center().y - g.size().y / 2.0), g, t.text_disabled);
            }
        } else {
            self.campo = Some(r);
        }
        let mut s = rico.texto.clone();
        let este = &*self;
        let mut pinta = |ui: &Ui, b: &dyn egui::TextBuffer, _w: f32| {
            let mut r = rico.clone();
            if b.as_str() != r.texto {
                let antes = std::mem::replace(&mut r.texto, b.as_str().into());
                r.sigue(&antes, con.clone());
            }
            este.galera(ui.ctx(), &i, &r, &r.texto, q.size(), z, fondo)
        };
        let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(caja).id_salt(tid));
        hijo.set_clip_rect(self.vista);
        let ali = rico.halign();
        let out = egui::TextEdit::multiline(&mut s)
            .id(tid)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_rows(1)
            .desired_width(caja.width())
            .align(egui::Align2([ali, egui::Align::TOP]))
            .text_color(sobre(AUTO, fondo))
            .layouter(&mut pinta)
            .show(&mut hijo);
        if primero {
            // Hasta que lo tiene de verdad: un campo recién creado puede perderlo.
            if !out.response.has_focus()
                && let Some(Edicion::Texto { foco, .. }) = &mut self.edicion
            {
                *foco = true;
            }
            out.response.request_focus();
        }
        // Se entra con el cursor donde se ha pulsado.
        if let Some(q) = self.apunta.take() {
            let mut s = out.state.clone();
            s.cursor.set_char_range(Some(egui::text::CCursorRange::one(out.galley.cursor_from_pos(q - out.galley_pos))));
            s.store(ui.ctx(), tid);
        }
        let rango = out.cursor_range.map(|r| r.as_sorted_char_range()).map(|r| (r.start.0, r.end.0));
        if s != rico.texto {
            let con = if let Some(Edicion::Texto { proxima, .. }) = &mut self.edicion { proxima.take() } else { None };
            if let Some(r) = self.rico_mut(id) {
                let antes = std::mem::replace(&mut r.texto, s);
                r.sigue(&antes, con);
            }
        }
        if let (Some(n), Some(Edicion::Texto { rango, proxima, .. })) = (rango, &mut self.edicion) {
            if *rango != n && n.0 != n.1 {
                *proxima = None;
            }
            *rango = n;
        }
        if out.response.has_focus() || out.response.lost_focus() {
            let (esc, b, i, u) = ui.input_mut(|i| (i.key_pressed(Key::Escape), i.consume_key(egui::Modifiers::COMMAND, Key::B), i.consume_key(egui::Modifiers::COMMAND, Key::I), i.consume_key(egui::Modifiers::COMMAND, Key::U)));
            if esc {
                self.cierra_edicion();
            } else if b {
                self.formatea(&|l| l.negrita = !l.negrita);
            } else if i {
                self.formatea(&|l| l.cursiva = !l.cursiva);
            } else if u {
                self.formatea(&|l| l.subrayado = !l.subrayado);
            }
        }
    }
    /// Formato del texto que se está editando o eligiendo.
    pub fn letra_actual(&self) -> Option<Letra> {
        if let Some(Edicion::Texto { id, rango, proxima, .. }) = &self.edicion {
            return proxima.clone().or_else(|| self.rico(*id).map(|r| r.letra(if rango.0 == rango.1 { rango.0.saturating_sub(1) } else { rango.0 })));
        }
        self.sel.iter().find_map(|i| self.rico(*i)).map(|r| r.letra(0))
    }
    /// Cambia el formato de las letras elegidas, de lo próximo que se escriba o de los objetos elegidos.
    pub fn formatea(&mut self, f: &dyn Fn(&mut Letra)) {
        let actual = self.letra_actual().unwrap_or_default();
        // Todas las letras acaban con el mismo valor aunque partieran de varios.
        let mut nueva = actual.clone();
        f(&mut nueva);
        let pon = |l: &mut Letra| {
            macro_rules! c { ($($k:ident),*) => { $( if nueva.$k != actual.$k { l.$k = nueva.$k.clone(); } )* } }
            c!(tipo, cuerpo, negrita, cursiva, subrayado, tachado, color, resalte, sube);
        };
        let edita = if let Some(Edicion::Texto { id, rango, foco, proxima }) = &mut self.edicion {
            *foco = true;
            if rango.0 == rango.1 {
                *proxima = Some(nueva.clone());
            }
            Some((*id, *rango))
        } else {
            None
        };
        if let Some((id, (a, b))) = edita {
            self.recuerda();
            if let Some(r) = self.rico_mut(id)
                && (a != b || r.texto.is_empty())
            {
                r.aplica(a, b, &pon);
            }
        } else {
            self.recuerda();
            for id in self.sel.clone() {
                if let Some(r) = self.rico_mut(id) {
                    let n = r.texto.chars().count();
                    r.aplica(0, n, &pon);
                }
            }
        }
        // El próximo texto empieza con lo último elegido, sin resaltes ni índices.
        self.ajustes.letra = Letra { resalte: None, sube: 0, subrayado: false, tachado: false, ..nueva };
    }

    // ------------------------------------------------------------ entrada
    /// Dibuja la pizarra y sus barras en todo el hueco.
    pub fn muestra(&mut self, ui: &mut Ui, mut imagen: Option<Vec<u8>>) {
        let ctx = ui.ctx().clone();
        crate::texto::busca(&ctx);
        let t = Tokens::get(&ctx);
        let todo = ui.max_rect();
        let ahora = ctx.input(|i| i.time);
        self.vista = Rect::from_min_max(pos2(todo.min.x, todo.min.y + crate::barras::ALTO), todo.max);
        self.libre = Rect::from_min_max(self.vista.min, self.vista.max - vec2(if self.panel_visible() && !self.estrecha() { crate::barras::PANEL + 14.0 } else { 0.0 }, 62.0));
        self.atiende_sesion(&ctx);
        let mira = self.solo_mira();
        if mira {
            self.sin_cambios();
            if self.modo != Modo::Laser {
                self.modo = Modo::Mano;
            }
            self.sel.clear();
        }
        self.calcula();
        self.recibe(&ctx);
        self.atiende_datos(&ctx);
        if let Some(mut e) = self.estudio.take() {
            let r = self.vista;
            // Si al usarla se abre otra, manda la nueva.
            if self.muestra_estudio(ui, r, &mut e) && self.estudio.is_none() {
                self.estudio = Some(e);
            }
            self.titulo(ui, &t);
            self.preguntas(&ctx, &t);
            self.avisa(ui, &t);
            self.autoguarda(ahora, false);
            return;
        }
        if let Some(mut e) = self.taller.take() {
            let r = self.vista;
            if self.muestra_taller(ui, r, &mut e) && self.taller.is_none() {
                self.taller = Some(e);
            }
            self.titulo(ui, &t);
            self.preguntas(&ctx, &t);
            self.avisa(ui, &t);
            self.autoguarda(ahora, false);
            return;
        }
        if let Some((id, mut vista)) = self.hoja.take()
            && let Some(Cosa::Hoja { libro }) = self.item(id).map(|i| i.cosa.clone())
        {
            let mut b = libro.clone();
            let v = self.calc.celdas.get(&id).cloned().unwrap_or_default();
            let pide = hoja::ventana(ui, self.vista, &mut b, &v, &mut vista, self.ajustes.forma.dec);
            if b != libro {
                self.recuerda();
                if let Some(i) = self.muta(id) {
                    i.cosa = Cosa::Hoja { libro: b };
                }
            }
            if let Some((a, y)) = pide.grafica {
                self.grafica_de(id, &a, &y);
            } else if !pide.cierra {
                self.hoja = Some((id, vista));
            }
            self.titulo(ui, &t);
            self.autoguarda(ahora, false);
            return;
        }
        // Al salir el teclado de la pantalla, lo que se escribe no se queda debajo.
        let alto = self.vista.height();
        if alto < self.alto_antes - 80.0
            && let Some(r) = self.edita_a().and_then(|i| self.item(i)).map(Item::rect)
        {
            let sobra = self.cam().a(r.max).y - (self.libre.max.y - 40.0);
            if sobra > 0.0 {
                let zoom = self.capa().zoom;
                self.capa_mut().origen.y += sobra / zoom;
            }
        }
        self.alto_antes = alto;
        self.ventana_foto(&ctx, &t, &mut imagen);
        let resp = ui.interact(self.vista, Id::unique("lienzo"), Sense::click_and_drag());
        self.raton(ui, &resp);
        if !mira {
            self.teclado(ui, resp.id, &mut imagen);
            // Dejar el lápiz quieto sobre la pantalla no pide el menú.
            if !(resp.long_touched() && matches!(self.modo, Modo::Lapiz(_) | Modo::Goma | Modo::Laser)) {
                self.menu_contexto(&resp);
            }
        }
        for f in ctx.input(|i| i.raw.dropped_files.clone()).into_iter().filter(|_| !mira) {
            let c = self.cam().de(ctx.input(|i| i.pointer.latest_pos()).unwrap_or(self.libre.center()));
            crate::sistema::suelta(&ctx, &self.cola, crate::sistema::Para::Importar(c), f);
        }
        self.mide(&ctx, t.dark);
        if let Some(id) = self.baja_cruz.take()
            && let Some(r) = self.item(id).map(Item::rect)
            && self.cruz.is_some()
        {
            self.cruz = Some(pos2(r.min.x, r.max.y + CUERPO * 1.5));
        }
        self.pinta(ui, &t);
        self.edita_mate(ui);
        self.edita_texto(ui, &t);
        self.pinta_gente(&ui.painter().with_clip_rect(self.vista), &t);
        self.barras(ui, &t);
        self.titulo(ui, &t);
        self.preguntas(&ctx, &t);
        self.autoguarda(ahora, false);
        if self.sucio {
            ctx.request_repaint_after(std::time::Duration::from_secs(3));
        }
    }
    fn grafica_de(&mut self, id: u64, a: &str, y: &str) {
        let nombre = self.hojas().into_iter().find(|h| h.1 == id).map(|h| h.0 + "!").unwrap_or_default();
        let mut f = Fig::de(strix_plot::fig::Tipo::Linea);
        if let Some(c) = f.capas.first_mut() {
            c.a = if a.is_empty() { String::new() } else { format!("{nombre}{a}") };
            c.b = format!("{nombre}{y}");
            c.marca = 1;
        }
        let r = self.item(id).map_or(Rect::ZERO, Item::rect);
        let g = self.agrega(Rect::from_min_size(r.right_top() + vec2(30.0, 0.0), vec2(420.0, 290.0)), Cosa::Grafica { fig: f });
        self.sel = vec![g];
        self.pon_panel(true);
    }
    /// Pone una hoja o un gráfico nuevo en el centro.
    pub fn nuevo_grande(&mut self, cosa: Cosa, tam: Vec2) -> u64 {
        self.cierra_edicion();
        let c = self.cruz.take().map_or_else(|| self.cam().de(self.libre.center()) - tam / 2.0, |c| c);
        let id = self.agrega(Rect::from_min_size(c, tam), cosa);
        self.sel = vec![id];
        self.modo = Modo::Elige;
        id
    }
    pub fn forma_de(&self, f: Option<Forma>) -> Forma {
        f.unwrap_or(self.ajustes.forma)
    }
    pub fn libro_vacio() -> Libro {
        Libro::default()
    }
}
/// Color del papel subrayado.
pub(crate) fn tinte(c: crate::modelo::Rgb3) -> Color32 {
    Color32::WHITE.lerp_to_gamma(sobre(c, Color32::WHITE), 0.62)
}
/// Subrayado del texto de una página que ocupa `r` en la pantalla.
fn pinta_marcas(p: &Painter, r: Rect, marcas: &[([f32; 4], crate::modelo::Rgb3)], pagina: Option<egui::TextureId>) {
    for (m, c) in marcas {
        let q = Rect::from_min_max(r.min + vec2(m[0], m[1]) * r.size(), r.min + vec2(m[2], m[3]) * r.size());
        match pagina {
            // La propia página teñida: el papel coge el color y la letra sigue negra, como con tinta de verdad.
            Some(t) => {
                let uv = Rect::from_min_max(pos2(m[0], m[1]), pos2(m[2], m[3]));
                p.add(egui::epaint::RectShape::filled(q, q.height() * 0.14, tinte(*c)).with_texture(t, uv));
            }
            None => {
                p.rect_filled(q, q.height() * 0.14, tiza::de_marcador(sobre(*c, Color32::WHITE), true));
            }
        }
    }
}
fn con_asas(i: &Item) -> bool {
    !matches!(i.cosa, Cosa::Trazo { .. } | Cosa::Nodo(_) | Cosa::Conector { .. } | Cosa::Pagina { .. } | Cosa::Marco { .. })
}
fn etiqueta(p: &Painter, c: Pos2, s: &str, t: &Tokens) {
    let g = p.layout_no_wrap(s.into(), theme::medium(12.0), t.text);
    let r = Rect::from_center_size(c, g.size() + vec2(14.0, 7.0));
    p.rect(r, 6.0, t.menu, Stroke::new(1.0, t.border), StrokeKind::Inside);
    p.galley(r.min + vec2(7.0, 3.5), g, t.text);
}
fn pinta_conector(p: &Painter, v: Vec<Pos2>, puntas: [bool; 2], c: Color32, w: f32) {
    let w = w.max(0.8);
    let n = v.len();
    if n < 2 {
        return;
    }
    let (a, b, a1, b1) = (v[0], v[n - 1], v[1], v[n - 2]);
    let mut u = v;
    // La línea acaba dentro de la punta, para que no asome por delante.
    if puntas[0] {
        u[0] = a + (a1 - a).normalized() * w * 2.0;
    }
    if puntas[1] {
        u[n - 1] = b - (b - b1).normalized() * w * 2.0;
    }
    p.add(Shape::line(u, Stroke::new(w, c)));
    if puntas[0] {
        punta(p, a1, a, w, c);
    }
    if puntas[1] {
        punta(p, b1, b, w, c);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn aligerar_conserva_la_forma() {
        let v: Vec<Pos2> = (0..100).map(|i| pos2(i as f32, if i < 50 { 0.0 } else { i as f32 - 50.0 })).collect();
        let a = aligera(&v, 0.3);
        assert!(a.len() < 6 && a[0] == v[0] && a[a.len() - 1] == v[99]);
        assert!(aligera(&[], 0.3).is_empty());
    }
    #[test]
    fn la_goma_parte_el_trazo() {
        let v = [pos2(0.0, 0.0), pos2(100.0, 0.0)];
        let t = recorta(&v, &[pos2(50.0, 0.0)], 10.0).unwrap();
        assert_eq!(t.len(), 2);
        assert!((t[0][t[0].len() - 1].x - 39.0).abs() < 3.0 && (t[1][0].x - 61.0).abs() < 3.0);
        assert!(recorta(&v, &[pos2(50.0, 40.0)], 10.0).is_none());
        assert!(recorta(&v, &[pos2(50.0, 0.0)], 80.0).unwrap().is_empty());
    }
    #[test]
    fn dentro_del_lazo() {
        let v = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0)];
        assert!(dentro(pos2(5.0, 5.0), &v) && !dentro(pos2(15.0, 5.0), &v));
    }
}
