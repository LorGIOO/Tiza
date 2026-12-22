//! Tinta: bolígrafo, marcador, flecha y tiza. La tiza es una cinta con grano, irregular en los
//! bordes y más tenue donde la mano va deprisa.
use crate::modelo::Tinta;
use egui::{Color32, ColorImage, Mesh, Painter, Pos2, Shape, Stroke, TextureHandle, TextureOptions, Vec2, pos2};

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
    if ti == Tinta::Marcador {
        p.add(Shape::line(s, Stroke::new(w, c.gamma_multiply(0.42))));
        return;
    }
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
