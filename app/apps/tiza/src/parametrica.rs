//! Imágenes paramétricas: un SVG, o un HTML, cuyas medidas son expresiones entre llaves.
//!
//! `width="{b}"` toma el valor de `b`. `for="i in 1..n"` repite un elemento e `if="n > 2"` lo pone o
//! lo quita. `<param name="b" value="300 mm"/>` da un valor de partida y `<cota …/>` acota.
//!
//! Lo que se lee puede venir de cualquiera: no se ejecuta ningún guion, no se abre ningún archivo ni
//! dirección, y hay un tope de elementos.
use crate::mates::l;
use crate::modelo::Rgb3;
use egui::{Color32, Rect, Vec2, pos2, vec2};
use nucleo::{Formato, Hoja};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

/// Lo que hay al empezar uno: nada.
pub(crate) const VACIA: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n</svg>\n";
/// Dibujos para las pruebas. No salen en la app.
#[cfg(test)]
pub(crate) const PRUEBAS: [&str; 6] = [include_str!("../pruebas/columna.svg"), include_str!("../pruebas/circular.svg"), include_str!("../pruebas/viga.svg"), include_str!("../pruebas/te.svg"), include_str!("../pruebas/perfil.svg"), include_str!("../pruebas/zapata.svg")];
pub(crate) const UNIDADES: [(&str, f64); 4] = [("mm", 0.001), ("cm", 0.01), ("m", 1.0), ("in", 0.0254)];
/// Tope de lo que se dibuja, ya repetido.
const TOPE: usize = 20_000;
const HONDO: usize = 60;
pub(crate) const LARGO: usize = 2 << 20;

/// Código de un dibujo. Se copia y se compara sin recorrerlo: puede ser largo.
#[derive(Clone)]
pub(crate) struct Fuente(Arc<str>, u64);
impl Fuente {
    pub fn sello(&self) -> u64 {
        self.1
    }
}
impl From<&str> for Fuente {
    fn from(s: &str) -> Self {
        let mut h = DefaultHasher::new();
        s.hash(&mut h);
        Fuente(s.into(), h.finish())
    }
}
impl Default for Fuente {
    fn default() -> Self {
        "".into()
    }
}
impl std::ops::Deref for Fuente {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl PartialEq for Fuente {
    fn eq(&self, o: &Self) -> bool {
        self.1 == o.1 && (Arc::ptr_eq(&self.0, &o.0) || self.0 == o.0)
    }
}
impl std::fmt::Debug for Fuente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:x}", self.1)
    }
}
impl Serialize for Fuente {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}
impl<'de> Deserialize<'de> for Fuente {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(String::deserialize(d)?.as_str().into())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Viva {
    pub fuente: Fuente,
    /// Lo que mide una unidad del dibujo.
    pub unidad: String,
    /// Medidas totales a las que se estira el dibujo entero.
    pub ancho: String,
    pub alto: String,
    /// El marco se ajusta a lo dibujado, y no al que diga el archivo.
    pub encaja: bool,
    pub papel: Option<Rgb3>,
    /// Sin la caja alrededor cuando no está elegida.
    pub solo: bool,
}
impl Default for Viva {
    fn default() -> Self {
        Viva { fuente: Fuente::default(), unidad: "mm".into(), ancho: String::new(), alto: String::new(), encaja: true, papel: None, solo: false }
    }
}
impl Viva {
    pub fn de(fuente: &str) -> Viva {
        let fuente = Fuente::from(fuente.trim_start_matches('\u{feff}'));
        let d = lee(&fuente);
        let encaja = d.html || d.raiz.atributo("viewBox").is_none();
        // Un dibujo de fuera suele ir en negro sobre blanco; el que usa el color del texto se adapta, y uno en blanco no lleva papel.
        let papel = (!fuente.contains("currentColor") && d.raiz.elementos().next().is_some()).then_some([255, 255, 255]);
        // Sin medidas que cambiar es una imagen más: no hace falta la caja.
        let solo = d.puertos.is_empty();
        Viva { fuente, encaja, papel, solo, ..Viva::default() }
    }
    pub fn sana(&mut self) {
        if self.fuente.len() > LARGO {
            self.fuente = Fuente::default();
        }
        for s in [&mut self.unidad, &mut self.ancho, &mut self.alto] {
            *s = s.chars().take(400).collect();
        }
    }
    fn metros(&self) -> f64 {
        UNIDADES.iter().find(|u| u.0 == self.unidad).map_or(0.001, |u| u.1)
    }
    /// Entradas de la caja: las medidas declaradas y todo nombre que se use.
    pub fn puertos(&self) -> Vec<String> {
        let d = lee(&self.fuente);
        let mut v = d.puertos.clone();
        let h = Hoja::new();
        for p in h.libres(&self.ancho).into_iter().chain(h.libres(&self.alto)) {
            if !v.contains(&p) {
                v.push(p);
            }
        }
        v
    }
}
/// ¿Parece el código de un dibujo?
pub(crate) fn es_codigo(s: &str) -> bool {
    let t = s.trim_start_matches('\u{feff}').trim_start().get(..400.min(s.trim_start_matches('\u{feff}').trim_start().len())).unwrap_or("").to_lowercase();
    s.len() <= LARGO && (t.starts_with("<svg") || t.starts_with("<!doctype html") || t.starts_with("<html") || (t.starts_with("<?xml") || t.starts_with("<!--") || t.starts_with("<!doctype svg")) && s.contains("<svg"))
}

/// El número «redondo» más cercano: 1, 2 o 5 por una potencia de diez.
pub(crate) fn redondo(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return 1.0;
    }
    let p = 10f64.powf(x.abs().log10().floor());
    let m = x.abs() / p;
    let m = if m < 1.5 { 1.0 } else if m < 3.5 { 2.0 } else if m < 7.5 { 5.0 } else { 10.0 };
    format!("{:.12}", m * p * x.signum()).parse().unwrap_or(x)
}

// ---------------------------------------------------------------- lectura
#[derive(Clone, Debug)]
pub(crate) struct Atr {
    pub nombre: String,
    pub valor: String,
    /// Sitio del valor en el código, sin las comillas.
    pub r: Range<usize>,
    /// Sitio del atributo entero.
    pub todo: Range<usize>,
}
#[derive(Clone, Debug)]
pub(crate) enum Hijo {
    E(El),
    T(String, Range<usize>),
}
#[derive(Clone, Debug, Default)]
pub(crate) struct El {
    pub nombre: String,
    pub atr: Vec<Atr>,
    pub hijos: Vec<Hijo>,
    /// Orden en el código: es como se le llama al pulsarlo.
    pub k: usize,
    /// Justo detrás del nombre: ahí se añaden atributos.
    pub tras: usize,
    /// Donde acaba la etiqueta de apertura.
    pub abre: usize,
    /// Donde empieza la de cierre.
    pub cierra: usize,
    pub todo: Range<usize>,
}
impl El {
    pub fn atributo(&self, n: &str) -> Option<&str> {
        self.atr.iter().find(|a| a.nombre == n).map(|a| a.valor.as_str())
    }
    pub fn elementos(&self) -> impl Iterator<Item = &El> {
        self.hijos.iter().filter_map(|h| if let Hijo::E(e) = h { Some(e) } else { None })
    }
    fn texto(&self) -> String {
        self.hijos.iter().map(|h| match h { Hijo::T(s, _) => s.clone(), Hijo::E(e) => e.texto() }).collect()
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Medida {
    pub nombre: String,
    pub valor: String,
    pub r: Range<usize>,
}
#[derive(Debug, Default)]
pub(crate) struct Doc {
    pub raiz: El,
    pub estilos: String,
    pub medidas: Vec<Medida>,
    pub puertos: Vec<String>,
    /// No lleva ningún SVG dentro: se dibujan sus cajas.
    pub html: bool,
    pub guion: bool,
}
const SOLAS: [&str; 13] = ["param", "input", "br", "img", "hr", "meta", "link", "base", "col", "embed", "source", "wbr", "area"];

fn descifra(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut o = String::with_capacity(s.len());
    let mut q = s;
    while let Some(i) = q.find('&') {
        o.push_str(&q[..i]);
        q = &q[i..];
        let fin = q.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let c = fin.and_then(|f| {
            let n = &q[1..f];
            if let Some(n) = n.strip_prefix('#') {
                return n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32);
            }
            Some(match n {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                "deg" => '°',
                "times" => '×',
                "middot" => '·',
                "Oslash" => 'Ø',
                "oslash" => 'ø',
                "phi" => 'φ',
                "Phi" => 'Φ',
                "sigma" => 'σ',
                "alpha" => 'α',
                "beta" => 'β',
                "plusmn" => '±',
                "ge" => '≥',
                "le" => '≤',
                "sup2" => '²',
                _ => return None,
            })
        });
        match (c, fin) {
            (Some(c), Some(f)) => {
                o.push(c);
                q = &q[f + 1..];
            }
            _ => {
                o.push('&');
                q = &q[1..];
            }
        }
    }
    o.push_str(q);
    o
}
pub(crate) fn cifra(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).fold(String::with_capacity(s.len()), |mut o, c| {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c => o.push(c),
        }
        o
    })
}
/// Árbol de un SVG o un HTML, aunque no esté bien cerrado.
fn arbol(s: &str) -> El {
    let b = s.as_bytes();
    let mut pila = vec![El::default()];
    let mut k = 0;
    let mut i = 0;
    let busca = |de: usize, q: &str| s.get(de..).and_then(|t| t.find(q)).map_or(s.len(), |x| de + x);
    let cierra = |pila: &mut Vec<El>, desde: usize, hasta: usize| {
        if pila.len() > 1
            && let Some(mut e) = pila.pop()
            && let Some(p) = pila.last_mut()
        {
            e.cierra = desde.max(e.abre);
            e.todo.end = hasta.max(e.cierra);
            p.hijos.push(Hijo::E(e));
        }
    };
    let pon = |pila: &mut Vec<El>, t: String, r: Range<usize>| {
        if let Some(p) = pila.last_mut().filter(|_| !t.is_empty()) {
            p.hijos.push(Hijo::T(t, r));
        }
    };
    while i < b.len() {
        let etiqueta = b[i] == b'<' && b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?'));
        if !etiqueta {
            let mut j = i + 1;
            while j < b.len() && !(b[j] == b'<' && b.get(j + 1).is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?'))) {
                j += 1;
            }
            pon(&mut pila, descifra(&s[i..j]), i..j);
            i = j;
            continue;
        }
        let q = &s[i..];
        if q.starts_with("<!--") {
            i = (busca(i + 4, "-->") + 3).min(s.len());
        } else if q.starts_with("<![CDATA[") {
            let f = busca(i + 9, "]]>");
            pon(&mut pila, s[i + 9..f].into(), i + 9..f);
            i = (f + 3).min(s.len());
        } else if q.starts_with("<!") || q.starts_with("<?") {
            let f = busca(i, ">");
            i = if s[i..f].contains('[') { busca(i, "]>") + 2 } else { f + 1 }.min(s.len());
        } else if q.starts_with("</") {
            let f = busca(i, ">");
            let n = s[i + 2..f].trim();
            if let Some(p) = pila.iter().rposition(|e| e.nombre.eq_ignore_ascii_case(n)).filter(|p| *p > 0) {
                while pila.len() > p {
                    // Lo que quedó sin cerrar acaba donde su padre.
                    let fin = if pila.len() == p + 1 { (f + 1).min(s.len()) } else { i };
                    cierra(&mut pila, i, fin);
                }
            }
            i = (f + 1).min(s.len());
        } else {
            let mut j = i + 1;
            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' && b[j] != b'/' {
                j += 1;
            }
            k += 1;
            let mut e = El { nombre: s[i + 1..j].into(), k, tras: j, todo: i..i, ..El::default() };
            let mut sola = false;
            loop {
                while j < b.len() && (b[j].is_ascii_whitespace() || b[j] == b'/') {
                    sola = b[j] == b'/';
                    j += 1;
                }
                if j >= b.len() {
                    break;
                }
                if b[j] == b'>' {
                    j += 1;
                    break;
                }
                sola = false;
                let a = j;
                while j < b.len() && !b[j].is_ascii_whitespace() && !matches!(b[j], b'=' | b'>' | b'/') {
                    j += 1;
                }
                if j == a {
                    j += 1;
                    while !s.is_char_boundary(j) {
                        j += 1;
                    }
                    continue;
                }
                let nombre = s[a..j].to_string();
                let mut m = j;
                while m < b.len() && b[m].is_ascii_whitespace() {
                    m += 1;
                }
                let mut r = j..j;
                if m < b.len() && b[m] == b'=' {
                    m += 1;
                    while m < b.len() && b[m].is_ascii_whitespace() {
                        m += 1;
                    }
                    if m < b.len() && matches!(b[m], b'"' | b'\'') {
                        let f = busca(m + 1, if b[m] == b'"' { "\"" } else { "'" });
                        r = m + 1..f;
                        j = (f + 1).min(s.len());
                    } else {
                        let mut f = m;
                        while f < b.len() && !b[f].is_ascii_whitespace() && b[f] != b'>' {
                            f += 1;
                        }
                        r = m..f;
                        j = f;
                    }
                }
                if !e.atr.iter().any(|x| x.nombre == nombre) {
                    e.atr.push(Atr { nombre, valor: descifra(&s[r.clone()]), r, todo: a..j });
                }
            }
            e.abre = j;
            let n = e.nombre.to_ascii_lowercase();
            i = j;
            if !sola && matches!(n.as_str(), "script" | "style") {
                let fin = format!("</{n}");
                let f = s[j..].to_ascii_lowercase().find(&fin).map_or(s.len(), |x| j + x);
                e.hijos.push(Hijo::T(s[j..f].into(), j..f));
                i = (busca(f, ">") + 1).min(s.len());
                sola = true;
            }
            pila.push(e);
            // Lo que se anida sin fin se deja plano.
            if sola || SOLAS.contains(&n.as_str()) || pila.len() > HONDO {
                cierra(&mut pila, i, i);
            }
        }
    }
    while pila.len() > 1 {
        cierra(&mut pila, s.len(), s.len());
    }
    pila.pop().unwrap_or_default()
}
#[derive(Debug, PartialEq)]
enum Trozo<'a> {
    L(&'a str),
    E(&'a str),
}
/// Separa lo escrito tal cual de lo que va entre llaves.
fn trozos(s: &str) -> Vec<Trozo<'_>> {
    let mut o = vec![];
    let mut q = 0;
    let mut i = 0;
    let b = s.as_bytes();
    while i < b.len() {
        if b[i] == b'{' {
            let mut p = 0;
            let f = b[i..].iter().position(|c| {
                p += i32::from(*c == b'{') - i32::from(*c == b'}');
                p == 0
            });
            if let Some(f) = f.filter(|f| *f > 1) {
                if i > q {
                    o.push(Trozo::L(&s[q..i]));
                }
                o.push(Trozo::E(s[i + 1..i + f].trim()));
                i += f + 1;
                q = i;
                continue;
            }
        }
        i += 1;
    }
    if q < s.len() {
        o.push(Trozo::L(&s[q..]));
    }
    o
}
pub(crate) fn sin_llaves(s: &str) -> &str {
    match trozos(s.trim()).as_slice() {
        [Trozo::E(e)] => e,
        _ => s.trim(),
    }
}
/// «i in 1..n step 2» → nombre, principio, fin y paso.
fn vueltas(s: &str) -> Option<(&str, &str, &str, &str)> {
    let (v, r) = sin_llaves(s).split_once(" in ")?;
    let (a, r) = r.split_once("..")?;
    let (b, p) = r.split_once(" step ").unwrap_or((r, "1"));
    let v = v.trim();
    (!v.is_empty() && v.chars().all(|c| c.is_alphanumeric() || c == '_')).then(|| (v, a.trim(), b.trim(), p.trim()))
}
/// Partes de una condición que dan un número.
fn sumandos<'a>(s: &'a str, o: &mut Vec<&'a str>) {
    match parte_cond(s) {
        Cond::O(v) | Cond::Y(v) => v.into_iter().for_each(|s| sumandos(s, o)),
        Cond::No(s) => sumandos(s, o),
        Cond::Comp(a, _, b) => o.extend([a, b]),
        Cond::Suelta(s) => o.push(s),
    }
}
enum Cond<'a> {
    O(Vec<&'a str>),
    Y(Vec<&'a str>),
    No(&'a str),
    Comp(&'a str, &'a str, &'a str),
    Suelta(&'a str),
}
fn parte_cond(s: &str) -> Cond<'_> {
    let mut s = s.trim();
    // Posiciones de `q` fuera de paréntesis.
    let fuera = |s: &str, q: &str| -> Vec<usize> {
        let mut p = 0;
        s.char_indices()
            .filter(|(i, c)| {
                p += i32::from(matches!(c, '(' | '{' | '[')) - i32::from(matches!(c, ')' | '}' | ']'));
                p == 0 && s[*i..].starts_with(q)
            })
            .map(|x| x.0)
            .collect()
    };
    while s.starts_with('(') && fuera(s, ")").first() == Some(&(s.len() - 1)) {
        s = s[1..s.len() - 1].trim();
    }
    for (q, o) in [(" or ", true), (" and ", false)] {
        let v = fuera(s, q);
        if !v.is_empty() {
            let mut a = 0;
            let mut t: Vec<&str> = v.into_iter().map(|i| { let x = &s[a..i]; a = i + q.len(); x }).collect();
            t.push(&s[a..]);
            return if o { Cond::O(t) } else { Cond::Y(t) };
        }
    }
    if let Some(r) = s.strip_prefix("not ") {
        return Cond::No(r);
    }
    for q in ["==", "!=", "<=", ">=", "≤", "≥", "<", ">"] {
        if let Some(i) = fuera(s, q).first() {
            return Cond::Comp(&s[..*i], q, &s[i + q.len()..]);
        }
    }
    Cond::Suelta(s)
}
fn repite(e: &El) -> Option<(&str, &str, &str, &str)> {
    e.atributo("for").and_then(vueltas)
}
fn muda(n: &str) -> bool {
    matches!(n, "script" | "param" | "metadata" | "title" | "desc" | "head" | "meta" | "link" | "input" | "label" | "button" | "noscript" | "iframe" | "object" | "embed" | "canvas")
        || n.contains(':')
        // Efectos que con dos números pueden tener al equipo ocupado un buen rato.
        || matches!(n, "feTurbulence" | "feConvolveMatrix" | "feMorphology" | "feDiffuseLighting" | "feSpecularLighting" | "feImage" | "feturbulence" | "feconvolvematrix" | "femorphology" | "fediffuselighting" | "fespecularlighting" | "feimage")
}
fn sirve(a: &str) -> bool {
    !a.starts_with("on") && !matches!(a, "for" | "if" | "xmlns" | "contenteditable") && (!a.contains(':') || a.starts_with("xlink:") || a.starts_with("xml:"))
}
/// Expresiones que quedan sin valor en `e`, por orden de aparición.
fn usa(e: &El, h: &Hoja, vistas: &mut HashMap<String, Vec<String>>, lazos: &mut Vec<String>, o: &mut Vec<String>) {
    if muda(&e.nombre.to_ascii_lowercase()) {
        return;
    }
    let antes = lazos.len();
    let mut x: Vec<&str> = vec![];
    let v = repite(e);
    if let Some((_, a, b, p)) = v {
        x.extend([a, b, p]);
    }
    let mut dentro: Vec<&str> = vec![];
    for a in &e.atr {
        if a.nombre == "if" {
            sumandos(sin_llaves(&a.valor), &mut dentro);
        } else if sirve(&a.nombre) {
            dentro.extend(trozos(&a.valor).into_iter().filter_map(|t| if let Trozo::E(s) = t { Some(s) } else { None }));
        }
    }
    let estilo = e.nombre.eq_ignore_ascii_case("style");
    for t in &e.hijos {
        if let Hijo::T(s, _) = t && !estilo {
            dentro.extend(trozos(s).into_iter().filter_map(|t| if let Trozo::E(s) = t { Some(s) } else { None }));
        }
    }
    let mut apunta = |x: &[&str], lazos: &[String]| {
        for s in x {
            let f = vistas.entry((*s).to_string()).or_insert_with(|| h.libres(s));
            for n in f {
                if !lazos.contains(n) && !o.contains(n) {
                    o.push(n.clone());
                }
            }
        }
    };
    apunta(&x, lazos);
    if let Some(v) = v {
        lazos.push(h.nombre(v.0).unwrap_or_else(|| v.0.into()));
    }
    apunta(&dentro, lazos);
    for q in e.elementos() {
        usa(q, h, vistas, lazos, o);
    }
    lazos.truncate(antes);
}
fn busca_svg(e: &El) -> Option<&El> {
    e.elementos().find(|x| x.nombre.eq_ignore_ascii_case("svg")).or_else(|| e.elementos().find_map(busca_svg))
}
fn recoge<'a>(e: &'a El, f: &mut dyn FnMut(&'a El)) {
    f(e);
    e.elementos().for_each(|x| recoge(x, f));
}
fn lee_ya(s: &str) -> Doc {
    let todo = arbol(s);
    let h = Hoja::new();
    let mut d = Doc::default();
    let mut campos = vec![];
    recoge(&todo, &mut |e| match e.nombre.to_ascii_lowercase().as_str() {
        "script" => d.guion = true,
        "param" => {
            if let (Some(n), Some(v)) = (e.atributo("name"), e.atr.iter().find(|a| a.nombre == "value"))
                && let Some(nombre) = h.nombre(n)
                && !d.medidas.iter().any(|m| m.nombre == nombre)
            {
                d.medidas.push(Medida { nombre, valor: v.valor.clone(), r: v.r.clone() });
            }
        }
        // Los campos de una página dan el valor de partida de lo que se llame como ellos.
        "input" => {
            if let (Some(n), Some(v)) = (e.atributo("name").or(e.atributo("id")), e.atr.iter().find(|a| a.nombre == "value"))
                && let Some(nombre) = h.nombre(n)
            {
                campos.push(Medida { nombre, valor: v.valor.clone(), r: v.r.clone() });
            }
        }
        _ => {}
    });
    let svg = busca_svg(&todo).cloned();
    d.html = svg.is_none();
    if svg.is_some() {
        let mut fuera = String::new();
        // Los estilos de la página también valen para el dibujo que lleva dentro.
        fn estilos(e: &El, o: &mut String) {
            for x in e.elementos().filter(|x| !x.nombre.eq_ignore_ascii_case("svg")) {
                if x.nombre.eq_ignore_ascii_case("style") {
                    o.push_str(&x.texto());
                }
                estilos(x, o);
            }
        }
        estilos(&todo, &mut fuera);
        d.estilos = fuera;
    } else {
        recoge(&todo, &mut |e| {
            if e.nombre.eq_ignore_ascii_case("style") {
                d.estilos.push_str(&e.texto());
            }
        });
    }
    d.raiz = svg.unwrap_or(todo);
    let mut v: Vec<String> = d.medidas.iter().map(|m| m.nombre.clone()).collect();
    usa(&d.raiz, &h, &mut HashMap::new(), &mut vec![], &mut v);
    v.truncate(80);
    d.medidas.extend(campos.into_iter().filter(|m| v.contains(&m.nombre)));
    d.puertos = v;
    d
}
/// Lee un dibujo, o lo recuerda si se acaba de leer.
pub(crate) fn lee(s: &Fuente) -> Arc<Doc> {
    thread_local!(static LEIDOS: RefCell<Vec<(Fuente, Arc<Doc>)>> = const { RefCell::new(vec![]) });
    LEIDOS.with_borrow_mut(|v| {
        if let Some(k) = v.iter().position(|x| x.0 == *s) {
            let x = v.remove(k);
            let d = x.1.clone();
            v.push(x);
            return d;
        }
        let d = Arc::new(lee_ya(s));
        v.push((s.clone(), d.clone()));
        if v.len() > 40 {
            v.remove(0);
        }
        d
    })
}

// ---------------------------------------------------------------- medidas
/// Elemento con sus medidas ya puestas.
#[derive(Clone, Debug, Default)]
struct N {
    nombre: String,
    atr: Vec<(String, String)>,
    hijos: Vec<Result<N, String>>,
}
impl N {
    fn de(nombre: &str, atr: &[(&str, String)]) -> N {
        N { nombre: nombre.into(), atr: atr.iter().map(|a| (a.0.into(), a.1.clone())).collect(), hijos: vec![] }
    }
    fn at(&self, n: &str) -> Option<&str> {
        self.atr.iter().find(|a| a.0 == n).map(|a| a.1.as_str())
    }
    fn escribe(&self, o: &mut String) {
        o.push('<');
        o.push_str(&self.nombre);
        for (n, v) in &self.atr {
            o.push(' ');
            o.push_str(n);
            o.push_str("=\"");
            o.push_str(&cifra(v));
            o.push('"');
        }
        o.push('>');
        for h in &self.hijos {
            match h {
                Ok(n) => n.escribe(o),
                Err(t) => o.push_str(&cifra(t)),
            }
        }
        o.push_str("</");
        o.push_str(&self.nombre);
        o.push('>');
    }
}
fn num(x: f64) -> String {
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
type Campo = Box<dyn Fn(&[f64]) -> f64>;
struct Ev<'a> {
    /// Las longitudes como números, en la unidad del dibujo.
    llana: Hoja,
    con_unidades: &'a Hoja,
    nombres: Vec<String>,
    vals: Vec<f64>,
    /// Variables que no son ni longitudes ni números.
    otras: HashSet<String>,
    lazos: Vec<(String, f64)>,
    cache: HashMap<String, Option<Campo>>,
    u: f64,
    forma: Formato,
    mal: Option<String>,
    n: usize,
}
impl<'a> Ev<'a> {
    fn nueva(m: &'a Hoja, puertos: &[String], u: f64) -> Ev<'a> {
        let mut e = Ev { llana: m.clone(), con_unidades: m, nombres: vec![], vals: vec![], otras: HashSet::new(), lazos: vec![], cache: HashMap::new(), u, forma: m.formato.clone(), mal: None, n: 0 };
        for p in puertos {
            match m.si(p) {
                Some((x, d)) if d[1..].iter().all(|k| *k == 0) => {
                    let x = x / u.powi(i32::from(d[0]));
                    e.llana.pon_si(p, x, [0; 7]);
                    e.nombres.push(p.clone());
                    e.vals.push(x);
                }
                _ => {
                    e.otras.insert(p.clone());
                }
            }
        }
        e
    }
    fn numero(&mut self, s: &str) -> Result<f64, String> {
        if let Ok(x) = s.parse::<f64>() {
            return Ok(x);
        }
        let clave = self.lazos.iter().fold(s.to_string(), |c, l| c + "\u{1}" + &l.0);
        if !self.cache.contains_key(&clave) {
            let raras = self.otras.iter().any(|o| Hoja::new().libres(s).contains(o));
            let xs: Vec<&str> = self.nombres.iter().chain(self.lazos.iter().map(|l| &l.0)).map(String::as_str).collect();
            // Lo que lleve unidades escritas no se puede sumar a números sueltos.
            let mut h = self.llana.clone();
            for (n, x) in &self.lazos {
                h.pon_si(n, *x, [0; 7]);
            }
            let sola = !raras && h.calcula(s).valor.is_some_and(|v| {
                h.pon("zz", v);
                h.si("zz").is_some_and(|x| x.1 == [0; 7])
            });
            let f = if !sola { None } else { self.llana.campo(s, &xs).ok().map(|f| Box::new(f) as Campo) };
            self.cache.insert(clave.clone(), f);
        }
        if let Some(Some(f)) = self.cache.get(&clave) {
            let v: Vec<f64> = self.vals.iter().copied().chain(self.lazos.iter().map(|l| l.1)).collect();
            let x = f(&v);
            if x.is_finite() {
                return Ok(x);
            }
        }
        // Con unidades escritas dentro, o con fuerzas y tensiones: el cálculo completo.
        let mut h = self.con_unidades.clone();
        for (n, x) in &self.lazos {
            h.pon_si(n, *x, [0; 7]);
        }
        let r = h.calcula(s);
        let v = r.valor.ok_or_else(|| r.error.unwrap_or_else(|| l("no da un número", "is not a number").into()))?;
        if let Some(f) = v.simbolos().first() {
            return Err(format!("{} «{f}»", l("falta", "missing")));
        }
        h.pon("zz", v);
        let (x, d) = h.si("zz").filter(|x| x.0.is_finite()).ok_or_else(|| l("no da un número", "is not a number").to_string())?;
        Ok(if d[1..].iter().all(|k| *k == 0) { x / self.u.powi(i32::from(d[0])) } else { x })
    }
    fn cumple(&mut self, s: &str) -> Result<bool, String> {
        Ok(match parte_cond(s) {
            Cond::O(v) => {
                for x in v {
                    if self.cumple(x)? {
                        return Ok(true);
                    }
                }
                false
            }
            Cond::Y(v) => {
                for x in v {
                    if !self.cumple(x)? {
                        return Ok(false);
                    }
                }
                true
            }
            Cond::No(x) => !self.cumple(x)?,
            Cond::Comp(a, q, b) => {
                let (a, b) = (self.numero(a.trim())?, self.numero(b.trim())?);
                let e = 1e-9 * (1.0 + a.abs().max(b.abs()));
                match q {
                    "==" => (a - b).abs() <= e,
                    "!=" => (a - b).abs() > e,
                    "<=" | "≤" => a <= b + e,
                    ">=" | "≥" => a >= b - e,
                    "<" => a < b - e,
                    _ => a > b + e,
                }
            }
            Cond::Suelta(x) => self.numero(x)? != 0.0,
        })
    }
    /// Un valor para leerlo: con su unidad y los decimales de la pizarra.
    fn escrito(&mut self, s: &str) -> Result<String, String> {
        if !self.lazos.is_empty() && let Ok(x) = self.numero(s) && Hoja::new().libres(s).iter().any(|n| self.lazos.iter().any(|l| l.0 == *n)) {
            return Ok(self.decimal(x));
        }
        let mut h = self.con_unidades.clone();
        h.formato = self.forma.clone();
        let r = h.calcula(s);
        match (&r.valor, &r.error) {
            (Some(v), None) if v.simbolos().is_empty() => {
                let t = r.tex.trim_start();
                let t = t.rsplit_once("\\approx").map_or(t, |x| x.1);
                Ok(llano(t.trim_start().trim_start_matches('=')))
            }
            _ => self.numero(s).map(|x| self.decimal(x)),
        }
    }
    fn decimal(&self, x: f64) -> String {
        let s = format!("{x:.*}", self.forma.dec.min(12));
        let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
        if self.forma.coma { s.replace('.', ",") } else { s }
    }
    fn pon(&mut self, s: &str, texto: bool) -> Result<String, String> {
        let mut o = String::new();
        for t in trozos(s) {
            match t {
                Trozo::L(s) => o.push_str(s),
                Trozo::E(e) if texto => o.push_str(&self.escrito(e).map_err(|m| format!("{e}: {m}"))?),
                Trozo::E(e) => o.push_str(&num(self.numero(e).map_err(|m| format!("{e}: {m}"))?)),
            }
        }
        Ok(o)
    }
    fn falla(&mut self, e: &El, m: String) {
        if self.mal.is_none() {
            self.mal = Some(format!("<{}> {m}", e.nombre));
        }
    }
    fn pasa(&mut self, e: &El, o: &mut Vec<Result<N, String>>) {
        let Some((v, a, b, p)) = repite(e) else { return self.uno(e, o) };
        let r = (|| Ok::<_, String>((self.numero(a)?, self.numero(b)?, self.numero(p)?)))();
        let (a, b, p) = match r {
            Ok(x) => x,
            Err(m) => return self.falla(e, m),
        };
        let n = ((b - a) / p + 1e-9).floor();
        if !n.is_finite() || n < 0.0 {
            return;
        }
        let nombre = self.llana.nombre(v).unwrap_or_else(|| v.into());
        for k in 0..=(n.min(TOPE as f64) as usize) {
            self.lazos.push((nombre.clone(), a + p * k as f64));
            self.uno(e, o);
            self.lazos.pop();
            if self.n > TOPE {
                break;
            }
        }
    }
    fn uno(&mut self, e: &El, o: &mut Vec<Result<N, String>>) {
        let nombre = if e.nombre.chars().any(|c| c.is_ascii_uppercase()) && !e.nombre.chars().any(|c| c.is_ascii_lowercase()) { e.nombre.to_ascii_lowercase() } else { e.nombre.clone() };
        if muda(&nombre) || !nombre.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return;
        }
        self.n += 1;
        if self.n > TOPE {
            self.mal = Some(l("Son demasiados elementos", "Too many elements").into());
            return;
        }
        if let Some(c) = e.atributo("if") {
            match self.cumple(sin_llaves(c)) {
                Ok(true) => {}
                Ok(false) => return,
                Err(m) => return self.falla(e, m),
            }
        }
        let mut n = N { nombre, ..N::default() };
        for a in e.atr.iter().filter(|a| sirve(&a.nombre)) {
            if !a.nombre.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')) {
                continue;
            }
            match self.pon(&a.valor, n.nombre == "cota" && a.nombre == "texto") {
                Ok(v) => n.atr.push((a.nombre.clone(), v)),
                Err(m) => return self.falla(e, m),
            }
        }
        // Con un nombre propio se sabe qué se ha pulsado.
        if n.at("id").is_none() && !matches!(n.nombre.as_str(), "svg" | "g" | "defs" | "tspan" | "style") {
            n.atr.push(("id".into(), format!("~{}", e.k)));
        }
        if n.nombre == "cota" {
            o.push(Ok(self.cota(&n)));
            return;
        }
        let estilo = n.nombre == "style";
        for h in &e.hijos {
            match h {
                Hijo::E(x) => self.pasa(x, &mut n.hijos),
                Hijo::T(s, _) if estilo => n.hijos.push(Err(s.clone())),
                Hijo::T(s, _) => match self.pon(s, true) {
                    Ok(t) => n.hijos.push(Err(t)),
                    Err(m) => self.falla(e, m),
                },
            }
        }
        o.push(Ok(n));
    }
    /// Cota entre dos puntos, separada `sep` hacia la izquierda de quien va del primero al segundo.
    fn cota(&self, c: &N) -> N {
        let x = |n: &str, d: f64| c.at(n).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(d);
        let (a, b) = ((x("x1", 0.0), x("y1", 0.0)), (x("x2", 0.0), x("y2", 0.0)));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let largo = dx.hypot(dy);
        let z = x("letra", 12.0).abs();
        let sep = x("sep", z * 2.0);
        let mut g = N::de("g", &[("stroke", c.at("color").unwrap_or("currentColor").into()), ("fill", c.at("color").unwrap_or("currentColor").into()), ("stroke-width", num(x("grosor", z / 16.0)))]);
        if largo < 1e-9 {
            return g;
        }
        let id = c.at("id").unwrap_or_default().to_string();
        let (ux, uy) = (dx / largo, dy / largo);
        let (nx, ny) = (uy, -ux);
        let s = sep.signum();
        let q = |p: (f64, f64), k: f64| (p.0 + nx * k, p.1 + ny * k);
        let mut d = String::new();
        let mut linea = |a: (f64, f64), b: (f64, f64)| d.push_str(&format!("M{} {}L{} {}", num(a.0), num(a.1), num(b.0), num(b.1)));
        for p in [a, b] {
            linea(q(p, s * z * 0.25), q(p, sep + s * z * 0.3));
            // Remate en diagonal, como en un plano.
            let (m, t) = (q(p, sep), z * 0.28);
            linea((m.0 - (ux + nx) * t, m.1 - (uy + ny) * t), (m.0 + (ux + nx) * t, m.1 + (uy + ny) * t));
        }
        linea(q(a, sep), q(b, sep));
        g.hijos.push(Ok(N::de("path", &[("id", id.clone()), ("fill", "none".into()), ("d", d)])));
        // El texto se lee siempre de izquierda a derecha o de abajo arriba.
        let mut ang = dy.atan2(dx).to_degrees();
        let vuelta = !(-90.001..=89.999).contains(&ang);
        if vuelta {
            ang += if ang > 0.0 { -180.0 } else { 180.0 };
        }
        let arriba = if vuelta { -1.0 } else { 1.0 };
        let m = q(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), sep + arriba * z * 0.35);
        let mut t = N::de("text", &[("id", id), ("stroke", "none".into()), ("text-anchor", "middle".into()), ("font-size", num(z)), ("transform", format!("translate({} {}) rotate({})", num(m.0), num(m.1), num(ang)))]);
        t.hijos.push(Err(c.at("texto").map_or_else(|| self.decimal(largo), str::to_string)));
        g.hijos.push(Ok(t));
        g
    }
}
/// Un resultado en LaTeX, escrito como texto corriente.
pub(crate) fn llano(s: &str) -> String {
    let mut o = String::new();
    let mut c = s.trim().chars().peekable();
    let mut alto = false;
    let elevado = |x: char| "0123456789-".chars().position(|q| q == x).and_then(|k| "⁰¹²³⁴⁵⁶⁷⁸⁹⁻".chars().nth(k));
    while let Some(x) = c.next() {
        match x {
            '\\' => {
                let mut n = String::new();
                while let Some(y) = c.peek().copied().filter(char::is_ascii_alphabetic) {
                    n.push(y);
                    c.next();
                }
                match n.as_str() {
                    "" => match c.next() {
                        Some(',' | ';' | ':' | ' ' | '!') if !o.ends_with(' ') => o.push(' '),
                        Some(',' | ';' | ':' | ' ' | '!') | None => {}
                        Some(y) => o.push(y),
                    },
                    "cdot" | "times" => o.push('·'),
                    "pi" => o.push('π'),
                    "degree" | "circ" => o.push('°'),
                    "mu" => o.push('µ'),
                    "mathrm" | "text" | "operatorname" | "mathit" | "left" | "right" | "quad" | "displaystyle" => {}
                    n => o.push_str(n),
                }
            }
            '^' => alto = true,
            '{' => {}
            '}' => alto = false,
            x if alto => {
                o.push(elevado(x).unwrap_or(x));
                alto = c.peek().is_some_and(|y| y.is_ascii_digit());
            }
            '~' => o.push(' '),
            x => o.push(x),
        }
    }
    o.trim().into()
}

/// Dibujo con las medidas puestas, a falta del color de la tinta.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hecho {
    pub xml: String,
    pub encaja: bool,
    /// Proporción a la que se estira.
    pub aspecto: Option<f32>,
    pub error: Option<String>,
}
const TINTA: &str = "#0a0b0c";
/// Pone las medidas de `m` en el dibujo. Si no ha cambiado ninguna, vale lo ya hecho.
pub(crate) fn hazlo(v: &Viva, m: &Hoja) -> Arc<Hecho> {
    thread_local!(static HECHOS: RefCell<Vec<(u64, Arc<Hecho>)>> = const { RefCell::new(vec![]) });
    let mut c = DefaultHasher::new();
    (v.fuente.sello(), &v.unidad, &v.ancho, &v.alto, v.encaja, format!("{:?}", m.formato), crate::i18n::current().code()).hash(&mut c);
    for p in v.puertos() {
        let x = m.si(&p);
        (p, x.map(|x| (x.0.to_bits(), x.1))).hash(&mut c);
    }
    let c = c.finish();
    if let Some(h) = HECHOS.with_borrow(|v| v.iter().find(|x| x.0 == c).map(|x| x.1.clone())) {
        return h;
    }
    let h = Arc::new(mide(v, m));
    HECHOS.with_borrow_mut(|v| {
        v.push((c, h.clone()));
        if v.len() > 40 {
            v.remove(0);
        }
    });
    h
}
fn mide(v: &Viva, m: &Hoja) -> Hecho {
    let d = lee(&v.fuente);
    let mut h = Hecho { encaja: v.encaja || d.html, ..Hecho::default() };
    let mut e = Ev::nueva(m, &v.puertos(), v.metros());
    let mut o = vec![];
    if d.html {
        for x in d.raiz.elementos() {
            e.pasa(x, &mut o);
        }
        let mut s = String::new();
        let css = reglas(&d.estilos);
        let mut y = 0.0;
        for n in o.iter().filter_map(|n| n.as_ref().ok()) {
            y += caja(n, &css, &Letras::default(), pos2(0.0, y), 800.0, &mut s, 0);
        }
        if s.is_empty() && e.mal.is_none() {
            e.mal = Some(if d.guion { l("Este HTML se dibuja con JavaScript, y aquí no se ejecuta: guarda el dibujo como SVG", "This HTML draws with JavaScript, which doesn't run here: save the drawing as SVG") } else { l("No hay nada que dibujar", "There's nothing to draw") }.into());
        }
        h.xml = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"800\" height=\"800\" color=\"{TINTA}\">{s}</svg>");
    } else {
        e.uno(&d.raiz, &mut o);
        if let Some(Ok(mut r)) = o.pop() {
            r.nombre = "svg".into();
            let fuera: &[&str] = if h.encaja { &["x", "y", "id", "xmlns:xlink", "width", "height", "viewBox", "preserveAspectRatio"] } else { &["x", "y", "id", "xmlns:xlink"] };
            r.atr.retain(|a| !fuera.contains(&a.0.as_str()));
            // El tamaño y el borde que le diera la página no son parte del dibujo.
            for a in r.atr.iter_mut().filter(|a| a.0 == "style") {
                a.1 = a.1.split(';').filter(|p| p.split_once(':').is_some_and(|p| ["fill", "stroke", "font", "color", "text", "opacity"].iter().any(|q| p.0.trim().starts_with(q)))).collect::<Vec<_>>().join(";");
            }
            if h.encaja {
                r.atr.extend([("width".into(), "1000".into()), ("height".into(), "1000".into())]);
            }
            r.atr.extend([("xmlns".into(), "http://www.w3.org/2000/svg".into()), ("xmlns:xlink".into(), "http://www.w3.org/1999/xlink".into())]);
            if r.at("color").is_none() {
                r.atr.push(("color".into(), TINTA.into()));
            }
            if !d.estilos.trim().is_empty() {
                r.hijos.insert(0, Ok(N { nombre: "style".into(), atr: vec![], hijos: vec![Err(d.estilos.clone())] }));
            }
            if copias(&r) > TOPE {
                e.mal = Some(l("Son demasiados elementos", "Too many elements").into());
            } else {
                r.escribe(&mut h.xml);
            }
        }
    }
    if !v.ancho.trim().is_empty() && !v.alto.trim().is_empty() {
        match (e.numero(&v.ancho), e.numero(&v.alto)) {
            (Ok(a), Ok(b)) if a > 0.0 && b > 0.0 => h.aspecto = Some(((a / b) as f32).clamp(0.001, 1000.0)),
            (Err(m), _) | (_, Err(m)) => e.mal = e.mal.or(Some(m)),
            _ => {}
        }
    }
    h.error = e.mal;
    h
}
/// Elementos que salen al seguir las copias con `use`: unas pocas líneas pueden pedir millones.
fn copias(r: &N) -> usize {
    fn ids<'a>(n: &'a N, o: &mut HashMap<&'a str, &'a N>) {
        if let Some(i) = n.at("id") {
            o.entry(i).or_insert(n);
        }
        n.hijos.iter().flatten().for_each(|x| ids(x, o));
    }
    fn citados(s: &str) -> impl Iterator<Item = &str> {
        s.split("url(").skip(1).filter_map(|x| x.split(')').next()).filter_map(|x| x.trim().trim_matches(['"', '\'']).strip_prefix('#'))
    }
    fn cuenta<'a>(n: &'a N, m: &HashMap<&'a str, &'a N>, css: &[&'a str], ya: &mut HashMap<&'a str, usize>, hondo: usize) -> usize {
        if hondo > 200 {
            return TOPE + 1;
        }
        let mut c = 1usize;
        for x in n.hijos.iter().flatten() {
            c = c.saturating_add(cuenta(x, m, css, ya, hondo + 1));
        }
        let mut pide: Vec<(&str, usize)> = vec![];
        if n.nombre == "use" {
            pide.extend(n.at("href").or(n.at("xlink:href")).and_then(|h| h.trim().strip_prefix('#')).map(|q| (q, 1)));
        }
        // Motivos, recortes, máscaras y puntas de flecha también se dibujan enteros cada vez.
        for (a, v) in &n.atr {
            let veces = if a.starts_with("marker") || v.contains("marker") { n.at("d").or(n.at("points")).map_or(1, |d| d.len() / 4 + 1) } else { 1 };
            pide.extend(citados(v).map(|q| (q, veces)));
        }
        if n.at("class").is_some() {
            pide.extend(css.iter().map(|q| (*q, 1)));
        }
        for (q, veces) in pide {
            let Some((k, d)) = m.get_key_value(q).filter(|x| !x.1.nombre.ends_with("Gradient")) else { continue };
            let v = match ya.get(k) {
                Some(v) => *v,
                None => {
                    // Mientras se cuenta vale por muchos: así se cortan las vueltas en círculo.
                    ya.insert(k, TOPE + 1);
                    let v = cuenta(d, m, css, ya, hondo + 1);
                    ya.insert(k, v);
                    v
                }
            };
            c = c.saturating_add(v.saturating_mul(veces));
        }
        c
    }
    let mut m = HashMap::new();
    ids(r, &mut m);
    let mut css = vec![];
    fn hojas<'a>(n: &'a N, o: &mut Vec<&'a str>) {
        for h in &n.hijos {
            match h {
                Ok(x) => hojas(x, o),
                Err(t) if n.nombre == "style" => o.extend(citados(t)),
                Err(_) => {}
            }
        }
    }
    hojas(r, &mut css);
    cuenta(r, &m, &css, &mut HashMap::new(), 0)
}

// ---------------------------------------------------------------- cajas de HTML
type Estilo = HashMap<String, String>;
type Reglas = Vec<(String, Estilo)>;
fn propiedades(s: &str) -> Estilo {
    s.split(';').filter_map(|p| p.split_once(':')).map(|(a, b)| (a.trim().to_lowercase(), b.trim().trim_end_matches("!important").trim().to_string())).collect()
}
/// Reglas de un selector sencillo: etiqueta, `.clase` o `#nombre`.
fn reglas(s: &str) -> Reglas {
    let mut o = vec![];
    let mut q = s;
    while let Some((a, r)) = q.split_once('{') {
        let Some((b, r)) = r.split_once('}') else { break };
        q = r;
        if a.contains('@') {
            continue;
        }
        let p = propiedades(b);
        o.extend(a.split(',').map(str::trim).filter(|x| !x.is_empty() && !x.contains([' ', '>', ':', '+', '['])).map(|x| (x.to_string(), p.clone())));
    }
    o.sort_by_key(|x| if x.0.starts_with('#') { 2 } else { u8::from(x.0.starts_with('.')) });
    o
}
#[derive(Clone)]
struct Letras {
    z: f32,
    color: String,
    alinea: String,
    peso: String,
}
impl Default for Letras {
    fn default() -> Self {
        Letras { z: 16.0, color: "currentColor".into(), alinea: "left".into(), peso: "400".into() }
    }
}
fn largo(s: &str, de: f32, z: f32) -> Option<f32> {
    let s = s.trim();
    let n = s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    let x: f32 = n.trim().parse().ok()?;
    Some(x * match &s[n.len()..] {
        "" | "px" => 1.0,
        "%" => de / 100.0,
        "em" | "rem" => z,
        "mm" => 96.0 / 25.4,
        "cm" => 96.0 / 2.54,
        "in" => 96.0,
        "pt" => 96.0 / 72.0,
        _ => return None,
    })
}
/// Dibuja una caja con borde, fondo y texto. Devuelve lo que ocupa hacia abajo.
fn caja(n: &N, css: &Reglas, padre: &Letras, en: egui::Pos2, ancho: f32, o: &mut String, hondo: usize) -> f32 {
    use std::fmt::Write as _;
    if n.nombre == "style" || hondo > HONDO {
        return 0.0;
    }
    let mut e = Estilo::new();
    let clases: Vec<&str> = n.at("class").unwrap_or_default().split_whitespace().collect();
    for (s, p) in css {
        if s == "*" || *s == n.nombre || s.strip_prefix('.').is_some_and(|c| clases.contains(&c)) || s.strip_prefix('#').is_some_and(|c| n.at("id") == Some(c)) {
            e.extend(p.clone());
        }
    }
    e.extend(propiedades(n.at("style").unwrap_or_default()));
    let g = |k: &str| e.get(k).map(String::as_str);
    if g("display") == Some("none") {
        return 0.0;
    }
    let mut t = padre.clone();
    t.z = g("font-size").and_then(|s| largo(s, t.z, t.z)).unwrap_or(match n.nombre.as_str() { "h1" => 32.0, "h2" => 24.0, "h3" => 19.0, _ => t.z });
    if let Some(c) = g("color") {
        t.color = c.into();
    }
    if let Some(c) = g("text-align") {
        t.alinea = c.into();
    }
    t.peso = g("font-weight").map_or_else(|| if matches!(n.nombre.as_str(), "h1" | "h2" | "h3" | "b" | "strong" | "th") { "700".into() } else { t.peso.clone() }, str::to_string);
    let m = |k: &str, d: &str| g(&format!("{k}-{d}")).and_then(|s| largo(s, ancho, t.z)).or_else(|| {
        let v: Vec<f32> = g(k)?.split_whitespace().map(|s| largo(s, ancho, t.z).unwrap_or(0.0)).collect();
        let i = match d { "top" => 0, "right" => 1, "bottom" => 2, _ => 3 };
        Some(match v.len() { 0 => 0.0, 1 => v[0], 2 => v[i % 2], 3 => v[if i == 3 { 1 } else { i }], _ => v[i] })
    }).unwrap_or(0.0);
    let suelta = matches!(g("position"), Some("absolute" | "fixed"));
    let mut p = en + vec2(m("margin", "left"), m("margin", "top"));
    let w = g("width").and_then(|s| largo(s, ancho, t.z)).unwrap_or((ancho - m("margin", "left") - m("margin", "right")).max(0.0));
    if g("position").is_some_and(|p| p != "static") {
        p.x += g("left").and_then(|s| largo(s, ancho, t.z)).or_else(|| g("right").and_then(|s| largo(s, ancho, t.z)).map(|r| ancho - r - w)).unwrap_or(0.0);
        p.y += g("top").and_then(|s| largo(s, ancho, t.z)).unwrap_or(0.0);
    }
    let borde = g("border").unwrap_or_default();
    let bw = g("border-width").and_then(|s| largo(s, 0.0, t.z)).or_else(|| borde.split_whitespace().find_map(|s| largo(s, 0.0, t.z))).unwrap_or(0.0);
    let bc = g("border-color").or_else(|| borde.split_whitespace().find(|s| largo(s, 0.0, 1.0).is_none() && !matches!(*s, "solid" | "dashed" | "dotted" | "double" | "none"))).unwrap_or(&t.color).to_string();
    let (pi, pa) = (m("padding", "left") + bw, m("padding", "top") + bw);
    let q = p + vec2(pi, pa);
    let dentro = (w - pi - m("padding", "right") - bw).max(0.0);
    // Primero lo de dentro, para saber cuánto ocupa.
    let mut s = String::new();
    let mut y = 0.0;
    let fila = g("display") == Some("flex") && g("flex-direction") != Some("column");
    let hueco = g("gap").and_then(|s| largo(s, w, t.z)).unwrap_or(0.0);
    let (mut x, mut alto_fila) = (0.0, 0.0f32);
    for h in &n.hijos {
        match h {
            Err(texto) if texto.trim().is_empty() => {}
            Err(texto) => {
                let (tx, a) = match t.alinea.as_str() { "center" => (dentro / 2.0, "middle"), "right" | "end" => (dentro, "end"), _ => (0.0, "start") };
                let _ = write!(s, "<text id=\"{}\" x=\"{}\" y=\"{}\" font-size=\"{}\" font-weight=\"{}\" text-anchor=\"{a}\" fill=\"{}\">{}</text>", cifra(n.at("id").unwrap_or_default()), q.x + tx, q.y + y + t.z * 0.95, t.z, cifra(&t.peso), cifra(&t.color), cifra(&texto.split_whitespace().collect::<Vec<_>>().join(" ")));
                y += t.z * 1.25;
            }
            Ok(hijo) if fila => {
                let e: Estilo = css.iter().filter(|r| r.0.strip_prefix('.').is_some_and(|c| hijo.at("class").unwrap_or_default().split_whitespace().any(|x| x == c))).flat_map(|r| r.1.clone()).chain(propiedades(hijo.at("style").unwrap_or_default())).collect();
                let wh = e.get("width").and_then(|s| largo(s, dentro, t.z)).unwrap_or(dentro / n.hijos.iter().flatten().count().max(1) as f32);
                alto_fila = alto_fila.max(caja(hijo, css, &t, q + vec2(x, y), dentro, &mut s, hondo + 1));
                x += wh + hueco;
            }
            Ok(hijo) => y += caja(hijo, css, &t, q + vec2(0.0, y), dentro, &mut s, hondo + 1) + hueco,
        }
    }
    let h = g("height").and_then(|s| largo(s, ancho, t.z)).unwrap_or(y.max(alto_fila) + pa + m("padding", "bottom") + bw);
    let fondo = g("background-color").or(g("background")).filter(|f| !f.contains('(') || f.starts_with("rgb"));
    if fondo.is_some() || bw > 0.0 {
        let r = g("border-radius").and_then(|s| largo(s, w, t.z)).unwrap_or(0.0).min(w.min(h) / 2.0);
        let _ = write!(o, "<rect id=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{bw}\"/>", cifra(n.at("id").unwrap_or_default()), p.x + bw / 2.0, p.y + bw / 2.0, (w - bw).max(0.0), (h - bw).max(0.0), (r - bw / 2.0).max(0.0), cifra(fondo.unwrap_or("none")), if bw > 0.0 { cifra(&bc) } else { "none".into() });
    }
    o.push_str(&s);
    if suelta { 0.0 } else { h + m("margin", "top") + m("margin", "bottom") }
}

// ---------------------------------------------------------------- dibujo
/// Trazo de contorno, en las unidades del dibujo.
pub(crate) struct Camino {
    pub d: tiny_skia::Path,
    pub color: Color32,
    pub par: bool,
}
struct Tipos;
impl usvg::FontResolver for Tipos {
    fn select_font(&self, f: &usvg::Font) -> Option<usvg::FontKey> {
        use usvg::FontFamily as F;
        let n = f.families().iter().find_map(|x| match x {
            F::Monospace => Some("JetBrains Mono"),
            F::Serif => Some("Source Serif 4"),
            F::SansSerif => Some("Inter"),
            F::Named(n) => crate::theme::PROPIOS.iter().find(|p| p.0.eq_ignore_ascii_case(n)).map(|p| p.0),
            _ => None,
        });
        let (n, b, i) = (n.unwrap_or("Inter"), f.weight() >= 600, f.style() != usvg::FontStyle::Normal);
        crate::theme::PROPIOS.iter().enumerate().filter(|p| p.1.0 == n).max_by_key(|p| u8::from(p.1.1 == b) * 2 + u8::from(p.1.2 == i)).map(|p| usvg::FontKey(p.0 as u64))
    }
    fn select_fallback(&self, c: char, _: &usvg::Font, usadas: &[usvg::FontKey]) -> Option<usvg::FontKey> {
        crate::theme::PROPIOS.iter().enumerate().map(|(k, p)| (usvg::FontKey(k as u64), p.4)).find(|(k, b)| !usadas.contains(k) && ttf_parser::Face::parse(b, 0).is_ok_and(|f| f.glyph_index(c).is_some())).map(|x| x.0)
    }
    fn load(&self, k: usvg::FontKey) -> Option<usvg::FontData> {
        crate::theme::PROPIOS.get(k.0 as usize).map(|p| usvg::FontData::new(p.4, 0))
    }
}
/// Una imagen que va dentro del dibujo. Otro SVG no: se saltaría los topes de éste.
fn foto(_: &str, b: Arc<Vec<u8>>, _: &usvg::Options, _: &usvg::Resolvers<'_>) -> Option<usvg::ImageKind> {
    let r = image::ImageReader::new(std::io::Cursor::new(&**b)).with_guessed_format().ok()?;
    let f = r.format()?;
    let (w, h) = r.into_dimensions().ok()?;
    if u64::from(w) * u64::from(h) > 40_000_000 {
        return None;
    }
    match f {
        image::ImageFormat::Png => Some(usvg::ImageKind::PNG(b)),
        image::ImageFormat::Jpeg => Some(usvg::ImageKind::JPEG(b)),
        image::ImageFormat::WebP => Some(usvg::ImageKind::WEBP(b)),
        image::ImageFormat::Gif => Some(usvg::ImageKind::GIF(b)),
        _ => None,
    }
}
/// Dibujo listo para pintarse.
pub(crate) struct Cuadro {
    pub arbol: Option<usvg::Tree>,
    /// Trozo del dibujo que se ve.
    pub marco: Rect,
    /// Elementos que se pueden pulsar, con su sitio en el dibujo.
    pub partes: Vec<(String, Rect)>,
    pub aspecto: f32,
    pub error: Option<String>,
}
fn rect(r: tiny_skia::Rect) -> Rect {
    Rect::from_min_max(pos2(r.left(), r.top()), pos2(r.right(), r.bottom()))
}
impl Cuadro {
    pub fn nuevo(h: &Hecho, tinta: Color32) -> Cuadro {
        let [r, g, b, _] = tinta.to_array();
        let xml = h.xml.replace(TINTA, &format!("#{r:02x}{g:02x}{b:02x}"));
        let ops = usvg::Options { font_family: "Inter".into(), ..Default::default() };
        // Nada de leer archivos: sólo valen las imágenes que van dentro del propio dibujo.
        let de = usvg::Resolvers { font: &Tipos, image_href: usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), resolve_data: Box::new(foto) } };
        let mut c = Cuadro { arbol: None, marco: Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(1.0)), partes: vec![], aspecto: 1.0, error: h.error.clone() };
        if h.xml.is_empty() {
            return c;
        }
        match usvg::Tree::from_str(&xml, &ops, &de) {
            Ok(a) => {
                let caja = a.root().abs_layer_bounding_box().map(|b| Rect::from_min_size(pos2(b.x(), b.y()), vec2(b.width(), b.height())));
                c.marco = if h.encaja { caja.unwrap_or(c.marco) } else { Rect::from_min_size(egui::Pos2::ZERO, vec2(a.size().width(), a.size().height())) };
                let lado = c.marco.width().max(c.marco.height()).max(1e-3);
                if h.encaja {
                    c.marco = c.marco.expand(lado * 0.02);
                }
                c.marco = Rect::from_min_size(c.marco.min, c.marco.size().max(Vec2::splat(lado * 1e-3)));
                partes(a.root(), &mut c.partes);
                c.arbol = Some(a);
            }
            Err(e) => c.error = c.error.or(Some(format!("{}: {e}", l("No se puede dibujar", "Can't draw it")))),
        }
        c.aspecto = h.aspecto.unwrap_or_else(|| (c.marco.width() / c.marco.height()).clamp(0.001, 1000.0));
        c
    }
    /// Sitio del dibujo dentro de `r`, sin deformarlo.
    pub fn sitio(&self, r: Rect) -> Rect {
        let w = r.width().min(r.height() * self.aspecto);
        Rect::from_center_size(r.center(), vec2(w, w / self.aspecto))
    }
    /// Imagen con el ancho pedido en píxeles.
    pub fn imagen(&self, w: u32) -> Option<egui::ColorImage> {
        let w = w.clamp(4, 4096) as f32;
        let k = (4096.0 / (w / self.aspecto)).min(1.0);
        let (w, h) = ((w * k).round().max(1.0), (w * k / self.aspecto).round().max(1.0));
        let mut m = tiny_skia::Pixmap::new(w as u32, h as u32)?;
        let t = tiny_skia::Transform::from_translate(-self.marco.min.x, -self.marco.min.y).post_scale(w / self.marco.width(), h / self.marco.height());
        resvg::render(self.arbol.as_ref()?, t, &mut m.as_mut());
        Some(egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], m.data()))
    }
    /// Todo el dibujo como contornos rellenos, llevado a `r`. `None` si tiene degradados, recortes o
    /// algo que no se pueda decir así, o si se sale del marco y hay que cortarlo.
    pub fn caminos(&self, r: Rect) -> Option<Vec<Camino>> {
        let t = tiny_skia::Transform::from_translate(-self.marco.min.x, -self.marco.min.y).post_scale(r.width() / self.marco.width(), r.height() / self.marco.height()).post_translate(r.min.x, r.min.y);
        let raiz = self.arbol.as_ref()?.root();
        let b = raiz.abs_stroke_bounding_box();
        let dentro = self.marco.expand(self.marco.width().max(self.marco.height()) * 0.01);
        if b.is_some_and(|b| b.left() < dentro.min.x || b.top() < dentro.min.y || b.right() > dentro.max.x || b.bottom() > dentro.max.y) {
            return None;
        }
        let mut o = vec![];
        contornos(raiz, t, &mut o)?;
        Some(o)
    }
    /// Elemento bajo un punto del dibujo: el más pequeño de los que lo contienen.
    pub fn parte(&self, p: egui::Pos2) -> Option<&str> {
        let tol = self.marco.width().max(self.marco.height()) * 0.006;
        self.partes.iter().rev().filter(|x| x.1.expand(tol).contains(p)).min_by(|a, b| (a.1.area() + tol).total_cmp(&(b.1.area() + tol))).map(|x| x.0.as_str())
    }
}
fn contornos(g: &usvg::Group, t: tiny_skia::Transform, o: &mut Vec<Camino>) -> Option<()> {
    if g.opacity().get() < 1.0 || g.blend_mode() != usvg::BlendMode::Normal || g.clip_path().is_some() || g.mask().is_some() || !g.filters().is_empty() {
        return None;
    }
    let color = |p: &usvg::Paint, a: usvg::Opacity| if let usvg::Paint::Color(c) = p { Some(Color32::from_rgba_unmultiplied(c.red, c.green, c.blue, a.to_u8())) } else { None };
    for n in g.children() {
        match n {
            usvg::Node::Group(g) => contornos(g, t, o)?,
            usvg::Node::Text(x) => contornos(x.flattened(), t, o)?,
            usvg::Node::Image(_) => return None,
            usvg::Node::Path(p) if !p.is_visible() => {}
            usvg::Node::Path(p) => {
                let m = p.abs_transform().post_concat(t);
                let mut dos: Vec<Option<Camino>> = vec![];
                if let Some(f) = p.fill() {
                    dos.extend(p.data().clone().transform(m).map(|d| Some(Camino { d, color: color(f.paint(), f.opacity())?, par: f.rule() == usvg::FillRule::EvenOdd })));
                }
                if let Some(s) = p.stroke() {
                    let k = tiny_skia::PathStroker::compute_resolution_scale(&m);
                    let e = s.to_tiny_skia();
                    let base = match &e.dash {
                        Some(r) => p.data().dash(r, k)?,
                        None => p.data().clone(),
                    };
                    dos.extend(base.stroke(&e, k).and_then(|d| d.transform(m)).map(|d| Some(Camino { d, color: color(s.paint(), s.opacity())?, par: false })));
                }
                if p.paint_order() == usvg::PaintOrder::StrokeAndFill {
                    dos.reverse();
                }
                for c in dos {
                    o.push(c?);
                }
            }
        }
    }
    Some(())
}
fn partes(g: &usvg::Group, o: &mut Vec<(String, Rect)>) {
    for n in g.children() {
        if !n.id().is_empty() && !matches!(n, usvg::Node::Group(_)) && let Some(b) = n.abs_stroke_bounding_box() {
            o.push((n.id().into(), rect(b)));
        }
        if let usvg::Node::Group(g) = n {
            if !g.id().is_empty() && let Some(b) = g.abs_stroke_bounding_box() {
                o.push((g.id().into(), rect(b)));
            }
            partes(g, o);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn hoja(v: &[&str]) -> Hoja {
        let mut h = Hoja::new();
        for s in v {
            assert!(h.calcula(s).error.is_none(), "{s}");
        }
        h
    }
    fn con(s: &str, v: &[&str]) -> Hecho {
        mide(&Viva::de(s), &hoja(v))
    }
    #[test]
    fn las_medidas_salen_de_las_variables() {
        let s = r#"<svg><rect width="{b}" height="{h/2 + 10}"/><text>{b} x {h}</text></svg>"#;
        assert_eq!(Viva::de(s).puertos(), ["b", "h"]);
        let r = con(s, &["b=30 cm", "h=400 mm"]);
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(r.xml.contains(r#"width="300" height="210""#), "{}", r.xml);
        assert!(r.xml.contains("30 cm x 400 mm"), "{}", r.xml);
    }
    #[test]
    fn con_unidades_dentro_y_con_otras_magnitudes() {
        let r = con(r#"<svg><circle r="{b + 5 cm}" cx="{N/(2 kN)}"/></svg>"#, &["b=1 m", "N=8 kN"]);
        assert!(r.xml.contains(r#"r="1050" cx="4""#), "{:?} {}", r.error, r.xml);
    }
    #[test]
    fn se_repite_y_se_quita() {
        let s = r#"<svg><g for="i in 1..n"><circle for="j in 1..3" if="i == 1 or i == n and j < 3" cx="{i*10}" cy="{j}"/></g></svg>"#;
        assert_eq!(Viva::de(s).puertos(), ["n"]);
        let r = con(s, &["n=4"]);
        assert_eq!(r.xml.matches("<circle").count(), 5, "{:?} {}", r.error, r.xml);
        assert!(con(s, &["n=10^9"]).error.is_some());
    }
    #[test]
    fn se_lee_aunque_este_mal_escrito() {
        let d = lee_ya("<!DOCTYPE html><html><head><style>.a{fill:red}</style></head><body><p>hola<br>que tal<div><svg viewBox='0 0 9 9'><rect class=a width=5 height='{x < 2}' /><script>alert(1)</script></svg>");
        assert!(!d.html && d.guion);
        assert_eq!(d.raiz.elementos().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["rect", "script"]);
        assert_eq!(d.estilos, ".a{fill:red}");
        for s in ["<", "<svg", "<svg a", "<svg a=", "<svg a='", "</", "<!--", "<![CDATA[", "<!x[", "<svg>{", "<é é=é>", "<svg ñ/é>", "<style>"] {
            lee_ya(s);
            mide(&Viva::de(s), &Hoja::new());
        }
        lee_ya(&"<g>".repeat(5000));
    }
    #[test]
    fn nada_de_fuera_entra() {
        let r = con(r##"<svg onload="x()"><script>x()</script><image href="file:///C:/a.png" width="9" height="9"/><rect onclick="x()" width="5" height="5"/></svg>"##, &[]);
        assert!(!r.xml.contains("x()"));
        let c = Cuadro::nuevo(&r, Color32::WHITE);
        assert_eq!(c.partes.len(), 1);
        // Cada línea copia diez veces la anterior.
        let mut s = String::from("<svg><defs><g id='a0'><rect width='1' height='1'/></g>");
        for i in 1..12 {
            s += &format!("<g id='a{i}'>{}</g>", format!("<use href='#a{}'/>", i - 1).repeat(10));
        }
        assert!(con(&(s + "</defs><use href='#a11'/></svg>"), &[]).xml.is_empty());
        let mut s = String::from("<svg><defs><pattern id='p0' width='1' height='1'><rect width='1' height='1'/></pattern>");
        for i in 1..12 {
            s += &format!("<pattern id='p{i}' width='1' height='1'>{}</pattern>", format!("<rect width='1' height='1' style='fill:url(#p{})'/>", i - 1).repeat(10));
        }
        assert!(con(&(s + "</defs><rect width='9' height='9' fill='url(#p11)'/></svg>"), &[]).xml.is_empty());
        assert!(!con("<svg><style>.a{fill:url(#g)}</style><linearGradient id='g'/><rect class='a'/><path marker-end='url(#m)' d='M0 0L1 1'/><marker id='m'><path d='M0 0'/></marker></svg>", &[]).xml.is_empty());
        assert!(con("<svg><g id='a'><use href='#a'/></g></svg>", &[]).xml.is_empty());
    }
    #[test]
    fn el_html_se_dibuja_con_sus_cajas() {
        let s = r#"<html><style>.c{position:relative;border:2px solid #333;background:#eee}</style><input id="b" value="120"><div class="c" style="width:{b}px;height:{2*b}px"><div style="position:absolute;left:10px;top:20px;width:30px;height:40px;background:red">A</div></div></html>"#;
        let v = Viva::de(s);
        assert_eq!(v.puertos(), ["b"]);
        assert_eq!(lee(&s.into()).medidas[0].valor, "120");
        let r = mide(&v, &hoja(&["b=120"]));
        assert!(r.xml.contains("height=\"238\"") && r.xml.contains("x=\"12\" y=\"22\" width=\"30\""), "{}", r.xml);
        assert!(con("<html><script>dibuja()</script><canvas></canvas></html>", &[]).error.is_some());
    }
    #[test]
    fn los_de_prueba_se_dibujan() {
        for (n, s) in PRUEBAS.into_iter().enumerate() {
            let d = lee(&s.into());
            let mut h = Hoja::new();
            for m in &d.medidas {
                h.calcula(&m.valor);
                let v = h.calcula(&m.valor).valor.unwrap();
                h.pon(&m.nombre, v);
            }
            assert_eq!(d.puertos.len(), d.medidas.len(), "{n}: {:?}", d.puertos);
            let r = mide(&Viva::de(s), &h);
            assert_eq!(r.error, None, "{n}");
            let c = Cuadro::nuevo(&r, Color32::WHITE);
            assert!(c.error.is_none() && c.partes.len() > 4, "{n} {:?}", c.error);
            assert!(c.imagen(300).unwrap().pixels.iter().any(|p| p.a() > 0));
        }
    }
    #[test]
    fn uno_nuevo_esta_vacio() {
        let v = Viva::de(VACIA);
        assert!(v.puertos().is_empty() && v.papel.is_none());
        let r = mide(&v, &Hoja::new());
        let c = Cuadro::nuevo(&r, Color32::WHITE);
        assert!(r.error.is_none() && c.error.is_none() && c.partes.is_empty(), "{:?}", c.error);
    }
    #[test]
    fn se_estira_a_las_medidas_totales() {
        let v = Viva { ancho: "b".into(), alto: "2*b".into(), ..Viva::de("<svg viewBox='0 0 10 10'><path d='M0 0L10 10'/></svg>") };
        assert_eq!(v.puertos(), ["b"]);
        assert_eq!(Cuadro::nuevo(&mide(&v, &hoja(&["b=3 m"])), Color32::WHITE).aspecto, 0.5);
    }
    #[test]
    fn los_resultados_se_leen_como_texto() {
        assert_eq!(llano("30\\,\\mathrm{cm}^{2}"), "30 cm²");
        assert_eq!(llano("1{,}5\\;\\mathrm{kN}\\cdot \\mathrm{m}"), "1,5 kN· m");
    }
}
