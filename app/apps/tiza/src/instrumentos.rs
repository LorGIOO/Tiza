//! Regla, escuadras, transportador y compás, para dibujar sobre la pizarra con medidas reales.
use crate::lienzo::Cam;
use crate::modelo::CM;
use crate::theme::{self, Tokens};
use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2, vec2};
use std::f32::consts::{PI, TAU};

/// Regla (0), escuadra (1), cartabón (2) o transportador (3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Regla {
    pub clase: u8,
    /// Centro, en la pizarra.
    pub c: Pos2,
    pub a: f32,
}
const LARGO: f32 = 660.0;
const ALTO: f32 = 62.0;
const RADIO: f32 = 190.0;
impl Regla {
    pub fn nueva(clase: u8, c: Pos2) -> Regla {
        Regla { clase, c, a: 0.0 }
    }
    /// Contorno en pantalla. Mide siempre lo mismo a la vista; lo que cambia es su escala.
    fn contorno(&self, cam: &Cam) -> Vec<Pos2> {
        let v: Vec<Vec2> = match self.clase {
            0 => vec![vec2(-LARGO / 2.0, -ALTO / 2.0), vec2(LARGO / 2.0, -ALTO / 2.0), vec2(LARGO / 2.0, ALTO / 2.0), vec2(-LARGO / 2.0, ALTO / 2.0)],
            1 => vec![vec2(-150.0, 150.0), vec2(270.0, 150.0), vec2(-150.0, -270.0)],
            2 => vec![vec2(-190.0, 120.0), vec2(330.0, 120.0), vec2(-190.0, 120.0 - 520.0 * 0.577_35)],
            _ => (0..=48).map(|i| Vec2::angled(PI + PI * i as f32 / 48.0) * RADIO).chain([vec2(RADIO, 26.0), vec2(-RADIO, 26.0)]).collect(),
        };
        let r = egui::emath::Rot2::from_angle(self.a);
        let c = cam.a(self.c);
        v.into_iter().map(|q| c + r * q).collect()
    }
    pub fn dentro(&self, cam: &Cam, q: Pos2) -> bool {
        crate::lienzo::dentro(q, &self.contorno(cam))
    }
    /// Lejos del centro, arrastrar gira.
    pub fn gira(&self, cam: &Cam, q: Pos2) -> bool {
        q.distance(cam.a(self.c)) > if self.clase == 3 { 130.0 } else { 175.0 }
    }
    /// Borde sobre el que se apoya el lápiz: punto y dirección en la pizarra.
    pub fn borde(&self, cam: &Cam, q: Pos2) -> Option<(Pos2, Vec2)> {
        let v = self.contorno(cam);
        let n = v.len();
        let lados: Vec<usize> = if self.clase == 3 { vec![n - 2] } else { (0..n).collect() };
        lados.into_iter().map(|i| (v[i], v[(i + 1) % n])).filter_map(|(a, b)| {
            let d = (b - a).normalized();
            let (x, y) = ((q - a).dot(d), (q - a).dot(d.rot90()));
            (y.abs() < 14.0 && x > -10.0 && x < a.distance(b) + 10.0).then_some((y.abs(), a, d))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, a, d)| (cam.de(a), d))
    }
    pub fn pinta(&self, p: &Painter, cam: &Cam, t: &Tokens) {
        let v = self.contorno(cam);
        let borde = Stroke::new(1.0, t.text_dim.gamma_multiply(0.8));
        let relleno = if t.dark { Color32::from_rgba_unmultiplied(120, 120, 116, 46) } else { Color32::from_rgba_unmultiplied(150, 150, 144, 60) };
        p.add(Shape::convex_polygon(v.clone(), relleno, borde));
        let r = egui::emath::Rot2::from_angle(self.a);
        let c = cam.a(self.c);
        let tinta = t.text.gamma_multiply(0.75);
        let fino = Stroke::new(1.0, tinta);
        let texto = |q: Pos2, s: String, z: f32| {
            let g = p.layout_no_wrap(s, theme::regular(z), tinta);
            // El rótulo se lee siempre del derecho.
            let a = if self.a.cos() < -0.01 { self.a + PI } else { self.a };
            let m = egui::emath::Rot2::from_angle(a) * (g.size() / 2.0);
            p.add(egui::epaint::TextShape::new(q - m, g, tinta).with_angle(a));
        };
        if self.clase == 3 {
            for g in 0..=180 {
                let d = Vec2::angled(PI + (g as f32).to_radians());
                let k = if g % 10 == 0 { 15.0 } else if g % 5 == 0 { 11.0 } else { 6.0 };
                p.line_segment([c + r * (d * RADIO), c + r * (d * (RADIO - k))], fino);
                if g % 30 == 0 {
                    texto(c + r * (d * (RADIO - 27.0)), format!("{}", 180 - g), 11.0);
                }
            }
            p.line_segment([c - r * vec2(RADIO, 0.0), c + r * vec2(RADIO, 0.0)], fino);
            p.circle_stroke(c, 3.0, fino);
        } else {
            // Graduación en centímetros de la pizarra, a la escala con la que se mira.
            let mut paso = CM * cam.zoom / 10.0;
            let mut vale = 0.1f64;
            let mut k = 0;
            while paso < 5.5 {
                let f = if k % 3 == 1 { 2.5 } else { 2.0 };
                paso *= f;
                vale *= f64::from(f);
                k += 1;
            }
            while paso > 24.0 {
                paso /= 10.0;
                vale /= 10.0;
            }
            let (a, b, adentro) = match self.clase {
                0 => (v[0], v[1], -1.0),
                _ => (v[0], v[1], -1.0),
            };
            let d = (b - a).normalized();
            let n = d.rot90() * adentro;
            let largo = a.distance(b) - 12.0;
            let mut i = 0;
            while i as f32 * paso <= largo && i < 2000 {
                let q = a + d * (6.0 + i as f32 * paso);
                let h = if i % 10 == 0 { 15.0 } else if i % 5 == 0 { 11.0 } else { 6.5 };
                p.line_segment([q, q + n * h], fino);
                if i % 10 == 0 {
                    texto(q + n * 23.0 + d * if i == 0 { 3.0 } else { 0.0 }, crate::numero(vale * f64::from(i)), 10.5);
                }
                i += 1;
            }
            if self.clase == 0 {
                texto(c + r * vec2(LARGO / 2.0 - 22.0, ALTO / 2.0 - 12.0), "cm".into(), 10.0);
            }
        }
        let g = (-self.a.to_degrees()).rem_euclid(360.0).round() % 360.0 + 0.0;
        let o = if self.clase == 0 { c + r * vec2(0.0, 12.0) } else { c + r * vec2(0.0, if self.clase == 3 { -46.0 } else { 40.0 }) };
        texto(o, format!("{g}°"), 12.5);
    }
}

/// Qué parte del compás se arrastra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parte {
    /// La punta fija: mueve el compás entero.
    Aguja,
    /// La mina: gira y dibuja.
    Mina,
    /// La cabeza: abre y cierra, sin dibujar.
    Cabeza,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Compas {
    pub c: Pos2,
    /// Radio en la pizarra.
    pub r: f32,
    pub a: f32,
    /// Ángulo desde el que se está dibujando y lo recorrido.
    pub arco: Option<(f32, f32)>,
}
impl Compas {
    pub fn nuevo(c: Pos2) -> Compas {
        Compas { c, r: 3.0 * CM, a: 0.0, arco: None }
    }
    pub fn mina(&self) -> Pos2 {
        self.c + Vec2::angled(self.a) * self.r
    }
    /// La cabeza queda siempre hacia arriba, a la altura que dan las patas.
    fn cabeza(&self, cam: &Cam) -> Pos2 {
        let (a, b) = (cam.a(self.c), cam.a(self.mina()));
        let medio = a.distance(b) / 2.0;
        let h = (150.0f32.powi(2) - medio * medio).max(55.0 * 55.0).sqrt();
        let n = (b - a).normalized().rot90();
        let n = if !n.is_finite() || n == Vec2::ZERO { vec2(0.0, -1.0) } else if n.y > 0.0 || n.y == 0.0 && n.x < 0.0 { -n } else { n };
        a + (b - a) / 2.0 + n * h
    }
    pub fn parte(&self, cam: &Cam, q: Pos2) -> Option<Parte> {
        if q.distance(cam.a(self.mina())) < 13.0 {
            Some(Parte::Mina)
        } else if q.distance(self.cabeza(cam)) < 16.0 {
            Some(Parte::Cabeza)
        } else if q.distance(cam.a(self.c)) < 15.0 {
            Some(Parte::Aguja)
        } else {
            None
        }
    }
    /// Arrastra una parte de `antes` a `m`, en la pizarra. Con `salta`, ángulos y radios redondos.
    pub fn arrastra(&mut self, parte: Parte, antes: Pos2, m: Pos2, salta: bool) {
        match parte {
            Parte::Aguja => self.c += m - antes,
            Parte::Cabeza => {
                // Se abre con el movimiento de lado en el sentido de las patas.
                let d = Vec2::angled(self.a);
                let r = (self.r + (m - antes).dot(d) * 1.6).max(0.05 * CM);
                self.r = r;
            }
            Parte::Mina => {
                let mut a = (m - self.c).angle();
                if salta {
                    a = (a / (PI / 12.0)).round() * (PI / 12.0);
                }
                let mut d = a - self.a;
                d -= (d / TAU).round() * TAU;
                self.a += d;
                if let Some((_, x)) = &mut self.arco {
                    *x = (*x + d).clamp(-TAU, TAU);
                }
            }
        }
    }
    /// Puntos del arco dibujado, en la pizarra.
    pub fn puntos(&self, desde: f32, giro: f32, zoom: f32) -> Vec<Pos2> {
        let n = ((self.r * zoom * giro.abs() / 5.0) as usize).clamp(2, 600);
        (0..=n).map(|i| self.c + Vec2::angled(desde + giro * i as f32 / n as f32) * self.r).collect()
    }
    pub fn pinta(&self, p: &Painter, cam: &Cam, t: &Tokens, mina: Color32) {
        let (a, b, k) = (cam.a(self.c), cam.a(self.mina()), self.cabeza(cam));
        let metal = if t.dark { Color32::from_rgb(168, 167, 162) } else { Color32::from_rgb(110, 109, 104) };
        let sombra = Color32::from_black_alpha(if t.dark { 90 } else { 34 });
        let guia = Stroke::new(1.0, t.text_dim.gamma_multiply(0.45));
        p.extend(Shape::dashed_line(&self.puntos(0.0, TAU, cam.zoom).iter().map(|q| cam.a(*q)).collect::<Vec<_>>(), guia, 3.0, 5.0));
        p.line_segment([a, b], guia);
        for (o, w) in [(vec2(2.0, 4.0), 7.0), (Vec2::ZERO, 6.0)] {
            let c = if o == Vec2::ZERO { metal } else { sombra };
            for q in [a, b] {
                // Las patas se afinan hacia la punta.
                let d = (q - k).normalized();
                let n = d.rot90();
                let fin = q - d * 11.0;
                p.add(Shape::convex_polygon(vec![k + o + n * w / 2.0, k + o - n * w / 2.0, fin + o - n * 1.9, fin + o + n * 1.9], c, Stroke::NONE));
            }
        }
        for (q, c) in [(a, metal), (b, mina)] {
            let d = (q - k).normalized();
            let n = d.rot90() * 2.2;
            p.add(Shape::convex_polygon(vec![q, q - d * 11.5 + n, q - d * 11.5 - n], c, Stroke::NONE));
        }
        p.circle(k, 11.0, t.menu, Stroke::new(2.2, metal));
        p.circle_filled(k, 3.0, metal);
        p.line_segment([k + vec2(0.0, -11.0), k + vec2(0.0, -22.0)], Stroke::new(5.0, metal));
        p.circle_stroke(b, 12.0, guia);
        let mut s = format!("r = {} cm", crate::numero(f64::from((self.r / CM * 100.0).round() / 100.0)));
        if let Some((_, x)) = self.arco {
            s = format!("{s}   {}°", x.abs().to_degrees().round());
        }
        let g = p.layout_no_wrap(s, theme::medium(12.0), t.text);
        let caja = egui::Rect::from_center_size(a + (b - a) / 2.0 + vec2(0.0, 18.0), g.size() + vec2(14.0, 7.0));
        p.rect(caja, 6.0, t.menu, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        p.galley(caja.min + vec2(7.0, 3.5), g, t.text);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use egui::{Rect, pos2};
    #[test]
    fn el_compas_mide_el_arco() {
        let mut c = Compas::nuevo(pos2(0.0, 0.0));
        c.arco = Some((0.0, 0.0));
        for g in 1..=270 {
            c.arrastra(Parte::Mina, pos2(0.0, 0.0), Pos2::ZERO + Vec2::angled((g as f32).to_radians()) * 50.0, false);
        }
        let (desde, giro) = c.arco.unwrap();
        assert!((giro.to_degrees() - 270.0).abs() < 0.1);
        let v = c.puntos(desde, giro, 1.0);
        assert!(v.iter().all(|q| (q.to_vec2().length() - 3.0 * CM).abs() < 0.01));
        // Ni con el radio más pequeño se queda sin cabeza de la que tirar.
        c.r = 0.0;
        let cam = Cam { zoom: 1.0, origen: Vec2::ZERO, vista: Rect::EVERYTHING };
        assert!(c.cabeza(&Cam { vista: Rect::from_min_size(Pos2::ZERO, vec2(10.0, 10.0)), ..cam }).is_finite());
    }
}
