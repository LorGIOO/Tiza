//! Motor de gráficos único de la app. Una [`Fig`] es una pila de capas sobre unos ejes, al modo
//! de pgfplots: cada capa es una expresión del motor de cálculo o unas columnas de datos. Sale
//! siempre en milímetros de papel, así que pantalla, documento y SVG son el mismo dibujo.
use crate::{PlotAnchor as A, PlotPrim as P, PlotRendered};
use nucleo::Hoja;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[path = "mas.rs"]
mod mas;

pub type C = [u8; 3];
type Pt = (f64, f64);
/// Colores de serie, distinguibles también con daltonismo por su claridad.
pub const PALETA: [C; 8] = [[84, 124, 176], [206, 112, 62], [98, 152, 106], [196, 82, 78], [134, 112, 170], [204, 162, 72], [84, 152, 156], [186, 112, 146]];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tipo {
    #[default]
    Funcion,
    Parametrica,
    Polar,
    Implicita,
    Linea,
    Puntos,
    Barras,
    Area,
    Escalon,
    Histograma,
    Cajas,
    Superficie,
    Contorno,
    Calor,
    Campo,
    Integral,
    Region,
    Tangente,
    Pendientes,
    Corriente,
    Burbujas,
    BarrasH,
    Violin,
    Densidad,
    Tallos,
    Tarta,
    Curva3,
    Puntos3,
    Superficie3,
}
impl Tipo {
    pub const TODOS: [Tipo; 29] = [
        Tipo::Funcion,
        Tipo::Parametrica,
        Tipo::Polar,
        Tipo::Implicita,
        Tipo::Region,
        Tipo::Integral,
        Tipo::Tangente,
        Tipo::Linea,
        Tipo::Puntos,
        Tipo::Area,
        Tipo::Escalon,
        Tipo::Tallos,
        Tipo::Burbujas,
        Tipo::Barras,
        Tipo::BarrasH,
        Tipo::Tarta,
        Tipo::Histograma,
        Tipo::Densidad,
        Tipo::Cajas,
        Tipo::Violin,
        Tipo::Contorno,
        Tipo::Calor,
        Tipo::Campo,
        Tipo::Corriente,
        Tipo::Pendientes,
        Tipo::Superficie,
        Tipo::Superficie3,
        Tipo::Curva3,
        Tipo::Puntos3,
    ];
    /// Usa columnas de datos en vez de una expresión.
    pub fn datos(self) -> bool {
        matches!(
            self,
            Tipo::Linea | Tipo::Puntos | Tipo::Barras | Tipo::Area | Tipo::Escalon | Tipo::Histograma | Tipo::Cajas | Tipo::Burbujas | Tipo::BarrasH | Tipo::Violin | Tipo::Densidad | Tipo::Tallos | Tipo::Tarta | Tipo::Puntos3
        )
    }
    /// Le basta con una columna de datos.
    pub fn una(self) -> bool {
        matches!(self, Tipo::Histograma | Tipo::Cajas | Tipo::Violin | Tipo::Densidad)
    }
    pub fn tres(self) -> bool {
        matches!(self, Tipo::Superficie | Tipo::Superficie3 | Tipo::Curva3 | Tipo::Puntos3)
    }
    /// Se dibuja sobre los ejes x e y elegidos, sin ajustarlos al resultado.
    fn plano(self) -> bool {
        matches!(self, Tipo::Superficie | Tipo::Contorno | Tipo::Calor | Tipo::Campo | Tipo::Corriente | Tipo::Pendientes | Tipo::Region | Tipo::Implicita)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Capa {
    pub tipo: Tipo,
    /// Expresión, x(t), o datos de abscisas (puede ir vacío: 1, 2, 3…).
    pub a: String,
    /// y(t) o datos de ordenadas.
    pub b: String,
    /// z(t) o tercera columna de datos.
    pub c: String,
    /// Barras de error: un valor o una columna.
    pub error: String,
    pub nombre: String,
    pub color: Option<C>,
    pub grosor: f64,
    /// 0 continuo, 1 a trazos, 2 punteado.
    pub trazo: u8,
    /// 0 ninguna, 1 círculo, 2 cuadrado, 3 triángulo, 4 cruz.
    pub marca: u8,
    /// Recta de regresión de los gráficos antiguos.
    pub ajuste: bool,
    /// 0 ninguna, 1 recta, 2 a 4 polinomio, 5 exponencial, 6 logarítmica, 7 potencial.
    pub regresion: u8,
    /// Señala ceros, máximos, mínimos y cortes con otras funciones.
    pub notables: bool,
    /// Escribe el valor de cada barra o punto.
    pub valores: bool,
    /// Intensidad del relleno, de 0 a 1; en una tarta, el hueco del centro.
    pub relleno: f64,
    /// Límites de integración, abscisa de la tangente o recorrido de v.
    pub p: [f64; 2],
    pub visible: bool,
}
impl Default for Capa {
    fn default() -> Self {
        Capa { tipo: Tipo::Funcion, a: String::new(), b: String::new(), c: String::new(), error: String::new(), nombre: String::new(), color: None, grosor: 0.55, trazo: 0, marca: 0, ajuste: false, regresion: 0, notables: false, valores: false, relleno: 0.3, p: [0.0, 1.0], visible: true }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fig {
    pub capas: Vec<Capa>,
    pub titulo: String,
    pub ejes: [String; 3],
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub auto_x: bool,
    pub auto_y: bool,
    pub log: [bool; 2],
    pub rejilla: bool,
    /// 0 caja, 1 en L, 2 centrados en el origen.
    pub estilo: u8,
    /// 0 sin leyenda, 1 arriba a la derecha, 2 arriba a la izquierda, 3 abajo a la derecha, 4 abajo a la izquierda.
    pub leyenda: u8,
    pub iguales: bool,
    pub letra: f64,
    pub oscuro: bool,
    pub giro: [f64; 2],
    pub mapa: u8,
    pub t: [f64; 2],
    /// Rejilla fina entre las líneas principales.
    pub menor: bool,
    /// Números del eje x en múltiplos de π.
    pub pi: bool,
    /// Varias series de barras, una encima de otra.
    pub apila: bool,
    /// Nombres para 1, 2, 3… del eje x, separados por «;».
    pub rotulos: String,
    pub sin_numeros: bool,
    /// Valores de las variables sueltas: nombre, valor, mínimo y máximo.
    pub params: Vec<(String, f64, f64, f64)>,
    /// Colores propios; sin ellos, los que van con el fondo.
    pub fondo: Option<C>,
    pub color_ejes: Option<C>,
    pub color_texto: Option<C>,
    pub color_rejilla: Option<C>,
    /// Color de lo que hay detrás del gráfico. Lo pone la app al dibujar.
    #[serde(skip)]
    pub detras: Option<C>,
}
impl Default for Fig {
    fn default() -> Self {
        Fig {
            capas: vec![],
            titulo: String::new(),
            ejes: ["x".into(), "y".into(), "z".into()],
            x: [-10.0, 10.0],
            y: [-10.0, 10.0],
            auto_x: true,
            auto_y: true,
            log: [false; 2],
            rejilla: true,
            estilo: 0,
            leyenda: 5,
            iguales: false,
            letra: 3.1,
            oscuro: false,
            giro: [35.0, 28.0],
            mapa: 0,
            t: [0.0, std::f64::consts::TAU],
            menor: false,
            pi: false,
            apila: false,
            rotulos: String::new(),
            sin_numeros: false,
            params: vec![],
            fondo: None,
            color_ejes: None,
            color_texto: None,
            color_rejilla: None,
            detras: None,
        }
    }
}

pub fn mapa(k: u8, t: f64) -> C {
    const V: [&[C]; 4] = [
        &[[68, 1, 84], [59, 82, 139], [33, 145, 140], [94, 201, 98], [253, 231, 37]],
        &[[13, 8, 135], [126, 3, 168], [204, 71, 120], [248, 149, 64], [240, 249, 33]],
        &[[33, 102, 172], [146, 197, 222], [247, 247, 247], [244, 165, 130], [178, 24, 43]],
        &[[30, 41, 59], [71, 85, 105], [148, 163, 184], [203, 213, 225], [248, 250, 252]],
    ];
    let v = V.get(k as usize).copied().unwrap_or(V[0]);
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 } * (v.len() - 1) as f64;
    let i = (t as usize).min(v.len() - 2);
    let f = t - i as f64;
    std::array::from_fn(|k| (f64::from(v[i][k]) * (1.0 - f) + f64::from(v[i + 1][k]) * f) as u8)
}
fn mezcla(a: C, b: C, f: f64) -> C {
    std::array::from_fn(|k| (f64::from(a[k]) * (1.0 - f) + f64::from(b[k]) * f) as u8)
}
/// Escritura de un número en un eje.
/// Los números de los gráficos llevan coma decimal.
pub static COMA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn cifra(x: f64) -> String {
    let s = cifra_punto(x);
    if COMA.load(std::sync::atomic::Ordering::Relaxed) { s.replace('.', ",") } else { s }
}
fn cifra_punto(x: f64) -> String {
    if x.abs() < 1e-12 {
        return "0".into();
    }
    let s = if x.abs() < 1e-3 || x.abs() >= 1e5 {
        let e = x.abs().log10().floor();
        let m = x / 10f64.powf(e);
        let sup: String = format!("{e}").chars().map(|c| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(c.to_digit(10).unwrap_or(0) as usize).filter(|_| c != '-').unwrap_or('⁻')).collect();
        let m = format!("{m:.2}").trim_end_matches('0').trim_end_matches('.').to_string();
        if m == "1" { format!("10{sup}") } else { format!("{m}·10{sup}") }
    } else {
        format!("{x:.4}").trim_end_matches('0').trim_end_matches('.').to_string()
    };
    s.replace('-', "−")
}
/// Texto sencillo a partir de LaTeX, para títulos y leyendas.
pub fn llano(s: &str) -> String {
    let mut o = String::new();
    let mut c = s.chars().peekable();
    while let Some(x) = c.next() {
        match x {
            '\\' => {
                let mut w = String::new();
                while let Some(l) = c.peek().filter(|l| l.is_ascii_alphabetic()) {
                    w.push(*l);
                    c.next();
                }
                match w.as_str() {
                    "" => {
                        c.next();
                    }
                    "cdot" | "times" => o.push('·'),
                    "le" | "leq" => o.push('≤'),
                    "ge" | "geq" => o.push('≥'),
                    "left" | "right" | "mathrm" | "text" | "frac" => {}
                    w => o.push_str(nucleo::lector::simbolo(w).unwrap_or(w)),
                }
            }
            '^' if c.peek() == Some(&'2') => {
                c.next();
                o.push('²');
            }
            '^' if c.peek() == Some(&'3') => {
                c.next();
                o.push('³');
            }
            '^' if c.peek() == Some(&'{') => {
                c.next();
                let g: String = c.by_ref().take_while(|x| *x != '}').collect();
                match g.as_str() {
                    "2" => o.push('²'),
                    "3" => o.push('³'),
                    g => {
                        let _ = write!(o, "^{g}");
                    }
                }
            }
            '{' | '}' | '$' => {}
            '*' => o.push('·'),
            x => o.push(x),
        }
    }
    o.chars().take(80).collect()
}
fn extremos(it: impl Iterator<Item = f64>) -> Option<Pt> {
    let r = it.filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)));
    (r.0 <= r.1).then_some(r)
}
fn marcas(a: f64, b: f64, n: f64) -> Vec<f64> {
    if !(b > a) || !(b - a).is_finite() {
        return vec![];
    }
    let bruto = (b - a) / n;
    let pot = 10f64.powf(bruto.log10().floor());
    let paso = pot * [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().find(|f| pot * f >= bruto * 0.999).unwrap_or(10.0);
    let i0 = (a / paso - 1e-9).ceil();
    (0..60).map(|i| (i0 + f64::from(i)) * paso).take_while(|x| *x <= b + paso * 1e-6).collect()
}
/// Recorte de un segmento a un rectángulo.
fn recorta(a: Pt, b: Pt, r: [f64; 4]) -> Option<(Pt, Pt)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.0 - r[0]), (dx, r[2] - a.0), (-dy, a.1 - r[1]), (dy, r[3] - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 <= t1).then(|| ((a.0 + t0 * dx, a.1 + t0 * dy), (a.0 + t1 * dx, a.1 + t1 * dy)))
}

/// Curva muestreada con más puntos donde cambia deprisa y cortada en las discontinuidades.
fn muestrea(f: &dyn Fn(f64) -> f64, a: f64, b: f64, log: bool) -> Vec<Pt> {
    let n = 400;
    let en = |i: f64| if log && a > 0.0 { (a.ln() + (b.ln() - a.ln()) * i / f64::from(n)).exp() } else { a + (b - a) * i / f64::from(n) };
    let base: Vec<Pt> = (0..=n).map(|i| (en(f64::from(i)), f(en(f64::from(i))))).collect();
    let mut ys: Vec<f64> = base.iter().map(|p| p.1).filter(|y| y.is_finite()).collect();
    ys.sort_by(f64::total_cmp);
    let q = |k: f64| ys.get(((ys.len().max(1) - 1) as f64 * k) as usize).copied().unwrap_or(0.0);
    let alto = (q(0.95) - q(0.05)).abs().max(1e-12);
    let mut v = Vec::with_capacity(base.len());
    for w in base.windows(2) {
        let (p, r) = (w[0], w[1]);
        v.push(p);
        if p.1.is_finite() != r.1.is_finite() {
            // Busca el borde del dominio.
            let (mut d, mut u) = (p, r);
            for _ in 0..24 {
                let m = (d.0 + u.0) / 2.0;
                let y = f(m);
                if y.is_finite() == d.1.is_finite() { d = (m, y) } else { u = (m, y) }
            }
            v.push(d);
            v.push(u);
        } else if (r.1 - p.1).abs() > alto * 0.04 {
            let (mut d, mut u) = (p, r);
            for _ in 0..30 {
                let m = (d.0 + u.0) / 2.0;
                let y = f(m);
                if !y.is_finite() || (y - d.1).abs() > (u.1 - y).abs() { u = (m, y) } else { d = (m, y) }
                if !y.is_finite() {
                    break;
                }
            }
            if !u.1.is_finite() || (u.1 - d.1).abs() > alto * 0.02 {
                v.push(d);
                v.push((d.0, f64::NAN));
                v.push(u);
            } else {
                for k in 1..8 {
                    let x = p.0 + (r.0 - p.0) * f64::from(k) / 8.0;
                    v.push((x, f(x)));
                }
            }
        }
    }
    v.extend(base.last());
    v
}

/// Lo que una capa aporta una vez calculada.
enum Hecha {
    Curva(Vec<Pt>),
    Puntos(Vec<Pt>),
    /// Izquierda, derecha, base y altura.
    Barras(Vec<(f64, f64, f64, f64)>),
    Cajas(Vec<[f64; 5]>),
    Segmentos(Vec<(Pt, Pt)>),
    Malla { n: usize, z: Vec<f64> },
    Flechas(Vec<(Pt, Pt, f64)>),
    Tarta(Vec<(String, f64)>),
    Violin(Vec<(Vec<Pt>, [f64; 5])>),
    Globos(Vec<(Pt, f64)>),
    /// Zona donde se cumple: valores positivos dentro.
    Region { n: usize, z: Vec<f64> },
    /// Abscisa y las dos ordenadas, con el valor de la integral.
    Entre(Vec<(f64, f64, f64)>, f64),
    Corriente(Vec<Vec<Pt>>),
    Curva3(Vec<[f64; 3]>),
    Puntos3(Vec<[f64; 3]>),
    Malla3 { n: usize, p: Vec<[f64; 3]> },
}
/// Datos de una referencia de hoja («A1:A20»); `None` si no lo es.
pub type Datos<'a> = &'a dyn Fn(&str) -> Option<Vec<f64>>;

impl Fig {
    /// Figura nueva con una capa vacía del tipo pedido.
    pub fn de(t: Tipo) -> Fig {
        let mut f = Fig { capas: vec![Capa { tipo: t, ..Capa::default() }], ..Fig::default() };
        f.prepara(t);
        f
    }
    /// Valores cómodos para un tipo de capa recién elegido.
    pub fn prepara(&mut self, t: Tipo) {
        match t {
            Tipo::Superficie | Tipo::Contorno | Tipo::Calor | Tipo::Campo | Tipo::Corriente | Tipo::Pendientes | Tipo::Region => {
                self.x = [-3.0, 3.0];
                self.y = [-3.0, 3.0];
                self.auto_y = false;
            }
            Tipo::Polar | Tipo::Parametrica | Tipo::Implicita => {
                self.iguales = true;
                if t == Tipo::Implicita {
                    self.x = [-5.0, 5.0];
                    self.y = [-5.0, 5.0];
                    self.auto_y = false;
                }
            }
            Tipo::Integral | Tipo::Tangente => self.x = [-5.0, 5.0],
            _ => {}
        }
    }
    /// Desplaza los ejes la fracción pedida de su recorrido.
    pub fn desplaza(&mut self, d: [f64; 2]) {
        for (r, (k, log)) in [&mut self.x, &mut self.y].into_iter().zip(d.into_iter().zip(self.log)) {
            if log && r[0] > 0.0 {
                let f = (r[1] / r[0]).powf(k);
                *r = [r[0] * f, r[1] * f];
            } else {
                let q = (r[1] - r[0]) * k;
                *r = [r[0] + q, r[1] + q];
            }
        }
        self.auto_x = false;
        self.auto_y = false;
    }
    /// Acerca o aleja los ejes alrededor de su centro.
    pub fn acerca(&mut self, f: f64) {
        for (r, log) in [&mut self.x, &mut self.y].into_iter().zip(self.log) {
            if log && r[0] > 0.0 {
                let (c, h) = ((r[0].ln() + r[1].ln()) / 2.0, (r[1].ln() - r[0].ln()) / 2.0 / f);
                *r = [(c - h).exp(), (c + h).exp()];
            } else {
                let (c, h) = ((r[0] + r[1]) / 2.0, (r[1] - r[0]) / 2.0 / f);
                *r = [c - h, c + h];
            }
        }
        self.auto_x = false;
        self.auto_y = false;
    }
    pub fn tridi(&self) -> bool {
        self.capas.iter().any(|c| c.visible && c.tipo.tres())
    }
    fn calcula(&self, c: &Capa, h: &Hoja, d: Datos<'_>) -> Result<Hecha, String> {
        let num = |s: &str| -> Result<Vec<f64>, String> {
            if let Some(v) = d(s.trim()) {
                return Ok(v);
            }
            h.datos(s)
        };
        let par = || -> Result<Vec<Pt>, String> {
            let y = num(&c.b)?;
            let x = if c.a.trim().is_empty() { (1..=y.len()).map(|i| i as f64).collect() } else { num(&c.a)? };
            if x.len() != y.len() {
                return Err(format!("Las columnas tienen {} y {} valores", x.len(), y.len()));
            }
            Ok(x.into_iter().zip(y).filter(|p| p.0.is_finite() && p.1.is_finite()).take(20000).collect())
        };
        let en = |s: &str, v: &[&str]| -> Result<nucleo::hoja::Curva, String> {
            let mut e = String::new();
            for x in v {
                match h.curva(s, x) {
                    Ok(c) => return Ok(c),
                    Err(m) => e = m,
                }
            }
            Err(e)
        };
        let vacia = if c.tipo.datos() && !c.tipo.una() { &c.b } else { &c.a };
        if vacia.trim().is_empty() {
            return Err(String::new());
        }
        let xs = |i: usize, n: usize| self.x[0] + (self.x[1] - self.x[0]) * i as f64 / n as f64;
        let ys = |i: usize, n: usize| self.y[0] + (self.y[1] - self.y[0]) * i as f64 / n as f64;
        Ok(match c.tipo {
            Tipo::Funcion => {
                let f = en(&c.a, &["x", "t", "θ"])?;
                Hecha::Curva(muestrea(&|x| f.en(x), self.x[0], self.x[1], self.log[0]))
            }
            Tipo::Parametrica => {
                let (f, g) = (en(&c.a, &["t"])?, en(&c.b, &["t"])?);
                Hecha::Curva((0..=1200).map(|i| self.t[0] + (self.t[1] - self.t[0]) * f64::from(i) / 1200.0).map(|t| (f.en(t), g.en(t))).collect())
            }
            Tipo::Polar => {
                let f = en(&c.a, &["θ", "t", "x"])?;
                Hecha::Curva((0..=1200).map(|i| self.t[0] + (self.t[1] - self.t[0]) * f64::from(i) / 1200.0).map(|t| (f.en(t) * t.cos(), f.en(t) * t.sin())).collect())
            }
            Tipo::Linea | Tipo::Area => Hecha::Curva(par()?),
            Tipo::Escalon => {
                let p = par()?;
                Hecha::Curva(p.iter().enumerate().flat_map(|(i, q)| p.get(i + 1).map_or_else(|| vec![*q], |s| vec![*q, (s.0, q.1)])).collect())
            }
            Tipo::Puntos | Tipo::Tallos => Hecha::Puntos(par()?),
            Tipo::Burbujas => {
                let p = par()?;
                let k = if c.c.trim().is_empty() { vec![1.0; p.len()] } else { num(&c.c)? };
                let m = k.iter().copied().filter(|x| x.is_finite()).fold(0.0, |a: f64, b| a.max(b.abs())).max(1e-300);
                Hecha::Globos(p.into_iter().zip(k).map(|(p, k)| (p, (k.abs() / m).sqrt())).collect())
            }
            Tipo::Tarta => {
                let v: Vec<f64> = num(&c.b)?.into_iter().map(|x| if x.is_finite() { x.max(0.0) } else { 0.0 }).take(40).collect();
                if v.iter().sum::<f64>() <= 0.0 {
                    return Err("Sin datos".into());
                }
                let n: Vec<&str> = c.a.split(';').map(str::trim).collect();
                Hecha::Tarta(v.into_iter().enumerate().map(|(i, x)| (n.get(i).map(|s| llano(s)).unwrap_or_default(), x)).collect())
            }
            Tipo::Densidad => {
                let mut v = num(&c.a)?;
                v.retain(|x| x.is_finite());
                Hecha::Curva(mas::densidad(&v, 240))
            }
            Tipo::Violin => {
                let Hecha::Cajas(q) = self.calcula(&Capa { tipo: Tipo::Cajas, ..c.clone() }, h, d)? else { return Err(String::new()) };
                let mut o = vec![];
                for (s, q) in listas(&c.a).into_iter().zip(q) {
                    let mut v = num(s)?;
                    v.retain(|x| x.is_finite());
                    o.push((mas::densidad(&v, 90), q));
                }
                Hecha::Violin(o)
            }
            Tipo::Puntos3 => {
                let (x, y, z) = (num(&c.a)?, num(&c.b)?, num(&c.c)?);
                if x.len() != y.len() || y.len() != z.len() {
                    return Err(format!("Las columnas tienen {}, {} y {} valores", x.len(), y.len(), z.len()));
                }
                Hecha::Puntos3(x.into_iter().zip(y).zip(z).map(|((x, y), z)| [x, y, z]).filter(|p| p.iter().all(|v| v.is_finite())).take(20000).collect())
            }
            Tipo::Curva3 => {
                let f = [en(&c.a, &["t"])?, en(&c.b, &["t"])?, en(&c.c, &["t"])?];
                Hecha::Curva3((0..=900).map(|i| self.t[0] + (self.t[1] - self.t[0]) * f64::from(i) / 900.0).map(|t| [f[0].en(t), f[1].en(t), f[2].en(t)]).collect())
            }
            Tipo::Superficie3 => {
                let f = (h.superficie(&c.a, "u", "v")?, h.superficie(&c.b, "u", "v")?, h.superficie(&c.c, "u", "v")?);
                let n = 48;
                let e = |r: [f64; 2], i: usize| r[0] + (r[1] - r[0]) * i as f64 / n as f64;
                Hecha::Malla3 { n, p: (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j))).map(|(i, j)| (e(self.t, i), e(c.p, j))).map(|(u, v)| [f.0(u, v), f.1(u, v), f.2(u, v)]).collect() }
            }
            Tipo::Integral => {
                let f = en(&c.a, &["x", "t"])?;
                let g = if c.b.trim().is_empty() { None } else { Some(en(&c.b, &["x", "t"])?) };
                let (a, b) = (c.p[0], c.p[1]);
                let n = 2000;
                let q: Vec<(f64, f64, f64)> = (0..=n).map(|i| a + (b - a) * f64::from(i) / f64::from(n)).map(|x| (x, f.en(x), g.as_ref().map_or(0.0, |g| g.en(x)))).collect();
                // Simpson.
                let s: f64 = q.iter().enumerate().map(|(i, q)| (q.1 - q.2) * if i == 0 || i == n as usize { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
                Hecha::Entre(q.into_iter().step_by(5).collect(), s * (b - a) / f64::from(n) / 3.0)
            }
            Tipo::Tangente => {
                let f = en(&c.a, &["x", "t"])?;
                let (x, k) = (c.p[0], (self.x[1] - self.x[0]).abs() * 1e-5);
                let (y, m) = (f.en(x), (f.en(x + k) - f.en(x - k)) / (2.0 * k));
                if !y.is_finite() || !m.is_finite() {
                    return Err(format!("La función no tiene tangente en x = {}", cifra(x)));
                }
                Hecha::Curva(self.x.iter().map(|u| (*u, y + m * (u - x))).collect())
            }
            Tipo::Region => {
                let (e, menor) = mas::desigualdad(&c.a).ok_or("Escribe una desigualdad, como y < x²")?;
                let f = h.superficie(&e, "x", "y")?;
                let n = 120;
                Hecha::Region { n, z: (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j))).map(|(i, j)| f(xs(i, n), ys(j, n)) * if menor { -1.0 } else { 1.0 }).collect() }
            }
            Tipo::Corriente => {
                let (f, g) = (h.superficie(&c.a, "x", "y")?, h.superficie(&c.b, "x", "y")?);
                Hecha::Corriente(mas::corrientes(&|x, y| (f(x, y), g(x, y)), self.x, self.y))
            }
            Tipo::Pendientes => {
                let f = h.superficie(&c.a, "x", "y")?;
                let n = 20;
                let (w, a) = ((self.x[1] - self.x[0]) / n as f64, (self.y[1] - self.y[0]) / n as f64);
                let v = (0..n).flat_map(|j| (0..n).map(move |i| (i, j))).map(|(i, j)| (self.x[0] + (i as f64 + 0.5) * w, self.y[0] + (j as f64 + 0.5) * a));
                Hecha::Segmentos(
                    v.map(|p| (p, f(p.0, p.1)))
                        .filter(|q| q.1.is_finite())
                        .map(|(p, m)| {
                            let k = 0.38 / (1.0f64).hypot(m * w / a);
                            ((p.0 - w * k, p.1 - m * w * k), (p.0 + w * k, p.1 + m * w * k))
                        })
                        .collect(),
                )
            }
            Tipo::Barras | Tipo::BarrasH => {
                let p = par()?;
                let w = p.windows(2).map(|w| (w[1].0 - w[0].0).abs()).filter(|d| *d > 0.0).fold(f64::INFINITY, f64::min);
                let w = if w.is_finite() { w * 0.72 } else { 0.72 };
                Hecha::Barras(p.into_iter().map(|q| (q.0 - w / 2.0, q.0 + w / 2.0, 0.0, q.1)).collect())
            }
            Tipo::Histograma => {
                let mut v = num(&c.a)?;
                v.retain(|x| x.is_finite());
                let (a, b) = extremos(v.iter().copied()).ok_or("Sin datos")?;
                let k = ((v.len() as f64).log2().ceil() as usize + 1).clamp(1, 60);
                let w = if b > a { (b - a) / k as f64 } else { 1.0 };
                let mut n = vec![0.0; k];
                for x in &v {
                    n[(((x - a) / w) as usize).min(k - 1)] += 1.0;
                }
                Hecha::Barras(n.into_iter().enumerate().map(|(i, m)| (a + i as f64 * w, a + (i + 1) as f64 * w, 0.0, m)).collect())
            }
            Tipo::Cajas => {
                let mut o = vec![];
                for s in listas(&c.a) {
                    let mut v = num(s)?;
                    v.retain(|x| x.is_finite());
                    v.sort_by(f64::total_cmp);
                    if v.is_empty() {
                        return Err("Sin datos".into());
                    }
                    let q = |p: f64| {
                        let k = p * (v.len() - 1) as f64;
                        let (i, f) = (k as usize, k.fract());
                        v[i] + f * (v[(i + 1).min(v.len() - 1)] - v[i])
                    };
                    o.push([q(0.0), q(0.25), q(0.5), q(0.75), q(1.0)]);
                }
                Hecha::Cajas(o)
            }
            Tipo::Implicita => {
                let e = c.a.split_once('=').map_or_else(|| c.a.clone(), |(a, b)| format!("({a})-({b})"));
                let f = h.superficie(&e, "x", "y")?;
                let n = 160;
                let z: Vec<f64> = (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j))).map(|(i, j)| f(xs(i, n), ys(j, n))).collect();
                Hecha::Segmentos(nivel(&z, n, 0.0).into_iter().map(|(a, b)| (self.de_malla(a, n), self.de_malla(b, n))).collect())
            }
            Tipo::Superficie | Tipo::Contorno | Tipo::Calor => {
                let f = h.superficie(&c.a, "x", "y")?;
                let n = if c.tipo == Tipo::Superficie { 44 } else { 90 };
                Hecha::Malla { n, z: (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j))).map(|(i, j)| f(xs(i, n), ys(j, n))).collect() }
            }
            Tipo::Campo => {
                let (f, g) = (h.superficie(&c.a, "x", "y")?, h.superficie(&c.b, "x", "y")?);
                let n = 17;
                let v: Vec<(Pt, Pt)> = (0..n).flat_map(|j| (0..n).map(move |i| (i, j))).map(|(i, j)| ((xs(i, n) + xs(i + 1, n)) / 2.0, (ys(j, n) + ys(j + 1, n)) / 2.0)).map(|p| (p, (f(p.0, p.1), g(p.0, p.1)))).collect();
                let m = extremos(v.iter().map(|q| q.1.0.hypot(q.1.1))).map_or(1.0, |e| e.1.max(1e-12));
                let paso = (self.x[1] - self.x[0]) / n as f64;
                let paso_y = (self.y[1] - self.y[0]) / n as f64;
                Hecha::Flechas(
                    v.into_iter()
                        .filter(|q| q.1.0.is_finite() && q.1.1.is_finite() && q.1.0.hypot(q.1.1) > 0.0)
                        .map(|(p, u)| {
                            let k = u.0.hypot(u.1);
                            let z = (k / m).sqrt() * 0.92 / k;
                            {
                                // Centradas en su punto, para que no se salgan del recuadro.
                                let (a, b) = (u.0 * z * paso / 2.0, u.1 * z * paso_y / 2.0);
                                ((p.0 - a, p.1 - b), (p.0 + a, p.1 + b), k / m)
                            }
                        })
                        .collect(),
                )
            }
        })
    }
    fn de_malla(&self, p: Pt, n: usize) -> Pt {
        (self.x[0] + (self.x[1] - self.x[0]) * p.0 / n as f64, self.y[0] + (self.y[1] - self.y[0]) * p.1 / n as f64)
    }

    /// Dibuja la figura en `w × h` milímetros.
    pub fn pinta(&self, w: f64, h: f64, hoja: &Hoja, d: Datos<'_>) -> PlotRendered {
        let (w, h) = (w.clamp(20.0, 2000.0), h.clamp(15.0, 2000.0));
        let mut o = PlotRendered { size: (w, h), ..PlotRendered::default() };
        let t = Tema::de(self);
        // Sobre la pizarra, sin color propio, el gráfico es transparente.
        if self.fondo.is_some() || self.detras.is_none() {
            o.prims.push(P::Rect { rect: [0.0, 0.0, w, h], fill: Some(t.fondo), stroke: None });
        }
        let con: Hoja;
        let hoja = if self.params.is_empty() {
            hoja
        } else {
            let mut n = hoja.clone();
            for (s, v, ..) in self.params.iter().filter(|p| p.1.is_finite()) {
                n.calcula(&format!("{s}={v:.12}"));
            }
            con = n;
            &con
        };
        let mut hechas = vec![];
        let ok = |r: &[f64; 2]| r[0].is_finite() && r[1].is_finite() && r[1] > r[0] && r[1] - r[0] < 1e15;
        if !ok(&self.x) || !ok(&self.y) || !ok(&self.t) {
            o.errors.push("El intervalo de los ejes no es válido".into());
        } else {
            for (i, c) in self.capas.iter().enumerate().filter(|c| c.1.visible).take(32) {
                let color = c.color.unwrap_or(PALETA[i % PALETA.len()]);
                let color = if self.oscuro { mezcla(color, [255; 3], 0.28) } else { color };
                match self.calcula(c, hoja, d) {
                    Ok(x) => hechas.push((c, color, x)),
                    Err(e) if e.is_empty() => {}
                    Err(e) => o.errors.push(e),
                }
            }
        }
        if let Some(e) = o.errors.first() {
            o.prims.push(P::Text { at: (w / 2.0, h - 2.2), text: e.chars().take(110).collect(), height: t.letra * 0.85, bold: false, anchor: A::Center, color: t.aviso });
        }
        agrupa(&mut hechas, self.apila);
        o.log = self.log;
        for (c, k, d) in &hechas {
            if let (Hecha::Curva(q), Tipo::Funcion | Tipo::Linea | Tipo::Tangente | Tipo::Densidad) = (d, c.tipo) {
                o.curvas.push((*k, q.clone()));
            }
        }
        if hechas.iter().any(|x| matches!(x.2, Hecha::Tarta(_))) {
            self.tarta(&mut o, &t, &hechas);
        } else if self.tridi() {
            self.pinta3(&mut o, &t, &hechas);
        } else {
            self.pinta2(&mut o, &t, &hechas, hoja, d);
        }
        if !self.titulo.is_empty() {
            o.prims.push(P::Text { at: (w / 2.0, 3.0 + t.letra * 0.6), text: llano(&self.titulo), height: t.letra * 1.25, bold: true, anchor: A::Center, color: t.texto });
        }
        o
    }

    fn pinta2(&self, o: &mut PlotRendered, t: &Tema, v: &[(&Capa, C, Hecha)], hoja: &Hoja, datos: Datos<'_>) {
        let (w, h) = o.size;
        let z = t.letra;
        let malla = v.iter().any(|x| matches!(x.2, Hecha::Malla { .. }));
        // Intervalos.
        let (mut x, mut y) = (self.x, self.y);
        let (mut px, mut py): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
        let (mut solo_datos, mut cero) = (true, false);
        for (c, _, d) in v {
            match d {
                Hecha::Curva(p) | Hecha::Puntos(p) => {
                    px.extend(p.iter().filter(|p| p.1.is_finite()).map(|p| p.0));
                    py.extend(p.iter().map(|p| p.1).filter(|y| y.is_finite()));
                    solo_datos &= c.tipo.datos() || matches!(c.tipo, Tipo::Parametrica | Tipo::Polar);
                    cero |= matches!(c.tipo, Tipo::Area | Tipo::Tallos | Tipo::Densidad);
                }
                Hecha::Barras(b) if c.tipo == Tipo::BarrasH => {
                    py.extend(b.iter().flat_map(|b| [b.0, b.1]));
                    px.extend(b.iter().flat_map(|b| [b.2, b.3]));
                }
                Hecha::Barras(b) => {
                    px.extend(b.iter().flat_map(|b| [b.0, b.1]));
                    // Con los valores escritos, sitio para ellos por encima.
                    let k = if c.valores { 1.1 } else { 1.0 };
                    py.extend(b.iter().flat_map(|b| [b.2, b.3 * k]));
                    cero = true;
                }
                Hecha::Violin(b) => {
                    px.extend([0.4, b.len() as f64 + 0.6]);
                    py.extend(b.iter().flat_map(|b| &b.0).map(|p| p.0));
                }
                Hecha::Globos(p) => {
                    for (o, k) in [(&mut px, 0), (&mut py, 1)] {
                        if let Some((a, b)) = extremos(p.iter().map(|p| if k == 0 { p.0.0 } else { p.0.1 })) {
                            o.extend([a - (b - a) * 0.12, a, b, b + (b - a) * 0.12]);
                        }
                    }
                }
                Hecha::Entre(p, _) => {
                    py.extend(p.iter().flat_map(|p| [p.1, p.2]).filter(|y| y.is_finite()));
                    solo_datos = false;
                }
                Hecha::Cajas(b) => {
                    px.extend([0.4, b.len() as f64 + 0.6]);
                    py.extend(b.iter().flat_map(|b| [b[0], b[4]]));
                }
                _ => solo_datos = false,
            }
        }
        if solo_datos && self.auto_x && let Some((a, b)) = extremos(px.iter().copied()) {
            let m = if b > a { (b - a) * if v.iter().any(|x| matches!(x.2, Hecha::Barras(_) | Hecha::Cajas(_))) { 0.02 } else { 0.04 } } else { 1.0 };
            x = if self.log[0] && a > 0.0 { [a / 1.15, b * 1.15] } else { [a - m, b + m] };
        }
        let auto_y = self.auto_y && !v.iter().any(|x| x.0.tipo.plano());
        if auto_y && !py.is_empty() {
            py.sort_by(f64::total_cmp);
            let q = |k: f64| py[((py.len() - 1) as f64 * k) as usize];
            let (mut a, mut b) = (q(0.0), q(1.0));
            // Una asíntota no debe aplastar el resto de la curva.
            let (c, d) = (q(0.04), q(0.96));
            if !solo_datos && b - a > 7.0 * (d - c).max(1e-300) {
                (a, b) = (c - (d - c) * 0.3, d + (d - c) * 0.3);
            }
            if cero {
                (a, b) = (a.min(0.0), b.max(0.0));
            }
            if b - a < 1e-12 * a.abs().max(1.0) {
                (a, b) = (a - 1.0, b + 1.0);
            }
            let m = (b - a) * 0.06;
            y = if self.log[1] && a > 0.0 { [a / 1.3, b * 1.3] } else { [if cero && a == 0.0 { 0.0 } else { a - m }, if cero && b == 0.0 { 0.0 } else { b + m }] };
        }
        let log = [self.log[0] && x[0] > 0.0, self.log[1] && y[0] > 0.0];
        // Hueco para números y rótulos.
        let centro = self.estilo == 2;
        let ty = if log[1] { decadas(y) } else { marcas(y[0], y[1], (h / 13.0).clamp(3.0, 8.0)) };
        let ancho_y = if self.sin_numeros { 0.0 } else { ty.iter().map(|v| cifra(*v).chars().count()).max().unwrap_or(1) as f64 * z * 0.6 };
        let izq = if centro { 4.0 } else { ancho_y + 4.0 + if self.ejes[1].is_empty() { 0.0 } else { z * 2.0 } };
        let der = w - if malla { 9.0 + z * 3.4 } else { 5.0 };
        let sup = if self.titulo.is_empty() { 4.0 } else { 5.5 + z * 1.6 };
        let inf = h - if centro { 4.0 } else { 3.5 + z * 1.5 + if self.ejes[0].is_empty() { 0.0 } else { z * 1.55 } } - if o.errors.is_empty() { 0.0 } else { z };
        if der - izq < 8.0 || inf - sup < 8.0 {
            return;
        }
        if self.iguales && !log[0] && !log[1] {
            let (ex, ey) = ((x[1] - x[0]) / (der - izq), (y[1] - y[0]) / (inf - sup));
            if ex < ey {
                let (c, r) = ((x[0] + x[1]) / 2.0, ey * (der - izq) / 2.0);
                x = [c - r, c + r];
            } else {
                let (c, r) = ((y[0] + y[1]) / 2.0, ex * (inf - sup) / 2.0);
                y = [c - r, c + r];
            }
        }
        let fr = |v: f64, r: [f64; 2], l: bool| if l { (v.max(1e-300).ln() - r[0].ln()) / (r[1].ln() - r[0].ln()) } else { (v - r[0]) / (r[1] - r[0]) };
        let xx = |v: f64| izq + fr(v, x, log[0]) * (der - izq);
        let yy = |v: f64| inf - fr(v, y, log[1]) * (inf - sup);
        o.range = [x[0], x[1], y[0], y[1]];
        o.viewport = [izq, sup, der - izq, inf - sup];
        let marco = [izq, sup, der, inf];
        let p = &mut o.prims;
        let raya = |p: &mut Vec<P>, a: Pt, b: Pt, g: f64, c: C| p.push(P::Path { pts: vec![a, b], closed: false, stroke: Some((c, g)), fill: None, dash: vec![] });
        p.push(P::Rect { rect: [izq, sup, der - izq, inf - sup], fill: Some(t.papel), stroke: None });
        // Mallas de color, debajo de todo.
        let mut escala = None;
        for (c, _, d) in v {
            let Hecha::Malla { n, z: zz } = d else { continue };
            let Some((a, b)) = extremos(zz.iter().copied()) else { continue };
            let b = if b > a { b } else { a + 1.0 };
            escala = Some((a, b));
            let pm = |q: Pt| {
                let q = self.de_malla(q, *n);
                (xx(q.0), yy(q.1))
            };
            if c.tipo == Tipo::Calor {
                let v = |i: usize, j: usize| zz.get(j * (n + 1) + i).copied().unwrap_or(f64::NAN);
                for j in 0..*n {
                    for i in 0..*n {
                        let m = (v(i, j) + v(i + 1, j) + v(i, j + 1) + v(i + 1, j + 1)) / 4.0;
                        if m.is_finite() {
                            let (q, r) = (pm((i as f64, j as f64 + 1.0)), pm((i as f64 + 1.0, j as f64)));
                            let (x0, y0, x1, y1) = (q.0.max(izq), q.1.max(sup), (r.0 + 0.05).min(der), (r.1 + 0.05).min(inf));
                            if x1 > x0 && y1 > y0 {
                                p.push(P::Rect { rect: [x0, y0, x1 - x0, y1 - y0], fill: Some(mapa(self.mapa, (m - a) / (b - a))), stroke: None });
                            }
                        }
                    }
                }
            } else {
                let k = 14;
                for i in 1..k {
                    let f = f64::from(i) / f64::from(k);
                    for (q, r) in nivel(zz, *n, a + (b - a) * f) {
                        if let Some((q, r)) = recorta(pm(q), pm(r), marco) {
                            raya(p, q, r, c.grosor * 0.8, mapa(self.mapa, f));
                        }
                    }
                }
            }
        }
        // Rejilla y números.
        let nombres: Vec<&str> = self.rotulos.split(';').map(str::trim).filter(|s| !s.is_empty()).collect();
        let tx = if !nombres.is_empty() {
            (1..=nombres.len()).map(|i| i as f64).filter(|v| *v >= x[0] && *v <= x[1]).collect()
        } else if self.pi && !log[0] {
            mas::marcas_pi(x[0], x[1], ((der - izq) / (z * 4.6)).clamp(3.0, 11.0))
        } else if log[0] { decadas(x) } else { marcas(x[0], x[1], ((der - izq) / (z * 4.6)).clamp(3.0, 11.0)) };
        let (ox, oy) = if centro { (xx(0.0f64.clamp(x[0], x[1])), yy(0.0f64.clamp(y[0], y[1]))) } else { (izq, inf) };
        if self.menor && self.rejilla && !malla {
            let (mx, my) = (menores(&tx, x, log[0]), menores(&ty, y, log[1]));
            let c = mezcla(t.guia, t.papel, 0.55);
            mx.into_iter().map(xx).for_each(|u| raya(p, (u, sup), (u, inf), 0.09, c));
            my.into_iter().map(yy).for_each(|u| raya(p, (izq, u), (der, u), 0.09, c));
        }
        for &m in &tx {
            let u = xx(m);
            if self.rejilla && !malla {
                raya(p, (u, sup), (u, inf), 0.13, t.guia);
            }
            raya(p, (u, oy), (u, oy + 1.1), 0.2, t.eje);
            if !(centro && m.abs() < 1e-12) && !self.sin_numeros {
                let s = nombres.get((m as usize).wrapping_sub(1)).map_or_else(|| if self.pi { mas::cifra_pi(m) } else { cifra(m) }, |s| llano(s));
                p.push(P::Text { at: (u, oy + 1.6 + z * 0.62), text: s, height: z, bold: false, anchor: A::Center, color: t.numero });
            }
        }
        for &m in &ty {
            let u = yy(m);
            if u < sup - 1e-6 || u > inf + 1e-6 {
                continue;
            }
            if self.rejilla && !malla {
                raya(p, (izq, u), (der, u), 0.13, t.guia);
            }
            raya(p, (ox - 1.1, u), (ox, u), 0.2, t.eje);
            if !(centro && m.abs() < 1e-12) && !self.sin_numeros {
                p.push(P::Text { at: (ox - 1.7, u), text: cifra(m), height: z, bold: false, anchor: A::Right, color: t.numero });
            }
        }
        match self.estilo {
            0 => p.push(P::Rect { rect: [izq, sup, der - izq, inf - sup], fill: None, stroke: Some((t.eje, 0.22)) }),
            1 => {
                raya(p, (izq, sup), (izq, inf), 0.28, t.eje);
                raya(p, (izq, inf), (der, inf), 0.28, t.eje);
            }
            _ => {
                raya(p, (izq, oy), (der, oy), 0.28, t.eje);
                raya(p, (ox, sup), (ox, inf), 0.28, t.eje);
                let f = |a: Pt, b: Pt, c: Pt| P::Path { pts: vec![a, b, c], closed: true, stroke: None, fill: Some(t.eje), dash: vec![] };
                p.push(f((der + 1.5, oy), (der - 0.7, oy - 0.8), (der - 0.7, oy + 0.8)));
                p.push(f((ox, sup - 1.5), (ox - 0.8, sup + 0.7), (ox + 0.8, sup + 0.7)));
            }
        }
        // Capas.
        let mut renglon = 0.0;
        let desde = p.len();
        for (c, col, d) in v {
            let g = c.grosor.clamp(0.1, 4.0);
            let guion = match c.trazo {
                1 => vec![2.2, 1.3],
                2 => vec![0.5, 1.1],
                _ => vec![],
            };
            match d {
                Hecha::Curva(q) => {
                    if matches!(c.tipo, Tipo::Area | Tipo::Densidad) {
                        let base = yy(0.0f64.clamp(y[0], y[1]));
                        for s in q.windows(2) {
                            let (a, b) = ((xx(s[0].0), yy(s[0].1).clamp(sup, inf)), (xx(s[1].0), yy(s[1].1).clamp(sup, inf)));
                            p.push(P::Path { pts: vec![(a.0, base), a, b, (b.0, base)], closed: true, stroke: None, fill: Some(mezcla(*col, t.papel, 1.0 - c.relleno)), dash: vec![] });
                        }
                    }
                    traza(p, q.iter().map(|q| (xx(q.0), if q.1.is_finite() { yy(q.1) } else { f64::NAN })), marco, g, *col, &guion);
                    if c.tipo == Tipo::Tangente
                        && let [a, b] = q.as_slice()
                    {
                        let m = (b.1 - a.1) / (b.0 - a.0);
                        let y = a.1 + m * (c.p[0] - a.0);
                        marca(p, (xx(c.p[0]), yy(y)), marco, 1, g * 1.4, *col, t.papel);
                        p.push(P::Text { at: (xx(c.p[0]) + 1.8, yy(y) + z), text: format!("m = {}", cifra(red(m))), height: z * 0.95, bold: false, anchor: A::Left, color: *col });
                    }
                    if c.marca > 0 && q.len() <= 2000 && c.tipo.datos() && c.tipo != Tipo::Densidad {
                        q.iter().for_each(|q| marca(p, (xx(q.0), yy(q.1)), marco, c.marca, g, *col, t.papel));
                    }
                }
                Hecha::Puntos(q) => {
                    if c.tipo == Tipo::Tallos {
                        let base = yy(0.0f64.clamp(y[0], y[1]));
                        for q in q {
                            if let Some((a, b)) = recorta((xx(q.0), base), (xx(q.0), yy(q.1)), marco) {
                                raya(p, a, b, g, *col);
                            }
                        }
                    }
                    q.iter().for_each(|q| marca(p, (xx(q.0), yy(q.1)), marco, c.marca.max(1), g, *col, t.papel));
                }
                Hecha::Barras(b) => {
                    let junto = c.tipo == Tipo::Histograma;
                    let tumba = c.tipo == Tipo::BarrasH;
                    for &(a, b, base, v) in b {
                        let (r0, texto, ancla) = if tumba {
                            let (l, r) = (xx(base.max(x[0])).clamp(izq, der), xx(v).clamp(izq, der));
                            let (u, d) = (yy(b).clamp(sup, inf), yy(a).clamp(sup, inf));
                            ([l.min(r), u, (r - l).abs(), d - u], (r + 1.0, (u + d) / 2.0), A::Left)
                        } else {
                            let base = yy(if log[1] { y[0] } else { base.clamp(y[0], y[1]) });
                            let (l, r, u) = (xx(a).clamp(izq, der), xx(b).clamp(izq, der), yy(v).clamp(sup, inf));
                            ([l, u.min(base), r - l, (u - base).abs()], ((l + r) / 2.0, u - z * 0.6), A::Center)
                        };
                        if r0[2] > 0.0 && r0[3] > 0.0 {
                            p.push(P::Rect { rect: r0, fill: Some(mezcla(*col, t.papel, if junto { 0.3 } else { 0.08 })), stroke: junto.then_some((t.papel, 0.25)) });
                        }
                        if c.valores {
                            p.push(P::Text { at: texto, text: cifra(red(v - base)), height: z * 0.88, bold: false, anchor: ancla, color: t.texto });
                        }
                    }
                }
                Hecha::Violin(b) => {
                    for (i, (d, q)) in b.iter().enumerate() {
                        let i = (i + 1) as f64;
                        let m = d.iter().map(|p| p.1).fold(0.0, f64::max).max(1e-300);
                        for w in d.windows(2) {
                            let (a, b) = (w[0].1 / m * 0.36, w[1].1 / m * 0.36);
                            let (u, v) = (yy(w[0].0).clamp(sup, inf), yy(w[1].0).clamp(sup, inf));
                            p.push(P::Path { pts: vec![(xx(i - a), u), (xx(i + a), u), (xx(i + b), v), (xx(i - b), v)], closed: true, stroke: None, fill: Some(mezcla(*col, t.papel, 1.0 - c.relleno)), dash: vec![] });
                        }
                        for s in [-1.0, 1.0] {
                            traza(p, d.iter().map(|w| (xx(i + s * w.1 / m * 0.36), yy(w.0))), marco, g * 0.7, *col, &[]);
                        }
                        raya(p, (xx(i), yy(q[1]).clamp(sup, inf)), (xx(i), yy(q[3]).clamp(sup, inf)), g * 2.4, *col);
                        marca(p, (xx(i), yy(q[2])), marco, 1, g, t.papel, *col);
                    }
                }
                Hecha::Globos(q) => {
                    for (q, k) in q {
                        let (q, r) = ((xx(q.0), yy(q.1)), 0.6 + k * 5.0);
                        if q.0 >= izq && q.0 <= der && q.1 >= sup && q.1 <= inf {
                            p.push(P::Dot { at: q, r, fill: mezcla(*col, t.papel, 1.0 - c.relleno), stroke: Some((*col, 0.25)) });
                        }
                    }
                }
                Hecha::Entre(q, total) => {
                    let f = mezcla(*col, t.papel, 1.0 - c.relleno);
                    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
                    for s in q.windows(2) {
                        let e = |q: (f64, f64, f64)| (xx(q.0).clamp(izq, der), yy(q.1).clamp(sup, inf), yy(q.2).clamp(sup, inf));
                        let (a, b) = (e(s[0]), e(s[1]));
                        if [a.1, a.2, b.1, b.2].iter().all(|v| v.is_finite()) {
                            // Si se cruzan, dos triángulos en vez de un lazo.
                            if (a.1 - a.2) * (b.1 - b.2) >= 0.0 {
                                p.push(P::Path { pts: vec![(a.0, a.2), (a.0, a.1), (b.0 + 0.03, b.1), (b.0 + 0.03, b.2)], closed: true, stroke: None, fill: Some(f), dash: vec![] });
                            }
                            (sx, sy, n) = (sx + (a.0 + b.0) / 2.0, sy + (a.1 + a.2 + b.1 + b.2) / 4.0, n + 1.0);
                        }
                    }
                    let lados: [fn(&(f64, f64, f64)) -> f64; 2] = [|q| q.1, |q| q.2];
                    for l in lados.iter().take(if c.b.trim().is_empty() { 1 } else { 2 }) {
                        traza(p, q.iter().map(|q| (xx(q.0), yy(l(q)))), marco, g, *col, &guion);
                    }
                    if n > 0.0 && total.is_finite() {
                        p.push(P::Text { at: (sx / n, sy / n), text: format!("A = {}", cifra(red(*total))), height: z * 1.05, bold: true, anchor: A::Center, color: t.texto });
                    }
                }
                Hecha::Region { n, z } => {
                    let f = mezcla(*col, t.papel, 1.0 - c.relleno);
                    for poli in zona(z, *n) {
                        p.push(P::Path { pts: poli.into_iter().map(|q| self.de_malla(q, *n)).map(|q| (xx(q.0).clamp(izq, der), yy(q.1).clamp(sup, inf))).collect(), closed: true, stroke: None, fill: Some(f), dash: vec![] });
                    }
                    for (a, b) in nivel(z, *n, 0.0) {
                        let e = |q: Pt| {
                            let q = self.de_malla(q, *n);
                            (xx(q.0), yy(q.1))
                        };
                        if let Some((a, b)) = recorta(e(a), e(b), marco) {
                            raya(p, a, b, g, *col);
                        }
                    }
                }
                Hecha::Corriente(v) => {
                    for q in v {
                        traza(p, q.iter().map(|q| (xx(q.0), yy(q.1))), marco, g * 0.7, *col, &guion);
                        let k = q.len() * 3 / 5;
                        if let (Some(a), Some(b)) = (q.get(k.saturating_sub(2)), q.get(k)) {
                            punta(p, (xx(a.0), yy(a.1)), (xx(b.0), yy(b.1)), 1.1 + g, *col);
                        }
                    }
                }
                Hecha::Cajas(b) => {
                    for (i, q) in b.iter().enumerate() {
                        let i = (i + 1) as f64;
                        let (l, r, m) = (xx(i - 0.28), xx(i + 0.28), xx(i));
                        let y = q.map(yy);
                        raya(p, (m, y[0]), (m, y[1]), g * 0.7, *col);
                        raya(p, (m, y[3]), (m, y[4]), g * 0.7, *col);
                        raya(p, (xx(i - 0.14), y[0]), (xx(i + 0.14), y[0]), g * 0.7, *col);
                        raya(p, (xx(i - 0.14), y[4]), (xx(i + 0.14), y[4]), g * 0.7, *col);
                        p.push(P::Rect { rect: [l, y[3], r - l, (y[1] - y[3]).max(0.05)], fill: Some(mezcla(*col, t.papel, 0.72)), stroke: Some((*col, g * 0.7)) });
                        raya(p, (l, y[2]), (r, y[2]), g * 1.3, *col);
                    }
                }
                Hecha::Segmentos(s) => {
                    for (a, b) in s {
                        if let Some((a, b)) = recorta((xx(a.0), yy(a.1)), (xx(b.0), yy(b.1)), marco) {
                            raya(p, a, b, g, *col);
                        }
                    }
                }
                Hecha::Flechas(f) => {
                    for (a, b, k) in f {
                        let (a, b) = ((xx(a.0), yy(a.1)), (xx(b.0), yy(b.1)));
                        let c = c.color.map_or_else(|| mapa(self.mapa, 0.12 + 0.7 * k), |_| *col);
                        raya(p, a, b, g * 0.6, c);
                        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                        let l = dx.hypot(dy).max(1e-9);
                        let (ux, uy) = (dx / l, dy / l);
                        let m = (l * 0.35).min(1.5);
                        p.push(P::Path { pts: vec![b, (b.0 - ux * m - uy * m * 0.45, b.1 - uy * m + ux * m * 0.45), (b.0 - ux * m + uy * m * 0.45, b.1 - uy * m - ux * m * 0.45)], closed: true, stroke: None, fill: Some(c), dash: vec![] });
                    }
                }
                _ => {}
            }
            // Barras de error.
            if !c.error.trim().is_empty()
                && let Hecha::Curva(q) | Hecha::Puntos(q) = d
                && c.tipo.datos()
            {
                let e = datos(c.error.trim()).or_else(|| hoja.datos(&c.error).ok()).unwrap_or_default();
                for (i, q) in q.iter().enumerate() {
                    let Some(e) = e.get(if e.len() == 1 { 0 } else { i }).copied().filter(|e| e.is_finite()) else { continue };
                    let (u, a, b) = (xx(q.0), yy(q.1 - e), yy(q.1 + e));
                    if a.is_finite() && b.is_finite() && u >= izq && u <= der {
                        raya(p, (u, a.clamp(sup, inf)), (u, b.clamp(sup, inf)), g * 0.6, *col);
                        for v in [a, b].into_iter().filter(|v| *v >= sup && *v <= inf) {
                            raya(p, (u - 0.9, v), (u + 0.9, v), g * 0.6, *col);
                        }
                    }
                }
            }
            if c.valores
                && c.tipo.datos()
                && let Hecha::Curva(q) | Hecha::Puntos(q) = d
                && q.len() <= 200
            {
                for q in q.iter().filter(|q| q.0 >= x[0] && q.0 <= x[1] && q.1 >= y[0] && q.1 <= y[1]) {
                    p.push(P::Text { at: (xx(q.0), yy(q.1) - z * 0.95), text: cifra(red(q.1)), height: z * 0.88, bold: false, anchor: A::Center, color: t.texto });
                }
            }
            let k = if c.regresion > 0 { c.regresion } else { u8::from(c.ajuste) };
            if k > 0
                && c.tipo.datos()
                && let Hecha::Curva(q) | Hecha::Puntos(q) = d
                && let Some(a) = mas::ajusta(k, q)
            {
                let e = mezcla(*col, t.texto, 0.4);
                traza(p, (0..=240).map(|i| x[0] + (x[1] - x[0]) * f64::from(i) / 240.0).map(|u| (xx(u), yy((a.f)(u)))), marco, g * 0.8, e, &[1.6, 1.0]);
                let lw = a.texto.chars().count() as f64 * z * 0.5;
                let en = |k: u8| (if matches!(k, 1 | 3) { der - lw - 2.0 } else { izq + 2.0 }, if k <= 2 { sup + 2.0 + renglon * z * 1.35 } else { inf - 2.0 - z - renglon * z * 1.35 });
                let en = en(esquina(p, desde, lw, z, &en));
                p.push(P::Text { at: (en.0, en.1 + z * 0.5), text: a.texto, height: z * 0.92, bold: false, anchor: A::Left, color: e });
                renglon += 1.0;
            }
            // Ceros, extremos y cortes.
            if c.notables
                && c.tipo == Tipo::Funcion
                && let Ok(f) = hoja.curva(&c.a, "x")
            {
                let otras: Vec<_> = v.iter().filter(|o| o.0.tipo == Tipo::Funcion && !std::ptr::eq(o.0, *c)).filter_map(|o| hoja.curva(&o.0.a, "x").ok()).collect();
                let fs: Vec<Box<dyn Fn(f64) -> f64>> = otras.iter().map(|o| Box::new(move |x| o.en(x)) as _).collect();
                let rs: Vec<&dyn Fn(f64) -> f64> = fs.iter().map(|f| &**f).collect();
                let mut puestos: Vec<[f64; 4]> = vec![];
                for q in mas::notables(&|x| f.en(x), &rs, x) {
                    let u = (xx(q.0), yy(q.1));
                    if u.1 >= sup && u.1 <= inf {
                        marca(p, u, marco, 1, g, *col, t.papel);
                        let k = |x: f64| cifra((x * 1000.0).round() / 1000.0);
                        let s = format!("({}; {})", k(q.0), k(q.1));
                        // El rótulo va donde no pise otro; si no cabe, se queda sólo el punto.
                        let w = s.chars().count() as f64 * z * 0.44;
                        let libre = [(1.6, -0.8), (1.6, 0.9), (-1.6 - w, -0.8), (-1.6 - w, 0.9)].into_iter().map(|d| [u.0 + d.0, u.1 + d.1 * z - z * 0.45, w, z * 0.9]).find(|a| {
                            a[0] > izq && a[0] + w < der && a[1] > sup && a[1] + a[3] < inf && puestos.iter().all(|b| a[0] > b[0] + b[2] || b[0] > a[0] + a[2] || a[1] > b[1] + b[3] || b[1] > a[1] + a[3])
                        });
                        if let Some(a) = libre {
                            puestos.push(a);
                            p.push(P::Text { at: (a[0], a[1] + z * 0.45), text: s, height: z * 0.86, bold: false, anchor: A::Left, color: t.texto });
                        }
                    }
                }
            }
        }
        // Rótulos.
        if centro {
            p.push(P::Text { at: (der - 1.0, oy - 1.0 - z * 0.6), text: llano(&self.ejes[0]), height: z * 1.05, bold: false, anchor: A::Right, color: t.texto });
            p.push(P::Text { at: (ox + 2.0, sup + z * 0.5), text: llano(&self.ejes[1]), height: z * 1.05, bold: false, anchor: A::Left, color: t.texto });
        } else {
            p.push(P::Text { at: ((izq + der) / 2.0, inf + 2.4 + z * 2.0), text: llano(&self.ejes[0]), height: z * 1.05, bold: false, anchor: A::Center, color: t.texto });
            p.push(P::TextAt { at: (1.2 + z * 0.6, (sup + inf) / 2.0), text: llano(&self.ejes[1]), height: z * 1.05, angle: 90.0, color: t.texto });
        }
        if let Some((a, b)) = escala {
            barra(p, self.mapa, [der + 2.5, sup, 2.6, inf - sup], (a, b), t);
        }
        // Leyenda.
        let e: Vec<(String, C, &Capa)> = v.iter().filter(|(c, _, d)| !matches!(d, Hecha::Malla { .. }) && (!c.nombre.is_empty() || v.len() > 1)).map(|(c, k, _)| (llano(if !c.nombre.is_empty() { &c.nombre } else if c.tipo.datos() && !c.b.is_empty() { &c.b } else { &c.a }), *k, *c)).collect();
        if self.leyenda > 0 && !e.is_empty() {
            let (lw, lh) = (e.iter().map(|x| x.0.chars().count()).max().unwrap_or(1) as f64 * z * 0.62 + 12.0, e.len() as f64 * z * 1.5 + 2.0);
            let en = |k: u8| (if matches!(k, 1 | 3) { der - lw - 2.0 } else { izq + 2.0 }, if k <= 2 { sup + 2.0 } else { inf - lh - 2.0 });
            let (lx, ly) = en(if self.leyenda > 4 { esquina(p, desde, lw, lh, &en) } else { self.leyenda });
            p.push(P::Rect { rect: [lx, ly, lw, lh], fill: Some(t.papel), stroke: Some((t.guia, 0.2)) });
            for (i, (s, col, c)) in e.iter().enumerate() {
                let y = ly + 1.0 + z * 1.5 * (i as f64 + 0.5);
                if matches!(c.tipo, Tipo::Barras | Tipo::BarrasH | Tipo::Histograma | Tipo::Area | Tipo::Cajas | Tipo::Violin | Tipo::Densidad | Tipo::Region | Tipo::Integral) {
                    p.push(P::Rect { rect: [lx + 3.0, y - z * 0.35, 3.6, z * 0.7], fill: Some(*col), stroke: None });
                } else {
                    if !matches!(c.tipo, Tipo::Puntos | Tipo::Burbujas) {
                        p.push(P::Path { pts: vec![(lx + 1.8, y), (lx + 7.6, y)], closed: false, stroke: Some((*col, c.grosor)), fill: None, dash: if c.trazo > 0 { vec![1.4, 0.8] } else { vec![] } });
                    }
                    if matches!(c.tipo, Tipo::Puntos | Tipo::Burbujas) || c.marca > 0 {
                        marca(p, (lx + 4.7, y), marco, c.marca.max(1), c.grosor, *col, t.papel);
                    }
                }
                p.push(P::Text { at: (lx + 9.3, y), text: s.clone(), height: z, bold: false, anchor: A::Left, color: t.texto });
            }
        }
    }

    fn pinta3(&self, o: &mut PlotRendered, t: &Tema, v: &[(&Capa, C, Hecha)]) {
        let (w, h) = o.size;
        let z = t.letra;
        let nube = |k: usize| {
            v.iter().filter_map(|(_, _, d)| if let Hecha::Curva3(p) | Hecha::Puntos3(p) | Hecha::Malla3 { p, .. } = d { Some(p) } else { None }).flatten().map(move |p| p[k])
        };
        let zz = || v.iter().filter_map(|(_, _, d)| if let Hecha::Malla { z, .. } = d { Some(z) } else { None }).flatten().copied().chain(nube(2));
        // Lo que no depende de los ejes manda sobre ellos, salvo que se hayan fijado.
        let funcion = v.iter().any(|x| matches!(x.2, Hecha::Malla { .. }));
        let eje = |r: [f64; 2], auto: bool, k: usize| match extremos(nube(k)).filter(|e| auto && !funcion && e.1 > e.0) {
            Some((a, b)) => [a - (b - a) * 0.04, b + (b - a) * 0.04],
            None => r,
        };
        let (rx, ry) = (eje(self.x, self.auto_x, 0), eje(self.y, self.auto_y, 1));
        let (z0, mut z1) = extremos(zz()).unwrap_or((-1.0, 1.0));
        if z1 - z0 < 1e-12 {
            z1 = z0 + 1.0;
        }
        let (a, e) = (self.giro[0].to_radians(), self.giro[1].clamp(-89.0, 89.0).to_radians());
        let pr = |x: f64, y: f64, q: f64| {
            let (x, y, q) = (x - 0.5, y - 0.5, (q - 0.5) * 0.72);
            let d = x * a.sin() + y * a.cos();
            (x * a.cos() - y * a.sin(), d * e.sin() - q * e.cos(), d * e.cos() + q * e.sin())
        };
        let esq: Vec<_> = (0..8).map(|i| pr(f64::from(i & 1), f64::from(i >> 1 & 1), f64::from(i >> 2))).collect();
        let (u0, u1) = extremos(esq.iter().map(|q| q.0)).unwrap_or((-1.0, 1.0));
        let (v0, v1) = extremos(esq.iter().map(|q| q.1)).unwrap_or((-1.0, 1.0));
        let sup = if self.titulo.is_empty() { 4.0 } else { 6.0 + z * 1.6 };
        let caja = [6.0 + z * 3.2, sup, w - 14.0 - z * 3.4, h - 5.0 - z * 2.6];
        let k = ((caja[2] - caja[0]) / (u1 - u0)).min((caja[3] - caja[1]) / (v1 - v0)).max(1.0);
        let (cx, cy) = ((caja[0] + caja[2]) / 2.0, (caja[1] + caja[3]) / 2.0);
        let at = |x: f64, y: f64, q: f64| {
            let s = pr(x, y, q);
            (cx + (s.0 - (u0 + u1) / 2.0) * k, cy + (s.1 - (v0 + v1) / 2.0) * k)
        };
        o.range = [rx[0], rx[1], ry[0], ry[1]];
        o.viewport = [caja[0], caja[1], caja[2] - caja[0], caja[3] - caja[1]];
        let p = &mut o.prims;
        let raya = |p: &mut Vec<P>, a: Pt, b: Pt, g: f64, c: C| p.push(P::Path { pts: vec![a, b], closed: false, stroke: Some((c, g)), fill: None, dash: vec![] });
        // Caras del fondo según el giro.
        let bx = if a.sin() > 0.0 { 0.0 } else { 1.0 };
        let by = if a.cos() > 0.0 { 0.0 } else { 1.0 };
        let suelo = if e >= 0.0 { 0.0 } else { 1.0 };
        for c in [[(0., 0., suelo), (1., 0., suelo), (1., 1., suelo), (0., 1., suelo)], [(bx, 0., 0.), (bx, 1., 0.), (bx, 1., 1.), (bx, 0., 1.)], [(0., by, 0.), (1., by, 0.), (1., by, 1.), (0., by, 1.)]] {
            p.push(P::Path { pts: c.iter().map(|q| at(q.0, q.1, q.2)).collect(), closed: true, stroke: Some((t.guia, 0.2)), fill: Some(t.papel), dash: vec![] });
        }
        let f = |v: f64, r: [f64; 2]| (v - r[0]) / (r[1] - r[0]);
        let (tx, ty, tz) = (marcas(rx[0], rx[1], 5.0), marcas(ry[0], ry[1], 5.0), marcas(z0, z1, 4.0));
        if self.rejilla {
            for m in &tx {
                let u = f(*m, rx);
                raya(p, at(u, 0.0, suelo), at(u, 1.0, suelo), 0.13, t.guia);
                raya(p, at(u, by, 0.0), at(u, by, 1.0), 0.13, t.guia);
            }
            for m in &ty {
                let u = f(*m, ry);
                raya(p, at(0.0, u, suelo), at(1.0, u, suelo), 0.13, t.guia);
                raya(p, at(bx, u, 0.0), at(bx, u, 1.0), 0.13, t.guia);
            }
            for m in &tz {
                let u = f(*m, [z0, z1]);
                raya(p, at(bx, 0.0, u), at(bx, 1.0, u), 0.13, t.guia);
                raya(p, at(0.0, by, u), at(1.0, by, u), 0.13, t.guia);
            }
        }
        // Caras ordenadas de atrás adelante.
        let mut caras: Vec<(f64, P)> = vec![];
        for (c, col, d) in v {
            let g = c.grosor.clamp(0.1, 4.0);
            let en = |q: &[f64; 3]| (f(q[0], rx), f(q[1], ry), f(q[2], [z0, z1]));
            let ve = |q: &(f64, f64, f64)| [q.0, q.1, q.2].iter().all(|v| (-1e-6..=1.0 + 1e-6).contains(v));
            let (n, malla): (usize, Vec<(f64, f64, f64)>) = match d {
                Hecha::Malla { n, z } => (*n, z.iter().enumerate().map(|(k, z)| ((k % (n + 1)) as f64 / *n as f64, (k / (n + 1)) as f64 / *n as f64, f(*z, [z0, z1]))).collect()),
                Hecha::Malla3 { n, p } => (*n, p.iter().map(en).collect()),
                Hecha::Curva3(q) => {
                    for w in q.windows(2) {
                        let (a, b) = (en(&w[0]), en(&w[1]));
                        if ve(&a) && ve(&b) {
                            let prof = pr((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0).2 + 0.004;
                            caras.push((prof, P::Path { pts: vec![at(a.0, a.1, a.2), at(b.0, b.1, b.2)], closed: false, stroke: Some((*col, g * 1.2)), fill: None, dash: vec![] }));
                        }
                    }
                    continue;
                }
                Hecha::Puntos3(q) => {
                    for q in q.iter().map(en).filter(ve) {
                        let k = if c.color.is_some() { *col } else { mapa(self.mapa, q.2) };
                        caras.push((pr(q.0, q.1, q.2).2, P::Dot { at: at(q.0, q.1, q.2), r: 0.6 + g * 0.6, fill: k, stroke: Some((t.papel, 0.12)) }));
                    }
                    continue;
                }
                _ => continue,
            };
            for j in 0..n {
                for i in 0..n {
                    let Some(e4) = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| malla.get(j * (n + 1) + i).copied()).into_iter().collect::<Option<Vec<_>>>() else { continue };
                    if e4.iter().any(|v| !v.0.is_finite() || !v.1.is_finite() || !v.2.is_finite()) {
                        continue;
                    }
                    let m = e4.iter().fold((0.0, 0.0, 0.0), |s, q| (s.0 + q.0 / 4.0, s.1 + q.1 / 4.0, s.2 + q.2 / 4.0));
                    // Luz según hacia dónde mira la cara, para que se lea el relieve.
                    let (a, b) = ((e4[2].0 - e4[0].0, e4[2].1 - e4[0].1, e4[2].2 - e4[0].2), (e4[3].0 - e4[1].0, e4[3].1 - e4[1].1, e4[3].2 - e4[1].2));
                    let nn = (a.1 * b.2 - a.2 * b.1, a.2 * b.0 - a.0 * b.2, a.0 * b.1 - a.1 * b.0);
                    let l = (nn.0 * nn.0 + nn.1 * nn.1 + nn.2 * nn.2).sqrt().max(1e-300);
                    let luz = ((nn.0 * 0.45 - nn.1 * 0.35 + nn.2 * 0.82) / l).abs();
                    let k = if c.color.is_some() { *col } else { mapa(self.mapa, m.2) };
                    let k = mezcla(mezcla(k, [0; 3], (1.0 - luz) * 0.42), [255; 3], (luz - 0.72).max(0.0) * 0.35);
                    let pts = e4.iter().map(|q| at(q.0, q.1, q.2)).collect();
                    caras.push((pr(m.0, m.1, m.2).2, P::Path { pts, closed: true, stroke: Some((mezcla(k, [0; 3], 0.18), 0.06)), fill: Some(k), dash: vec![] }));
                }
            }
        }
        caras.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.extend(caras.into_iter().map(|c| c.1));
        // Ejes: los bordes delanteros del suelo y la arista vertical de la izquierda.
        let (fx, fy) = (1.0 - bx, 1.0 - by);
        let c0 = at(0.5, 0.5, suelo);
        let fuera = |q: Pt, d: f64| {
            let (dx, dy) = (q.0 - c0.0, q.1 - c0.1);
            let l = dx.hypot(dy).max(1e-9);
            (q.0 + dx / l * d, q.1 + dy / l * d)
        };
        let num = |p: &mut Vec<P>, q: Pt, s: String, k: f64, c: C| p.push(P::Text { at: q, text: s, height: z * k, bold: false, anchor: A::Center, color: c });
        raya(p, at(0.0, fy, suelo), at(1.0, fy, suelo), 0.28, t.eje);
        raya(p, at(fx, 0.0, suelo), at(fx, 1.0, suelo), 0.28, t.eje);
        let dir = |m: Pt, q: Pt, d: f64| {
            let r = fuera(m, d);
            (q.0 + r.0 - m.0, q.1 + r.1 - m.1)
        };
        let (mx, my) = (at(0.5, fy, suelo), at(fx, 0.5, suelo));
        for m in &tx {
            num(p, dir(mx, at(f(*m, rx), fy, suelo), z * 1.2), cifra(*m), 0.95, t.numero);
        }
        for m in &ty {
            num(p, dir(my, at(fx, f(*m, ry), suelo), z * 1.2), cifra(*m), 0.95, t.numero);
        }
        num(p, fuera(mx, z * 3.0), llano(&self.ejes[0]), 1.1, t.texto);
        num(p, fuera(my, z * 3.0), llano(&self.ejes[1]), 1.1, t.texto);
        let (qa, qb) = ((bx, fy), (fx, by));
        let e = if at(qa.0, qa.1, 0.5).0 < at(qb.0, qb.1, 0.5).0 { qa } else { qb };
        raya(p, at(e.0, e.1, 0.0), at(e.0, e.1, 1.0), 0.28, t.eje);
        for m in &tz {
            let q = at(e.0, e.1, f(*m, [z0, z1]));
            p.push(P::Text { at: (q.0 - 1.3, q.1), text: cifra(*m), height: z * 0.95, bold: false, anchor: A::Right, color: t.numero });
        }
        let q = at(e.0, e.1, 1.0);
        num(p, (q.0, q.1 - z), llano(&self.ejes[2]), 1.1, t.texto);
        if v.iter().any(|(c, _, d)| matches!(d, Hecha::Malla { .. } | Hecha::Malla3 { .. }) && c.color.is_none()) {
            barra(p, self.mapa, [w - 6.0 - z * 3.0, sup + 4.0, 2.6, (h - sup - 14.0).max(8.0)], (z0, z1), t);
        }
    }
}

struct Tema {
    fondo: C,
    papel: C,
    guia: C,
    eje: C,
    numero: C,
    texto: C,
    aviso: C,
    letra: f64,
}
impl Tema {
    fn de(f: &Fig) -> Tema {
        let letra = f.letra.clamp(1.2, 9.0);
        // Todo sale de lo que hay detrás y de un gris que contraste con ello.
        let base = f.fondo.or(f.detras).unwrap_or(if f.oscuro { [25; 3] } else { [255; 3] });
        let luz = f64::from(base[0]) * 0.3 + f64::from(base[1]) * 0.59 + f64::from(base[2]) * 0.11;
        let tinta = if luz > 140.0 { [31, 30, 29] } else { [237, 237, 236] };
        let texto = f.color_texto.unwrap_or(tinta);
        Tema {
            fondo: base,
            papel: base,
            guia: f.color_rejilla.unwrap_or(mezcla(base, tinta, 0.13)),
            eje: f.color_ejes.unwrap_or(mezcla(base, tinta, 0.55)),
            numero: f.color_texto.unwrap_or(mezcla(base, tinta, 0.68)),
            texto,
            aviso: if luz > 140.0 { [190, 60, 50] } else { [228, 128, 118] },
            letra,
        }
    }
}
/// Reparte varias series de barras: juntas en cada grupo o una encima de otra.
fn agrupa(v: &mut [(&Capa, C, Hecha)], apila: bool) {
    for t in [Tipo::Barras, Tipo::BarrasH] {
        let n = v.iter().filter(|x| x.0.tipo == t).count();
        if n < 2 {
            continue;
        }
        let mut pila: Vec<(f64, f64, f64)> = vec![];
        for (k, x) in v.iter_mut().filter(|x| x.0.tipo == t).enumerate() {
            let Hecha::Barras(b) = &mut x.2 else { continue };
            for q in b {
                if apila {
                    let c = (q.0 + q.1) / 2.0;
                    let j = pila.iter().position(|p| (p.0 - c).abs() < 1e-9).unwrap_or_else(|| {
                        pila.push((c, 0.0, 0.0));
                        pila.len() - 1
                    });
                    let s = if q.3 < 0.0 { &mut pila[j].2 } else { &mut pila[j].1 };
                    *q = (q.0, q.1, *s, *s + q.3);
                    *s = q.3;
                } else {
                    let w = (q.1 - q.0) / n as f64;
                    *q = (q.0 + w * k as f64, q.0 + w * (k + 1) as f64, q.2, q.3);
                }
            }
        }
    }
}
/// Esquina donde un cartel de `w` × `h` tapa menos: 1 y 2 arriba, 3 y 4 abajo.
fn esquina(p: &[P], desde: usize, w: f64, h: f64, en: &dyn Fn(u8) -> (f64, f64)) -> u8 {
    let tapa = |k: u8| {
        let (x, y) = en(k);
        let dentro = |q: &Pt| q.0 > x - 1.0 && q.0 < x + w + 1.0 && q.1 > y - 1.0 && q.1 < y + h + 1.0;
        p.iter()
            .skip(desde)
            .map(|p| match p {
                P::Path { pts, .. } => pts.iter().filter(|q| dentro(q)).count(),
                P::Rect { rect: [a, b, c, d], .. } => 12 * usize::from(*a < x + w && a + c > x && *b < y + h && b + d > y),
                P::Dot { at, .. } | P::Text { at, .. } => 4 * usize::from(dentro(at)),
                P::TextAt { .. } => 0,
            })
            .sum::<usize>()
    };
    (1..=4).min_by_key(|k| tapa(*k)).unwrap_or(1)
}
fn menores(m: &[f64], r: [f64; 2], log: bool) -> Vec<f64> {
    let [a, .., b] = m else { return vec![] };
    if log {
        let d = a.log10().floor() as i32 - 1;
        return (0..40).flat_map(|k| (2..10).map(move |i| f64::from(i) * 10f64.powi(d + k))).filter(|v| *v > r[0] && *v < r[1]).collect();
    }
    let paso = (b - a) / (m.len() - 1) as f64;
    let i0 = ((r[0] - a) / paso * 5.0).ceil() as i64;
    (0..400).map(|i| a + paso * (i0 + i) as f64 / 5.0).take_while(|v| *v < r[1]).collect()
}
/// Polígonos de la malla donde `z` es positivo. Las filas llenas salen de una pieza.
fn zona(z: &[f64], n: usize) -> Vec<Vec<Pt>> {
    let v = |i: usize, j: usize| z.get(j * (n + 1) + i).copied().unwrap_or(f64::NAN);
    let mut o = vec![];
    for j in 0..n {
        let mut lleno: Option<usize> = None;
        for i in 0..=n {
            let e = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let q = e.map(|(a, b)| if a <= n { v(a, b) } else { f64::NAN });
            if i < n && q.iter().all(|v| *v > 0.0) {
                lleno.get_or_insert(i);
                continue;
            }
            if let Some(a) = lleno.take() {
                let (a, b, c) = (a as f64, i as f64, j as f64);
                o.push(vec![(a, c), (b, c), (b, c + 1.0), (a, c + 1.0)]);
            }
            if i == n || q.iter().any(|v| !v.is_finite()) || q.iter().all(|v| *v <= 0.0) {
                continue;
            }
            let mut p = vec![];
            for k in 0..4 {
                let (a, b) = (k, (k + 1) % 4);
                let f = |k: usize| (e[k].0 as f64, e[k].1 as f64);
                if q[a] > 0.0 {
                    p.push(f(a));
                }
                if (q[a] > 0.0) != (q[b] > 0.0) {
                    let t = q[a] / (q[a] - q[b]);
                    p.push((f(a).0 + t * (f(b).0 - f(a).0), f(a).1 + t * (f(b).1 - f(a).1)));
                }
            }
            o.push(p);
        }
    }
    o
}
fn punta(p: &mut Vec<P>, a: Pt, b: Pt, m: f64, c: C) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    if l > 1e-9 && l.is_finite() {
        let (ux, uy) = (dx / l, dy / l);
        p.push(P::Path { pts: vec![b, (b.0 - ux * m - uy * m * 0.45, b.1 - uy * m + ux * m * 0.45), (b.0 - ux * m + uy * m * 0.45, b.1 - uy * m - ux * m * 0.45)], closed: true, stroke: None, fill: Some(c), dash: vec![] });
    }
}
/// Separa por «;» sin partir las listas entre llaves.
fn listas(s: &str) -> Vec<&str> {
    let (mut n, mut i, mut v) = (0, 0, vec![]);
    for (k, c) in s.char_indices() {
        match c {
            '{' | '(' | '[' => n += 1,
            '}' | ')' | ']' => n -= 1,
            ';' if n == 0 => {
                v.push(&s[i..k]);
                i = k + 1;
            }
            _ => {}
        }
    }
    v.push(&s[i..]);
    v.retain(|s| !s.trim().is_empty());
    v
}
fn red(x: f64) -> f64 {
    format!("{x:.4e}").parse().unwrap_or(x)
}
fn decadas(r: [f64; 2]) -> Vec<f64> {
    let (a, b) = (r[0].log10(), r[1].log10());
    let v: Vec<f64> = (0..40).map(|i| a.ceil() + f64::from(i)).take_while(|e| *e <= b + 1e-9).map(|e| 10f64.powf(e)).collect();
    if v.len() >= 2 { v } else { marcas(r[0], r[1], 5.0) }
}
/// Curva de nivel en coordenadas de malla.
fn nivel(z: &[f64], n: usize, c: f64) -> Vec<(Pt, Pt)> {
    let v = |i: usize, j: usize| z.get(j * (n + 1) + i).copied().unwrap_or(f64::NAN) - c;
    let mut o = vec![];
    for j in 0..n {
        for i in 0..n {
            let e = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| (i as f64, j as f64, v(i, j)));
            if e.iter().any(|q| !q.2.is_finite()) {
                continue;
            }
            let mut k = vec![];
            for a in 0..4 {
                let (p, q) = (e[a], e[(a + 1) % 4]);
                if (p.2 < 0.0) != (q.2 < 0.0) {
                    let t = p.2 / (p.2 - q.2);
                    k.push((p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1)));
                }
            }
            // En un polo el signo cambia sin pasar por cero.
            let m = e.iter().map(|q| q.2.abs()).fold(0.0, f64::max);
            let centro = e.iter().map(|q| q.2).sum::<f64>().abs() / 4.0;
            if m > 1e6 && centro > 1e3 {
                continue;
            }
            for s in k.chunks_exact(2) {
                o.push((s[0], s[1]));
            }
        }
    }
    o
}
fn traza(p: &mut Vec<P>, q: impl Iterator<Item = Pt>, m: [f64; 4], g: f64, c: C, guion: &[f64]) {
    let mut act: Vec<Pt> = vec![];
    let mut previo: Option<Pt> = None;
    let mut suelta = |v: &mut Vec<Pt>| {
        if v.len() > 1 {
            p.push(P::Path { pts: std::mem::take(v), closed: false, stroke: Some((c, g)), fill: None, dash: guion.to_vec() });
        }
        v.clear();
    };
    for b in q {
        if !(b.0.is_finite() && b.1.is_finite()) {
            suelta(&mut act);
            previo = None;
            continue;
        }
        if let Some(a) = previo {
            match recorta(a, b, m) {
                Some((x, y)) => {
                    if act.last().is_none_or(|l| (l.0 - x.0).abs() + (l.1 - x.1).abs() > 1e-6) {
                        suelta(&mut act);
                        act.push(x);
                    }
                    act.push(y);
                }
                None => suelta(&mut act),
            }
        }
        previo = Some(b);
    }
    suelta(&mut act);
}
fn marca(p: &mut Vec<P>, q: Pt, m: [f64; 4], k: u8, g: f64, c: C, papel: C) {
    if !(q.0 >= m[0] - 1e-6 && q.0 <= m[2] + 1e-6 && q.1 >= m[1] - 1e-6 && q.1 <= m[3] + 1e-6) {
        return;
    }
    let r = 0.65 + g * 0.55;
    match k {
        2 => p.push(P::Rect { rect: [q.0 - r, q.1 - r, 2.0 * r, 2.0 * r], fill: Some(c), stroke: Some((papel, 0.18)) }),
        3 => p.push(P::Path { pts: vec![(q.0, q.1 - r * 1.25), (q.0 + r * 1.1, q.1 + r * 0.75), (q.0 - r * 1.1, q.1 + r * 0.75)], closed: true, stroke: None, fill: Some(c), dash: vec![] }),
        4 => {
            for s in [1.0, -1.0] {
                p.push(P::Path { pts: vec![(q.0 - r, q.1 - r * s), (q.0 + r, q.1 + r * s)], closed: false, stroke: Some((c, g * 0.8)), fill: None, dash: vec![] });
            }
        }
        _ => p.push(P::Dot { at: q, r, fill: c, stroke: Some((papel, 0.18)) }),
    }
}
fn barra(p: &mut Vec<P>, k: u8, r: [f64; 4], (a, b): Pt, t: &Tema) {
    let n = 48;
    for i in 0..n {
        let f = f64::from(i) / f64::from(n);
        p.push(P::Rect { rect: [r[0], r[1] + r[3] * (1.0 - f - 1.0 / f64::from(n)), r[2], r[3] / f64::from(n) + 0.05], fill: Some(mapa(k, f)), stroke: None });
    }
    p.push(P::Rect { rect: r, fill: None, stroke: Some((t.eje, 0.15)) });
    for m in marcas(a, b, 5.0) {
        p.push(P::Text { at: (r[0] + r[2] + 1.0, r[1] + r[3] * (1.0 - (m - a) / (b - a))), text: cifra(m), height: t.letra * 0.88, bold: false, anchor: A::Left, color: t.numero });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn capa(t: Tipo, a: &str, b: &str) -> Capa {
        Capa { tipo: t, a: a.into(), b: b.into(), ..Capa::default() }
    }
    #[test]
    fn todos_los_tipos_dibujan() {
        let h = Hoja::new();
        for t in Tipo::TODOS {
            let (a, b) = match t {
                Tipo::Funcion => ("\\frac{1}{x}", ""),
                Tipo::Parametrica => ("\\cos t", "\\sin(2t)"),
                Tipo::Polar => ("1+\\cos θ", ""),
                Tipo::Implicita => ("x^{2}+y^{2}=9", ""),
                Tipo::Histograma | Tipo::Cajas => ("{1;2;2;3;3;3;4;9}", ""),
                Tipo::Superficie | Tipo::Contorno | Tipo::Calor => ("\\sin x\\cdot \\cos y", ""),
                Tipo::Campo | Tipo::Corriente => ("-y", "x"),
                Tipo::Pendientes => ("x-y", ""),
                Tipo::Region => ("y<x^{2}", ""),
                Tipo::Integral | Tipo::Tangente => ("x^{2}", ""),
                Tipo::Violin | Tipo::Densidad => ("{1;2;2;3;3;3;4;9}", ""),
                Tipo::Curva3 => ("\\cos t", "\\sin t"),
                Tipo::Superficie3 => ("\\cos u\\cdot v", "\\sin u\\cdot v"),
                _ => ("", "{1;4;2;5}"),
            };
            let mut f = Fig::de(t);
            f.capas = vec![Capa { c: match t { Tipo::Puntos3 => "{1;2;3;4}", Tipo::Curva3 => "t", Tipo::Superficie3 => "v", _ => "" }.into(), ..capa(t, a, b) }];
            if t == Tipo::Puntos3 {
                f.capas[0].a = "{1;2;3;4}".into();
            }
            let r = f.pinta(120.0, 80.0, &h, &|_| None);
            assert!(r.errors.is_empty(), "{t:?}: {:?}", r.errors);
            let vacia = Fig { capas: vec![capa(t, "", "")], ..f.clone() }.pinta(120.0, 80.0, &h, &|_| None);
            let vivo = |c: &C| c.iter().max().unwrap() - c.iter().min().unwrap() > 28;
            let color = |r: &PlotRendered| {
                r.prims.iter().any(|p| match p {
                    P::Path { stroke, fill, .. } | P::Rect { stroke, fill, .. } => stroke.as_ref().is_some_and(|s| vivo(&s.0)) || fill.as_ref().is_some_and(vivo),
                    P::Dot { fill, stroke, .. } => vivo(fill) || stroke.as_ref().is_some_and(|s| vivo(&s.0)),
                    _ => false,
                })
            };
            assert!(vacia.errors.is_empty() && color(&r) && !color(&vacia), "{t:?} no dibuja nada");
            let fuera = r.prims.iter().any(|p| matches!(p, P::Path { pts, .. } if pts.iter().any(|q| !q.0.is_finite() || !q.1.is_finite())));
            assert!(!fuera, "{t:?} con puntos no finitos");
        }
    }
    #[test]
    fn asintota_cortada() {
        let v = muestrea(&|x: f64| 1.0 / x, -5.0, 5.01, false);
        assert!(v.iter().any(|p| p.1.is_nan()));
        let v = muestrea(&|x: f64| x.sqrt(), -5.0, 5.0, false);
        assert!(v.iter().filter(|p| p.1.is_finite()).map(|p| p.0).fold(9.0, f64::min).abs() < 1e-3);
    }
    #[test]
    fn intervalos_malos_no_fallan() {
        for r in [[0.0, 0.0], [f64::NAN, 1.0], [5.0, -5.0], [0.0, f64::INFINITY]] {
            let f = Fig { x: r, y: r, capas: vec![capa(Tipo::Superficie, "x", "")], ..Fig::default() };
            assert!(!f.pinta(100.0, 70.0, &Hoja::new(), &|_| None).errors.is_empty());
        }
    }
}
