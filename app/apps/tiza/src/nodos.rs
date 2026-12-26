//! Cajas de cálculo conectadas con cables: cada una recibe valores, los opera y da un resultado.
use crate::formula;
use crate::iconos::icono;
use crate::mates::compone::Composicion;
use crate::mates::{caja, l, visor};
use crate::modelo::{Forma, Rgb3, clara, rgb};
use crate::parametrica::{Hecho, Viva};
use crate::theme::{self, Tokens};
use egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use nucleo::{E, Hoja, Pide};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use strix_plot::fig::{Fig, Tipo};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Clase {
    #[default]
    Formula,
    Dato,
    Deslizador,
    Selector,
    Condicion,
    Bloque,
    Unidades,
    Comprueba,
    Resultado,
    Grafica,
    Dibujo,
}
pub(crate) const CLASES: [Clase; 11] = [Clase::Dato, Clase::Deslizador, Clase::Selector, Clase::Formula, Clase::Condicion, Clase::Bloque, Clase::Unidades, Clase::Comprueba, Clase::Resultado, Clase::Grafica, Clase::Dibujo];
impl Clase {
    pub fn nombre(self) -> &'static str {
        match self {
            Clase::Formula => l("Fórmula", "Formula"),
            Clase::Dato => l("Dato", "Value"),
            Clase::Deslizador => l("Deslizador", "Slider"),
            Clase::Selector => l("Selector", "Selector"),
            Clase::Condicion => "if / else",
            Clase::Bloque => l("Bloque de código", "Code block"),
            Clase::Unidades => l("Conversor de unidades", "Unit converter"),
            Clase::Comprueba => l("Comprobación", "Check"),
            Clase::Resultado => l("Resultado", "Result"),
            Clase::Grafica => l("Gráfico", "Plot"),
            Clase::Dibujo => l("Imagen paramétrica", "Parametric image"),
        }
    }
    pub fn ayuda(self) -> &'static str {
        match self {
            Clase::Formula => l("Calcula con lo que recibe", "Computes with its inputs"),
            Clase::Dato => l("Un valor con su unidad", "A value with its unit"),
            Clase::Deslizador => l("Un valor que se cambia arrastrando", "A value you drag"),
            Clase::Selector => l("Elige entre varios valores", "Pick one of several values"),
            Clase::Condicion => l("Un resultado según se cumpla o no", "A result depending on a condition"),
            Clase::Bloque => l("if, for, while y varias líneas", "if, for, while and several lines"),
            Clase::Unidades => l("Pasa un valor a otra unidad", "Turns a value into another unit"),
            Clase::Comprueba => l("Dice si algo se cumple", "Tells whether something holds"),
            Clase::Resultado => l("Muestra un valor en grande con sus pasos", "Shows a value with its steps"),
            Clase::Grafica => l("Dibuja una función de lo que recibe", "Plots a function of its inputs"),
            Clase::Dibujo => l("Un dibujo con las medidas que recibe", "A drawing sized by its inputs"),
        }
    }
    pub fn icono(self) -> &'static str {
        match self {
            Clase::Formula => "mate",
            Clase::Dato => "dato",
            Clase::Deslizador => "deslizador",
            Clase::Selector => "selector",
            Clase::Condicion => "condicion",
            Clase::Bloque => "bloque",
            Clase::Unidades => "unidades",
            Clase::Comprueba => "comprueba",
            Clase::Resultado => "resultado",
            Clase::Grafica => "grafica",
            Clase::Dibujo => "parametrica",
        }
    }
    /// Tiene salida.
    pub fn da(self) -> bool {
        !matches!(self, Clase::Resultado | Clase::Grafica | Clase::Dibujo)
    }
    /// Se le da el tamaño que se quiera, en vez de medirse sola.
    pub fn libre(self) -> bool {
        matches!(self, Clase::Grafica | Clase::Dibujo)
    }
    /// Se escribe una fórmula dentro.
    pub fn escribe(self) -> bool {
        matches!(self, Clase::Formula | Clase::Dato | Clase::Condicion | Clase::Bloque | Clase::Comprueba | Clase::Resultado | Clase::Unidades)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Cable {
    pub puerto: String,
    /// Caja de la que sale.
    pub de: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Nodo {
    pub clase: Clase,
    pub nombre: String,
    pub tex: String,
    pub unidad: String,
    pub forma: Option<Forma>,
    pub entradas: Vec<Cable>,
    pub min: f64,
    pub max: f64,
    pub paso: f64,
    pub valor: f64,
    /// El deslizador sólo da números enteros.
    pub entero: bool,
    /// El carril va por décadas: para valores de tamaños muy distintos.
    pub log: bool,
    /// Escribe el mínimo y el máximo bajo el carril.
    pub extremos: bool,
    pub largo: f32,
    /// Lo que pone en la cabecera en vez del nombre de la caja.
    pub titulo: String,
    /// Lo que dice una comprobación cuando cumple y cuando no.
    pub dice: [String; 2],
    /// Opciones de un selector: rótulo y valor.
    pub opciones: Vec<[String; 2]>,
    pub elegida: usize,
    pub color: Option<Rgb3>,
    pub pasos: bool,
    /// Aumento de la caja entera, con todo lo que lleva dentro.
    pub escala: f32,
    pub fig: Option<Fig>,
    pub viva: Option<Viva>,
}
impl Dibujo {
    /// La caja con el aumento que se le ha dado.
    pub fn aumentada(mut self, k: f32) -> Dibujo {
        if k == 1.0 {
            return self;
        }
        let r = |r: &mut Rect| *r = Rect::from_min_max((r.min.to_vec2() * k).to_pos2(), (r.max.to_vec2() * k).to_pos2());
        self.tam *= k;
        self.puertos.iter_mut().for_each(|p| p.1 *= k);
        self.partes.iter_mut().for_each(|p| p.1 *= k);
        self.salida.iter_mut().chain(&mut self.raya).for_each(|y| *y *= k);
        self.pista.iter_mut().chain(&mut self.fig).chain(&mut self.resultado).chain(&mut self.opciones).for_each(r);
        self
    }
}
/// Largo del carril de un deslizador.
const LARGO: f32 = 150.0;
impl Default for Nodo {
    fn default() -> Self {
        Nodo { clase: Clase::Formula, nombre: String::new(), tex: String::new(), unidad: String::new(), forma: None, entradas: vec![], min: 0.0, max: 10.0, paso: 0.1, valor: 5.0, entero: false, log: false, extremos: false, largo: LARGO, titulo: String::new(), dice: Default::default(), opciones: vec![], elegida: 0, color: None, pasos: false, escala: 1.0, fig: None, viva: None }
    }
}
/// «σ = N/A» → nombre y expresión. Las funciones, «f(x) = …», se dejan enteras.
pub(crate) fn separa(t: &str) -> Option<(String, String)> {
    if nucleo::es_bloque(t) {
        return None;
    }
    let (a, b) = t.split_once('=')?;
    let a = a.trim();
    let nombre = !a.is_empty() && !b.trim().is_empty() && !b.starts_with('=') && a.chars().all(|c| c.is_alphanumeric() || matches!(c, '\\' | '_' | '{' | '}' | '\'')) && !a.starts_with(|c: char| c.is_ascii_digit());
    nombre.then(|| (a.to_string(), b.trim().trim_end_matches('=').trim().to_string()))
}
impl Nodo {
    pub fn nuevo(clase: Clase, nombre: String) -> Nodo {
        let mut n = Nodo { clase, nombre, ..Nodo::default() };
        match clase {
            Clase::Dato => n.tex = "1".into(),
            Clase::Unidades | Clase::Resultado => n.tex = "x".into(),
            Clase::Comprueba => n.tex = "a <= b".into(),
            Clase::Condicion => n.tex = "if a > b:\n    a\nelse:\n    b".into(),
            Clase::Formula => n.tex = "a + b".into(),
            Clase::Bloque => n.tex = "s = 0\nfor i in 1..n:\n    s = s + i\ns".into(),
            Clase::Selector => n.opciones = vec![["A".into(), "1".into()], ["B".into(), "2".into()]],
            Clase::Grafica => {
                let mut f = Fig::de(Tipo::Funcion);
                if let Some(c) = f.capas.first_mut() {
                    c.a = "a*sin(x)".into();
                }
                n.fig = Some(f);
            }
            Clase::Dibujo => n.viva = Some(Viva::de(crate::parametrica::VACIA)),
            Clase::Deslizador => {}
        }
        n
    }
    /// Deja en rango lo que venga de un archivo.
    pub fn sana(&mut self) {
        for x in [&mut self.min, &mut self.max, &mut self.paso, &mut self.valor] {
            if !x.is_finite() {
                *x = 0.0;
            }
        }
        self.escala = if self.escala.is_finite() { self.escala.clamp(0.2, 20.0) } else { 1.0 };
        self.largo = if self.largo.is_finite() { self.largo.clamp(60.0, 1000.0) } else { LARGO };
        self.paso = self.paso.max(0.0);
        for s in self.dice.iter_mut().chain([&mut self.titulo]) {
            if s.chars().count() > 200 {
                *s = s.chars().take(200).collect();
            }
        }
        self.viva.iter_mut().for_each(Viva::sana);
        self.opciones.truncate(200);
        self.entradas.truncate(200);
    }
    /// Entradas: los nombres sueltos de lo que calcula.
    pub fn puertos(&self) -> Vec<String> {
        let h = Hoja::new();
        match self.clase {
            Clase::Deslizador | Clase::Selector => vec![],
            Clase::Grafica => {
                let mut v = vec![];
                for c in self.fig.iter().flat_map(|f| &f.capas).filter(|c| !c.tipo.datos()) {
                    for s in h.libres(&c.a).into_iter().chain(h.libres(&c.b)) {
                        if !matches!(s.as_str(), "x" | "y" | "t" | "theta" | "θ" | "\\theta") && !v.contains(&s) {
                            v.push(s);
                        }
                    }
                }
                v
            }
            Clase::Dibujo => self.viva.as_ref().map(Viva::puertos).unwrap_or_default(),
            _ => h.libres(&self.tex),
        }
    }
    /// Lleva el valor del deslizador a `x`, ajustado a su paso.
    pub fn desliza(&mut self, x: f64) {
        let (mut a, mut b, mut paso) = (self.min.min(self.max), self.min.max(self.max), self.paso);
        if self.entero {
            (a, b, paso) = (a.ceil(), b.floor().max(a.ceil()), paso.round().max(1.0));
        }
        let x = if paso > 0.0 { a + ((x - a) / paso).round() * paso } else { x };
        // Sin restos binarios: 0,30000000000000004.
        self.valor = format!("{:.12}", x.clamp(a, b)).parse().unwrap_or(a);
    }
    /// Los dos extremos tienen que ser positivos para ir por décadas.
    pub fn decadas(&self) -> bool {
        self.log && self.min > 0.0 && self.max > 0.0
    }
    /// Valor que toca a una fracción del carril.
    pub fn en(&self, k: f64) -> f64 {
        if self.decadas() { self.min * (self.max / self.min).powf(k) } else { self.min + (self.max - self.min) * k }
    }
    /// Fracción del carril a la que está el valor.
    pub fn fraccion(&self) -> f32 {
        let k = if self.max == self.min {
            0.0
        } else if self.decadas() {
            (self.valor / self.min).ln() / (self.max / self.min).ln()
        } else {
            (self.valor - self.min) / (self.max - self.min)
        };
        if k.is_finite() { k.clamp(0.0, 1.0) as f32 } else { 0.0 }
    }
    /// Lo que pone en la cabecera.
    pub fn rotulo(&self) -> &str {
        if self.titulo.trim().is_empty() { self.clase.nombre() } else { self.titulo.trim() }
    }
    fn expresion(&self) -> String {
        match self.clase {
            Clase::Deslizador => format!("({}){}", self.valor, crate::unidades::como_tex(&self.unidad)),
            Clase::Selector => self.opciones.get(self.elegida).map(|o| o[1].clone()).unwrap_or_default(),
            _ => self.tex.clone(),
        }
    }
}
/// Decimales que hacen falta para escribir un número.
fn decimales(x: f64) -> usize {
    let s = format!("{x:.9}");
    s.trim_end_matches('0').split_once('.').map_or(0, |p| p.1.len())
}
/// Resultado de una caja.
#[derive(Default)]
pub(crate) struct Res {
    /// Valor escrito, sin el signo igual.
    pub valor: String,
    pub error: Option<String>,
    pub cumple: Option<bool>,
    pub pasos: Vec<String>,
    pub salida: Option<nucleo::Salida>,
    /// Entradas: nombre y si le llega algo (0 nada, 1 una variable de la pizarra, 2 un cable, 3 su
    /// valor de partida).
    pub puertos: Vec<(String, u8)>,
    /// Variables con las que dibuja un gráfico.
    pub ambito: Option<Hoja>,
    /// Dibujo de una imagen paramétrica, con sus medidas.
    pub hecho: Option<Arc<Hecho>>,
}
/// Nombre interno con el que viaja el resultado de una caja por los cables.
fn clave(id: u64) -> String {
    format!("\u{1}{id}")
}
/// Calcula una caja y deja su resultado en la hoja, a la vista de las que van detrás.
pub(crate) fn calcula(h: &mut Hoja, id: u64, n: &Nodo) -> Res {
    let mut r = Res::default();
    let mut m = h.clone();
    // Un cable que viene de una caja sin resultado tampoco trae nada.
    let mut seca = None;
    for p in n.puertos() {
        let e = match n.entradas.iter().find(|c| c.puerto == p) {
            Some(c) => {
                if !m.copia(h, &clave(c.de), &p) {
                    m.quita(&p);
                    seca = seca.or(Some(p.clone()));
                }
                2
            }
            None => u8::from(h.nombres().contains(&p)),
        };
        r.puertos.push((p, e));
    }
    if let (Clase::Dibujo, Some(v)) = (n.clase, &n.viva) {
        let doc = crate::parametrica::lee(&v.fuente);
        for (p, e) in &mut r.puertos {
            // Lo que no llega de ningún sitio usa el valor que trae el dibujo.
            if (*e == 0 || !m.nombres().contains(p))
                && let Some(d) = doc.medidas.iter().find(|d| d.nombre == *p)
                && let Some(x) = m.clone().calcula(&formula::arregla(&d.valor)).valor
            {
                m.pon(p, x);
                *e = if *e == 2 { 2 } else { 3 };
            }
        }
        let h = crate::parametrica::hazlo(v, &m);
        r.error = match r.puertos.iter().filter(|p| p.1 == 0).map(|p| crate::parametrica::llano(&p.0)).collect::<Vec<_>>() {
            v if v.is_empty() => h.error.clone(),
            v => Some(format!("{} {}", l("Falta", "Missing"), v.join(", "))),
        };
        r.hecho = Some(h);
        return r;
    }
    if n.clase == Clase::Grafica {
        r.ambito = Some(m);
        return r;
    }
    let sin = r.puertos.iter().find(|p| p.1 == 0).map(|p| p.0.clone()).or(seca);
    let e = n.expresion();
    if e.trim().is_empty() {
        return r;
    }
    let mut forma = n.forma.map(Forma::nucleo);
    // Sin formato propio, el deslizador enseña los decimales con los que salta: si no, parecería quieto.
    if forma.is_none() && n.clase == Clase::Deslizador && decimales(n.paso).max(decimales(n.valor).min(4)) > h.formato.dec {
        forma = Some(nucleo::Formato { dec: decimales(n.paso).max(decimales(n.valor).min(4)), ..h.formato.clone() });
    }
    let suya = |s: &str| Pide { tex: s.into(), unidad: if n.clase == Clase::Deslizador { String::new() } else { n.unidad.clone() }, formato: forma.clone() };
    let salida = m.calcula_con(&[suya(&e)]).pop();
    let Some(s) = salida else { return r };
    r.error = s.error.clone();
    if let Some(p) = sin.filter(|_| s.valor.as_ref().is_none_or(|v| !v.simbolos().is_empty())) {
        r.error = None;
        r.valor = String::new();
        r.pasos = vec![format!("\\text{{{} }}{p}", l("Falta", "Missing"))];
        r.salida = Some(s);
        return r;
    }
    if n.clase == Clase::Comprueba {
        r.cumple = s.valor.as_ref().and_then(verdad);
    }
    // Se guarda con sus unidades: como definición, no sólo como número.
    let nombre = "zz";
    let def = if nucleo::es_bloque(&e) || formula::igual(&e, false).is_some() { None } else { m.calcula_con(&[Pide { tex: format!("{nombre}={e}"), unidad: String::new(), formato: None }]).pop() };
    let como = match (&def, &s.nombre, &s.valor) {
        (Some(d), ..) if d.error.is_none() => Some(nombre.to_string()),
        (_, Some(x), _) => Some(x.clone()),
        (_, _, Some(v)) => {
            m.pon(nombre, v.clone());
            Some(nombre.into())
        }
        _ => None,
    };
    if let Some(c) = como {
        h.copia(&m, &c, &clave(id));
        if !n.nombre.is_empty() && n.clase.da() {
            let limpio = h.nombre(&n.nombre).unwrap_or_else(|| n.nombre.clone());
            h.copia(&m, &c, &limpio);
        }
    }
    let t = s.tex.trim_start();
    r.valor = if let Some(x) = t.strip_prefix('=').or_else(|| t.strip_prefix("\\to")) {
        x.trim().into()
    } else {
        s.valor.as_ref().map(|v| m.muestra(v, &n.unidad, &forma.unwrap_or_else(|| h.formato.clone()))).unwrap_or_default()
    };
    r.pasos = s.pasos.clone();
    r.salida = Some(s);
    r
}
fn verdad(e: &E) -> Option<bool> {
    match e {
        E::Bool(b) => Some(*b),
        e => nucleo::numerico::real_si(e).map(|x| x != 0.0),
    }
}

// ---------------------------------------------------------------- dibujo
/// Caja compuesta, en unidades de la pizarra.
#[derive(Default)]
pub(crate) struct Dibujo {
    pub tam: Vec2,
    /// Rótulo, altura y estado de cada entrada.
    pub puertos: Vec<(String, f32, u8)>,
    pub salida: Option<f32>,
    partes: Vec<(Composicion, Vec2)>,
    raya: Option<f32>,
    /// Carril del deslizador u opciones del selector.
    pub pista: Option<Rect>,
    pub opciones: Vec<Rect>,
    pub fig: Option<Rect>,
    pub error: Option<String>,
    /// Sitio del resultado, para pulsarlo.
    pub resultado: Option<Rect>,
}
/// Un extremo del carril, corto.
fn extremo(x: f64) -> String {
    let s = if x != 0.0 && (x.abs() < 1e-4 || x.abs() >= 1e9) { return format!("{x:e}").replace('e', "\\cdot 10^{") + "}" } else { format!("{x:.6}") };
    strix_plot::fig::separa(s.trim_end_matches('0').trim_end_matches('.')).replace(',', "{,}")
}
const CAB: f32 = 25.0;
pub(crate) fn compone(ctx: &egui::Context, n: &Nodo, r: Option<&Res>, t: &Tokens, antes: Vec2) -> Dibujo {
    let mut d = Dibujo::default();
    let vacio = Res::default();
    let r = r.unwrap_or(&vacio);
    let z = 16.0;
    let mut izq = 13.0f32;
    let paso = 21.0;
    let mut y = CAB + 15.0;
    for (p, e) in &r.puertos {
        let b = visor::compone(ctx, &caja::lee(&formula::arregla(p)), 13.0, if *e == 0 { t.orange } else { t.text_dim }, false);
        izq = izq.max(b.w + 22.0);
        d.partes.push((b, vec2(11.0, y + 4.0)));
        d.puertos.push((p.clone(), y, *e));
        y += paso;
    }
    let alto_p = if r.puertos.is_empty() { 0.0 } else { y - 6.0 };
    let mut y = CAB + 9.0;
    let w = std::cell::Cell::new(60.0f32);
    let pon = |d: &mut Dibujo, b: Composicion, y: &mut f32, sep: f32| {
        let base = *y + b.asc.max(z * 0.72);
        w.set(w.get().max(b.w));
        *y = base + b.desc.max(z * 0.22) + sep;
        d.partes.push((b, vec2(izq, base)));
    };
    match n.clase {
        Clase::Grafica | Clase::Dibujo => {
            d.error = r.error.clone();
            // Un dibujo sin medidas y sin caja es una imagen: ocupa todo su sitio.
            if n.suelta() && r.puertos.is_empty() {
                d.fig = Some(Rect::from_min_size(Pos2::ZERO, antes));
                d.tam = antes;
                return d;
            }
            let tam = vec2(antes.x.max(220.0) - izq - 10.0, antes.y.max(170.0) - CAB - 10.0);
            d.fig = Some(Rect::from_min_size(pos2(izq, CAB + 4.0), tam));
            d.tam = vec2(izq + tam.x + 10.0, (CAB + tam.y + 10.0).max(alto_p));
            return d;
        }
        Clase::Deslizador => {
            d.pista = Some(Rect::from_min_size(pos2(izq + 2.0, y + 4.0), vec2(n.largo, 14.0)));
            y += 26.0;
            if n.extremos {
                let alto = y + 6.0;
                for (x, lado) in [(n.min, 0.0), (n.max, 1.0)] {
                    let b = visor::compone(ctx, &caja::lee(&extremo(x)), 11.0, t.text_dim, false);
                    let x = izq + 2.0 + (n.largo - b.w) * lado;
                    d.partes.push((b, vec2(x, alto)));
                }
                y += 13.0;
            }
            pon(&mut d, visor::compone(ctx, &caja::lee(&r.valor), z, t.text, false), &mut y, 5.0);
            w.set(w.get().max(n.largo + 6.0));
        }
        Clase::Selector => {
            for o in &n.opciones {
                let g = ctx.fonts_mut(|f| f.layout_no_wrap(o[0].clone(), theme::regular(12.5), t.text));
                w.set(w.get().max(g.size().x + 26.0));
                d.opciones.push(Rect::from_min_size(pos2(izq, y), vec2(0.0, 21.0)));
                y += 21.0;
            }
            y += 4.0;
            d.raya = Some(y);
            y += 5.0;
            pon(&mut d, visor::compone(ctx, &caja::lee(&r.valor), z, t.text, false), &mut y, 5.0);
        }
        _ => {
            // `5 m` ya es su propio resultado: no se repite.
            let solo = n.clase == Clase::Dato && r.error.is_none() && !r.valor.is_empty() && n.unidad.is_empty() && n.forma.is_none() && r.puertos.is_empty() && n.tex.trim_start().starts_with(|c: char| c.is_ascii_digit()) && !n.tex.contains(['+', '*', '^', '(', '\\', '=', '-']);
            if !matches!(n.clase, Clase::Resultado | Clase::Unidades) || n.tex.trim() != "x" {
                pon(&mut d, formula::compone(ctx, &n.tex, z, t.text), &mut y, 7.0);
                if !solo {
                    d.raya = Some(y);
                    y += 6.0;
                }
            }
            if n.pasos && r.pasos.len() > 1 {
                for p in &r.pasos[..r.pasos.len() - 1] {
                    pon(&mut d, visor::compone(ctx, &caja::lee(p), z * 0.92, t.text_dim, false), &mut y, 5.0);
                }
            }
            let falta = r.valor.is_empty() && r.error.is_none();
            let y0 = y;
            let grande = if matches!(n.clase, Clase::Resultado | Clase::Unidades) { 1.35 } else { 1.05 };
            if n.clase == Clase::Comprueba && r.cumple.is_some() {
                let suyo = n.dice[usize::from(r.cumple != Some(true))].trim();
                let s = if !suyo.is_empty() { suyo } else if r.cumple == Some(true) { l("Cumple", "Passes") } else { l("No cumple", "Fails") };
                let c = if r.cumple == Some(true) { verde(t) } else { rojo(t) };
                pon(&mut d, visor::compone(ctx, &caja::lee(&format!("\\text{{{s}}}")), z, c, false), &mut y, 5.0);
            } else if falta {
                let s = r.pasos.first().cloned().unwrap_or_else(|| "\\text{—}".into());
                pon(&mut d, visor::compone(ctx, &caja::lee(&s), z * 0.82, t.text_disabled, false), &mut y, 5.0);
            } else if !r.valor.is_empty() && !solo {
                pon(&mut d, visor::compone(ctx, &caja::lee(&r.valor), z * grande, t.text, false), &mut y, 5.0);
            }
            d.resultado = Some(Rect::from_min_max(pos2(izq, y0), pos2(izq + w.get(), y)));
        }
    }
    let titulo = ctx.fonts_mut(|f| f.layout_no_wrap(n.rotulo().into(), theme::regular(11.0), t.text)).size().x;
    let cab = visor::compone(ctx, &caja::lee(&formula::arregla(&n.nombre)), 14.0, t.text, false);
    let ancho = (izq + w.get() + 16.0).max(titulo + cab.w + 52.0);
    if n.clase.da() && !n.nombre.is_empty() {
        d.partes.push((cab.clone(), vec2(ancho - cab.w - 11.0, CAB / 2.0 + 4.5)));
        d.salida = Some(CAB + ((y + 3.0).max(alto_p) - CAB) / 2.0);
    }
    d.tam = vec2(ancho, (y + 3.0).max(alto_p));
    for o in &mut d.opciones {
        o.max.x = ancho - 8.0;
    }
    if let Some(e) = &r.error {
        d.error = Some(e.clone());
    }
    d
}
pub(crate) fn verde(t: &Tokens) -> Color32 {
    if t.dark { Color32::from_rgb(137, 184, 132) } else { Color32::from_rgb(62, 118, 60) }
}
pub(crate) fn rojo(t: &Tokens) -> Color32 {
    if t.dark { Color32::from_rgb(222, 128, 114) } else { Color32::from_rgb(178, 58, 46) }
}
/// Sitio de una entrada en la pizarra.
pub(crate) fn entrada(r: Rect, y: f32) -> Pos2 {
    pos2(r.min.x, r.min.y + y)
}
pub(crate) fn salida(r: Rect, y: f32) -> Pos2 {
    pos2(r.max.x, r.min.y + y)
}
/// Color del cuerpo de una caja.
pub(crate) fn cuerpo(_: &Nodo, t: &Tokens) -> Color32 {
    t.menu
}
/// Pinta la caja en `r`, ya en pantalla, con aumento `z`.
pub(crate) fn pinta(p: &Painter, r: Rect, d: &Dibujo, n: &Nodo, res: Option<&Res>, lienzo: f32, t: &Tokens, editando: bool) {
    let z = lienzo * n.escala;
    let borde = match res.and_then(|r| r.cumple) {
        Some(true) => verde(t),
        Some(false) => rojo(t),
        None if d.error.is_some() => rojo(t),
        None => t.border_strong,
    };
    p.rect_filled(r.translate(vec2(0.0, 2.5 * z)).expand(1.0 * z), 8.0 * z, Color32::from_black_alpha(if t.dark { 70 } else { 20 }));
    p.rect_filled(r, 7.0 * z, t.menu);
    let cab = Rect::from_min_size(r.min, vec2(r.width(), CAB * z));
    let tono = n.color.map_or(t.hover, rgb);
    let radio = (7.0 * z).min(200.0) as u8;
    p.rect_filled(cab, egui::CornerRadius { nw: radio, ne: radio, sw: 0, se: 0 }, tono);
    let ct = if n.color.is_some() { if clara(tono) { Color32::from_rgb(30, 30, 29) } else { Color32::WHITE } } else { t.text_dim };
    icono(p, Rect::from_center_size(cab.left_center() + vec2(14.0, 0.0) * z, Vec2::splat(13.0 * z)), n.clase.icono(), ct);
    if z > 0.25 {
        p.text(cab.left_center() + vec2(25.0, 0.0) * z, Align2::LEFT_CENTER, n.rotulo(), theme::regular(11.0 * z), ct);
    }
    p.rect_stroke(r, 7.0 * z, Stroke::new((1.0 * z).clamp(0.8, 2.0), borde), StrokeKind::Inside);
    let q = |v: Vec2| r.min + v * lienzo;
    if let Some(y) = d.raya {
        p.line_segment([q(vec2(1.0, y)), pos2(r.max.x - z, r.min.y + y * lienzo)], Stroke::new(1.0, t.border));
    }
    if !editando {
        for (b, o) in &d.partes {
            visor::pinta(p, b, q(*o), z);
        }
    }
    if let Some(s) = d.pista {
        let s = Rect::from_min_max(q(s.min.to_vec2()), q(s.max.to_vec2()));
        let k = n.fraccion();
        let c = s.center().y;
        let x = s.min.x + s.width() * k;
        p.line_segment([s.left_center(), s.right_center()], Stroke::new(3.0 * z, t.border_strong));
        p.line_segment([s.left_center(), pos2(x, c)], Stroke::new(3.0 * z, t.text_dim));
        p.circle(pos2(x, c), 6.5 * z, t.text, Stroke::new(1.5 * z, t.menu));
    }
    for (k, o) in d.opciones.iter().enumerate() {
        let s = Rect::from_min_max(q(o.min.to_vec2()), q(o.max.to_vec2()));
        let c = s.left_center() + vec2(8.0, 0.0) * z;
        p.circle_stroke(c, 5.0 * z, Stroke::new(1.2 * z, if k == n.elegida { t.text } else { t.text_dim }));
        if k == n.elegida {
            p.circle_filled(c, 2.6 * z, t.text);
        }
        p.text(s.left_center() + vec2(20.0, 0.0) * z, Align2::LEFT_CENTER, n.opciones.get(k).map_or("", |o| o[0].as_str()), theme::regular(12.5 * z), if k == n.elegida { t.text } else { t.text_dim });
    }
    if let Some(e) = &d.error {
        p.text(r.left_bottom() + vec2(2.0, 4.0) * z, Align2::LEFT_TOP, e, theme::regular((11.0 * z).max(6.0)), rojo(t));
    }
    for (_, y, e) in &d.puertos {
        patilla(p, entrada(r, y * lienzo), z, *e == 2, if *e == 0 { t.orange } else { t.text_dim }, t);
    }
    if let Some(y) = d.salida {
        patilla(p, salida(r, y * lienzo), z, true, t.text_dim, t);
    }
}
fn patilla(p: &Painter, c: Pos2, z: f32, llena: bool, col: Color32, t: &Tokens) {
    p.circle(c, 4.6 * z, if llena { col } else { t.menu }, Stroke::new(1.4 * z, col));
}
/// Cable: una curva que sale y llega en horizontal.
pub(crate) fn cable(a: Pos2, b: Pos2, z: f32) -> Vec<Pos2> {
    let k = ((b.x - a.x).abs() * 0.5).clamp(26.0 * z, 170.0 * z).max((a.y - b.y).abs().min(90.0 * z) * 0.4);
    let (c, d) = (a + vec2(k, 0.0), b - vec2(k, 0.0));
    (0..=28)
        .map(|i| i as f32 / 28.0)
        .map(|t| {
            let u = 1.0 - t;
            (a.to_vec2() * u * u * u + c.to_vec2() * 3.0 * u * u * t + d.to_vec2() * 3.0 * u * t * t + b.to_vec2() * t * t * t).to_pos2()
        })
        .collect()
}
pub(crate) fn pinta_cable(p: &Painter, a: Pos2, b: Pos2, z: f32, c: Color32, viva: bool) {
    let v = cable(a, b, z);
    let s = Stroke::new((if viva { 2.6 } else { 1.8 }) * z.max(0.45), c);
    if viva {
        p.add(Shape::line(v, s));
    } else {
        p.add(Shape::line(v, s));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_separa_el_nombre() {
        assert_eq!(separa("\\sigma = N/A"), Some(("\\sigma".into(), "N/A".into())));
        assert_eq!(separa("f(x) = x^2"), None);
        assert_eq!(separa("a <= b"), None);
        assert_eq!(separa("a == b"), None);
        assert_eq!(separa("a_{1}=3 m"), Some(("a_{1}".into(), "3 m".into())));
    }
    #[test]
    fn el_deslizador_va_a_saltos() {
        let mut n = Nodo::nuevo(Clase::Deslizador, "a".into());
        n.desliza(0.333);
        assert_eq!(n.valor, 0.3);
        n.desliza(1e9);
        assert_eq!(n.valor, 10.0);
        n.paso = 0.0;
        n.desliza(1.25);
        assert_eq!(n.valor, 1.25);
        (n.min, n.max, n.paso, n.entero) = (0.5, 9.7, 0.1, true);
        for (x, y) in [(0.0, 1.0), (3.4, 3.0), (99.0, 9.0)] {
            n.desliza(x);
            assert_eq!(n.valor, y);
        }
        // Por décadas, el centro es la media geométrica.
        (n.min, n.max, n.paso, n.entero, n.log) = (0.01, 100.0, 0.0, false, true);
        n.desliza(n.en(0.5));
        assert!((n.valor - 1.0).abs() < 1e-9 && (n.fraccion() - 0.5).abs() < 1e-6);
        // Con un extremo que no es positivo, vuelve a ser recto.
        n.min = 0.0;
        assert_eq!(n.en(0.5), 50.0);
    }
    #[test]
    fn el_deslizador_ensena_los_decimales_de_su_paso() {
        let n = Nodo { paso: 0.00001, valor: 0.12345, ..Nodo::nuevo(Clase::Deslizador, "a".into()) };
        let v = calcula(&mut Hoja::new(), 1, &n).valor;
        assert!(v.contains("12345"), "{v}");
        let n = Nodo { forma: Some(Forma { dec: 2, modo: 0, fijos: false }), ..n };
        let v = calcula(&mut Hoja::new(), 1, &n).valor;
        assert!(v.contains("12") && !v.contains("123"), "{v}");
    }
}
