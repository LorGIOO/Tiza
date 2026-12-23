//! Tinta: bolígrafo, marcador, flecha y tiza. La tiza es una cinta con grano, irregular en los
//! bordes y más tenue donde la mano va deprisa.
use crate::modelo::Tinta;
use egui::{Color32, ColorImage, Mesh, Painter, Pos2, Shape, Stroke, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::hash::{Hash as _, Hasher as _};
use std::sync::{Arc, Mutex};

const W: usize = 1024;
const H: usize = 96;

fn azar(x: i64, y: i64, s: u64) -> f32 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ s.wrapping_mul(0x1656_67B1_9E37_79F9);
    h = (h ^ (h >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}
/// Ruido suave que se repite cada `px` celdas en horizontal.
fn ruido(x: f32, y: f32, px: i64, s: u64) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (a, b) = (x - i, y - j);
    let (a, b) = (a * a * (3.0 - 2.0 * a), b * b * (3.0 - 2.0 * b));
    let q = |di: i64, dj: i64| azar((i as i64 + di).rem_euclid(px), j as i64 + dj, s);
    (q(0, 0) * (1.0 - a) + q(1, 0) * a) * (1.0 - b) + (q(0, 1) * (1.0 - a) + q(1, 1) * a) * b
}
/// Opacidad del grano de tiza, de 0 a 255. Se repite sin costura a lo largo.
pub(crate) fn grano() -> &'static [u8] {
    static G: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    G.get_or_init(|| {
        let mut o = Vec::with_capacity(W * H);
        for y in 0..H {
            let v = (y as f32 + 0.5) / H as f32;
            for x in 0..W {
                let (fx, fy) = (x as f32, y as f32);
                // Poro fino de la pizarra, manchas y vetas en el sentido del trazo.
                let fino = ruido(fx / 2.0, fy / 2.0, 512, 1);
                let medio = ruido(fx / 6.0 * (6.0 * 171.0 / 1024.0), fy / 6.0, 171, 2);
                let veta = ruido(fx / 32.0, fy / 3.0, 32, 3);
                let mancha = ruido(fx / 64.0, fy / 24.0, 16, 4);
                let n = fino * 0.44 + medio * 0.26 + veta * 0.18 + mancha * 0.12;
                // El borde se deshace.
                let borde = (2.0 * (v - 0.5)).abs() + (ruido(fx / 8.0, if v < 0.5 { 0.0 } else { 9.0 }, 128, 5) - 0.5) * 0.36;
                let corte = 0.33 + 0.55 * ((borde - 0.58) / 0.42).clamp(0.0, 1.3);
                let a = ((n - corte) / 0.13).clamp(0.0, 1.0);
                o.push((a * 255.0) as u8);
            }
        }
        o
    })
}
/// Opacidad del grano en coordenadas de textura.
pub(crate) fn muestra(u: f32, v: f32) -> f32 {
    let x = ((u.rem_euclid(1.0)) * W as f32) as usize % W;
    let y = ((v.clamp(0.0, 1.0)) * (H - 1) as f32) as usize;
    f32::from(grano().get(y * W + x).copied().unwrap_or(0)) / 255.0
}
fn textura(ctx: &egui::Context) -> TextureHandle {
    let id = egui::Id::unique("grano_tiza");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let img = ColorImage::new([W, H], grano().iter().map(|a| Color32::from_rgba_premultiplied(*a, *a, *a, *a)).collect());
    let t = ctx.load_texture("tiza", img, TextureOptions { wrap_mode: egui::TextureWrapMode::MirroredRepeat, mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR });
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}
/// Curva suave por los puntos de un trazo a mano.
pub(crate) fn suave(v: &[Pos2]) -> Vec<Pos2> {
    if v.len() < 3 {
        return v.to_vec();
    }
    let mut o = vec![v[0]];
    for i in 0..v.len() - 1 {
        let (p0, p1, p2, p3) = (v[i.saturating_sub(1)], v[i], v[i + 1], v[(i + 2).min(v.len() - 1)]);
        let n = ((p2 - p1).length() / 4.0).clamp(1.0, 10.0) as usize;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let (a, b, c, d) = (p0.to_vec2(), p1.to_vec2(), p2.to_vec2(), p3.to_vec2());
            o.push((0.5 * (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t)).to_pos2());
        }
    }
    o
}
/// Cinta de tiza: dos pasadas, el trazo y el polvo que deja alrededor. `z` es el aumento con el
/// que se mira, para que el grano no cambie al acercarse.
pub(crate) fn cinta(v: &[Pos2], w: f32, z: f32, c: Color32) -> Mesh {
    let mut m = Mesh::default();
    let Some(a) = v.first().copied() else { return m };
    let mut s = suave(v);
    if s.len() < 2 || s.iter().all(|q| q.distance(a) < 0.3) {
        s = vec![a - Vec2::X * w * 0.35, a + Vec2::X * w * 0.35];
    }
    // Puntos repartidos con regularidad: ni huecos ni pliegues en las curvas cerradas.
    let paso = (w * 0.22).clamp(1.5, 9.0);
    let mut u = vec![s[0]];
    let mut falta = paso;
    for q in s.windows(2) {
        let (mut p, d) = (q[0], q[1] - q[0]);
        let mut l = d.length();
        let d = if l > 0.0 { d / l } else { Vec2::X };
        while l >= falta {
            p += d * falta;
            l -= falta;
            falta = paso;
            u.push(p);
        }
        falta -= l;
        if u.len() > 60_000 {
            break;
        }
    }
    if let Some(f) = s.last() {
        u.push(*f);
    }
    if let [p, q, ..] = u[..] {
        u.insert(0, p - (q - p).normalized() * w * 0.22);
    }
    if let [.., p, q] = u[..] {
        u.push(q + (q - p).normalized() * w * 0.22);
    }
    let n = u.len();
    // Velocidad de la mano en cada punto: los puntos originales van a ritmo constante.
    let medio = (v.windows(2).map(|q| q[0].distance(q[1])).sum::<f32>() / v.len().max(1) as f32 / z).max(0.1);
    let suma: f32 = v.iter().take(4).map(|p| p.x / z * 0.37 + p.y / z * 0.71).sum();
    let semilla = suma.abs() as u64;
    let ligero = (1.0 - (medio - 6.0) / 60.0).clamp(0.72, 1.0);
    for (ancho, alfa, desfase) in [(1.55, 0.13, 0.41), (1.0, 0.94, 0.0f32)] {
        let base = m.vertices.len() as u32;
        let mut l = 0.0;
        for i in 0..n {
            if i > 0 {
                l += u[i].distance(u[i - 1]);
            }
            let d = (u[(i + 1).min(n - 1)] - u[i.saturating_sub(1)]).normalized();
            let d = if d.is_finite() { d } else { Vec2::X };
            let k = l / z;
            let tiembla = ruido(k / 14.0, 0.0, 1 << 30, semilla ^ 7);
            let punta = if i == 0 || i + 1 == n { 0.72 } else { 1.0 };
            let ww = w * ancho * (0.88 + 0.24 * tiembla) * punta / 2.0;
            let presion = 0.8 + 0.28 * ruido(k / 46.0, 3.0, 1 << 30, semilla ^ 11);
            let col = c.gamma_multiply((alfa * presion * ligero).min(1.0));
            // Una vuelta de textura cada 10,7 anchos deja el grano sin estirar.
            let tu = l / (w.max(0.5) * W as f32 / H as f32) + desfase + azar(semilla as i64, 1, 5);
            let nn = d.rot90() * ww;
            m.vertices.push(egui::epaint::Vertex { pos: u[i] + nn, uv: pos2(tu, 0.0), color: col });
            m.vertices.push(egui::epaint::Vertex { pos: u[i] - nn, uv: pos2(tu, 1.0), color: col });
            if i > 0 {
                let b = base + 2 * i as u32;
                m.indices.extend([b - 2, b - 1, b, b - 1, b + 1, b]);
            }
        }
    }
    m
}
pub(crate) fn punta(p: &Painter, a: Pos2, b: Pos2, w: f32, c: Color32) {
    let d = (b - a).normalized();
    if !d.is_finite() || d == Vec2::ZERO {
        return;
    }
    let l = 7.0 + w * 2.6;
    let n = d.rot90() * l * 0.42;
    p.add(Shape::convex_polygon(vec![b, b - d * l + n, b - d * l - n], c, Stroke::NONE));
}
/// Lo que cubre una pasada de marcador: una sola mancha aunque el trazo vuelva sobre sí mismo.
struct Mancha {
    /// Contornos de cada pieza: el de fuera y sus huecos.
    piezas: Vec<Vec<Vec<Pos2>>>,
    puntos: Vec<Pos2>,
    indices: Vec<u32>,
}
fn mancha(v: &[Pos2], w: f32) -> Mancha {
    use i_overlay::mesh::float::outline::offset::OutlineOffset;
    use i_overlay::mesh::float::stroke::offset::StrokeOffset;
    use i_overlay::mesh::float::style::{LineJoin, OutlineStyle, StrokeStyle};
    use i_triangle::float::triangulatable::Triangulatable;
    let mut s: Vec<[f32; 2]> = suave(v).iter().map(|p| [p.x, p.y]).collect();
    s.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.05);
    if let [a] = s[..] {
        s = vec![[a[0] - w * 0.2, a[1]], [a[0] + w * 0.2, a[1]]];
    }
    // Punta plana con las esquinas matadas, como la de un marcador de verdad.
    let r = w * 0.16;
    let trazo = s.stroke(StrokeStyle::new(w - 2.0 * r).line_join(LineJoin::Round(0.25)), false);
    let forma = trazo.outline(&OutlineStyle::new(r).line_join(LineJoin::Round(0.35)));
    let m = forma.triangulate().to_triangulation::<u32>();
    let pp = |q: &[f32; 2]| pos2(q[0], q[1]);
    Mancha { piezas: forma.iter().map(|f| f.iter().map(|c| c.iter().map(pp).collect()).collect()).collect(), puntos: m.points.iter().map(pp).collect(), indices: m.indices }
}
impl Mancha {
    fn malla(&self, o: Vec2, z: f32, w: f32, c: Color32) -> Mesh {
        let mut m = Mesh::default();
        let a = |p: Pos2| (p.to_vec2() * z + o).to_pos2();
        for p in &self.puntos {
            m.colored_vertex(a(*p), c);
        }
        m.indices.extend(&self.indices);
        let carga = c.gamma_multiply(0.3);
        let hondo = (w * z * 0.13).clamp(0.8, 7.0);
        for k in self.piezas.iter().flatten() {
            let n = k.len();
            if n < 3 {
                continue;
            }
            let area: f32 = self.piezas.iter().find(|p| p.iter().any(|q| std::ptr::eq(q, k))).and_then(|p| p.first()).map_or(0.0, |f| (0..f.len()).map(|i| f[i].x * f[(i + 1) % f.len()].y - f[(i + 1) % f.len()].x * f[i].y).sum());
            let sg = if area > 0.0 { 1.0 } else { -1.0 };
            let base = m.vertices.len() as u32;
            for i in 0..n {
                let (p, q, r) = (k[(i + n - 1) % n], k[i], k[(i + 1) % n]);
                let nn = |d: Vec2| vec2(d.y, -d.x).normalized() * sg;
                let (n1, n2) = (nn(q - p), nn(r - q));
                let u = (n1 + n2).normalized();
                let u = if u.is_finite() && u != Vec2::ZERO { u / u.dot(n1).max(0.5) } else { n1 };
                let q = a(q);
                // Hacia fuera se difumina un píxel; hacia dentro la tinta se carga en el borde.
                m.colored_vertex(q + u, Color32::TRANSPARENT);
                m.colored_vertex(q, c);
                m.colored_vertex(q, carga);
                m.colored_vertex(q - u * hondo, Color32::TRANSPARENT);
                let (b, d) = (base + 4 * i as u32, base + 4 * ((i + 1) % n) as u32);
                m.indices.extend([b, b + 1, d, b + 1, d + 1, d, b + 2, b + 3, d + 2, b + 3, d + 3, d + 2]);
            }
        }
        m
    }
    /// Contorno de una sola línea, con los huecos unidos por un corte, para pasarlo a vectores.
    fn camino(&self, o: Vec2, z: f32) -> Vec<Vec<Pos2>> {
        self.piezas
            .iter()
            .filter_map(|f| {
                let (fuera, huecos) = f.split_first()?;
                let mut v = fuera.clone();
                for h in huecos {
                    let (_, i, j) = v.iter().enumerate().flat_map(|(i, a)| h.iter().enumerate().map(move |(j, b)| (a.distance_sq(*b), i, j))).min_by(|a, b| a.0.total_cmp(&b.0))?;
                    let mut n = v[..=i].to_vec();
                    n.extend(h[j..].iter().chain(&h[..=j]));
                    n.extend(&v[i..]);
                    v = n;
                }
                Some(v.into_iter().map(|p| (p.to_vec2() * z + o).to_pos2()).collect())
            })
            .collect()
    }
}
/// Transparencia del marcador: deja leer lo que hay debajo sin apagarse.
pub(crate) fn de_marcador(c: Color32, clara: bool) -> Color32 {
    c.gamma_multiply(if clara { 0.46 } else { 0.58 })
}
/// Pinta una pasada de marcador. Los puntos van en la pizarra; `o` y `z` la llevan a la pantalla.
pub(crate) fn marcador(p: &Painter, v: &[Pos2], w: f32, o: Vec2, z: f32, c: Color32, exporta: bool) {
    type Guardadas = Arc<Mutex<HashMap<u64, (u64, Arc<Mancha>)>>>;
    let Some(v0) = v.first() else { return };
    let w = w.max(0.5);
    // Con los puntos relativos al primero, la forma vale aunque el trazo se mueva de sitio.
    let u: Vec<Pos2> = v.iter().map(|q| (*q - *v0).to_pos2()).collect();
    let o = o + v0.to_vec2() * z;
    let mut h = std::hash::DefaultHasher::new();
    w.to_bits().hash(&mut h);
    u.iter().for_each(|q| (q.x.to_bits(), q.y.to_bits()).hash(&mut h));
    let (k, n) = (h.finish(), p.ctx().cumulative_pass_nr());
    let g: Guardadas = p.ctx().data_mut(|d| d.get_temp_mut_or_default::<Guardadas>(egui::Id::unique("manchas")).clone());
    let Ok(mut g) = g.lock() else { return };
    if g.len() > 1500 {
        g.retain(|_, x| n.saturating_sub(x.0) < 240);
    }
    let x = g.entry(k).or_insert_with(|| (n, Arc::new(mancha(&u, w))));
    x.0 = n;
    let m = x.1.clone();
    drop(g);
    if exporta {
        for v in m.camino(o, z) {
            p.add(Shape::convex_polygon(v, c, Stroke::NONE));
        }
    } else {
        p.add(Shape::mesh(m.malla(o, z, w, c)));
    }
}
/// Pinta un trazo con puntos ya en pantalla y grosor `w` en pantalla.
pub(crate) fn trazo(p: &Painter, v: &[Pos2], ti: Tinta, c: Color32, w: f32, z: f32) {
    let w = w.max(0.6);
    let Some(a) = v.first().copied() else { return };
    if ti == Tinta::Tiza {
        let mut m = cinta(v, w, z, c);
        m.texture_id = textura(p.ctx()).id();
        p.add(Shape::mesh(m));
        return;
    }
    if v.len() == 1 {
        p.circle_filled(a, w / 2.0, c);
        return;
    }
    let s = suave(v);
    if let Some(b) = s.last().copied() {
        p.circle_filled(a, w / 2.0, c);
        if ti == Tinta::Flecha {
            // La punta mira hacia donde iba el trazo, no al último temblor de la mano.
            let atras = s.iter().rev().find(|q| q.distance(b) > 12.0).copied().unwrap_or(a);
            punta(p, atras, b + (b - atras).normalized() * w, w, c);
        } else {
            p.circle_filled(b, w / 2.0, c);
        }
    }
    p.add(Shape::line(s, Stroke::new(w, c)));
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn el_marcador_es_una_mancha_sin_solapes() {
        // Un ocho: se cruza y deja huecos.
        let v: Vec<Pos2> = (0..80).map(|i| i as f32 / 79.0 * std::f32::consts::TAU).map(|t| pos2(100.0 * t.sin(), 60.0 * (2.0 * t).sin())).collect();
        let m = mancha(&v, 12.0);
        assert_eq!((m.piezas.len(), m.piezas[0].len()), (1, 3));
        let area: f32 = m.indices.chunks(3).map(|t| { let [a, b, c] = [0, 1, 2].map(|k| m.puntos[t[k] as usize]); ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0 }).sum();
        let largo: f32 = suave(&v).windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!(area > largo * 9.0 && area < largo * 12.5, "{area} {largo}");
        assert_eq!(m.camino(Vec2::ZERO, 1.0).len(), 1);
        for v in [vec![pos2(3.0, 3.0)], vec![pos2(1.0, 1.0); 4]] {
            assert!(!mancha(&v, 8.0).indices.is_empty());
        }
    }
    #[test]
    fn la_tiza_tiene_grano_y_bordes_rotos() {
        let g = grano();
        assert_eq!(g.len(), W * H);
        let fila = |y: usize| g[y * W..(y + 1) * W].iter().map(|a| f32::from(*a)).sum::<f32>() / W as f32 / 255.0;
        assert!(fila(H / 2) > 0.55 && fila(H / 2) < 0.97, "centro {}", fila(H / 2));
        assert!(fila(0) < 0.12, "borde {}", fila(0));
        for v in [vec![], vec![pos2(1.0, 1.0)], vec![pos2(1.0, 1.0); 3], (0..50).map(|i| pos2(i as f32 * 3.0, 0.0)).collect()] {
            let m = cinta(&v, 8.0, 1.0, Color32::WHITE);
            assert!(m.is_valid() && m.vertices.iter().all(|v| v.pos.is_finite() && v.uv.is_finite()));
            assert_eq!(m.is_empty(), v.is_empty());
        }
    }
}
