//! Forma de las flechas: por dónde pasa un conector y cómo se dobla cualquiera de ellas a mano.
use crate::lienzo::{Gesto, cerca_de, dist};
use crate::modelo::{Cosa, Extremo, Item, Tinta, a2, v};
use crate::pizarra::Pizarra;
use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// De dónde se tira para darle forma a una flecha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tira {
    /// Un punto por el que ya pasa.
    Vertice(usize),
    /// Un punto nuevo en ese tramo.
    Nuevo(usize),
    /// Un tramo entero de un codo, que se desplaza de lado.
    Tramo(usize),
    /// Una flecha a mano, desde esa parte de su largo.
    Mano(f32),
}
/// Trozos en que se dibuja cada tramo curvo.
const N: usize = 32;

fn cubica(a: Pos2, c: Pos2, d: Pos2, b: Pos2) -> impl Iterator<Item = Pos2> {
    (0..=N).map(|i| i as f32 / N as f32).map(move |t| {
        let u = 1.0 - t;
        (a.to_vec2() * u * u * u + c.to_vec2() * 3.0 * u * u * t + d.to_vec2() * 3.0 * u * t * t + b.to_vec2() * t * t * t).to_pos2()
    })
}
/// Curva que pasa por todos los puntos. Sale y llega con esas direcciones, si las hay.
fn curva(p: &[Pos2], da: Option<Vec2>, db: Option<Vec2>) -> Vec<Pos2> {
    let n = p.len();
    let dir = |i: usize| {
        let d = if i == 0 {
            da.unwrap_or(p[1] - p[0])
        } else if i + 1 == n {
            db.map_or(p[i] - p[i - 1], |d| -d)
        } else {
            (p[i] - p[i - 1]).normalized() + (p[i + 1] - p[i]).normalized()
        };
        d.normalized()
    };
    let mut o = vec![];
    for i in 0..n - 1 {
        let k = p[i].distance(p[i + 1]) * 0.38;
        o.extend(cubica(p[i], p[i] + dir(i) * k, p[i + 1] - dir(i + 1) * k, p[i + 1]).skip(usize::from(i > 0)));
    }
    o
}
/// Quita los puntos que no hacen esquina.
fn esquinas(v: Vec<Pos2>) -> Vec<Pos2> {
    let mut o: Vec<Pos2> = Vec::with_capacity(v.len());
    for q in v {
        if o.last().is_some_and(|a| a.distance(q) < 0.01) {
            continue;
        }
        if let [.., a, b] = o.as_slice()
            && dist(*b, *a, q) < 0.05
        {
            o.pop();
        }
        o.push(q);
    }
    o
}
/// Un codo por los puntos dados: siempre en horizontal y vertical, aunque los extremos se hayan movido.
fn codo(a: Pos2, da: Vec2, pasos: &[Pos2], b: Pos2, db: Vec2) -> Vec<Pos2> {
    let mut p = pasos.to_vec();
    if let Some(q) = p.first_mut() {
        if da.x != 0.0 { q.y = a.y } else { q.x = a.x }
    }
    if let Some(q) = p.last_mut() {
        if db.x != 0.0 { q.y = b.y } else { q.x = b.x }
    }
    let mut o = vec![a];
    let mut tumbado = da.x != 0.0;
    for q in p.into_iter().chain([b]) {
        let u = o[o.len() - 1];
        if (u.x - q.x).abs() > 0.05 && (u.y - q.y).abs() > 0.05 {
            o.push(if tumbado { pos2(q.x, u.y) } else { pos2(u.x, q.y) });
        }
        let w = o[o.len() - 1];
        tumbado = (w.x - q.x).abs() <= (w.y - q.y).abs();
        o.push(q);
    }
    esquinas(o)
}
/// Codo de siempre, sin puntos puestos a mano.
fn codo_solo(a: Pos2, da: Vec2, b: Pos2, db: Vec2) -> Vec<Pos2> {
    let (p, q) = (a + da * 22.0, b + db * 22.0);
    let mut v = vec![a, p];
    match (da.x != 0.0, db.x != 0.0) {
        (true, true) => {
            // En horizontal los dos: codo a media distancia, o rodeo si se dan la espalda.
            if (q.x - p.x) * da.x >= 0.0 && (p.x - q.x) * db.x >= 0.0 {
                let m = (p.x + q.x) / 2.0;
                v.extend([pos2(m, p.y), pos2(m, q.y)]);
            } else {
                let m = (p.y + q.y) / 2.0;
                v.extend([pos2(p.x, m), pos2(q.x, m)]);
            }
        }
        (false, false) => {
            if (q.y - p.y) * da.y >= 0.0 && (p.y - q.y) * db.y >= 0.0 {
                let m = (p.y + q.y) / 2.0;
                v.extend([pos2(p.x, m), pos2(q.x, m)]);
            } else {
                let m = (p.x + q.x) / 2.0;
                v.extend([pos2(m, p.y), pos2(m, q.y)]);
            }
        }
        (true, false) => v.push(if (q.x - p.x) * da.x >= 0.0 { pos2(q.x, p.y) } else { pos2(p.x, q.y) }),
        (false, true) => v.push(if (q.y - p.y) * da.y >= 0.0 { pos2(p.x, q.y) } else { pos2(q.x, p.y) }),
    }
    v.extend([q, b]);
    esquinas(v)
}
/// Desplaza de lado un tramo de un codo. Los de los extremos salen antes un poco rectos.
fn corre(v: &[Pos2], k: usize, d: Vec2) -> Vec<Pos2> {
    let (Some(&p), Some(&q)) = (v.get(k), v.get(k + 1)) else { return v.to_vec() };
    let d = if (p.y - q.y).abs() <= (p.x - q.x).abs() { vec2(0.0, d.y) } else { vec2(d.x, 0.0) };
    let sale = (q - p).normalized() * (p.distance(q) / 3.0).min(22.0);
    let mut o = v[..k].to_vec();
    if k == 0 {
        o.extend([p, p + sale, p + sale + d]);
    } else {
        o.push(p + d);
    }
    if k + 2 == v.len() {
        o.extend([q - sale + d, q - sale, q]);
    } else {
        o.push(q + d);
    }
    o.extend(v.iter().skip(k + 2));
    esquinas(o)
}
/// Estira una flecha a mano desde una parte de su largo; el resto la sigue.
fn estira(v: &[Pos2], de: f32, d: Vec2) -> Vec<Pos2> {
    use std::f32::consts::FRAC_PI_2;
    let largo: f32 = v.windows(2).map(|w| w[0].distance(w[1])).sum();
    let trozos = (24 / (v.len() - 1).max(1)).max(1);
    let mut densos = vec![v[0]];
    for w in v.windows(2) {
        densos.extend((1..=trozos).map(|k| w[0] + (w[1] - w[0]) * (k as f32 / trozos as f32)));
    }
    let mut s = 0.0;
    let mut antes = densos[0];
    densos
        .into_iter()
        .map(|q| {
            s += antes.distance(q);
            antes = q;
            let t = (s / largo.max(1e-6)).clamp(0.0, 1.0);
            let peso = if de <= 0.0 {
                1.0 - t
            } else if de >= 1.0 {
                t
            } else if t <= de {
                (FRAC_PI_2 * t / de).sin()
            } else {
                (FRAC_PI_2 * (1.0 - t) / (1.0 - de)).sin()
            };
            q + d * peso
        })
        .collect()
}
/// Punto a esa parte del largo.
fn a_lo_largo(v: &[Pos2], t: f32) -> Pos2 {
    let mut s = v.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * t;
    for w in v.windows(2) {
        let l = w[0].distance(w[1]);
        if s <= l && l > 0.0 {
            return w[0] + (w[1] - w[0]) * (s / l);
        }
        s -= l;
    }
    v.last().copied().unwrap_or(Pos2::ZERO)
}
/// Un conector o una flecha a mano: se ve por sus puntos y no por un recuadro.
pub(crate) fn es_flecha(i: &Item) -> bool {
    matches!(i.cosa, Cosa::Conector { .. } | Cosa::Trazo { tinta: Tinta::Flecha, .. })
}
fn puntos(i: &Item) -> Vec<Pos2> {
    if let Cosa::Trazo { pts, .. } = &i.cosa { pts.iter().map(|p| (v(i.pos) + v(*p)).to_pos2()).collect() } else { vec![] }
}

impl Pizarra {
    /// Los puntos de paso van contados desde el centro de los extremos, para acompañarlos cuando se mueven.
    fn centro(&self, a: &Extremo, b: &Extremo) -> Vec2 {
        (self.punto(a).to_vec2() + self.punto(b).to_vec2()) / 2.0
    }
    fn sentidos(&self, a: &Extremo, b: &Extremo) -> (Vec2, Vec2) {
        let (p, q) = (self.punto(a), self.punto(b));
        let libre = |d: Vec2| if d.x.abs() > d.y.abs() { vec2(d.x.signum(), 0.0) } else { vec2(0.0, d.y.signum()) };
        let de = |e: &Extremo, d: Vec2| if e.id.is_some() { crate::lienzo::sentido(e.lado) } else { libre(d) };
        (de(a, q - p), de(b, p - q))
    }
    /// Camino de un conector.
    pub fn trazado(&self, a: &Extremo, b: &Extremo, tipo: u8, pasos: &[[f32; 2]]) -> Vec<Pos2> {
        let (p, q) = (self.punto(a), self.punto(b));
        let (da, db) = self.sentidos(a, b);
        let c = self.centro(a, b);
        let pasos: Vec<Pos2> = pasos.iter().map(|x| (c + v(*x)).to_pos2()).collect();
        match tipo {
            0 => std::iter::once(p).chain(pasos).chain([q]).collect(),
            2 if pasos.is_empty() => {
                let k = (p.distance(q) * 0.45).clamp(24.0, 260.0);
                cubica(p, p + da * k, q + db * k, q).collect()
            }
            2 => {
                let v: Vec<Pos2> = std::iter::once(p).chain(pasos).chain([q]).collect();
                curva(&v, a.id.map(|_| da), b.id.map(|_| db))
            }
            _ if pasos.is_empty() => codo_solo(p, da, q, db),
            _ => codo(p, da, &pasos, q, db),
        }
    }
    /// De dónde se puede tirar de una flecha.
    pub fn tiradores(&self, i: &Item) -> Vec<(Pos2, Tira)> {
        let z = self.capa().zoom;
        match &i.cosa {
            Cosa::Trazo { .. } => {
                let v = puntos(i);
                [0.0, 0.25, 0.5, 0.75, 1.0].map(|t| (a_lo_largo(&v, t), Tira::Mano(t))).into()
            }
            Cosa::Conector { a, b, tipo, pasos, .. } => {
                let v = self.trazado(a, b, *tipo, pasos);
                if !matches!(tipo, 0 | 2) {
                    return v.windows(2).enumerate().filter(|(_, w)| v.len() == 2 || w[0].distance(w[1]) * z > 26.0).map(|(k, w)| (w[0] + (w[1] - w[0]) / 2.0, Tira::Tramo(k))).collect();
                }
                let c = self.centro(a, b);
                let n = if *tipo == 0 { 1 } else { N };
                let nuevos = v.chunks_exact(1).step_by(n).zip(v.iter().skip(n).step_by(n)).enumerate().filter(|(_, (a, b))| a[0].distance(**b) * z > 40.0);
                let nuevos = nuevos.map(|(k, (a, b))| (if n == 1 { a[0] + (*b - a[0]) / 2.0 } else { v[k * n + n / 2] }, Tira::Nuevo(k)));
                pasos.iter().enumerate().map(|(k, x)| ((c + crate::modelo::v(*x)).to_pos2(), Tira::Vertice(k))).chain(nuevos).collect()
            }
            _ => vec![],
        }
    }
    /// Lo que se dobla al tirar de una flecha por cualquier sitio.
    pub fn tira_en(&self, i: &Item, m: Pos2) -> Option<Tira> {
        let Cosa::Conector { a, b, tipo, pasos, .. } = &i.cosa else { return None };
        let v = self.trazado(a, b, *tipo, pasos);
        let (k, _) = v.windows(2).map(|w| dist(m, w[0], w[1])).enumerate().min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some(match tipo {
            0 => Tira::Nuevo(k),
            2 => Tira::Nuevo(k / N),
            _ => Tira::Tramo(k),
        })
    }
    /// Da forma a una flecha a partir de cómo estaba al empezar.
    pub fn dobla(&mut self, base: &Item, tira: Tira, m: Pos2, d: Vec2) {
        let tol = 5.0 / self.capa().zoom;
        match (&base.cosa, tira) {
            (Cosa::Trazo { .. }, Tira::Mano(t)) => {
                let v = puntos(base);
                if v.is_empty() {
                    return;
                }
                let v = estira(&v, t, d);
                let r = v.iter().fold(Rect::NOTHING, |r, q| r.union(Rect::from_min_max(*q, *q)));
                if let Some(i) = self.muta(base.id) {
                    (i.pos, i.tam) = (a2(r.min), [r.width(), r.height()]);
                    if let Cosa::Trazo { pts, .. } = &mut i.cosa {
                        *pts = v.iter().map(|q| a2((*q - r.min).to_pos2())).collect();
                    }
                }
            }
            (Cosa::Conector { a, b, tipo, pasos, .. }, _) => {
                let c = self.centro(a, b);
                let mut n = pasos.clone();
                match tira {
                    Tira::Tramo(k) => {
                        let v = corre(&self.trazado(a, b, *tipo, pasos), k, d);
                        n = v[1..v.len().saturating_sub(1).max(1)].iter().map(|q| a2(*q - c)).collect();
                    }
                    Tira::Vertice(k) | Tira::Nuevo(k) => {
                        if matches!(tira, Tira::Nuevo(_)) {
                            n.insert(k.min(n.len()), [0.0; 2]);
                        }
                        let ve = |j: Option<usize>, e: &Extremo| j.and_then(|j| n.get(j)).map_or_else(|| self.punto(e), |x| (c + v(*x)).to_pos2());
                        let mut m = m;
                        for q in [ve(k.checked_sub(1), a), ve(Some(k + 1), b)] {
                            // Se endereza cuando casi queda a la altura del punto de al lado.
                            if (m.x - q.x).abs() < tol {
                                m.x = q.x;
                            }
                            if (m.y - q.y).abs() < tol {
                                m.y = q.y;
                            }
                        }
                        if let Some(x) = n.get_mut(k) {
                            *x = a2(m - c);
                        }
                    }
                    Tira::Mano(_) => return,
                }
                if n.len() <= crate::modelo::PASOS && let Some(Cosa::Conector { pasos, .. }) = self.muta(base.id).map(|i| &mut i.cosa) {
                    *pasos = n;
                }
            }
            _ => {}
        }
    }
    /// Quita los puntos de paso que ya no cambian nada: así se deshace un doblez devolviéndolo a su sitio.
    pub fn limpia_pasos(&mut self, id: u64) {
        let tol = 5.0 / self.capa().zoom;
        let Some(Cosa::Conector { a, b, tipo, pasos, .. }) = self.item(id).map(|i| &i.cosa) else { return };
        if !matches!(tipo, 0 | 2) {
            return;
        }
        let c = self.centro(a, b);
        let mut n = pasos.clone();
        let mut k = 0;
        while k < n.len() {
            let x = n.remove(k);
            if !cerca_de((c + v(x)).to_pos2(), &self.trazado(a, b, *tipo, &n), tol) {
                n.insert(k, x);
                k += 1;
            }
        }
        if n != *pasos && let Some(Cosa::Conector { pasos, .. }) = self.muta(id).map(|i| &mut i.cosa) {
            *pasos = n;
        }
    }
    /// Si lo elegido está por delante de todo, por detrás de todo o entre medias.
    pub fn altura(&self) -> Option<bool> {
        let v = self.items();
        let n = self.sel.len();
        let todos = |mut i: Box<dyn Iterator<Item = &std::sync::Arc<Item>> + '_>| i.all(|x| self.sel.contains(&x.id));
        if todos(Box::new(v.iter().rev().take(n))) {
            Some(true)
        } else if todos(Box::new(v.iter().take(n))) {
            Some(false)
        } else {
            None
        }
    }
    pub(crate) fn dobla_gesto(&mut self, id: u64, tira: Tira, m: Pos2) {
        if self.movido && let Some(base) = self.base.first().cloned() {
            if self.item(id).is_some_and(|i| *i == base) {
                self.recuerda();
            }
            self.dobla(&base, tira, m, m - self.inicio);
        }
        self.gesto = Gesto::Dobla { id, tira };
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::AUTO;
    fn recta(v: &[Pos2]) -> bool {
        v.windows(2).all(|w| (w[0].x - w[1].x).abs() < 0.06 || (w[0].y - w[1].y).abs() < 0.06)
    }
    #[test]
    fn el_conector_en_codo_sale_y_llega_de_frente() {
        let v = codo_solo(pos2(0.0, 0.0), vec2(1.0, 0.0), pos2(200.0, 100.0), vec2(-1.0, 0.0));
        assert_eq!((v[0], v[v.len() - 1]), (pos2(0.0, 0.0), pos2(200.0, 100.0)));
        assert!(recta(&v));
        // Dándose la espalda, rodea en vez de atravesar.
        let v = codo_solo(pos2(0.0, 0.0), vec2(-1.0, 0.0), pos2(200.0, 100.0), vec2(1.0, 0.0));
        assert!(v[1].x < 0.0 && v[v.len() - 2].x > 200.0);
    }
    fn con(tipo: u8) -> (Pizarra, u64) {
        let mut z = Pizarra::default();
        let e = |x: f32, y: f32| Extremo { id: None, lado: 0, p: [x, y] };
        let id = z.agrega(Rect::ZERO, Cosa::Conector { a: e(0.0, 0.0), b: e(300.0, 0.0), tipo, puntas: [false, true], color: AUTO, grosor: 2.0, pasos: vec![] });
        (z, id)
    }
    fn camino(z: &Pizarra, id: u64) -> Vec<Pos2> {
        let Some(Cosa::Conector { a, b, tipo, pasos, .. }) = z.item(id).map(|i| &i.cosa) else { panic!() };
        z.trazado(a, b, *tipo, pasos)
    }
    #[test]
    fn un_conector_se_dobla_y_se_endereza() {
        for tipo in [0, 2] {
            let (mut z, id) = con(tipo);
            let base = z.item(id).unwrap().clone();
            z.dobla(&base, Tira::Nuevo(0), pos2(150.0, 80.0), Vec2::ZERO);
            assert!(cerca_de(pos2(150.0, 80.0), &camino(&z, id), 0.5));
            // Moverlo se lleva el doblez.
            z.mueve(id, vec2(10.0, 20.0));
            assert!(cerca_de(pos2(160.0, 100.0), &camino(&z, id), 0.5));
            let base = z.item(id).unwrap().clone();
            assert_eq!(z.tiradores(&base).len(), 3);
            z.dobla(&base, Tira::Vertice(0), pos2(160.0, 21.0), Vec2::ZERO);
            z.limpia_pasos(id);
            assert!(matches!(&z.item(id).unwrap().cosa, Cosa::Conector { pasos, .. } if pasos.is_empty()));
        }
    }
    #[test]
    fn el_codo_sigue_recto_al_doblarlo_y_al_mover_sus_extremos() {
        let (mut z, id) = con(1);
        let base = z.item(id).unwrap().clone();
        assert_eq!(camino(&z, id).len(), 2);
        z.dobla(&base, Tira::Tramo(0), pos2(150.0, 60.0), vec2(5.0, 60.0));
        let v = camino(&z, id);
        assert!(v.len() == 6 && recta(&v) && cerca_de(pos2(150.0, 60.0), &v, 0.1), "{v:?}");
        if let Some(Cosa::Conector { b, .. }) = z.muta(id).map(|i| &mut i.cosa) {
            b.p = [340.0, 90.0];
        }
        let v = camino(&z, id);
        assert!(recta(&v) && v[v.len() - 1] == pos2(340.0, 90.0), "{v:?}");
    }
    #[test]
    fn la_flecha_a_mano_se_curva_sin_soltar_los_extremos() {
        let v = estira(&[pos2(0.0, 0.0), pos2(100.0, 0.0)], 0.5, vec2(0.0, 40.0));
        assert!(v[0].distance(pos2(0.0, 0.0)) < 0.01 && v[v.len() - 1].distance(pos2(100.0, 0.0)) < 0.01);
        assert!(cerca_de(pos2(50.0, 40.0), &v, 0.5));
    }
}
