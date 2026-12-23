//! Hoja de cálculo matemático: variables, funciones, ecuaciones pendientes y evaluación.
use crate::analisis as an;
use crate::expr::*;
use crate::funciones as fu;
use crate::lector::{self, P, Que, T, f1};
use crate::matriz as mz;
use crate::numerico::{self as nu, real_si};
use crate::polinomio as po;
use crate::resolver as re;
use crate::tex;
pub use crate::tex::Formato;
use crate::unidades as un;
use std::collections::BTreeMap;
use std::time::Duration;
use web_time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Vacio,
    Texto,
    Definicion,
    Funcion,
    Resultado,
    Simbolico,
    Ecuacion,
    Solucion,
    Error,
}
#[derive(Clone, Debug)]
pub struct Salida {
    pub tipo: Tipo,
    /// Lo que se escribe tras la fórmula, con su signo: «= 6 m²», «→ x²».
    pub tex: String,
    pub valor: Option<E>,
    pub error: Option<String>,
    pub aviso: Option<String>,
    /// Desarrollo: fórmula con valores sustituidos y resultado.
    pub pasos: Vec<String>,
    /// Nombre que define esta fórmula.
    pub nombre: Option<String>,
    /// Nombres sin valor que han quedado en el resultado.
    pub falta: Vec<String>,
}
impl Salida {
    fn de(tipo: Tipo) -> Salida {
        Salida { tipo, tex: String::new(), valor: None, error: None, aviso: None, pasos: vec![], nombre: None, falta: vec![] }
    }
}

#[derive(Clone, Debug)]
enum Def {
    /// Valor y unidades que escribió el usuario.
    Val(E, Vec<String>),
    Func(Vec<String>, E),
}
#[derive(Clone, Debug, Default)]
pub struct Hoja {
    defs: BTreeMap<String, Def>,
    /// Ecuaciones y restricciones a la espera de «hallar».
    pend: Vec<E>,
    pub formato: Formato,
    /// Ángulos sin unidad en grados.
    pub grados: bool,
    /// Unidad pedida para el resultado de la fórmula en curso.
    unidad: Option<E>,
}
/// Cómo quiere ver el usuario el resultado de una fórmula.
#[derive(Clone, Debug, Default)]
pub struct Pide {
    pub tex: String,
    /// Unidad de salida, como «cm» o «kN/m^2». Vacía: la mayor de las escritas.
    pub unidad: String,
    pub formato: Option<Formato>,
}

struct Amb<'a> {
    h: &'a Hoja,
    loc: Vec<(String, E)>,
    base: usize,
    prof: u32,
    pasos: u64,
    fin: Instant,
    /// Vueltas de los bucles y decisiones tomadas, para enseñarlas.
    traza: Option<Traza>,
}
#[derive(Default)]
pub(crate) struct Traza {
    dentro: u32,
    pub vueltas: Vec<Vec<(String, E)>>,
    pub total: usize,
    pub ramas: Vec<(E, bool)>,
}
enum Flujo {
    Sigue(E),
    Corta,
    Continua,
    Devuelve(E),
}

#[cfg(not(target_arch = "wasm32"))]
const PILA: usize = 256 << 20;
#[cfg(target_arch = "wasm32")]
fn con_pila<X: Send>(f: impl FnOnce() -> X + Send) -> Option<X> {
    Some(f())
}
#[cfg(not(target_arch = "wasm32"))]
fn con_pila<X: Send>(f: impl FnOnce() -> X + Send) -> Option<X> {
    std::thread::scope(|s| std::thread::Builder::new().stack_size(PILA).spawn_scoped(s, f).ok()?.join().ok())
}
pub(crate) fn en_nivel(t: &[T], f: &dyn Fn(&T) -> bool) -> Vec<usize> {
    let mut p = 0;
    let mut r = vec![];
    for (i, x) in t.iter().enumerate() {
        match x {
            T::G | T::Abre(_) | T::Ini(_) => p += 1,
            T::Gf | T::Cierra(_) | T::Fin => p -= 1,
            x if p == 0 && f(x) => r.push(i),
            _ => {}
        }
    }
    r
}

impl Hoja {
    pub fn new() -> Hoja {
        Hoja::default()
    }
    pub fn que(&self, s: &str) -> Que {
        match self.defs.get(s) {
            None => Que::Nada,
            Some(Def::Func(..)) => Que::Funcion,
            Some(Def::Val(E::Mat(..) | E::List(_), _)) => Que::Matriz,
            Some(_) => Que::Valor,
        }
    }
    pub fn nombres(&self) -> Vec<String> {
        self.defs.keys().cloned().collect()
    }
    pub fn valor(&self, s: &str) -> Option<&E> {
        match self.defs.get(s)? {
            Def::Val(e, _) => Some(e),
            Def::Func(..) => None,
        }
    }
    /// Define una variable desde fuera (celdas de una hoja de cálculo, documento…).
    pub fn pon(&mut self, s: &str, e: E) {
        self.defs.insert(s.into(), Def::Val(e, vec![]));
    }
    /// Valor numérico de una variable en unidades del SI y sus exponentes (m, kg, s, A, K, mol, cd).
    pub fn si(&self, s: &str) -> Option<(f64, [i8; 7])> {
        let (u, m) = un::separa(self.valor(s)?)?;
        let d = un::dim_de(&u)?;
        let mut k = [0i8; 7];
        for (k, d) in k.iter_mut().zip(&d) {
            if !d.is_integer() {
                return None;
            }
            *k = d.to_integer().try_into().ok()?;
        }
        Some((real_si(&m)?, k))
    }
    /// Define una variable con un valor del SI y sus exponentes.
    pub fn pon_si(&mut self, s: &str, v: f64, d: [i8; 7]) {
        let v = if v.fract() == 0.0 && v.abs() < 1e15 { n(v as i64) } else { E::Flt(v) };
        let u = d.iter().enumerate().filter(|(_, k)| **k != 0).map(|(i, k)| pow(E::Base(i as u8), n(i64::from(*k))));
        self.pon(s, mul(std::iter::once(v).chain(u).collect()));
    }
    /// Trae una definición de otra hoja, con sus unidades, bajo otro nombre.
    pub fn copia(&mut self, de: &Hoja, s: &str, como: &str) -> bool {
        let Some(d) = de.defs.get(s) else { return false };
        self.defs.insert(como.into(), d.clone());
        true
    }
    pub fn quita(&mut self, s: &str) {
        self.defs.remove(s);
    }

    /// Calcula una lista de fórmulas en orden de lectura.
    pub fn calcula_todo(&mut self, v: &[String]) -> Vec<Salida> {
        let v: Vec<Pide> = v.iter().map(|s| Pide { tex: s.clone(), ..Pide::default() }).collect();
        self.calcula_con(&v)
    }
    /// Como `calcula_todo`, con la unidad y el formato que pide cada fórmula.
    pub fn calcula_con(&mut self, v: &[Pide]) -> Vec<Salida> {
        let mut h = self.clone();
        let r = con_pila(move || {
            let r: Vec<Salida> = v.iter().map(|s| h.pide(s)).collect();
            (h, r)
        });
        match r {
            Some((h, r)) => {
                *self = h;
                r
            }
            None => v
                .iter()
                .map(|_| {
                    let mut s = Salida::de(Tipo::Error);
                    s.error = Some("El cálculo ha agotado los recursos".into());
                    s
                })
                .collect(),
        }
    }
    pub fn calcula(&mut self, s: &str) -> Salida {
        self.calcula_todo(&[s.to_string()]).pop().unwrap_or_else(|| Salida::de(Tipo::Vacio))
    }
    fn pide(&mut self, p: &Pide) -> Salida {
        let f = p.formato.as_ref().map(|f| std::mem::replace(&mut self.formato, f.clone()));
        let mut mala = None;
        if !p.unidad.trim().is_empty() {
            match lector::trocea(&p.unidad).ok().and_then(|t| self.como_unidad(&t)) {
                Some(u) => self.unidad = Some(u),
                None => mala = Some(format!("Unidad desconocida: {}", p.unidad)),
            }
        }
        let mut r = self.linea(&p.tex);
        if mala.is_some() && r.error.is_none() {
            r.aviso = mala;
        }
        self.unidad = None;
        if let Some(f) = f {
            self.formato = f;
        }
        r
    }
    /// Resultado escrito: en la unidad pedida si encaja, y si no en la mayor de las usadas.
    pub(crate) fn escribe(&self, v: &E, us: &[String]) -> String {
        if let Some(u) = &self.unidad
            && let Ok(s) = self.convierte(v, u)
        {
            return s;
        }
        tex::valor(v, us, &self.formato)
    }
    fn linea(&mut self, s: &str) -> Salida {
        match self.sentencia(s) {
            Ok(mut s) => {
                s.falta = s.valor.as_ref().map(E::simbolos).unwrap_or_default();
                s
            }
            Err(e) => {
                let mut r = Salida::de(Tipo::Error);
                r.error = Some(e);
                r
            }
        }
    }

    fn amb(&self) -> Amb<'_> {
        Amb { h: self, loc: vec![], base: 0, prof: 0, pasos: 0, fin: Instant::now() + Duration::from_secs(6), traza: None }
    }
    fn lee(&self, t: Vec<T>, ligadas: &[String], av: &mut Vec<String>) -> R<E> {
        let c = |s: &str| self.que(s);
        let mut p = P::new(t, &c).liga(ligadas);
        let e = p.todo()?;
        av.append(&mut p.avisos);
        Ok(e)
    }
    /// Nombres sin definir que necesita una fórmula o un bloque: las entradas de una caja de cálculo.
    pub fn libres(&self, s: &str) -> Vec<String> {
        let c = |s: &str| self.que(s);
        let mut v = vec![];
        let mut junta = |e: &E| {
            for s in e.simbolos() {
                if self.que(&s) == Que::Nada && un::constante(&s).is_none() && !v.contains(&s) {
                    v.push(s);
                }
            }
        };
        if crate::python::es_bloque(s) {
            let Ok(b) = crate::python::lee(s, &c) else { return vec![] };
            crate::python::expresiones(&b.ordenes, &mut |e| junta(e));
            v.retain(|s| !b.asignadas.contains(s) && !b.contadores.contains(s));
            return v;
        }
        let Ok(mut t) = lector::trocea(&s.replace('\n', " ")) else { return vec![] };
        while matches!(t.last(), Some(T::Op("="))) {
            t.pop();
        }
        if let Some(&i) = en_nivel(&t, &|t| *t == T::Op("=")).first()
            && self.es_destino(&t[..i])
        {
            t.drain(..=i);
        }
        if let Ok(e) = self.lee(t, &[], &mut vec![]) {
            junta(&e);
        }
        v
    }
    /// Nombre con el que se guarda una variable escrita en LaTeX: «\\sigma» → «σ».
    pub fn nombre(&self, s: &str) -> Option<String> {
        let t = lector::trocea(s).ok()?;
        (self.es_destino(&t) && !matches!(t.last(), Some(T::Cierra(')')))).then(|| nombre_de(&t).ok()).flatten()
    }
    /// Valor escrito con la unidad y el formato pedidos.
    pub fn muestra(&mut self, e: &E, unidad: &str, f: &Formato) -> String {
        let u = lector::trocea(unidad).ok().filter(|t| !t.is_empty()).and_then(|t| self.como_unidad(&t));
        let antes = (std::mem::replace(&mut self.unidad, u), std::mem::replace(&mut self.formato, f.clone()));
        let r = self.escribe(e, &[]);
        (self.unidad, self.formato) = antes;
        r
    }
    fn unidades_de(&self, e: &E) -> Vec<String> {
        let mut v = vec![];
        fn rec(h: &Hoja, e: &E, v: &mut Vec<String>) {
            match e {
                E::Fn(f, a) if f == "ud" => {
                    if let E::Str(s) = &a[0]
                        && !v.contains(s)
                    {
                        v.push(s.clone());
                    }
                }
                E::Sym(s) => {
                    if let Some(Def::Val(_, u)) = h.defs.get(s) {
                        for x in u {
                            if !v.contains(x) {
                                v.push(x.clone());
                            }
                        }
                    }
                }
                e => {
                    for h_ in e.hijos() {
                        rec(h, h_, v);
                    }
                }
            }
        }
        rec(self, e, &mut v);
        v
    }

    fn sentencia(&mut self, s: &str) -> R<Salida> {
        if crate::python::es_bloque(s) {
            return self.bloque_py(s);
        }
        // Los saltos de línea dentro de una fórmula LaTeX no cuentan.
        let s = &s.replace('\n', " ");
        let t = lector::trocea(s)?;
        if t.is_empty() {
            return Ok(Salida::de(Tipo::Vacio));
        }
        if t.iter().all(|t| matches!(t, T::Txt(_))) {
            return Ok(Salida::de(Tipo::Texto));
        }
        let mut av = vec![];
        let r = self.reparte(t, &mut av);
        r.map(|mut r| {
            av.dedup();
            if r.aviso.is_none() && !av.is_empty() {
                r.aviso = Some(av.join(". "));
            }
            r
        })
    }
    fn reparte(&mut self, mut t: Vec<T>, av: &mut Vec<String>) -> R<Salida> {
        // Definición explícita.
        if let Some(&i) = en_nivel(&t, &|t| *t == T::Op("←")).first() {
            let mut b = t.split_off(i + 1);
            t.pop();
            let ver = matches!(b.last(), Some(T::Op("=")));
            if ver {
                b.pop();
            }
            return self.define(t, b, ver, av);
        }
        // Cálculo simbólico: expresión → [orden].
        if let Some(&i) = en_nivel(&t, &|t| *t == T::Op("→")).first() {
            let o = t.split_off(i + 1);
            t.pop();
            return self.simbolico(t, o, av);
        }
        let ig = en_nivel(&t, &|t| *t == T::Op("="));
        if let [.., i] = ig.as_slice()
            && *i + 1 == t.len()
        {
            t.pop();
            // f(x) = a = : sólo cuenta la parte de antes.
            if ig.len() == 2 {
                let b = t.split_off(ig[0] + 1);
                t.pop();
                return self.define(t, b, true, av);
            }
            let e = self.lee(t, &[], av)?;
            return self.numerico(&e, None);
        }
        if let [i] = ig.as_slice() {
            let i = *i;
            let (a, b) = (t[..i].to_vec(), t[i + 1..].to_vec());
            // Conversión de unidades: v = km/h.
            if let Some(u) = self.como_unidad(&b)
                && let Ok(e) = self.lee(a.clone(), &[], &mut vec![])
                && self.incognitas(&e).is_empty()
            {
                return self.numerico(&e, Some(&u));
            }
            if self.es_destino(&a) {
                // Una igualdad con incógnitas también queda como ecuación para «hallar».
                let ec = self.lee(t.clone(), &[], &mut vec![]);
                let r = self.define(a, b, false, av)?;
                if let Ok(ec @ E::Rel(..)) = ec
                    && r.valor.as_ref().is_some_and(|v| !v.simbolos().is_empty())
                {
                    self.pend.push(ec);
                }
                return Ok(r);
            }
        }
        let e = self.lee(t, &[], av)?;
        self.suelta(e)
    }
    fn es_destino(&self, a: &[T]) -> bool {
        match a {
            [T::Id(s, _)] => un::constante(s).is_none(),
            [T::Id(..), T::Sub, ..] => a.len() == 3 || matches!(a[2], T::G) && en_nivel(&a[2..], &|_| true).is_empty(),
            [T::Id(s, _), T::Abre('('), r @ .., T::Cierra(')')] => lector::alias(s).is_none() && !r.is_empty() && r.iter().enumerate().all(|(i, t)| if i % 2 == 0 { matches!(t, T::Id(..)) } else { matches!(t, T::Op("," | ";")) }),
            _ => false,
        }
    }
    /// ¿El lado derecho son sólo unidades?
    fn como_unidad(&self, b: &[T]) -> Option<E> {
        // Las letras sueltas que ya son variables no cuentan como unidades.
        let nada = |s: &str| if un::unidad(s).is_some() && self.que(s) != Que::Nada { Que::Valor } else { Que::Nada };
        let b: Vec<T> = b.iter().map(|t| if let T::Id(s, _) = t && un::unidad(s).is_some() && self.que(s) == Que::Nada { T::Id(s.clone(), true) } else { t.clone() }).collect();
        let mut p = P::new(b, &nada);
        p.todo().ok().filter(lector::solo_unidades)
    }

    fn define(&mut self, a: Vec<T>, b: Vec<T>, ver: bool, av: &mut Vec<String>) -> R<Salida> {
        if b.is_empty() {
            return Err("Falta el valor".into());
        }
        // Función.
        if let [T::Id(..), .., T::Cierra(')')] = a.as_slice()
            && let Some(k) = a.iter().position(|t| *t == T::Abre('('))
        {
            let nom = nombre_de(&a[..k])?;
            let ps: Vec<String> = a[k + 1..a.len() - 1]
                .split(|t| matches!(t, T::Op("," | ";")))
                .map(nombre_de)
                .collect::<R<_>>()
                .map_err(|_| "Los parámetros de una función son nombres: f(x) = …")?;
            // Al leer el cuerpo ya se conoce el nombre, para poder ser recursiva.
            let cuerpo = {
                let c = |s: &str| if s == nom { Que::Funcion } else { self.que(s) };
                let mut p = P::new(b, &c).liga(&ps);
                let e = p.todo()?;
                av.append(&mut p.avisos);
                e
            };
            self.defs.insert(nom.clone(), Def::Func(ps, cuerpo));
            let mut r = Salida::de(Tipo::Funcion);
            r.nombre = Some(nom);
            return Ok(r);
        }
        // Varias variables a la vez: (a, b) = …
        if let [T::Abre('(' | '['), r @ .., T::Cierra(_)] = a.as_slice() {
            let ns: Vec<String> = r.split(|t| matches!(t, T::Op("," | ";"))).map(nombre_de).collect::<R<_>>()?;
            let e = self.lee(b, &[], av)?;
            let us = self.unidades_de(&e);
            let v = self.amb().ev(&e)?;
            let vs = if let E::List(v) = &v { v.clone() } else { fu::plano(std::slice::from_ref(&v)) };
            if vs.len() != ns.len() {
                return Err(format!("Hay {} nombres y {} valores", ns.len(), vs.len()));
            }
            for (s, e) in ns.iter().zip(vs) {
                self.defs.insert(s.clone(), Def::Val(e, us.clone()));
            }
            let mut r = Salida::de(Tipo::Definicion);
            r.tex = format!("={}", tex::valor(&v, &us, &self.formato));
            r.valor = Some(v);
            return Ok(r);
        }
        let (nom, ix) = {
            let c = |s: &str| self.que(s);
            let mut p = P::new(vec![], &c);
            lector::objetivo(&a, &mut p)?
        };
        let e = {
            // El nombre que se define todavía no vale como unidad ni como variable nueva.
            self.lee(b, &[], av)?
        };
        let us = self.unidades_de(&e);
        let v = self.amb().ev(&e).and_then(comprueba)?;
        if !ix.is_empty() {
            let mut am = self.amb();
            let i: Vec<E> = ix.iter().map(|e| am.ev(e)).collect::<R<_>>()?;
            let m = pon_elemento(self.valor(&nom).cloned(), &i, v.clone())?;
            self.defs.insert(nom.clone(), Def::Val(m, us));
            let mut r = Salida::de(Tipo::Definicion);
            r.valor = Some(v);
            r.nombre = Some(nom);
            return Ok(r);
        }
        let mut r = Salida::de(Tipo::Definicion);
        // Un dato escrito a mano no necesita repetirse detrás.
        if ver || !literal(&e) {
            r.tex = format!("={}", self.escribe(&v, &us));
            r.pasos = self.pasos(&e, &v, &us);
        } else if self.unidad.is_some() || self.formato.modo != tex::Modo::Normal {
            r.tex = format!("={}", self.escribe(&v, &us));
        }
        self.defs.insert(nom.clone(), Def::Val(v.clone(), us));
        r.valor = Some(v);
        r.nombre = Some(nom);
        Ok(r)
    }

    fn numerico(&mut self, e: &E, u: Option<&E>) -> R<Salida> {
        let mut us = self.unidades_de(e);
        let v = self.amb().ev(e).and_then(comprueba)?;
        if let Some(s) = v.simbolos().first()
            && u.is_none()
            && !matches!(v, E::Rel(..) | E::And(_) | E::Or(_))
        {
            // Sin valores, se muestra la forma simplificada y se avisa.
            let s = s.clone();
            let mut r = Salida::de(Tipo::Simbolico);
            let v = po::simplifica(&v);
            r.tex = format!("={}", tex::tex(&tex::decimales(&v), &self.formato));
            r.aviso = Some(if un::unidad(&s).is_some() { format!("«{s}» no tiene valor. Si es una unidad, escríbela pegada a un número: 1 {s}") } else { format!("«{s}» no tiene valor") });
            r.valor = Some(v);
            return Ok(r);
        }
        let mut r = Salida::de(Tipo::Resultado);
        if let Some(u) = u {
            r.tex = format!("={}", self.convierte(&v, u)?);
            r.valor = Some(v);
            return Ok(r);
        }
        if us.is_empty()
            && let E::Sym(s) = e
            && let Some(Def::Val(_, x)) = self.defs.get(s)
        {
            us.clone_from(x);
        }
        r.tex = format!("={}", self.escribe(&v, &us));
        r.pasos = self.pasos(e, &v, &us);
        r.valor = Some(v);
        Ok(r)
    }
    /// Valor expresado en la unidad pedida.
    fn convierte(&self, v: &E, u: &E) -> R<String> {
        let ut = tex::tex(u, &self.formato);
        if let E::Fn(f, a) = u
            && f == "ud"
            && let E::Str(s) = &a[0]
            && (s == "°C" || s == "°F")
        {
            if un::parte(v) != E::Base(4) {
                return Err("No es una temperatura".into());
            }
            let k = real_si(v).ok_or("Valor no numérico")?;
            let t = if s == "°C" { k - 273.15 } else { (k - 273.15) * 1.8 + 32.0 };
            return Ok(format!("{}\\,{ut}", tex::numero(t, &self.formato)));
        }
        let mut am = self.amb();
        let k = am.ev(u)?;
        let r = div(v.clone(), k.clone());
        if r.con_unidades() {
            return Err(format!("No se puede convertir {} a {}", un::describe(&un::parte(v)), un::describe(&un::parte(&k))));
        }
        let ut = if ut.starts_with("\\frac{\\mathrm") || ut.starts_with("\\mathrm") || ut.starts_with('^') || ut.starts_with('\\') { ut } else { format!("\\left({ut}\\right)") };
        Ok(format!("{}\\,{ut}", tex::valor(&r, &[], &self.formato)))
    }
    /// Desarrollo de la fórmula: valores sustituidos, operaciones parciales y resultado.
    fn pasos(&self, e: &E, v: &E, us: &[String]) -> Vec<String> {
        if matches!(e, E::Sym(_) | E::Num(_) | E::Prog(_)) || !v.simbolos().is_empty() || e.tam() > 160 {
            return vec![];
        }
        // Los datos se enseñan en formato corriente aunque el resultado pida otro.
        let f = Formato { modo: tex::Modo::Normal, ..self.formato.clone() };
        let mut hay = false;
        let s = self.sustituye(e, &mut vec![], &mut hay);
        let mut r = vec![tex::tex(&literales(e), &f)];
        if hay && s.tam() <= 120 {
            r.push(tex::tex(&literales(&s), &f));
        }
        let mut e = e;
        let elegida;
        if let E::Cases(c) = e {
            let mut am = self.amb();
            let Some((a, _)) = c.iter().find(|(_, k)| am.verdad(k) == Ok(true)) else { return vec![] };
            elegida = a.clone();
            e = &elegida;
            r.push(tex::tex(&literales(e), &f));
            r.push(tex::tex(&literales(&self.sustituye(e, &mut vec![], &mut hay)), &f));
        }
        if let E::Fn(g, a) = e
            && g == "Int"
            && let [g, E::Sym(x), p, q] = a.as_slice()
        {
            let mut am = self.amb();
            if let Ok(i) = am.con(&[x], |s| s.ev(g))
                && let Some(i) = an::primitiva(&i, x)
                && i.tam() < 60
                && let (Ok(p), Ok(q)) = (am.ev(p), am.ev(q))
                && !i.con_unidades()
            {
                r.push(format!("\\left[{}\\right]_{{{}}}^{{{}}}", tex::tex(&po::simplifica(&i), &f), tex::tex(&p, &f), tex::tex(&q, &f)));
            }
        }
        // Se van resolviendo las operaciones de dentro hacia fuera.
        let mut x = self.sustituye(e, &mut vec![], &mut hay);
        for _ in 0..5 {
            if let E::Add(ts) = &x
                && ts.iter().all(|t| hoja_valor(t).is_some())
                && let Some(d) = self.misma_unidad(ts, v, us)
            {
                r.push(tex::tex(&d, &f));
                break;
            }
            let Some(y) = self.reduce(&x, us) else { break };
            if hoja_valor(&y).is_some() {
                break;
            }
            r.push(tex::tex(&literales(&y), &f));
            x = y;
        }
        let fin = self.escribe(v, us);
        // El primero es la fórmula tal cual, que ya se ve: sólo sirve para no repetirla.
        r.dedup();
        r.remove(0);
        r.retain(|x| *x != fin);
        if !r.is_empty() {
            r.push(fin);
        }
        r
    }
    /// Los sumandos de una suma, todos en la unidad del resultado.
    fn misma_unidad(&self, ts: &[E], v: &E, us: &[String]) -> Option<E> {
        let u = un::parte(v);
        if u.es_uno() {
            return None;
        }
        let el = un::elige(&u, real_si(v)?, us);
        let [(s, 1)] = el.as_slice() else { return None };
        let l = E::List(vec![E::Str(s.clone())]);
        let mut am = self.amb();
        let v = ts
            .iter()
            .map(|t| {
                let (neg, t) = if let E::Fn(g, a) = t && g == "neg" { (true, &a[0]) } else { (false, t) };
                let x = f1("val", vec![am.ev(t).ok()?, l.clone()]);
                Some(if neg { f1("neg", vec![x]) } else { x })
            })
            .collect::<Option<Vec<E>>>()?;
        Some(E::Add(v))
    }
    /// Resuelve las operaciones cuyos términos ya son números.
    fn reduce(&self, e: &E, us: &[String]) -> Option<E> {
        if hoja_valor(e).is_some() {
            return None;
        }
        let ligada = matches!(e, E::Fn(f, _) if matches!(f.as_str(), "Int" | "Sum" | "Prod" | "Lim" | "Diff" | "solve" | "root" | "minimize" | "maximize" | "dsolve" | "odesolve" | "find"));
        let h = e.hijos();
        if ligada || h.is_empty() || h.iter().all(|h| hoja_valor(h).is_some()) {
            let v = self.amb().ev(e).ok()?;
            if !v.simbolos().is_empty() || v.tam() > 60 {
                return None;
            }
            return Some(f1("val", vec![v, E::List(us.iter().map(|s| E::Str(s.clone())).collect())]));
        }
        let mut hubo = false;
        let r = e.mapa(&mut |h| match self.reduce(h, us) {
            Some(x) => {
                hubo = true;
                x
            }
            None => h.clone(),
        });
        hubo.then_some(r)
    }
    fn sustituye(&self, e: &E, lig: &mut Vec<String>, hay: &mut bool) -> E {
        match e {
            E::Sym(s) if !lig.contains(s) => match self.defs.get(s) {
                Some(Def::Val(v, u)) if v.simbolos().is_empty() && v.tam() < 60 => {
                    *hay = true;
                    f1("val", vec![v.clone(), E::List(u.iter().map(|s| E::Str(s.clone())).collect())])
                }
                _ => e.clone(),
            },
            E::Fn(f, a) => {
                let m = lig.len();
                if matches!(f.as_str(), "Int" | "Sum" | "Prod" | "Lim" | "Diff")
                    && let Some(E::Sym(x)) = a.get(1)
                {
                    lig.push(x.clone());
                }
                let r = E::Fn(f.clone(), a.iter().map(|x| self.sustituye(x, lig, hay)).collect());
                lig.truncate(m);
                r
            }
            E::Pow(a, b) => E::Pow(self.sustituye(a, lig, hay).into(), self.sustituye(b, lig, hay).into()),
            E::Mul(v) => E::Mul(v.iter().map(|x| self.sustituye(x, lig, hay)).collect()),
            E::Add(v) => E::Add(v.iter().map(|x| self.sustituye(x, lig, hay)).collect()),
            E::And(v) => E::And(v.iter().map(|x| self.sustituye(x, lig, hay)).collect()),
            E::Or(v) => E::Or(v.iter().map(|x| self.sustituye(x, lig, hay)).collect()),
            E::Not(a) => E::Not(self.sustituye(a, lig, hay).into()),
            E::Rel(o, a, b) => E::Rel(*o, self.sustituye(a, lig, hay).into(), self.sustituye(b, lig, hay).into()),
            E::Mat(r, c, v) => E::Mat(*r, *c, v.iter().map(|x| self.sustituye(x, lig, hay)).collect()),
            E::List(v) => E::List(v.iter().map(|x| self.sustituye(x, lig, hay)).collect()),
            E::Cases(v) => E::Cases(v.iter().map(|(a, c)| (self.sustituye(a, lig, hay), self.sustituye(c, lig, hay))).collect()),
            e => e.clone(),
        }
    }

    fn simbolico(&mut self, a: Vec<T>, o: Vec<T>, av: &mut Vec<String>) -> R<Salida> {
        let e = self.lee(a, &[], av)?;
        let mut r = Salida::de(Tipo::Simbolico);
        if o.is_empty() {
            let v = self.amb().ev(&e).and_then(comprueba)?;
            // Una factorización o un desarrollo pedidos expresamente se dejan como salen.
            let dejar = matches!(&e,E::Fn(f,_) if matches!(f.as_str(),"factor"|"expand"|"apart"|"collect"|"taylor"|"primes"|"solve"|"find"|"simplify"));
            let v = if dejar { v } else { simplifica_todo(&v) };
            let asc = matches!(&e,E::Fn(f,_) if f=="taylor");
            r.tex = tex::tex(&v, &Formato { asc, ..self.formato.clone() });
            r.valor = Some(v);
            return Ok(r);
        }
        // Orden detrás de la flecha: «factor», «resolver, x», «taylor, x, 0, 4».
        let T::Id(s, _) = &o[0] else { return Err("Tras la flecha va una orden: simplificar, expandir, factorizar, resolver…".into()) };
        let f = lector::alias(s).ok_or_else(|| format!("No conozco la orden «{s}»"))?;
        let resto: Vec<T> = o[1..].to_vec();
        let resto: Vec<T> = match resto.first() {
            Some(T::Abre(_)) => resto[1..resto.len().saturating_sub(1).max(1)].to_vec(),
            Some(T::Op("," | ";")) => resto[1..].to_vec(),
            _ => resto,
        };
        let mut args = vec![e];
        if !resto.is_empty() {
            match self.lee(resto, &[], av)? {
                E::List(v) => args.extend(v),
                e => args.push(e),
            }
        }
        if f == "float" {
            let v = self.amb().ev(&args[0]).and_then(comprueba)?;
            r.tex = tex::valor(&v, &[], &self.formato);
            r.valor = Some(v);
            return Ok(r);
        }
        let v = self.amb().ev(&E::Fn(f.into(), args)).and_then(comprueba)?;
        r.tex = tex::tex(&v, &Formato { asc: f == "taylor", ..self.formato.clone() });
        r.valor = Some(v);
        Ok(r)
    }

    fn incognitas(&self, e: &E) -> Vec<String> {
        let mut v = vec![];
        crudos(e, &mut v, &mut vec![]);
        v.retain(|s| !self.defs.contains_key(s) && un::constante(s).is_none());
        v
    }
    /// Fórmula sin signo igual al final: comparación, ecuación o expresión.
    fn suelta(&mut self, e: E) -> R<Salida> {
        let es_rel = matches!(e, E::Rel(..) | E::And(_) | E::Or(_) | E::Not(_));
        if !es_rel {
            return self.numerico(&e, None);
        }
        let xs = self.incognitas(&e);
        if xs.is_empty() {
            let v = match self.amb().ev(&e) {
                Ok(v) => v,
                Err(m) => {
                    // x ya vale 12 m y se escribe x²−5x+6=0: ahí x es una incógnita, no aquella longitud.
                    let mut s = vec![];
                    crudos(&e, &mut s, &mut vec![]);
                    s.retain(|s| self.defs.contains_key(s));
                    s.dedup();
                    if let ([x], E::Rel(Op::Ig, ..)) = (s.as_slice(), &e)
                        && let Some(d) = self.defs.remove(x)
                    {
                        let r = self.suelta(e);
                        self.defs.insert(x.clone(), d);
                        return match r {
                            Ok(r) if r.tipo == Tipo::Solucion => Ok(r),
                            _ => Err(m),
                        };
                    }
                    return Err(m);
                }
            };
            let mut r = Salida::de(Tipo::Resultado);
            r.pasos = {
                let mut h = false;
                let s = self.sustituye(&e, &mut vec![], &mut h);
                if h { vec![tex::tex(&literales(&s), &self.formato)] } else { vec![] }
            };
            r.tex = format!("\\;{}", tex::tex(&v, &self.formato));
            r.valor = Some(v);
            return Ok(r);
        }
        self.pend.push(e.clone());
        let mut r = Salida::de(Tipo::Ecuacion);
        if let [x] = xs.as_slice() {
            // Una sola incógnita: se resuelve en el acto.
            let mut am = self.amb();
            am.loc.push((x.clone(), sym(x)));
            match am.resuelve(&e, x, None) {
                Ok(v) => {
                    r.tipo = Tipo::Solucion;
                    r.pasos = self.pasos_ecuacion(&e, x);
                    let us = self.unidades_de(&e);
                    if matches!(v, E::Rel(..)) && v.con_unidades() {
                        r.aviso = Some(format!("«{x}» no tiene valor"));
                    } else {
                        r.tex = format!("\\;\\Rightarrow \\;{}", self.solucion(&v, x, &us));
                    }
                    r.valor = Some(v);
                }
                Err(m) => r.aviso = Some(m),
            }
        }
        Ok(r)
    }
    /// Ecuaciones de primer y segundo grado: forma reducida, discriminante y fórmula.
    fn pasos_ecuacion(&self, e: &E, x: &str) -> Vec<String> {
        let E::Rel(Op::Ig, a, b) = e else { return vec![] };
        let mut am = self.amb();
        am.loc.push((x.into(), sym(x)));
        let (Ok(a), Ok(b)) = (am.ev(a), am.ev(b)) else { return vec![] };
        let p = po::expande(&sub(a, b));
        if p.con_unidades() || p.simbolos().len() != 1 {
            return vec![];
        }
        let Some(c) = po::coefs(&p, x) else { return vec![] };
        let f = Formato { modo: tex::Modo::Normal, ..self.formato.clone() };
        let t = |e: &E| tex::tex(e, &f);
        let nx = tex::nombre(x);
        match c.as_slice() {
            [c, b] => vec![format!("{}=0", t(&p)), format!("{nx}=\\frac{{{}}}{{{}}}", t(&neg(c.clone())), t(b))],
            [c, b, a] => {
                let d = po::simplifica(&sub(pow(b.clone(), n(2)), mul(vec![n(4), a.clone(), c.clone()])));
                let par = |e: &E| if e.negativo() { format!("\\left({}\\right)", t(e)) } else { t(e) };
                vec![
                    format!("{}=0", t(&p)),
                    format!("\\Delta =b^{{2}}-4ac={}^{{2}}-4\\cdot {}\\cdot {}={}", par(b), par(a), par(c), t(&d)),
                    format!("{nx}=\\frac{{-b\\pm \\sqrt{{\\Delta }}}}{{2a}}=\\frac{{{}\\pm \\sqrt{{{}}}}}{{{}}}", t(&neg(b.clone())), t(&d), t(&mul(vec![n(2), a.clone()]))),
                ]
            }
            _ => vec![],
        }
    }
    fn solucion(&self, v: &E, x: &str, us: &[String]) -> String {
        let nx = tex::nombre(x);
        let uno = |e: &E| {
            let ex = tex::tex(e, &self.formato);
            // Exacto y, si no es un entero, también su valor decimal.
            if e.simbolos().is_empty() && !e.con_unidades() && !matches!(e, E::Flt(_)) && e.entero().is_none() {
                let d = tex::valor(e, us, &self.formato);
                if d != ex {
                    return format!("{ex}\\approx {d}");
                }
            }
            if e.con_unidades() { tex::valor(e, us, &self.formato) } else { ex }
        };
        match v {
            E::List(v) if v.is_empty() => "\\text{sin solución}".into(),
            E::List(v) => v.iter().enumerate().map(|(i, e)| format!("{}={}", if v.len() > 1 { format!("{nx}_{{{}}}", i + 1) } else { nx.clone() }, uno(e))).collect::<Vec<_>>().join(",\\;"),
            E::Bool(true) => "\\text{siempre se cumple}".into(),
            E::Bool(false) => "\\text{sin solución}".into(),
            v @ (E::Rel(..) | E::And(_) | E::Or(_)) => tex::tex(v, &self.formato),
            v => format!("{nx}={}", uno(v)),
        }
    }

    /// Función real de una variable para representarla. `None` donde no está definida.
    pub fn curva(&self, s: &str, x: &str) -> R<Curva> {
        let t = lector::trocea(s)?;
        let t = match en_nivel(&t, &|t| matches!(t, T::Op("="))).first() {
            Some(i) if *i + 1 < t.len() => t[i + 1..].to_vec(),
            Some(i) => t[..*i].to_vec(),
            None => t,
        };
        let e = self.lee(t, &[x.to_string()], &mut vec![])?;
        let mut am = self.amb();
        // Un nombre de función suelto se dibuja aplicado a la variable.
        let e = if let E::Sym(s) = &e && self.que(s) == Que::Funcion { f1("llama", vec![E::Str(s.clone()), sym(x)]) } else { e };
        am.loc.push((x.into(), sym(x)));
        match am.ev(&e) {
            Ok(v) if v.simbolos().iter().all(|s| s == x) => Ok(Curva { x: x.into(), hoja: None, e: nu::flotante(&v) }),
            Ok(v) => Err(format!("«{}» no tiene valor", v.simbolos().into_iter().find(|s| s != x).unwrap_or_default())),
            // Programas con decisiones: punto a punto.
            Err(_) => {
                let mut am = self.amb();
                am.loc.push((x.into(), E::Flt(1.234_567)));
                am.ev(&e)?;
                Ok(Curva { x: x.into(), hoja: Some(Box::new(self.clone())), e })
            }
        }
    }
    /// Superficie z = f(x, y) lista para evaluar.
    pub fn superficie(&self, s: &str, x: &str, y: &str) -> R<impl Fn(f64, f64) -> f64 + use<>> {
        let t = lector::trocea(s)?;
        let t = match en_nivel(&t, &|t| matches!(t, T::Op("="))).first() {
            Some(i) if *i + 1 < t.len() => t[i + 1..].to_vec(),
            _ => t,
        };
        let e = self.lee(t, &[x.to_string(), y.to_string()], &mut vec![])?;
        let mut am = self.amb();
        am.loc.push((x.into(), sym(x)));
        am.loc.push((y.into(), sym(y)));
        let v = am.ev(&e)?;
        if let Some(s) = v.simbolos().iter().find(|s| *s != x && *s != y) {
            return Err(format!("«{s}» no tiene valor"));
        }
        let v = nu::flotante(&v);
        let (x, y) = (x.to_string(), y.to_string());
        Ok(move |a: f64, b: f64| nu::cev(&v, &|s| if s == x { Some(nu::C::r(a)) } else if s == y { Some(nu::C::r(b)) } else { None }).filter(|z| z.im.abs() < 1e-9 * (1.0 + z.re.abs())).map_or(f64::NAN, |z| z.re))
    }
    /// Función de varias variables lista para evaluar.
    pub fn campo(&self, s: &str, xs: &[&str]) -> R<impl Fn(&[f64]) -> f64 + use<>> {
        let xs: Vec<String> = xs.iter().map(|x| (*x).to_string()).collect();
        let e = self.lee(lector::trocea(s)?, &xs, &mut vec![])?;
        let mut am = self.amb();
        xs.iter().for_each(|x| am.loc.push((x.clone(), sym(x))));
        let v = am.ev(&e)?;
        if let Some(s) = v.simbolos().iter().find(|s| !xs.contains(s)) {
            return Err(format!("«{s}» no tiene valor"));
        }
        let v = nu::flotante(&v);
        Ok(move |q: &[f64]| nu::cev(&v, &|s| xs.iter().position(|x| x == s).and_then(|i| q.get(i)).map(|x| nu::C::r(*x))).filter(|z| z.im.abs() < 1e-9 * (1.0 + z.re.abs())).map_or(f64::NAN, |z| z.re))
    }
    /// Lista de números de una expresión: datos de una serie.
    pub fn datos(&self, s: &str) -> R<Vec<f64>> {
        let e = self.lee(lector::trocea(s)?, &[], &mut vec![])?;
        let v = self.amb().ev(&e)?;
        fu::plano(&[v]).iter().map(|e| real_si(e).ok_or_else(|| "La serie tiene valores que no son números".to_string())).collect()
    }
}
impl Hoja {
    /// Bloque con sangría al estilo de Python: sus variables quedan definidas en la hoja.
    fn bloque_py(&mut self, s: &str) -> R<Salida> {
        let c = |s: &str| self.que(s);
        let b = crate::python::lee(s, &c)?;
        for (nom, ps, cuerpo) in b.funciones {
            self.defs.insert(nom, Def::Func(ps, E::Prog(cuerpo)));
        }
        let mut r = Salida::de(Tipo::Funcion);
        if b.ordenes.is_empty() {
            r.nombre = b.nombre;
            return Ok(r);
        }
        let mut us = vec![];
        crate::python::expresiones(&b.ordenes, &mut |e| {
            for u in self.unidades_de(e) {
                if !us.contains(&u) {
                    us.push(u);
                }
            }
        });
        let (fin, loc, tr) = {
            let mut am = self.amb();
            am.traza = Some(Traza::default());
            let f = am.bloque(&b.ordenes)?;
            (f, am.loc, am.traza.unwrap_or_default())
        };
        let mut v = vec![];
        for (s, e) in loc {
            let e = comprueba(e)?;
            if b.asignadas.contains(&s) {
                v.push(format!("{}={}", tex::nombre(&s), self.escribe(&e, &us)));
                r.nombre = Some(s.clone());
                r.valor = Some(e.clone());
            }
            if !b.contadores.contains(&s) || b.asignadas.contains(&s) {
                self.defs.insert(s, Def::Val(e, us.clone()));
            }
        }
        match fin {
            Flujo::Devuelve(e) => {
                let e = comprueba(e)?;
                r.tex = format!("={}", self.escribe(&e, &us));
                r.valor = Some(e);
            }
            Flujo::Sigue(e) if v.is_empty() && !matches!(e, E::Undef) => {
                r.tex = format!("={}", self.escribe(&e, &us));
                r.valor = Some(e);
            }
            _ => r.tex = v.join(",\\;"),
        }
        r.tipo = Tipo::Resultado;
        let f = Formato { modo: tex::Modo::Normal, ..self.formato.clone() };
        // Decisiones y tabla de vueltas.
        for (c, si) in tr.ramas.iter().take(8) {
            let mut h = false;
            let s = tex::tex(&literales(&self.sustituye(c, &mut vec![], &mut h)), &f);
            r.pasos.push(format!("{}\\;\\Rightarrow \\;\\text{{{}}}", if h { s } else { tex::tex(c, &f) }, if *si { "True" } else { "False" }));
        }
        if let Some(p) = tr.vueltas.iter().max_by_key(|v| v.len()) {
            let ns: Vec<String> = p.iter().map(|x| x.0.clone()).collect();
            let mut fil = vec![ns.iter().map(|s| tex::nombre(s)).collect::<Vec<_>>().join("&")];
            for v in &tr.vueltas {
                fil.push(ns.iter().map(|s| v.iter().find(|x| x.0 == *s).map_or(String::new(), |x| tex::valor(&x.1, &us, &f))).collect::<Vec<_>>().join("&"));
            }
            if tr.total > tr.vueltas.len() {
                fil.push(vec!["\\ldots "; ns.len()].join("&"));
            }
            r.pasos.push(format!("\\begin{{matrix}}{}\\end{{matrix}}", fil.join("\\\\")));
        }
        Ok(r)
    }
}
/// Función lista para dibujar.
pub struct Curva {
    x: String,
    hoja: Option<Box<Hoja>>,
    e: E,
}
impl Curva {
    pub fn en(&self, t: f64) -> f64 {
        match &self.hoja {
            None => nu::cev(&self.e, &|s| (s == self.x).then_some(nu::C::r(t))).filter(|z| z.im.abs() <= 1e-10 * (1.0 + z.re.abs())).map_or(f64::NAN, |z| z.re),
            Some(h) => {
                let mut am = h.amb();
                am.loc.push((self.x.clone(), E::Flt(t)));
                am.ev(&self.e).ok().and_then(|e| real_si(&e)).unwrap_or(f64::NAN)
            }
        }
    }
}

/// Término que ya no hay que operar: número, constante o cantidad con unidades.
fn hoja_valor(e: &E) -> Option<()> {
    match e {
        E::Num(_) | E::Flt(_) | E::Pi | E::Eul | E::I | E::Inf | E::Sym(_) | E::Str(_) | E::Bool(_) => Some(()),
        E::Fn(f, _) if f == "val" || f == "ud" || f == "lit" => Some(()),
        E::Fn(f, a) if f == "neg" || f == "par" => hoja_valor(&a[0]),
        e if literal(e) => Some(()),
        _ => None,
    }
}
fn nombre_de(t: &[T]) -> R<String> {
    let c = |_: &str| Que::Nada;
    let mut p = P::new(vec![], &c);
    let (s, ix) = lector::objetivo(t, &mut p)?;
    if ix.is_empty() { Ok(s) } else { Err("Se esperaba un nombre".into()) }
}
/// Nombres libres de una fórmula sin evaluar.
fn crudos(e: &E, v: &mut Vec<String>, lig: &mut Vec<String>) {
    match e {
        E::Sym(s) => {
            if !lig.contains(s) && !v.contains(s) {
                v.push(s.clone())
            }
        }
        E::Fn(f, a) if matches!(f.as_str(), "Int" | "Sum" | "Prod" | "Lim") => {
            if let Some(E::Sym(x)) = a.get(1) {
                lig.push(x.clone());
                for e in a {
                    crudos(e, v, lig);
                }
                lig.pop();
            }
        }
        e => {
            for h in e.hijos() {
                crudos(h, v, lig);
            }
        }
    }
}
fn literal(e: &E) -> bool {
    match e {
        E::Num(_) | E::Str(_) | E::Bool(_) => true,
        E::Fn(f, a) => matches!(f.as_str(), "ud") || matches!(f.as_str(), "neg" | "par") && literal(&a[0]) || f == "div" && lector::solo_unidades(e),
        E::Mul(v) => v.iter().filter(|x| !lector::solo_unidades(x)).count() <= 1 && v.iter().all(|x| literal(x) || lector::solo_unidades(x)),
        E::Mat(_, _, v) | E::List(v) => v.iter().all(literal),
        _ => false,
    }
}
/// Los números escritos se vuelven a mostrar como se escribieron.
fn literales(e: &E) -> E {
    match e {
        E::Num(q) if !q.is_integer() => f1("lit", vec![e.clone()]),
        E::Pow(a, b) => E::Pow(literales(a).into(), literales(b).into()),
        E::Mul(v) => E::Mul(v.iter().map(literales).collect()),
        E::Add(v) => E::Add(v.iter().map(literales).collect()),
        E::Fn(f, _) if f == "val" => e.clone(),
        E::Fn(f, a) => E::Fn(f.clone(), a.iter().map(literales).collect()),
        E::Rel(o, a, b) => E::Rel(*o, literales(a).into(), literales(b).into()),
        E::And(v) => E::And(v.iter().map(literales).collect()),
        E::Or(v) => E::Or(v.iter().map(literales).collect()),
        E::Not(a) => E::Not(literales(a).into()),
        E::Mat(r, c, v) => E::Mat(*r, *c, v.iter().map(literales).collect()),
        E::List(v) => E::List(v.iter().map(literales).collect()),
        E::Cases(v) => E::Cases(v.iter().map(|(a, c)| (literales(a), literales(c))).collect()),
        e => e.clone(),
    }
}
fn simplifica_todo(e: &E) -> E {
    match e {
        E::Mat(r, c, v) => E::Mat(*r, *c, v.iter().map(simplifica_todo).collect()),
        E::List(v) => E::List(v.iter().map(simplifica_todo).collect()),
        E::Cases(v) => E::Cases(v.iter().map(|(a, c)| (simplifica_todo(a), c.clone())).collect()),
        E::Rel(o, a, b) => E::Rel(*o, simplifica_todo(a).into(), simplifica_todo(b).into()),
        E::Num(_) | E::Flt(_) | E::Str(_) | E::Bool(_) | E::And(_) | E::Or(_) | E::Not(_) => e.clone(),
        e => po::simplifica(e),
    }
}
fn comprueba(e: E) -> R<E> {
    if e.alguno(&|x| matches!(x, E::Undef)) {
        return Err("Resultado no definido: hay una división entre cero o una operación sin sentido".into());
    }
    Ok(e)
}
fn pon_elemento(m: Option<E>, i: &[E], v: E) -> R<E> {
    let ent = |e: &E| -> R<usize> { e.entero().filter(|k| (1..=100_000).contains(k)).map(|k| k as usize).ok_or_else(|| "Los índices son enteros y empiezan en 1".into()) };
    let (r, c) = match i {
        [a] => (ent(a)?, 1),
        [a, b] => (ent(a)?, ent(b)?),
        _ => return Err("Hacen falta uno o dos índices".into()),
    };
    let (f, g, w) = match m {
        Some(E::Mat(1, g, w)) if i.len() == 1 && g > 1 => {
            // Vector fila con un solo índice.
            let mut w = w;
            let k = g.max(r);
            w.resize(k, n(0));
            w[r - 1] = v;
            return Ok(E::Mat(1, k, w));
        }
        Some(E::Mat(f, g, w)) => (f, g, w),
        Some(E::List(mut w)) if i.len() == 1 => {
            if w.len() < r {
                w.resize(r, n(0));
            }
            w[r - 1] = v;
            return Ok(E::List(w));
        }
        _ => (0, 1, vec![]),
    };
    if r <= f && c <= g {
        let mut w = w;
        w[(r - 1) * g + c - 1] = v;
        return Ok(E::Mat(f, g, w));
    }
    let (nf, ng) = (f.max(r), g.max(c));
    if nf * ng > 1_000_000 {
        return Err("Matriz demasiado grande".into());
    }
    let mut out = vec![n(0); nf * ng];
    for (k, x) in w.into_iter().enumerate() {
        out[k / g * ng + k % g] = x;
    }
    out[(r - 1) * ng + c - 1] = v;
    Ok(E::Mat(nf, ng, out))
}
/// Los racionales enormes de un bucle pasan a decimal.
fn aligera(e: E) -> E {
    match &e {
        E::Num(q) if !q.is_integer() && q.denom().bits() > 256 => E::Flt(qf(q)),
        E::Num(q) if q.numer().bits() > 4096 => E::Flt(qf(q)),
        _ => e,
    }
}

impl Amb<'_> {
    fn gasta(&mut self) -> R<()> {
        self.pasos += 1;
        if self.pasos.is_multiple_of(256) && Instant::now() > self.fin {
            return Err("El cálculo tarda demasiado: revisa los límites o la condición de salida".into());
        }
        Ok(())
    }
    fn busca(&self, s: &str) -> Option<&E> {
        self.loc[self.base..].iter().rev().find(|(k, _)| k == s).map(|(_, v)| v)
    }
    /// Evalúa con unas variables ligadas a sí mismas.
    fn con<X>(&mut self, xs: &[&str], f: impl FnOnce(&mut Self) -> R<X>) -> R<X> {
        let m = self.loc.len();
        self.loc.extend(xs.iter().map(|x| ((*x).to_string(), sym(x))));
        let r = f(self);
        self.loc.truncate(m);
        r
    }
    fn verdad(&mut self, e: &E) -> R<bool> {
        match self.ev(e)? {
            E::Bool(b) => Ok(b),
            v => nu::verdad(&v, &|_| None).ok_or_else(|| {
                v.simbolos().first().map_or_else(|| "No se puede saber si la condición se cumple".into(), |s| format!("No se puede saber si la condición se cumple: «{s}» no tiene valor"))
            }),
        }
    }
    fn llama(&mut self, nom: &str, a: Vec<E>) -> R<E> {
        let Some(Def::Func(ps, cuerpo)) = self.h.defs.get(nom) else { return Err(format!("La función «{nom}» no está definida")) };
        if ps.len() != a.len() {
            return Err(format!("{nom} necesita {} argumento{}", ps.len(), if ps.len() == 1 { "" } else { "s" }));
        }
        self.prof += 1;
        if self.prof > 2000 {
            return Err(format!("«{nom}» se llama a sí misma sin fin: falta el caso final"));
        }
        let (m, b) = (self.loc.len(), self.base);
        self.base = m;
        self.loc.extend(ps.iter().cloned().zip(a));
        let r = self.ev(cuerpo);
        self.loc.truncate(m);
        self.base = b;
        self.prof -= 1;
        r
    }
    fn args(&mut self, a: &[E]) -> R<Vec<E>> {
        a.iter().map(|e| self.ev(e)).collect()
    }
    fn angulo(&self, f: &str, e: E) -> E {
        if self.h.grados && matches!(f, "sin" | "cos" | "tan" | "sec" | "csc" | "cot") && !matches!(e, E::Mat(..)) && !e.alguno(&|x| *x == E::Pi) { mul(vec![e, q(1, 180), E::Pi]) } else { e }
    }

    fn ev(&mut self, e: &E) -> R<E> {
        self.gasta()?;
        let r = self.ev0(e)?;
        if r.con_unidades() {
            un::revisa(&r)?;
        }
        Ok(r)
    }
    fn ev0(&mut self, e: &E) -> R<E> {
        Ok(match e {
            E::Sym(s) => {
                if let Some(v) = self.busca(s) {
                    return Ok(v.clone());
                }
                match self.h.defs.get(s) {
                    Some(Def::Val(v, _)) => {
                        // Valor simbólico: sus incógnitas pueden estar ligadas ahora o tener ya valor.
                        let mut v = v.clone();
                        for x in v.simbolos() {
                            if let Some(w) = self.busca(&x) {
                                let w = w.clone();
                                v = v.cambia(&x, &w);
                            } else if x != *s && let Some(Def::Val(w, _)) = self.h.defs.get(&x) && !w.tiene(&x) && !w.tiene(s) {
                                v = v.cambia(&x, w);
                            }
                        }
                        v
                    }
                    Some(Def::Func(..)) => e.clone(),
                    None => un::constante(s).unwrap_or_else(|| e.clone()),
                }
            }
            E::Add(v) => {
                let v = self.args(v)?;
                let r = add(v.clone());
                if r == E::Undef && v.iter().any(|x| matches!(x, E::Mat(..))) && !v.contains(&E::Undef) {
                    return Err("No se pueden sumar matrices de tamaños distintos".into());
                }
                if v.iter().any(E::con_unidades) && v.iter().all(|x| x.simbolos().is_empty() && !matches!(x, E::Mat(..) | E::List(_))) {
                    // Se comprueba antes de que un cero se cancele.
                    let u: Vec<E> = v.into_iter().filter(|x| !x.es_cero()).collect();
                    un::revisa(&E::Add(u))?;
                }
                r
            }
            E::Mul(v) => {
                // 25 °C es una temperatura absoluta.
                if let [a, E::Fn(f, u)] = v.as_slice()
                    && f == "ud"
                    && let E::Str(s) = &u[0]
                    && (s == "°C" || s == "°F")
                {
                    let a = self.ev(a)?;
                    let k = if s == "°C" { add(vec![a, q(27315, 100)]) } else { add(vec![mul(vec![sub(a, n(32)), q(5, 9)]), q(27315, 100)]) };
                    return Ok(mul(vec![k, E::Base(4)]));
                }
                let v = self.args(v)?;
                let r = mul(v.clone());
                if r == E::Undef && !v.contains(&E::Undef) && v.iter().any(|x| matches!(x, E::Mat(..))) {
                    let d: Vec<String> = v.iter().filter_map(|x| if let E::Mat(r, c, _) = x { Some(format!("{r}×{c}")) } else { None }).collect();
                    return Err(format!("Dimensiones incompatibles para multiplicar: {}", d.join(" por ")));
                }
                r
            }
            E::Pow(b, k) => {
                let (b, k) = (self.ev(b)?, self.ev(k)?);
                if b.es_cero() && k.negativo() && !matches!(b, E::Mat(..)) {
                    return Err("División entre cero".into());
                }
                if let E::Mat(r, c, _) = &b {
                    if r != c {
                        // v² de un vector es su producto escalar.
                        if k.entero() == Some(2) && *c == 1 {
                            return Ok(mul(vec![b.clone(), b]));
                        }
                        return Err("Sólo se pueden elevar matrices cuadradas".into());
                    }
                    if k == n(-1) {
                        return mz::inversa(&b);
                    }
                }
                pow(b, k)
            }
            E::Rel(o, a, b) => {
                let (a, b) = (self.ev(a)?, self.ev(b)?);
                un::revisa(&E::Rel(*o, a.clone().into(), b.clone().into()))?;
                rel(*o, a, b)
            }
            E::And(v) => {
                let mut r = vec![];
                for x in v {
                    let x = self.ev(x)?;
                    if x == E::Bool(false) {
                        return Ok(x);
                    }
                    r.push(x);
                }
                y(r)
            }
            E::Or(v) => {
                let mut r = vec![];
                for x in v {
                    let x = self.ev(x)?;
                    if x == E::Bool(true) {
                        return Ok(x);
                    }
                    r.push(x);
                }
                o(r)
            }
            E::Not(a) => no(self.ev(a)?),
            E::Cases(v) => {
                let mut r = vec![];
                for (a, c) in v {
                    let c = self.ev(c)?;
                    if c == E::Bool(false) {
                        continue;
                    }
                    let a = self.ev(a)?;
                    if c == E::Bool(true) && r.is_empty() {
                        return Ok(a);
                    }
                    let fin = c == E::Bool(true);
                    r.push((a, c));
                    if fin {
                        break;
                    }
                }
                if r.is_empty() {
                    return Err("No se cumple ninguna de las condiciones".into());
                }
                casos(r)
            }
            E::Mat(r, c, v) => {
                let v = self.args(v)?;
                bloques(*r, *c, v)?
            }
            E::List(v) => {
                // {1, 3..9}: serie con paso.
                if let [a, E::Fn(f, g)] = v.as_slice()
                    && f == "range"
                {
                    let (a, b, c) = (self.ev(a)?, self.ev(&g[0])?, self.ev(&g[1])?);
                    return fu::rango(&a, &c, &sub(b, a.clone()));
                }
                E::List(self.args(v)?)
            }
            E::Prog(v) => {
                let m = self.loc.len();
                let r = self.bloque(v);
                self.loc.truncate(m);
                match r? {
                    Flujo::Sigue(e) | Flujo::Devuelve(e) => e,
                    _ => E::Undef,
                }
            }
            E::Fn(f, a) => return self.funcion(f, a),
            e => e.clone(),
        })
    }
    fn asigna(&mut self, s: &str, v: E) {
        let v = aligera(v);
        if let Some(x) = self.loc[self.base..].iter_mut().rev().find(|(k, _)| k == s) {
            x.1 = v;
        } else {
            self.loc.push((s.into(), v));
        }
    }
    fn bloque(&mut self, v: &[Orden]) -> R<Flujo> {
        let mut ult = E::Undef;
        for x in v {
            self.gasta()?;
            match x {
                Orden::Asigna(d, e) => {
                    let e = self.ev(e)?;
                    match d {
                        E::Sym(s) => self.asigna(s, e.clone()),
                        E::Fn(_, a) => {
                            let E::Sym(s) = &a[0] else { return Err("Asignación no válida".into()) };
                            let ix = self.args(&a[1..])?;
                            // Se saca de la tabla para no copiar el vector en cada vuelta.
                            let k = self.loc[self.base..].iter().rposition(|(k, _)| k == s).map(|k| k + self.base);
                            let m = match k {
                                Some(k) => Some(std::mem::replace(&mut self.loc[k].1, E::Undef)),
                                None => self.h.valor(s).cloned(),
                            };
                            let m = pon_elemento(m.filter(|m| matches!(m, E::Mat(..) | E::List(_))), &ix, aligera(e.clone()))?;
                            self.asigna_directo(s, m);
                        }
                        _ => return Err("Asignación no válida".into()),
                    }
                    ult = e;
                }
                Orden::Expr(e) => ult = self.ev(e)?,
                Orden::Devuelve(e) => return Ok(Flujo::Devuelve(self.ev(e)?)),
                Orden::Corta => return Ok(Flujo::Corta),
                Orden::Sigue => return Ok(Flujo::Continua),
                Orden::Si(ramas, otro) => {
                    let mut hecho = false;
                    for (c, b) in ramas {
                        let si = self.verdad(c)?;
                        if let Some(t) = &mut self.traza
                            && t.dentro == 0
                        {
                            t.ramas.push((c.clone(), si));
                        }
                        if si {
                            match self.bloque(b)? {
                                Flujo::Sigue(e) => ult = e,
                                f => return Ok(f),
                            }
                            hecho = true;
                            break;
                        }
                    }
                    if !hecho && !otro.is_empty() {
                        match self.bloque(otro)? {
                            Flujo::Sigue(e) => ult = e,
                            f => return Ok(f),
                        }
                    }
                }
                Orden::Mientras(c, b) => {
                    while self.verdad(c)? {
                        self.gasta()?;
                        match self.vuelta(b)? {
                            Flujo::Sigue(e) => ult = e,
                            Flujo::Corta => break,
                            Flujo::Continua => {}
                            f => return Ok(f),
                        }
                    }
                }
                Orden::Para(s, a, z, p, b) => {
                    let (a, z, p) = (self.ev(a)?, self.ev(z)?, self.ev(p)?);
                    let (x, y, mut w) = (real_si(&a), real_si(&z), real_si(&p));
                    let mut p = p;
                    if let (Some(x), Some(y)) = (x, y)
                        && x > y
                        && w == Some(1.0)
                    {
                        // 5..1 cuenta hacia atrás.
                        p = n(-1);
                        w = Some(-1.0);
                    }
                    let (Some(_), Some(y), Some(w)) = (x, y, w) else { return Err("Los límites del bucle deben ser números".into()) };
                    if w == 0.0 {
                        return Err("El paso del bucle no puede ser cero".into());
                    }
                    let mut i = a;
                    while real_si(&i).is_some_and(|v| if w > 0.0 { v <= y + 1e-9 * w } else { v >= y + 1e-9 * w }) {
                        self.gasta()?;
                        self.asigna(s, i.clone());
                        match self.vuelta(b)? {
                            Flujo::Sigue(e) => ult = e,
                            Flujo::Corta => break,
                            Flujo::Continua => {}
                            f => return Ok(f),
                        }
                        i = add(vec![i, p.clone()]);
                    }
                }
                Orden::Recorre(s, l, b) => {
                    let l = self.ev(l)?;
                    for x in fu::plano(&[l]) {
                        self.gasta()?;
                        self.asigna(s, x);
                        match self.vuelta(b)? {
                            Flujo::Sigue(e) => ult = e,
                            Flujo::Corta => break,
                            Flujo::Continua => {}
                            f => return Ok(f),
                        }
                    }
                }
            }
        }
        Ok(Flujo::Sigue(ult))
    }
    fn vuelta(&mut self, b: &[Orden]) -> R<Flujo> {
        if let Some(t) = &mut self.traza {
            t.dentro += 1;
        }
        let r = self.bloque(b);
        let base = self.base;
        if let Some(t) = &mut self.traza {
            t.dentro -= 1;
            if t.dentro == 0 {
                t.total += 1;
                if t.vueltas.len() < 12 {
                    t.vueltas.push(self.loc[base..].iter().filter(|(_, v)| v.tam() < 12).cloned().collect());
                }
            }
        }
        r
    }
    fn asigna_directo(&mut self, s: &str, v: E) {
        if let Some(x) = self.loc[self.base..].iter_mut().rev().find(|(k, _)| k == s) {
            x.1 = v;
        } else {
            self.loc.push((s.into(), v));
        }
    }
    /// Variable de una orden: resolver(…, x).
    fn var(&self, e: Option<&E>) -> R<String> {
        match e {
            Some(E::Sym(s)) => Ok(s.clone()),
            Some(_) => Err("Se esperaba el nombre de una variable".into()),
            None => Err("Falta indicar la variable".into()),
        }
    }
    fn var_o_unica(&mut self, e: &E, x: Option<&E>) -> R<String> {
        if x.is_some() {
            return self.var(x);
        }
        let v = self.h.incognitas(e);
        match v.as_slice() {
            [x] => Ok(x.clone()),
            [] => Err("Indica respecto a qué variable".into()),
            v => Err(format!("Indica respecto a qué variable: {}", v.join(", "))),
        }
    }

    fn funcion(&mut self, f: &str, a: &[E]) -> R<E> {
        match (f, a) {
            ("par" | "lit", [x]) => return self.ev(x),
            ("val", [x, ..]) => return Ok(x.clone()),
            ("neg", [x]) => return Ok(neg(self.ev(x)?)),
            ("div", [x, y]) => {
                let (x, y) = (self.ev(x)?, self.ev(y)?);
                if y.es_cero() {
                    return Err("División entre cero".into());
                }
                if let E::Mat(r, c, _) = &y
                    && r == c
                {
                    return Ok(mul(vec![x, mz::inversa(&y)?]));
                }
                if matches!(y, E::Mat(..)) {
                    return Err("No se puede dividir entre un vector".into());
                }
                return Ok(div(x, y));
            }
            ("ud", [E::Str(s)]) => return un::unidad(s).ok_or_else(|| format!("Unidad desconocida: {s}")),
            ("aspa", [x, y]) => {
                let (x, y) = (self.ev(x)?, self.ev(y)?);
                if let (E::Mat(r, c, _), E::Mat(s, d, _)) = (&x, &y)
                    && r * c == 3
                    && s * d == 3
                    && (*c == 1) == (*d == 1)
                {
                    return fu::aplica("cross", &[x, y]).unwrap_or(Ok(E::Undef));
                }
                return self.ev0(&E::Mul(vec![x, y]));
            }
            ("barras", [x]) => {
                return Ok(match self.ev(x)? {
                    m @ E::Mat(r, c, _) if r == c && r > 1 => mz::det(&m)?,
                    m @ (E::Mat(..) | E::List(_)) => return fu::aplica("norm", &[m]).unwrap_or(Ok(E::Undef)),
                    x => func("abs", vec![x]),
                });
            }
            ("idx", [v, ix @ ..]) => {
                let m = self.ev(v)?;
                // v_{12} son la fila 1 y la columna 2 en una matriz, y el elemento 12 en un vector.
                let ix: Vec<E> = match ix {
                    [E::Fn(g, d)] if g == "doble" => {
                        if matches!(&m, E::Mat(_, c, _) if *c > 1) { d[1..].to_vec() } else { vec![d[0].clone()] }
                    }
                    ix => self.args(ix)?,
                };
                return elemento(&m, &ix);
            }
            ("llama", [E::Str(s), r @ ..]) => {
                let v = self.args(r)?;
                return self.llama(s, v);
            }
            ("prima", [E::Str(s), k, r @ ..]) => {
                let v = self.args(r)?;
                if v.len() != 1 {
                    return Err("La derivada con prima es para funciones de una variable".into());
                }
                let t = "x\u{4}";
                let e = self.llama(s, vec![sym(t)])?;
                let d = an::deriva_n(&e, t, k.entero().unwrap_or(1) as usize);
                sin_derivar(&d)?;
                return Ok(po::simplifica(&d).cambia(t, &v[0]));
            }
            ("range", [x, y]) => {
                let v = self.args(&[x.clone(), y.clone()])?;
                return fu::aplica("range", &v).unwrap_or(Ok(E::Undef));
            }
            ("Int", [g, E::Sym(x)]) => {
                let e = self.con(&[x], |s| s.ev(g))?;
                let p = an::primitiva(&e, x).ok_or("No se ha encontrado una primitiva con funciones elementales")?;
                return Ok(p);
            }
            ("Int", [g, E::Sym(x), p, r]) => {
                let (p, r) = (self.ev(p)?, self.ev(r)?);
                let e = self.con(&[x], |s| s.ev(g));
                let e = match e {
                    Ok(e) => e,
                    Err(m) => {
                        // Programas: cuadratura punto a punto.
                        let (Some(a), Some(b)) = (real_si(&p), real_si(&r)) else { return Err(m) };
                        return self.num_int(g, x, a, b).ok_or(m);
                    }
                };
                return an::definida_en(&e, x, &p, &r);
            }
            ("Sum" | "Prod", [g, E::Sym(x), p, r]) => {
                let (p, r) = (self.ev(p)?, self.ev(r)?);
                // Los índices de vectores necesitan el valor concreto de i.
                let e = self.con(&[x], |s| s.ev(g));
                match e {
                    Ok(e) => return an::suma(&e, x, &p, &r, f == "Prod"),
                    Err(m) => {
                        let (Some(a), Some(b)) = (p.entero(), r.entero()) else { return Err(m) };
                        return self.sumandos(g, x, (a..=b).map(n).collect(), f == "Prod");
                    }
                }
            }
            ("Sum" | "Prod", [g, E::Sym(x), l]) => {
                let l = self.ev(l)?;
                return self.sumandos(g, x, fu::plano(&[l]), f == "Prod");
            }
            ("Lim", [g, E::Sym(x), p, l]) => {
                let p = self.ev(p)?;
                let e = self.con(&[x], |s| s.ev(g))?;
                return an::limite(&e, x, &p, l.entero().unwrap_or(0) as i32);
            }
            ("Diff", [g, E::Sym(x), k]) => {
                let k = self.ev(k)?.entero().filter(|k| (0..=50).contains(k)).ok_or("Orden de derivada no válido")?;
                let fijo = self.busca(x).cloned().or_else(|| self.h.valor(x).cloned());
                let e = self.con(&[x], |s| s.ev(g))?;
                let d = an::deriva_n(&e, x, k as usize);
                sin_derivar(&d)?;
                let d = po::simplifica(&d);
                // Con x definida, la derivada se evalúa en ese punto.
                return Ok(match fijo {
                    Some(v) => d.cambia(x, &v),
                    None => d,
                });
            }
            ("if", [c, x, y]) => return if self.verdad(c)? { self.ev(x) } else { self.ev(y) },
            ("solve", _) => return self.orden_resolver(a),
            ("root", [g, E::Sym(x), r @ ..]) => {
                let r = self.args(r)?;
                let e = self.con(&[x], |s| s.ev(g))?;
                let e = if let E::Rel(Op::Ig, p, q) = e { sub(*p, *q) } else { e };
                let r: Vec<f64> = r.iter().map(|e| real_si(e).ok_or("Los extremos deben ser números")).collect::<Result<_, _>>()?;
                let h = nu::real_en(&e, x);
                let u = unidad_incognita(&e, x);
                let v = match r.as_slice() {
                    [a, b] => nu::brent(&h, *a, *b).ok_or("La función no cambia de signo entre los extremos")?,
                    [a] => {
                        let w = 1.0 + a.abs();
                        nu::raices(&h, a - 10.0 * w, a + 10.0 * w, 4001).into_iter().min_by(|x, y| (x - a).abs().total_cmp(&(y - a).abs())).ok_or("No se ha encontrado una raíz cerca de ese valor")?
                    }
                    _ => return Err("raiz(f; x; valor inicial) o raiz(f; x; a; b)".into()),
                };
                return Ok(mul(vec![E::Flt(v), u]));
            }
            ("find", _) => return self.hallar(a),
            ("minimize" | "maximize", _) => return self.optimiza(a, f == "maximize"),
            ("diff", [g, r @ ..]) => {
                let x = self.var_o_unica(g, r.first())?;
                return self.funcion("Diff", &[g.clone(), sym(&x), r.get(1).cloned().unwrap_or(n(1))]);
            }
            ("integrate", [g, r @ ..]) => {
                let x = self.var_o_unica(g, r.first())?;
                let mut v = vec![g.clone(), sym(&x)];
                v.extend(r.iter().skip(1).cloned());
                return self.funcion("Int", &v);
            }
            ("limit", [g, x, p, r @ ..]) => return self.funcion("Lim", &[g.clone(), x.clone(), p.clone(), r.first().cloned().unwrap_or(n(0))]),
            ("taylor", [g, r @ ..]) => {
                let x = self.var_o_unica(g, r.first())?;
                let e = self.con(&[&x], |s| s.ev(g))?;
                let p = r.get(1).map_or(Ok(n(0)), |e| self.ev(e))?;
                let k = r.get(2).map_or(Ok(n(5)), |e| self.ev(e))?.entero().filter(|k| (0..=60).contains(k)).ok_or("Orden no válido")?;
                return an::taylor(&e, &x, &p, k as usize);
            }
            ("apart" | "collect" | "coeffs", [g, r @ ..]) => {
                let x = self.var_o_unica(g, r.first())?;
                let e = self.con(&[&x], |s| s.ev(g))?;
                return match f {
                    "apart" => po::parciales(&e, &x),
                    "collect" => Ok(po::agrupa(&e, &x)),
                    _ => po::coefs(&po::expande(&e), &x).map(mz::columna).ok_or_else(|| format!("No es un polinomio en {x}")),
                };
            }
            ("subs", [g, r @ ..]) => {
                let mut e = self.ev(g)?;
                let mut it = r.iter();
                while let Some(x) = it.next() {
                    let (s, v) = match x {
                        E::Rel(Op::Ig, a, b) => (self.var(Some(a))?, self.ev(b)?),
                        x => (self.var(Some(x))?, self.ev(it.next().ok_or("Falta el valor a sustituir")?)?),
                    };
                    e = e.cambia(&s, &v);
                }
                return Ok(e);
            }
            ("grad" | "hessian", [g, r @ ..]) => {
                let xs = if r.is_empty() { self.h.incognitas(g) } else { nombres(r)? };
                let l: Vec<&str> = xs.iter().map(String::as_str).collect();
                let e = self.con(&l, |s| s.ev(g))?;
                let d = |e: &E, x: &str| po::simplifica(&an::deriva(e, x));
                if f == "grad" {
                    return Ok(mz::columna(xs.iter().map(|x| d(&e, x)).collect()));
                }
                let k = xs.len();
                return Ok(E::Mat(k, k, (0..k * k).map(|i| d(&d(&e, &xs[i / k]), &xs[i % k])).collect()));
            }
            ("jacobian", [g, r @ ..]) => {
                let xs = if r.is_empty() { self.h.incognitas(g) } else { nombres(r)? };
                let l: Vec<&str> = xs.iter().map(String::as_str).collect();
                let e = self.con(&l, |s| s.ev(g))?;
                let fs = fu::plano(&[e]);
                return Ok(E::Mat(fs.len(), xs.len(), fs.iter().flat_map(|e| xs.iter().map(|x| po::simplifica(&an::deriva(e, x)))).collect()));
            }
            ("dsolve", [ec, r @ ..]) => return self.edo(ec, r),
            ("odesolve", _) => return self.edonum(a),
            ("laplace" | "invlaplace", [g, r @ ..]) => {
                let (d, h) = if f == "laplace" { ("t", "s") } else { ("s", "t") };
                let x = r.first().map_or(Ok(d.to_string()), |e| self.var(Some(e)))?;
                let z = r.get(1).map_or(Ok(h.to_string()), |e| self.var(Some(e)))?;
                let e = self.con(&[&x, &z], |s| s.ev(g))?;
                return if f == "laplace" { an::laplace(&e, &x, &z) } else { an::laplace_inversa(&e, &x, &z) };
            }
            ("map", [E::Sym(g), l]) => {
                let l = self.ev(l)?;
                let g = g.clone();
                let ap = |s: &mut Self, v: &[E]| -> R<Vec<E>> { v.iter().map(|x| s.llama(&g, vec![x.clone()])).collect() };
                return Ok(match &l {
                    E::Mat(r, c, v) => E::Mat(*r, *c, ap(self, v)?),
                    l => E::List(ap(self, &fu::plano(std::slice::from_ref(l)))?),
                });
            }
            ("float", [x, ..]) => return Ok(tex::decimales(&self.ev(x)?)),
            ("unit", [x]) => return Ok(un::parte(&self.ev(x)?)),
            ("polyfit" | "charpoly", _) if a.len() > 1 => {
                // La variable del polinomio no se sustituye por su valor.
                let k = a.len() - 1;
                if let E::Sym(s) = &a[k]
                    && (f == "charpoly" || k == 3)
                {
                    let mut v = self.args(&a[..k])?;
                    v.push(sym(s));
                    return fu::aplica(f, &v).unwrap_or(Ok(E::Undef));
                }
            }
            _ => {}
        }
        let mut v = self.args(a)?;
        if v.len() == 1 {
            let x = v.remove(0);
            v.push(self.angulo(f, x));
        }
        if f == "factorial" && v[0].entero().is_none() && v[0].f().is_some() {
            return Ok(func("gamma", vec![add(vec![v[0].clone(), n(1)])]));
        }
        let r = fu::aplica(f, &v).unwrap_or_else(|| Err(format!("No conozco la función «{f}»")))?;
        if self.h.grados && matches!(f, "asin" | "acos" | "atan" | "atan2") && !matches!(r, E::Mat(..)) {
            return Ok(div(mul(vec![r, n(180)]), E::Pi));
        }
        Ok(r)
    }
    fn sumandos(&mut self, g: &E, x: &str, l: Vec<E>, prod: bool) -> R<E> {
        let m = self.loc.len();
        self.loc.push((x.into(), E::Undef));
        let mut r = vec![];
        for v in l {
            self.loc[m].1 = v;
            match self.ev(g) {
                Ok(v) => r.push(v),
                Err(e) => {
                    self.loc.truncate(m);
                    return Err(e);
                }
            }
        }
        self.loc.truncate(m);
        Ok(if prod { mul(r) } else { add(r) })
    }
    fn num_int(&mut self, g: &E, x: &str, a: f64, b: f64) -> Option<E> {
        let m = self.loc.len();
        self.loc.push((x.into(), E::Undef));
        let s = std::cell::RefCell::new(self);
        let r = nu::cuadratura(
            &|t| {
                let mut s = s.borrow_mut();
                s.loc[m].1 = E::Flt(t);
                s.ev(g).ok().and_then(|e| real_si(&e)).unwrap_or(f64::NAN)
            },
            a,
            b,
        );
        s.into_inner().loc.truncate(m);
        r.map(|r| E::Flt(r.0))
    }

    /// resolver(ecuación; x), resolver({…}; {x; y}), con valor inicial opcional.
    fn orden_resolver(&mut self, a: &[E]) -> R<E> {
        let ec = a.first().ok_or("Falta la ecuación")?;
        let varias = matches!(ec, E::List(_) | E::Mat(..)) || matches!(ec,E::And(v) if v.iter().all(|e|matches!(e,E::Rel(Op::Ig,..))));
        if varias {
            let ecs = match ec {
                E::List(v) | E::Mat(_, _, v) | E::And(v) => v.clone(),
                _ => vec![],
            };
            let xs = if a.len() > 1 { nombres(&a[1..])? } else { self.h.incognitas(ec) };
            return self.sistema(&ecs, &xs);
        }
        let x = self.var_o_unica(ec, a.get(1))?;
        self.con(&[&x], |s| {
            let cerca = match &a[2.min(a.len())..] {
                [] => None,
                [c] => {
                    let c = real_si(&s.ev(c)?).ok_or("El valor inicial debe ser un número")?;
                    let w = 1.0 + c.abs();
                    Some((c - w, c + w))
                }
                [p, r, ..] => Some((real_si(&s.ev(p)?).ok_or("Los extremos deben ser números")?, real_si(&s.ev(r)?).ok_or("Los extremos deben ser números")?)),
            };
            s.resuelve(ec, &x, cerca)
        })
    }
    /// Resuelve una condición ya con la incógnita ligada.
    fn resuelve(&mut self, ec: &E, x: &str, cerca: Option<(f64, f64)>) -> R<E> {
        let e = self.ev(ec)?;
        match e {
            E::Bool(b) => Ok(E::Bool(b)),
            E::Rel(Op::Ig, p, q) => self.despeja(&sub(*p, *q), x, cerca),
            e @ (E::Rel(..) | E::And(_) | E::Or(_)) => {
                if !e.con_unidades() {
                    return re::inecuacion(&e, x);
                }
                // Con unidades se resuelve la magnitud y se devuelve la unidad al final.
                let u = unidad_incognita(&primera(&e), x);
                let m = nu::flotante(&e.cambia(x, &mul(vec![sym(x), u.clone()])));
                let m = sin_base(&m);
                let r = re::inecuacion(&m, x)?;
                fn vuelve(e: &E, u: &E) -> E {
                    match e {
                        E::Rel(o, a, b) => {
                            let f = |e: &E| if e.simbolos().is_empty() { mul(vec![e.clone(), u.clone()]) } else { e.clone() };
                            E::Rel(*o, f(a).into(), f(b).into())
                        }
                        E::And(v) => E::And(v.iter().map(|e| vuelve(e, u)).collect()),
                        E::Or(v) => E::Or(v.iter().map(|e| vuelve(e, u)).collect()),
                        e => e.clone(),
                    }
                }
                Ok(vuelve(&r, &u))
            }
            e => self.despeja(&e, x, cerca),
        }
    }
    fn despeja(&mut self, e: &E, x: &str, cerca: Option<(f64, f64)>) -> R<E> {
        if let Some(c) = cerca {
            return Ok(lista(re::numerica(e, x, Some(c))?, &unidad_incognita(e, x)));
        }
        let v = re::ecuacion(e, x)?;
        let u = if e.con_unidades() && v.iter().any(|s| s.simbolos().is_empty() && !s.con_unidades() && !s.es_cero()) { unidad_incognita(e, x) } else { n(1) };
        Ok(lista(v, &u))
    }
    fn sistema(&mut self, ecs: &[E], xs: &[String]) -> R<E> {
        let l: Vec<&str> = xs.iter().map(String::as_str).collect();
        let v: Vec<E> = self.con(&l, |s| {
            ecs.iter()
                .map(|e| {
                    Ok(match s.ev(e)? {
                        E::Rel(Op::Ig, p, q) => sub(*p, *q),
                        E::Bool(true) => n(0),
                        E::Bool(false) => return Err("El sistema es incompatible".into()),
                        E::Rel(..) => return Err("Sólo se admiten igualdades en el sistema".into()),
                        e => e,
                    })
                })
                .collect::<R<Vec<E>>>()
        })?;
        // Ecuaciones entre matrices: una por elemento.
        let v: Vec<E> = v.into_iter().flat_map(|e| if let E::Mat(_, _, w) = e { w } else { vec![e] }).filter(|e| !e.es_cero()).collect();
        let v: Vec<E> = v.into_iter().flat_map(|e| if let E::And(w) = e { w } else { vec![e] }).collect();
        let sols = re::sistema(&v, xs, None)?;
        let col = |s: &re::Sol| -> E {
            let c: Vec<E> = xs.iter().map(|x| s.iter().find(|(y, _)| y == x).map_or(E::Undef, |(_, e)| e.clone())).collect();
            if c.len() == 1 { c[0].clone() } else { mz::columna(c) }
        };
        Ok(match sols.len() {
            0 => return Err("El sistema no tiene solución".into()),
            1 => col(&sols[0]),
            _ => E::List(sols.iter().map(col).collect()),
        })
    }
    /// hallar(x; y) con las ecuaciones escritas antes.
    fn hallar(&mut self, a: &[E]) -> R<E> {
        let xs = nombres(a)?;
        let ecs: Vec<E> = self.h.pend.iter().filter(|e| matches!(e, E::Rel(Op::Ig, ..)) && xs.iter().any(|x| crudo_tiene(e, x) || self.depende(e, x))).cloned().collect();
        if ecs.is_empty() {
            return Err("Escribe antes las ecuaciones".into());
        }
        // Las últimas ecuaciones escritas mandan si sobran.
        let r = self.sistema(&ecs, &xs);
        if r.is_err() && ecs.len() > xs.len() {
            return self.sistema(&ecs[ecs.len() - xs.len()..], &xs).or(r);
        }
        r
    }
    fn depende(&self, e: &E, x: &str) -> bool {
        let mut v = vec![];
        crudos(e, &mut v, &mut vec![]);
        v.iter().any(|s| self.h.valor(s).is_some_and(|w| w.tiene(x)))
    }
    /// minimizar(f; x; y): usa como restricciones las desigualdades y ecuaciones escritas antes.
    fn optimiza(&mut self, a: &[E], maximo: bool) -> R<E> {
        let g = a.first().ok_or("Falta la función")?;
        let xs = if a.len() > 1 { nombres(&a[1..])? } else { self.h.incognitas(g) };
        if xs.is_empty() {
            return Err("Indica las variables".into());
        }
        let l: Vec<&str> = xs.iter().map(String::as_str).collect();
        // f a secas: se aplica a las variables.
        let g = if let E::Sym(s) = g && self.h.que(s) == Que::Funcion { f1("llama", std::iter::once(E::Str(s.clone())).chain(xs.iter().map(|x| sym(x))).collect()) } else { g.clone() };
        let pend: Vec<E> = self.h.pend.iter().filter(|e| xs.iter().any(|x| crudo_tiene(e, x))).cloned().collect();
        let (e, rs) = self.con(&l, |s| Ok((s.ev(&g)?, pend.iter().map(|e| s.ev(e)).collect::<R<Vec<_>>>()?)))?;
        if let Some(s) = e.simbolos().iter().find(|s| !xs.contains(s)) {
            return Err(format!("«{s}» no tiene valor"));
        }
        let sg = if maximo { -1.0 } else { 1.0 };
        // Una variable sin restricciones: extremo exacto donde se anula la derivada.
        if xs.len() == 1 && rs.is_empty() && !e.con_unidades() {
            if let Ok(v) = re::ecuacion(&an::deriva(&e, &xs[0]), &xs[0]) {
                let h = nu::real_en(&e, &xs[0]);
                let mejor = v.into_iter().filter_map(|s| Some((sg * h(real_si(&s)?), s))).filter(|x| x.0.is_finite()).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((m, s)) = mejor {
                    let lejos = [-1e4, -100.0, 100.0, 1e4].iter().all(|t| {
                        let w = sg * h(*t);
                        w.is_nan() || w >= m - 1e-9 * (1.0 + m.abs())
                    });
                    if lejos {
                        return Ok(s);
                    }
                }
            }
        }
        let fl = nu::flotante(&e);
        let rs: Vec<(Op, E)> = rs
            .into_iter()
            .flat_map(|e| if let E::And(v) = e { v } else { vec![e] })
            .filter_map(|e| if let E::Rel(o, a, b) = e { Some((o, nu::flotante(&sub(*a, *b)))) } else { None })
            .collect();
        let ev = |e: &E, v: &[f64]| nu::cev(e, &|s| xs.iter().position(|x| x == s).map(|i| nu::C::r(v[i]))).filter(|z| z.real()).map_or(f64::NAN, |z| z.re);
        let viola = |v: &[f64]| -> f64 {
            rs.iter()
                .map(|(o, e)| {
                    let d = ev(e, v);
                    if d.is_nan() {
                        return 1e6;
                    }
                    match o {
                        Op::Ig => d.abs(),
                        Op::Men | Op::MenIg => d.max(0.0),
                        Op::May | Op::MayIg => (-d).max(0.0),
                        Op::Dist => 0.0,
                    }
                })
                .sum()
        };
        let mut mejor: Option<(Vec<f64>, f64)> = None;
        let k = xs.len();
        for (i, m) in [1.0, -1.0, 0.1, 10.0, -10.0, 100.0].into_iter().enumerate() {
            let mut x: Vec<f64> = (0..k).map(|j| m * (1.0 + 0.3 * ((i + j) % 3) as f64)).collect();
            // Penalización creciente.
            for p in if rs.is_empty() { vec![0.0, 0.0] } else { vec![1.0, 10.0, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e7] } {
                self.gasta()?;
                let h = |v: &[f64]| {
                    let y = sg * ev(&fl, v);
                    let w = viola(v);
                    if y.is_nan() { 1e30 } else { y + p * (w + w * w) }
                };
                let paso = x.iter().fold(0.0f64, |a, b| a.max(b.abs())).max(0.1) * 0.2;
                x = nu::nelder(&h, &x, paso).0;
            }
            let y = sg * ev(&fl, &x);
            if y.is_nan() || viola(&x) > 1e-5 * (1.0 + x.iter().map(|v| v.abs()).sum::<f64>()) || y < -1e14 {
                continue;
            }
            if mejor.as_ref().is_none_or(|b| y < b.1 - 1e-10 * (1.0 + b.1.abs())) {
                mejor = Some((x, y));
            }
        }
        let (v, _) = mejor.ok_or("No se ha encontrado un extremo que cumpla las condiciones")?;
        // Se redondea lo que está a un paso de un valor exacto.
        let v: Vec<E> = v
            .into_iter()
            .map(|t| {
                let r = (t * 1e6).round() / 1e6;
                E::Flt(if (t - r).abs() < 2e-7 * (1.0 + t.abs()) { r } else { t })
            })
            .collect();
        Ok(if v.len() == 1 { v[0].clone() } else { mz::columna(v) })
    }
    /// edo(y'' + y = 0; y; x; y(0) = 1; y'(0) = 0)
    fn edo(&mut self, ec: &E, r: &[E]) -> R<E> {
        let mut r = r.to_vec();
        let mut cond: Vec<E> = vec![];
        r.retain(|e| {
            let c = matches!(e, E::Rel(..));
            if c {
                cond.push(e.clone())
            }
            !c
        });
        let ns = nombres(&r)?;
        let y0 = match ns.first() {
            Some(y) => y.clone(),
            None => {
                let v = self.h.incognitas(ec);
                v.iter().find(|s| s.ends_with('\'')).map(|s| s.trim_end_matches('\'').to_string()).ok_or("Indica la función incógnita")?
            }
        };
        let x = match ns.get(1) {
            Some(x) => x.clone(),
            None => {
                let v: Vec<String> = self.h.incognitas(ec).into_iter().filter(|s| s.trim_end_matches('\'') != y0).collect();
                v.iter().find(|s| *s == "x" || *s == "t").cloned().unwrap_or("x".into())
            }
        };
        let (d1, d2) = (format!("{y0}'"), format!("{y0}''"));
        let l = [y0.as_str(), d1.as_str(), d2.as_str(), x.as_str(), "C_1", "C_2"];
        let e = sin_argumento(ec, &y0, &x);
        self.con(&l, |s| {
            let e = match s.ev(&e)? {
                E::Rel(Op::Ig, a, b) => sub(*a, *b),
                e => e,
            };
            let mut cs = vec![];
            for c in &cond {
                let E::Rel(Op::Ig, a, b) = c else { return Err("Condición no válida".into()) };
                let E::Mul(v) = &**a else { return Err("Las condiciones se escriben y(0) = 1".into()) };
                let [E::Sym(f), p] = v.as_slice() else { return Err("Las condiciones se escriben y(0) = 1".into()) };
                cs.push((f.len() - f.trim_end_matches('\'').len(), s.ev(p)?, s.ev(b)?));
            }
            an::edo(&e, &y0, &x, &cs)
        })
    }
    /// edonum(ecuación; y; t; t0; t1; y0; puntos): tabla con t, y (e y').
    fn edonum(&mut self, a: &[E]) -> R<E> {
        const AYUDA: &str = "edonum(y' = f; y; t; t0; t1; y0; puntos)";
        if a.len() < 6 {
            return Err(AYUDA.into());
        }
        let ys = nombres(&a[1..2])?;
        let t = self.var(a.get(2))?;
        let ecs = if let E::List(v) | E::Mat(_, _, v) | E::And(v) = &a[0] { v.clone() } else { vec![a[0].clone()] };
        let (t0, t1) = (self.ev(&a[3])?, self.ev(&a[4])?);
        let (ut, t0, t1) = (un::parte(&t1), real_si(&t0).ok_or(AYUDA)?, real_si(&t1).ok_or(AYUDA)?);
        let v0 = self.ev(&a[5])?;
        let v0 = fu::plano(&[v0]);
        let uy: Vec<E> = v0.iter().map(un::parte).collect();
        let v0: Vec<f64> = v0.iter().map(|e| real_si(e).ok_or("Los valores iniciales deben ser números")).collect::<Result<_, _>>()?;
        let k = a.get(6).map_or(Ok(n(100)), |e| self.ev(e))?.entero().filter(|k| (1..=20_000).contains(k)).ok_or("Número de puntos no válido")? as usize;
        // Estado: cada incógnita con sus derivadas hasta el orden menos uno.
        let mut est: Vec<String> = vec![];
        let mut fs: Vec<Option<E>> = vec![];
        for (i, y) in ys.iter().enumerate() {
            let e = sin_argumento(ecs.get(i).ok_or("Falta una ecuación por incógnita")?, y, &t);
            let ord = (1..=4).rev().find(|k| crudo_tiene(&e, &format!("{y}{}", "'".repeat(*k)))).ok_or("La ecuación no contiene la derivada")?;
            let mut l: Vec<String> = ys.iter().flat_map(|y| (0..=4).map(move |k| format!("{y}{}", "'".repeat(k)))).collect();
            l.push(t.clone());
            let l: Vec<&str> = l.iter().map(String::as_str).collect();
            let alta = format!("{y}{}", "'".repeat(ord));
            let e = ys.iter().fold(e, |e, y| sin_argumento(&e, y, &t));
            let s = self.con(&l, |s| {
                let e = match s.ev(&e)? {
                    E::Rel(Op::Ig, a, b) => sub(*a, *b),
                    e => e,
                };
                re::ecuacion(&e, &alta)?.into_iter().next().ok_or_else(|| "No se puede despejar la derivada".to_string())
            })?;
            for j in 0..ord {
                est.push(format!("{y}{}", "'".repeat(j)));
                fs.push((j + 1 == ord).then(|| nu::flotante(&s)));
            }
        }
        if est.len() != v0.len() {
            return Err(format!("Hacen falta {} valores iniciales", est.len()));
        }
        let g = |x: f64, v: &[f64]| -> Option<Vec<f64>> {
            (0..est.len())
                .map(|i| match &fs[i] {
                    None => Some(v[i + 1]),
                    Some(e) => nu::cev(e, &|s| if *s == t { Some(nu::C::r(x)) } else { est.iter().position(|e| e == s).map(|j| nu::C::r(v[j])) }).filter(|z| z.real()).map(|z| z.re),
                })
                .collect()
        };
        let r = nu::rk45(&g, t0, t1, &v0, k + 1).ok_or("La solución numérica no converge")?;
        Ok(mz::de_filas(r.into_iter().map(|f| f.into_iter().enumerate().map(|(i, v)| mul(vec![E::Flt(v), if i == 0 { ut.clone() } else { uy.get(i - 1).cloned().unwrap_or(n(1)) }])).collect()).collect()))
    }
}

fn sin_derivar(e: &E) -> R<()> {
    if e.alguno(&|x| matches!(x,E::Fn(f,_) if f=="Diff")) { Err("Esa función no se puede derivar".into()) } else { Ok(()) }
}
fn nombres(a: &[E]) -> R<Vec<String>> {
    let mut r = vec![];
    for e in a {
        match e {
            E::Sym(s) => r.push(s.clone()),
            E::List(v) | E::Mat(_, _, v) => r.extend(nombres(v)?),
            E::Fn(f, v) if f == "par" => r.extend(nombres(v)?),
            // «xy» leído como producto de dos variables conocidas.
            _ => return Err("Se esperaban nombres de variables".into()),
        }
    }
    Ok(r)
}
fn crudo_tiene(e: &E, x: &str) -> bool {
    let mut v = vec![];
    crudos(e, &mut v, &mut vec![]);
    v.iter().any(|s| s == x)
}
/// y'(x) se escribe a veces con su argumento: se quita.
fn sin_argumento(e: &E, y: &str, x: &str) -> E {
    let es = |e: &E| matches!(e,E::Sym(s) if s.trim_end_matches('\'')==y);
    let arg = |e: &E| matches!(e,E::Fn(f,a) if f=="par"&&a[0]==sym(x));
    let r = |e: &E| sin_argumento(e, y, x);
    match e {
        E::Mul(v) => {
            let mut w: Vec<E> = vec![];
            for t in v {
                if arg(t) && w.last().is_some_and(es) {
                    continue;
                }
                w.push(r(t));
            }
            if w.len() == 1 { w.remove(0) } else { E::Mul(w) }
        }
        E::Add(v) => E::Add(v.iter().map(r).collect()),
        E::Pow(a, b) => E::Pow(r(a).into(), r(b).into()),
        E::Rel(o, a, b) => E::Rel(*o, r(a).into(), r(b).into()),
        E::Fn(f, a) if f == "Diff" && a.len() == 3 && a[1] == sym(x) && es(&a[0]) => {
            // dy/dx
            let k = a[2].entero().unwrap_or(1) as usize;
            let E::Sym(s) = &a[0] else { return e.clone() };
            E::Sym(format!("{s}{}", "'".repeat(k)))
        }
        E::Fn(f, a) => E::Fn(f.clone(), a.iter().map(r).collect()),
        e => e.clone(),
    }
}
fn lista(mut v: Vec<E>, u: &E) -> E {
    if !u.es_uno() {
        v = v.into_iter().map(|e| if e.con_unidades() { e } else { mul(vec![e, u.clone()]) }).collect();
    }
    if v.len() == 1 { v.remove(0) } else { E::List(v) }
}
fn sin_base(e: &E) -> E {
    match e {
        E::Base(_) => n(1),
        e => e.mapa(&mut sin_base),
    }
}
fn primera(e: &E) -> E {
    match e {
        E::Rel(_, a, b) => sub((**a).clone(), (**b).clone()),
        e => e.hijos().first().map_or(E::Undef, |h| primera(h)),
    }
}
/// Unidad que debe tener x para que e sea homogénea.
fn unidad_incognita(e: &E, x: &str) -> E {
    if !e.con_unidades() {
        return n(1);
    }
    let b = |i: u8, k: i64| pow(E::Base(i), n(k));
    let mut op: Vec<E> = vec![n(1), b(0, 1), b(0, 2), b(0, 3), b(0, 4), b(2, 1), b(1, 1), b(4, 1), b(3, 1), b(2, -1), b(0, -1), b(5, 1)];
    for (l, m, t) in [(1, 0, -1), (1, 0, -2), (1, 1, -2), (-1, 1, -2), (2, 1, -2), (0, 1, -2), (-2, 1, -2), (2, 1, -3), (3, 0, -1), (-3, 1, 0), (0, 1, -1), (3, 1, -2), (1, 1, -1), (-1, 1, -1), (2, 0, -1), (0, 1, 1)] {
        op.push(mul(vec![b(0, l), b(1, m), b(2, t)]));
    }
    op.push(mul(vec![b(0, 2), b(1, 1), b(2, -3), b(3, -1)]));
    op.push(mul(vec![b(0, 2), b(1, 1), b(2, -3), b(3, -2)]));
    op.into_iter().find(|u| un::revisa(&e.cambia(x, &mul(vec![E::Flt(1.234_567_8), u.clone()]))).is_ok()).unwrap_or(n(1))
}
/// Matriz por bloques: si algún elemento es a su vez matriz, se encajan.
fn bloques(r: usize, c: usize, v: Vec<E>) -> R<E> {
    if !v.iter().any(|e| matches!(e, E::Mat(..))) || c == 1 && r == 1 {
        if r == 1 && c == 1 && matches!(v[0], E::Mat(..)) {
            return Ok(v[0].clone());
        }
        return Ok(E::Mat(r, c, v));
    }
    let mut out: Vec<Vec<E>> = vec![];
    for f in v.chunks(c) {
        let ms: Vec<Vec<Vec<E>>> = f.iter().map(|e| if matches!(e, E::Mat(..)) { mz::filas(e) } else { Ok(vec![vec![e.clone()]]) }).collect::<R<_>>()?;
        if ms.iter().any(|m| m.len() != ms[0].len()) {
            return Err("Los bloques de la matriz no encajan".into());
        }
        for i in 0..ms[0].len() {
            out.push(ms.iter().flat_map(|m| m[i].clone()).collect());
        }
    }
    if out.iter().any(|f| f.len() != out[0].len()) {
        return Err("Los bloques de la matriz no encajan".into());
    }
    Ok(mz::de_filas(out))
}
fn elemento(m: &E, ix: &[E]) -> R<E> {
    let fuera = |k: &str| Err(format!("El índice {k} está fuera del rango"));
    let ent = |e: &E| -> R<usize> {
        if let Some(s) = e.simbolos().first() {
            return Err(format!("«{s}» no tiene valor"));
        }
        e.entero().filter(|k| *k >= 1).map(|k| k as usize).ok_or_else(|| "Los índices son enteros y empiezan en 1".into())
    };
    match (m, ix) {
        (E::List(v), [i]) => {
            let i = ent(i)?;
            v.get(i - 1).cloned().map_or_else(|| fuera(&i.to_string()), Ok)
        }
        (E::Mat(r, c, v), [i]) if *r == 1 || *c == 1 => {
            let i = ent(i)?;
            v.get(i - 1).cloned().map_or_else(|| fuera(&i.to_string()), Ok)
        }
        (E::Mat(_, c, v), [i]) => {
            let i = ent(i)?;
            v.chunks(*c).nth(i - 1).map_or_else(|| fuera(&i.to_string()), |f| Ok(E::Mat(1, *c, f.to_vec())))
        }
        (E::Mat(r, c, v), [i, j]) => {
            let (i, j) = (ent(i)?, ent(j)?);
            if i > *r || j > *c {
                return fuera(&format!("{i}, {j}"));
            }
            Ok(v[(i - 1) * c + j - 1].clone())
        }
        _ => Err("Sólo los vectores, matrices y listas tienen índices".into()),
    }
}
