//! Libro de una hoja de cálculo: celdas, estilos, valores y su dibujo en milímetros.
//!
//! Lo usan la pizarra y el documento. La ventana que lo edita está en la interfaz.
use crate::fig::C;
use crate::render::{PlotAnchor as A, PlotPrim as P, PlotRendered};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use strix_calc::grid::{self, CellRef, Cells, col_to_letters};
use strix_calc::{Options, Quantity, Worksheet};

pub const FILAS: u32 = 1000;
pub const COLS: u32 = 78;
/// Ancho normal de una columna y alto de una fila, en puntos de pantalla.
pub const ANCHO: f32 = 84.0;
const ALTO: f64 = 23.0;
/// Milímetros por punto de pantalla en un libro sin ampliar.
const MM: f64 = 0.23;
const ALTO_MAX: f64 = 225.0;

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Estilo {
    pub negrita: bool,
    pub cursiva: bool,
    pub fondo: Option<C>,
    pub tinta: Option<C>,
    /// 0 según el contenido, 1 izquierda, 2 centro, 3 derecha.
    pub alin: u8,
    /// 0 general, 1 número con decimales, 2 porcentaje, 3 euros, 4 científico.
    pub formato: u8,
    pub dec: Option<u8>,
    pub borde: bool,
}
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Libro {
    pub titulo: String,
    pub celdas: Cells,
    pub estilos: BTreeMap<String, Estilo>,
    pub anchos: BTreeMap<u32, f32>,
}
impl Libro {
    /// Ancho de una columna en puntos de pantalla.
    pub fn ancho(&self, c: u32) -> f32 {
        self.anchos.get(&c).copied().filter(|x| x.is_finite()).unwrap_or(ANCHO).clamp(24.0, 600.0)
    }
    /// Palabras de las fórmulas que pueden ser variables de la pizarra.
    pub fn nombres(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .celdas
            .values()
            .filter(|s| s.starts_with('='))
            .flat_map(|s| s.split(|c: char| !(c.is_alphanumeric() || c == '_')))
            .filter(|w| w.starts_with(char::is_alphabetic) && CellRef::parse(w).is_none())
            .map(str::to_string)
            .collect();
        v.sort();
        v.dedup();
        v
    }
    /// Última fila y columna con algo.
    pub fn usado(&self) -> (u32, u32) {
        self.celdas.keys().chain(self.estilos.keys()).filter_map(|k| CellRef::parse(k)).fold((0, 0), |m, a| (m.0.max(a.row), m.1.max(a.col)))
    }
    /// Celdas listas para calcular: los números con punto y las fórmulas sin espacios.
    pub fn fuentes(&self) -> Cells {
        self.celdas
        .iter()
        .filter_map(|(k, s)| {
            let a = CellRef::parse(k)?;
            Some((a.a1(), if s.trim_start().starts_with('=') { s.trim().to_string() } else { numero(s).map_or_else(|| s.clone(), |x| x.to_string()) }))
        })
        .collect()
    }
}
/// «2,5» → 2.5. Sólo números sueltos.
pub fn numero(s: &str) -> Option<f64> {
    let s = s.trim();
    let t = if s.contains(',') && !s.contains('.') { s.replacen(',', ".", 1) } else { s.to_string() };
    if !t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
        return None;
    }
    if let Some(p) = t.strip_suffix('%') {
        return p.trim().parse::<f64>().ok().map(|x| x / 100.0);
    }
    t.parse().ok().filter(|x: &f64| x.is_finite())
}
pub fn rango(s: &str) -> Option<(CellRef, CellRef)> {
    let s = s.trim().replace('$', "").to_uppercase();
    let (a, b) = s.split_once(':').unwrap_or((&s, &s));
    let (a, b) = (CellRef::parse(a.trim())?, CellRef::parse(b.trim())?);
    Some((CellRef::new(a.row.min(b.row), a.col.min(b.col)), CellRef::new(a.row.max(b.row), a.col.max(b.col))))
}
/// Números de un rango, por columnas. Los textos y las celdas vacías se saltan.
pub fn numeros(v: &Cells, s: &str) -> Option<Vec<f64>> {
    let (a, b) = rango(s)?;
    let mut o = vec![];
    for c in a.col..=b.col.min(COLS) {
        for r in a.row..=b.row.min(FILAS) {
            if let Some(x) = v.get(&CellRef::new(r, c).a1()).and_then(|t| numero(t.split_whitespace().next()?)) {
                o.push(x);
            }
        }
    }
    Some(o)
}
/// Texto que se ve en una celda.
pub fn muestra(v: &str, e: Option<&Estilo>, dec: u8, coma: bool) -> String {
    let (cab, resto) = match v.split_once(' ') {
        Some((a, b)) if a.parse::<f64>().is_ok() => (a, format!(" {b}")),
        _ => (v, String::new()),
    };
    let Some(x) = numero(cab).filter(|_| !cab.ends_with('%') || resto.is_empty()) else { return v.into() };
    let f = e.map_or(0, |e| e.formato);
    let d = e.and_then(|e| e.dec);
    let fijo = |x: f64, d: usize| {
        let s = format!("{x:.d$}");
        if s.trim_start_matches('-').chars().all(|c| matches!(c, '0' | '.')) { s.replace('-', "") } else { s }
    };
    let general = |x: f64| {
        if let Some(d) = d {
            fijo(x, d.into())
        } else if x != 0.0 && (x.abs() < 1e-4 || x.abs() >= 1e12) {
            format!("{x:.3e}")
        } else {
            let s = fijo(x, usize::from(dec.max(2)));
            if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
        }
    };
    let s = match f {
        1 | 3 => {
            let s = fijo(x, d.unwrap_or(2).into());
            if crate::fig::MILES.load(std::sync::atomic::Ordering::Relaxed) > 0 {
                return crate::fig::separa(&s) + if f == 3 { " €" } else { "" } + &resto;
            }
            // Miles separados con un espacio fino.
            let (ent, frac) = s.split_once('.').map_or((s.as_str(), String::new()), |(a, b)| (a, format!(".{b}")));
            let (sg, ent) = ent.strip_prefix('-').map_or(("", ent), |x| ("-", x));
            let n = ent.len();
            let m: String = ent.chars().enumerate().flat_map(|(i, c)| (i > 0 && (n - i).is_multiple_of(3)).then_some('\u{202f}').into_iter().chain([c])).collect();
            format!("{sg}{m}{frac}{}", if f == 3 { " €" } else { "" })
        }
        2 => format!("{} %", fijo(x * 100.0, d.unwrap_or(1).into())),
        4 => format!("{x:.*e}", usize::from(d.unwrap_or(3))),
        _ => general(x),
    };
    (if crate::fig::MILES.load(std::sync::atomic::Ordering::Relaxed) > 0 { crate::fig::separa(&s) } else if coma { s.replace('.', ",") } else { s }) + &resto
}


/// Columnas con números, como rangos: «A1:A9».
pub fn columnas(v: &Cells) -> Vec<String> {
    let mut m: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for (k, s) in v {
        if let Some(a) = CellRef::parse(k)
            && s.split_whitespace().next().and_then(numero).is_some()
        {
            let e = m.entry(a.col).or_insert((a.row, a.row));
            *e = (e.0.min(a.row), e.1.max(a.row));
        }
    }
    m.into_iter().map(|(c, (a, b))| format!("{0}{1}:{0}{2}", col_to_letters(c), a + 1, b + 1)).collect()
}
/// Calcula el libro con las variables de `ws`, sin tocarlas. Devuelve lo que se ve en cada celda y
/// las que son números.
pub fn valores(ws: &Worksheet, b: &Libro) -> (Cells, Vec<(String, Quantity)>) {
    let mut h = ws.clone();
    h.set_options(Options { digits: 10, ..Options::default() });
    let v = grid::calculate(&mut h, &b.fuentes());
    let n = v
        .keys()
        .filter_map(|k| match h.scope().get(k) {
            Some(strix_calc::Value::Scalar(q)) if q.value.is_finite() => Some((k.clone(), *q)),
            _ => None,
        })
        .collect();
    (v, n)
}
impl Libro {
    /// Filas y columnas que se dibujan en el papel.
    fn cuadro(&self) -> (u32, u32) {
        let (f, c) = self.usado();
        ((f + 1).clamp(3, FILAS), (c + 1).clamp(2, COLS))
    }
    /// Ancho natural en milímetros.
    pub fn natural(&self) -> f64 {
        (0..self.cuadro().1).map(|c| f64::from(self.ancho(c)) * MM).sum::<f64>().clamp(30.0, 165.0)
    }
    /// Dibuja la hoja con `w` milímetros de ancho y el alto que pidan sus filas.
    pub fn pinta(&self, v: &Cells, w: f64, dec: u8, coma: bool) -> PlotRendered {
        const LINEA: C = [190, 196, 205];
        let (nf, nc) = self.cuadro();
        let xs: Vec<f64> = std::iter::once(0.0)
            .chain((0..nc).scan(0.0, |x, c| {
                *x += f64::from(self.ancho(c));
                Some(*x)
            }))
            .collect();
        let z = w / xs.last().copied().unwrap_or(1.0).max(1.0);
        let alto = ALTO * z;
        let cab = if self.titulo.trim().is_empty() { 0.0 } else { alto * 1.1 };
        let nf = nf.min((((ALTO_MAX - cab) / alto) as u32).max(1));
        let h = cab + alto * f64::from(nf);
        let mut o = PlotRendered { size: (w, h), viewport: [0.0, cab, w, h - cab], ..PlotRendered::default() };
        // Alto de las mayúsculas de una letra de 12 puntos de pantalla.
        let letra = 8.6 * z;
        if cab > 0.0 {
            o.prims.push(P::Text { at: (0.4, cab * 0.68), text: self.titulo.chars().take(80).collect(), height: letra * 1.05, bold: true, anchor: A::Left, color: [30, 34, 40] });
        }
        o.prims.push(P::Rect { rect: [0.0, cab, w, h - cab], fill: Some([255; 3]), stroke: None });
        let celdas = || (0..nf).flat_map(|f| xs.windows(2).zip(0u32..).map(move |(x, c)| (CellRef::new(f, c).a1(), x[0] * z, cab + alto * f64::from(f), (x[1] - x[0]) * z)));
        for (k, x, y, an) in celdas() {
            if let Some(c) = self.estilos.get(&k).and_then(|e| e.fondo) {
                o.prims.push(P::Rect { rect: [x, y, an, alto], fill: Some(c), stroke: None });
            }
        }
        let mut raya = |a: (f64, f64), b: (f64, f64)| o.prims.push(P::Path { pts: vec![a, b], closed: false, stroke: Some((LINEA, 0.12)), fill: None, dash: vec![] });
        for f in 0..=nf {
            let y = cab + alto * f64::from(f);
            raya((0.0, y), (w, y));
        }
        for x in &xs {
            raya((x * z, cab), (x * z, h));
        }
        for (k, x, y, an) in celdas() {
            let e = self.estilos.get(&k);
            if e.is_some_and(|e| e.borde) {
                o.prims.push(P::Rect { rect: [x, y, an, alto], fill: None, stroke: Some(([40, 44, 52], 0.3)) });
            }
            let Some(t) = v.get(&k).filter(|t| !t.is_empty()) else { continue };
            let logico = matches!(t.as_str(), "TRUE" | "FALSE");
            let num = numero(t.split_whitespace().next().unwrap_or("")).is_some();
            let mut s = match t.as_str() {
                "TRUE" if coma => "VERDADERO".into(),
                "FALSE" if coma => "FALSO".into(),
                _ => muestra(t, e, dec, coma),
            };
            let negrita = e.is_some_and(|e| e.negrita);
            let caben = ((an - 1.0) / (letra * if negrita { 0.82 } else { 0.76 })).max(1.0) as usize;
            if s.chars().count() > caben {
                // Un número cortado engañaría: se avisa como en cualquier hoja.
                s = if num { "#".repeat(caben.min(6)) } else { s.chars().take(caben.saturating_sub(1).max(1)).chain(['…']).collect() };
            }
            let a = match e.map_or(0, |e| e.alin) {
                1 => A::Left,
                2 => A::Center,
                3 => A::Right,
                _ if logico => A::Center,
                _ if num => A::Right,
                _ => A::Left,
            };
            let px = match a {
                A::Center => x + an / 2.0,
                A::Right => x + an - letra * 0.5,
                _ => x + letra * 0.5,
            };
            let color = if t.starts_with('#') { [200, 30, 30] } else { e.and_then(|e| e.tinta).unwrap_or([25, 28, 33]) };
            o.prims.push(P::Text { at: (px, y + alto / 2.0 + letra / 2.0), text: s, height: letra, bold: negrita, anchor: a, color });
        }
        o
    }
}

/// Hojas ya calculadas de un documento, en orden de lectura.
#[derive(Clone, Debug, Default)]
pub struct Hojas(Vec<(String, Cells)>);
impl Hojas {
    pub fn pon(&mut self, titulo: &str, v: Cells) {
        self.0.push((titulo.trim().to_string(), v));
    }
    /// Números de «A1:A9», de la última hoja, o de «Hoja2!A1:A9», por título o por orden.
    pub fn numeros(&self, s: &str) -> Option<Vec<f64>> {
        let (v, r) = match s.split_once('!') {
            Some((n, r)) => {
                let n = n.trim().trim_matches('\'');
                let orden = |i: usize| ["Hoja", "Sheet"].iter().any(|p| n.eq_ignore_ascii_case(&format!("{p}{}", i + 1)));
                (&self.0.iter().enumerate().rev().find(|(i, h)| h.0.eq_ignore_ascii_case(n) || orden(*i))?.1.1, r)
            }
            None => (&self.0.last()?.1, s),
        };
        numeros(v, r)
    }
    /// Columnas con números, con el nombre de su hoja: «Hoja1!A1:A9».
    pub fn rangos(&self, hoja: &str) -> Vec<String> {
        self.0.iter().enumerate().flat_map(|(i, (_, v))| columnas(v).into_iter().map(move |r| format!("{hoja}{}!{r}", i + 1))).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn el_libro_usa_las_variables_y_no_las_cambia() {
        let mut ws = Worksheet::new(Options::default());
        ws.eval_statement("k := 3");
        ws.eval_statement("A1 := 50");
        let mut b = Libro::default();
        for (k, s) in [("A1", "2"), ("A2", "4,5"), ("A3", "=SUM(A1:A2)*k"), ("B1", "Total")] {
            b.celdas.insert(k.into(), s.into());
        }
        let (v, n) = valores(&ws, &b);
        assert_eq!(v["A3"], "19.5");
        assert!(n.iter().any(|(k, q)| k == "A3" && q.value == 19.5));
        assert!(matches!(ws.scope().get("A1"), Some(strix_calc::Value::Scalar(q)) if q.value == 50.0));
        let d = b.pinta(&v, 60.0, 4, true);
        assert!(d.prims.iter().any(|p| matches!(p, P::Text { text, .. } if text == "19,5")));
        let mut h = Hojas::default();
        h.pon("Cargas", v);
        assert_eq!(h.numeros("A1:A3"), Some(vec![2.0, 4.5, 19.5]));
        assert_eq!(h.numeros("cargas!A1:A2"), h.numeros("Hoja1!A1:A2"));
        assert!(h.numeros("Otra!A1").is_none());
    }
}
