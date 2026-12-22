//! Expresiones y su forma canónica. Los números son racionales exactos hasta que se pide un decimal.
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::cmp::Ordering;
use std::collections::BTreeMap;

pub type Q = BigRational;
pub type R<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    Ig,
    Dist,
    Men,
    MenIg,
    May,
    MayIg,
}
impl Op {
    pub fn negado(self) -> Op {
        match self {
            Op::Ig => Op::Dist,
            Op::Dist => Op::Ig,
            Op::Men => Op::MayIg,
            Op::MenIg => Op::May,
            Op::May => Op::MenIg,
            Op::MayIg => Op::Men,
        }
    }
    pub fn vuelta(self) -> Op {
        match self {
            Op::Men => Op::May,
            Op::MenIg => Op::MayIg,
            Op::May => Op::Men,
            Op::MayIg => Op::MenIg,
            o => o,
        }
    }
    pub fn cumple(self, o: Ordering) -> bool {
        match self {
            Op::Ig => o.is_eq(),
            Op::Dist => o.is_ne(),
            Op::Men => o.is_lt(),
            Op::MenIg => o.is_le(),
            Op::May => o.is_gt(),
            Op::MayIg => o.is_ge(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum E {
    Num(Q),
    Flt(f64),
    /// Magnitud básica del SI: m, kg, s, A, K, mol, cd.
    Base(u8),
    Pi,
    Eul,
    I,
    Inf,
    Sym(String),
    Pow(Box<E>, Box<E>),
    Mul(Vec<E>),
    Add(Vec<E>),
    Fn(String, Vec<E>),
    Bool(bool),
    Rel(Op, Box<E>, Box<E>),
    And(Vec<E>),
    Or(Vec<E>),
    Not(Box<E>),
    Cases(Vec<(E, E)>),
    Mat(usize, usize, Vec<E>),
    List(Vec<E>),
    Str(String),
    Prog(Vec<Orden>),
    Undef,
}

/// Una línea de un bloque de programa.
#[derive(Clone, Debug)]
pub enum Orden {
    Asigna(E, E),
    Expr(E),
    Para(String, E, E, E, Vec<Orden>),
    Recorre(String, E, Vec<Orden>),
    Mientras(E, Vec<Orden>),
    Si(Vec<(E, Vec<Orden>)>, Vec<Orden>),
    Devuelve(E),
    Corta,
    Sigue,
}

fn rango(e: &E) -> u8 {
    match e {
        E::Num(_) | E::Flt(_) => 0,
        E::Pi => 1,
        E::Eul => 2,
        E::I => 3,
        E::Inf => 4,
        E::Sym(_) => 5,
        E::Fn(..) => 7,
        E::Pow(..) => 6,
        E::Mul(_) => 8,
        E::Add(_) => 9,
        E::Base(_) => 20,
        E::Bool(_) => 10,
        E::Rel(..) => 11,
        E::And(_) => 12,
        E::Or(_) => 13,
        E::Not(_) => 14,
        E::Cases(_) => 15,
        E::Mat(..) => 16,
        E::List(_) => 17,
        E::Str(_) => 18,
        E::Prog(_) => 19,
        E::Undef => 21,
    }
}
fn cmp_v(a: &[E], b: &[E]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| {
        for (x, y) in a.iter().zip(b) {
            let o = x.cmp(y);
            if o.is_ne() {
                return o;
            }
        }
        Ordering::Equal
    })
}
impl Ord for E {
    fn cmp(&self, o: &E) -> Ordering {
        // x y x^2 quedan juntos para que los polinomios salgan ordenados.
        rango(self).cmp(&rango(o)).then_with(|| match (self, o) {
            (E::Num(a), E::Num(b)) => a.cmp(b),
            (E::Flt(a), E::Flt(b)) => a.total_cmp(b),
            (E::Num(_), E::Flt(_)) => Ordering::Less,
            (E::Flt(_), E::Num(_)) => Ordering::Greater,
            (E::Sym(a), E::Sym(b)) | (E::Str(a), E::Str(b)) => a.cmp(b),
            (E::Base(a), E::Base(b)) => a.cmp(b),
            (E::Pow(a, b), E::Pow(c, d)) => a.cmp(c).then_with(|| b.cmp(d)),
            (E::Fn(a, x), E::Fn(b, y)) => a.cmp(b).then_with(|| cmp_v(x, y)),
            (E::Mul(a), E::Mul(b)) | (E::Add(a), E::Add(b)) | (E::And(a), E::And(b)) | (E::Or(a), E::Or(b)) | (E::List(a), E::List(b)) => cmp_v(a, b),
            (E::Bool(a), E::Bool(b)) => a.cmp(b),
            (E::Not(a), E::Not(b)) => a.cmp(b),
            (E::Rel(p, a, b), E::Rel(q, c, d)) => p.cmp(q).then_with(|| a.cmp(c)).then_with(|| b.cmp(d)),
            (E::Mat(r, c, a), E::Mat(s, d, b)) => (r, c).cmp(&(s, d)).then_with(|| cmp_v(a, b)),
            (E::Cases(a), E::Cases(b)) => {
                let f = |v: &[(E, E)]| v.iter().flat_map(|(x, y)| [x.clone(), y.clone()]).collect::<Vec<_>>();
                cmp_v(&f(a), &f(b))
            }
            (E::Prog(a), E::Prog(b)) => format!("{a:?}").cmp(&format!("{b:?}")),
            _ => Ordering::Equal,
        })
    }
}
impl PartialOrd for E {
    fn partial_cmp(&self, o: &E) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl PartialEq for E {
    fn eq(&self, o: &E) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for E {}

pub fn q(a: i64, b: i64) -> E {
    E::Num(Q::new(a.into(), b.into()))
}
pub fn n(a: i64) -> E {
    E::Num(Q::from_integer(a.into()))
}
pub fn sym(s: &str) -> E {
    E::Sym(s.into())
}
pub fn qf(x: &Q) -> f64 {
    x.to_f64().filter(|v| v.is_finite()).unwrap_or_else(|| {
        // Numerador y denominador enormes: se escala antes de dividir.
        let (a, b) = (x.numer(), x.denom());
        let s = a.bits().max(b.bits()).saturating_sub(1000);
        let (a, b) = ((a >> s).to_f64().unwrap_or(f64::NAN), (b >> s).to_f64().unwrap_or(f64::NAN));
        a / b
    })
}

impl E {
    pub fn es_cero(&self) -> bool {
        match self {
            E::Num(x) => x.is_zero(),
            E::Flt(x) => *x == 0.0,
            E::Mat(_, _, v) => v.iter().all(E::es_cero),
            _ => false,
        }
    }
    pub fn es_uno(&self) -> bool {
        matches!(self,E::Num(x) if x.is_one())
    }
    pub fn es_num(&self) -> bool {
        matches!(self, E::Num(_) | E::Flt(_))
    }
    pub fn entero(&self) -> Option<i64> {
        match self {
            E::Num(x) if x.is_integer() => x.to_integer().to_i64(),
            E::Flt(x) if x.fract() == 0.0 && x.abs() < 1e15 => Some(*x as i64),
            _ => None,
        }
    }
    pub fn f(&self) -> Option<f64> {
        match self {
            E::Num(x) => Some(qf(x)),
            E::Flt(x) => Some(*x),
            _ => None,
        }
    }
    pub fn negativo(&self) -> bool {
        match self {
            E::Num(x) => x.is_negative(),
            E::Flt(x) => *x < 0.0,
            E::Mul(v) => v.first().is_some_and(E::negativo),
            E::Add(v) => v.iter().all(E::negativo),
            _ => false,
        }
    }
    /// Positivo con seguridad: números, unidades, π, e y sus productos o potencias.
    pub fn positivo(&self) -> bool {
        match self {
            E::Num(x) => x.is_positive(),
            E::Flt(x) => *x > 0.0,
            E::Base(_) | E::Pi | E::Eul | E::Inf => true,
            E::Pow(b, _) => b.positivo(),
            E::Mul(v) | E::Add(v) => v.iter().all(E::positivo),
            E::Fn(f, _) => f == "exp" || f == "cosh",
            _ => false,
        }
    }
    pub fn hijos(&self) -> Vec<&E> {
        match self {
            E::Pow(a, b) | E::Rel(_, a, b) => vec![a, b],
            E::Mul(v) | E::Add(v) | E::Fn(_, v) | E::And(v) | E::Or(v) | E::Mat(_, _, v) | E::List(v) => v.iter().collect(),
            E::Not(a) => vec![a],
            E::Cases(v) => v.iter().flat_map(|(a, b)| [a, b]).collect(),
            _ => vec![],
        }
    }
    pub fn tiene(&self, x: &str) -> bool {
        matches!(self,E::Sym(s) if s==x) || self.hijos().into_iter().any(|e| e.tiene(x))
    }
    pub fn alguno(&self, f: &dyn Fn(&E) -> bool) -> bool {
        f(self) || self.hijos().into_iter().any(|e| e.alguno(f))
    }
    pub fn libres(&self, out: &mut Vec<String>) {
        if let E::Sym(s) = self
            && !out.contains(s)
        {
            out.push(s.clone());
        }
        // La variable ligada de una integral o una suma sin resolver no es una incógnita.
        if let E::Fn(f, a) = self
            && matches!(f.as_str(), "Int" | "Sum" | "Prod" | "Lim")
            && let Some(E::Sym(v)) = a.get(1)
        {
            let mut t = vec![];
            for e in a {
                e.libres(&mut t);
            }
            for s in t {
                if s != *v && !out.contains(&s) {
                    out.push(s);
                }
            }
            return;
        }
        for h in self.hijos() {
            h.libres(out);
        }
    }
    pub fn simbolos(&self) -> Vec<String> {
        let mut v = vec![];
        self.libres(&mut v);
        v
    }
    pub fn con_unidades(&self) -> bool {
        self.alguno(&|e| matches!(e, E::Base(_)))
    }
    pub fn tam(&self) -> usize {
        1 + self.hijos().into_iter().map(E::tam).sum::<usize>()
    }
    /// Reconstruye con los constructores canónicos tras transformar cada hijo.
    pub fn mapa(&self, f: &mut dyn FnMut(&E) -> E) -> E {
        match self {
            E::Pow(a, b) => pow(f(a), f(b)),
            E::Mul(v) => mul(v.iter().map(f).collect()),
            E::Add(v) => add(v.iter().map(f).collect()),
            E::Fn(s, v) => func(s, v.iter().map(f).collect()),
            E::Rel(o, a, b) => rel(*o, f(a), f(b)),
            E::And(v) => y(v.iter().map(f).collect()),
            E::Or(v) => o(v.iter().map(f).collect()),
            E::Not(a) => no(f(a)),
            E::Cases(v) => casos(v.iter().map(|(a, b)| (f(a), f(b))).collect()),
            E::Mat(r, c, v) => E::Mat(*r, *c, v.iter().map(f).collect()),
            E::List(v) => E::List(v.iter().map(f).collect()),
            e => e.clone(),
        }
    }
    pub fn cambia(&self, x: &str, v: &E) -> E {
        match self {
            E::Sym(s) if s == x => v.clone(),
            E::Fn(f, a) if matches!(f.as_str(), "Int" | "Sum" | "Prod" | "Lim") && a.get(1) == Some(&sym(x)) => {
                let mut a = a.clone();
                for e in a.iter_mut().skip(2) {
                    *e = e.cambia(x, v);
                }
                E::Fn(f.clone(), a)
            }
            _ if !self.tiene(x) => self.clone(),
            _ => self.mapa(&mut |e| e.cambia(x, v)),
        }
    }
    /// Cambia una subexpresión completa por otra.
    pub fn cambia_e(&self, de: &E, a: &E) -> E {
        if self == de {
            return a.clone();
        }
        self.mapa(&mut |e| e.cambia_e(de, a))
    }
}

fn nsum(a: &E, b: &E) -> E {
    match (a, b) {
        (E::Num(x), E::Num(y)) => E::Num(x + y),
        _ => {
            let (x, y) = (a.f().unwrap_or(f64::NAN), b.f().unwrap_or(f64::NAN));
            let s = x + y;
            // Restos de redondeo de una cancelación.
            E::Flt(if s.abs() < 1e-15 * x.abs().max(y.abs()) { 0.0 } else { s })
        }
    }
}
fn nmul(a: &E, b: &E) -> E {
    match (a, b) {
        (E::Num(x), E::Num(y)) => E::Num(x * y),
        _ => E::Flt(a.f().unwrap_or(f64::NAN) * b.f().unwrap_or(f64::NAN)),
    }
}
/// Separa el coeficiente numérico del resto.
pub fn coef(e: &E) -> (E, E) {
    match e {
        E::Num(_) | E::Flt(_) => (e.clone(), n(1)),
        E::Mul(v) if v[0].es_num() => {
            let r = if v.len() == 2 { v[1].clone() } else { E::Mul(v[1..].to_vec()) };
            (v[0].clone(), r)
        }
        _ => (n(1), e.clone()),
    }
}

pub fn add(ts: Vec<E>) -> E {
    let mut num = n(0);
    let mut t: BTreeMap<E, E> = BTreeMap::new();
    let mut mats: Option<E> = None;
    let (mut inf, mut otros) = (0i32, vec![]);
    let mut cola = ts;
    cola.reverse();
    while let Some(e) = cola.pop() {
        match e {
            E::Undef => return E::Undef,
            E::Num(_) | E::Flt(_) => num = nsum(&num, &e),
            E::Add(v) => cola.extend(v.into_iter().rev()),
            E::Mat(r, c, v) => {
                mats = Some(match mats {
                    None => E::Mat(r, c, v),
                    Some(E::Mat(a, b, w)) if (a, b) == (r, c) => E::Mat(r, c, w.into_iter().zip(v).map(|(x, y)| add(vec![x, y])).collect()),
                    _ => return E::Undef,
                })
            }
            E::Inf => inf |= 1,
            E::Mul(ref v) if v.len() == 2 && v[1] == E::Inf && v[0].es_num() => inf |= if v[0].negativo() { 2 } else { 1 },
            E::List(v) => otros = v,
            e => {
                let (c, r) = coef(&e);
                match t.get_mut(&r) {
                    Some(x) => *x = nsum(x, &c),
                    None => {
                        t.insert(r, c);
                    }
                }
            }
        }
    }
    if inf == 3 {
        return E::Undef;
    }
    if inf > 0 && t.keys().all(|k| k.simbolos().is_empty()) {
        return if inf == 1 { E::Inf } else { E::Mul(vec![n(-1), E::Inf]) };
    }
    let mut v: Vec<E> = t.into_iter().filter(|(_, c)| !c.es_cero()).map(|(r, c)| if c.es_uno() { r } else { con_coef(c, r) }).collect();
    if inf > 0 {
        v.push(if inf == 1 { E::Inf } else { E::Mul(vec![n(-1), E::Inf]) });
    }
    if !num.es_cero() || (v.is_empty() && matches!(num, E::Flt(_))) {
        v.push(num);
    }
    // sen² + cos² = 1 con el mismo coeficiente.
    if v.len() > 1 {
        v = pitagoras(v);
    }
    let r = match v.len() {
        0 => n(0),
        1 => v.pop().unwrap_or(E::Undef),
        _ => E::Add(v),
    };
    let r = match mats {
        None => r,
        Some(m) if r.es_cero() => m,
        Some(E::Mat(a, b, w)) => E::Mat(a, b, w.into_iter().map(|x| add(vec![x, r.clone()])).collect()),
        _ => E::Undef,
    };
    if otros.is_empty() { r } else { E::List(otros.into_iter().map(|x| add(vec![x, r.clone()])).collect()) }
}
fn pitagoras(mut v: Vec<E>) -> Vec<E> {
    let busca = |e: &E, f: &str| -> Option<(E, E)> {
        let (c, r) = coef(e);
        let (mut resto, mut arg) = (vec![c], None);
        let fs = if let E::Mul(w) = r { w } else { vec![r] };
        for x in fs {
            if let E::Pow(b, k) = &x
                && let E::Fn(g, a) = &**b
                && g == f
                && k.entero() == Some(2)
                && arg.is_none()
            {
                arg = Some(a[0].clone());
            } else {
                resto.push(x);
            }
        }
        arg.map(|a| (mul(resto), a))
    };
    for i in 0..v.len() {
        for (f, g, s) in [("sin", "cos", 1), ("cosh", "sinh", -1)] {
            let Some((c, a)) = busca(&v[i], f) else { continue };
            for j in 0..v.len() {
                if i != j
                    && let Some((d, b)) = busca(&v[j], g)
                    && a == b
                    && d == mul(vec![n(s), c.clone()])
                {
                    v[i] = c;
                    v.remove(j);
                    return match add(v) {
                        E::Add(w) => w,
                        e => vec![e],
                    };
                }
            }
        }
    }
    v
}
fn con_coef(c: E, r: E) -> E {
    match r {
        E::Mul(mut v) => {
            v.insert(0, c);
            E::Mul(v)
        }
        E::Add(v) => add(v.into_iter().map(|e| mul(vec![c.clone(), e])).collect()),
        r => E::Mul(vec![c, r]),
    }
}
pub fn sub(a: E, b: E) -> E {
    add(vec![a, neg(b)])
}
pub fn neg(a: E) -> E {
    mul(vec![n(-1), a])
}
pub fn div(a: E, b: E) -> E {
    mul(vec![a, pow(b, n(-1))])
}

pub fn mul(fs: Vec<E>) -> E {
    let mut num = n(1);
    let mut p: BTreeMap<E, E> = BTreeMap::new();
    let mut mat: Option<E> = None;
    let (mut inf, mut lista) = (false, vec![]);
    let mut cola = fs;
    cola.reverse();
    while let Some(e) = cola.pop() {
        match e {
            E::Undef => return E::Undef,
            E::Num(_) | E::Flt(_) => num = nmul(&num, &e),
            E::Mul(v) => cola.extend(v.into_iter().rev()),
            E::Inf => inf = true,
            E::List(v) => lista = v,
            E::Mat(..) => {
                mat = Some(match mat.take() {
                    None => e,
                    Some(m) => match crate::matriz::producto(&m, &e) {
                        Some(x @ E::Mat(..)) => x,
                        Some(x) => {
                            cola.push(x);
                            continue;
                        }
                        None => return E::Undef,
                    },
                })
            }
            E::Pow(b, x) => junta(&mut p, *b, *x),
            e => junta(&mut p, e, n(1)),
        }
    }
    if num.es_cero() && !inf {
        return match mat {
            Some(E::Mat(r, c, _)) => E::Mat(r, c, vec![n(0); r * c]),
            // Cero conserva su valor aunque lleve unidades.
            _ => num,
        };
    }
    let mut v = vec![];
    let mut otra = false;
    for (b, x) in p {
        if x.es_cero() {
            continue;
        }
        let r = pow(b, x);
        match r {
            E::Undef => return E::Undef,
            E::Num(_) | E::Flt(_) => num = nmul(&num, &r),
            E::Mul(_) => {
                otra = true;
                v.push(r)
            }
            r => v.push(r),
        }
    }
    if otra {
        // Una potencia se ha separado en factores: se combina de nuevo.
        v.push(num);
        if let Some(m) = mat {
            v.push(m);
        }
        if inf {
            v.push(E::Inf);
        }
        return mul(v);
    }
    if inf {
        if num.es_cero() {
            return E::Undef;
        }
        if v.iter().all(E::positivo) {
            return if num.negativo() { E::Mul(vec![n(-1), E::Inf]) } else { E::Inf };
        }
        v.push(E::Inf);
    }
    if num.es_cero() {
        return num;
    }
    v.sort();
    let r = if v.is_empty() {
        num
    } else if num.es_uno() {
        if v.len() == 1 { v.pop().unwrap_or(E::Undef) } else { E::Mul(v) }
    } else {
        let r = if v.len() == 1 { v.pop().unwrap_or(E::Undef) } else { E::Mul(v) };
        con_coef(num, r)
    };
    let r = match mat {
        None => r,
        Some(E::Mat(a, b, w)) => E::Mat(a, b, if r.es_uno() { w } else { w.into_iter().map(|x| mul(vec![r.clone(), x])).collect() }),
        _ => E::Undef,
    };
    if lista.is_empty() { r } else { E::List(lista.into_iter().map(|x| mul(vec![r.clone(), x])).collect()) }
}
fn junta(p: &mut BTreeMap<E, E>, b: E, x: E) {
    match p.get_mut(&b) {
        Some(y) => *y = add(vec![y.clone(), x]),
        None => {
            p.insert(b, x);
        }
    }
}

/// Raíz entera exacta de orden k: a = r^k · s, con s sin potencias k-ésimas pequeñas.
fn extrae(a: &BigInt, k: u32) -> (BigInt, BigInt) {
    let r = a.nth_root(k);
    if r.pow(k) == *a {
        return (r, One::one());
    }
    let (mut f, mut s) = (BigInt::one(), a.clone());
    if a.bits() < 200 {
        for p in 2u32..2000 {
            let pk = BigInt::from(p).pow(k);
            if pk > s {
                break;
            }
            while (&s % &pk).is_zero() {
                s /= &pk;
                f *= p;
            }
        }
    }
    (f, s)
}

pub fn pow(b: E, e: E) -> E {
    if matches!(b, E::Undef) || matches!(e, E::Undef) {
        return E::Undef;
    }
    if e.es_cero() {
        return match b {
            E::Mat(r, c, _) if r == c => crate::matriz::identidad(r),
            E::Inf => E::Undef,
            _ => n(1),
        };
    }
    if e.es_uno() {
        return b;
    }
    if b.es_uno() {
        return b;
    }
    if b.es_cero() && b.es_num() {
        return if e.positivo() { n(0) } else if e.negativo() { E::Undef } else { E::Pow(b.into(), e.into()) };
    }
    if let E::List(v) = b {
        return E::List(v.into_iter().map(|x| pow(x, e.clone())).collect());
    }
    match (&b, &e) {
        (E::Num(x), E::Num(k)) if k.is_integer() => {
            let Some(k) = k.to_integer().to_i32() else { return E::Flt(qf(x).powf(qf(k))) };
            let bits = (x.numer().bits() + x.denom().bits()) * u64::from(k.unsigned_abs());
            if bits > 40_000 {
                return E::Flt(qf(x).powi(k));
            }
            return E::Num(num_traits::Pow::pow(x.clone(), k));
        }
        (E::Num(x), E::Num(k)) => {
            let Some(d) = k.denom().to_u32().filter(|d| *d <= 64) else { return E::Pow(b.into(), e.into()) };
            if x.is_negative() {
                if d == 2 {
                    let m = k.numer().to_i64().unwrap_or(1);
                    return mul(vec![pow(E::I, n(m)), pow(E::Num(-x.clone()), e.clone())]);
                }
                return E::Pow(b.into(), e.into());
            }
            // a^(p/d) = a^⌊p/d⌋ · a^(resto/d), y se saca lo que tenga raíz exacta.
            let ent = k.floor();
            let r = k - &ent;
            let (fa, sa) = extrae(x.numer(), d);
            let (fb, sb) = extrae(x.denom(), d);
            let rp = r.numer().to_u32().unwrap_or(1);
            let rd = r.denom().to_u32().unwrap_or(d);
            if rd != d {
                return E::Pow(b.into(), e.into());
            }
            let fuera = Q::new(fa.pow(rp), fb.pow(rp)) * num_traits::Pow::pow(x.clone(), ent.to_integer().to_i32().unwrap_or(0));
            // El denominador se racionaliza: (s/t)^(r/d) = (s·t^(d-1))^(r/d)/t^r.
            let dentro = &sa * sb.pow(d - 1);
            let fuera = fuera / Q::from_integer(sb.pow(rp));
            if dentro.is_one() {
                return E::Num(fuera);
            }
            let raiz = E::Pow(E::Num(Q::from_integer(dentro)).into(), E::Num(r).into());
            return if fuera.is_one() { raiz } else { E::Mul(vec![E::Num(fuera), raiz]) };
        }
        (x, y) if x.es_num() && y.es_num() => {
            let (x, y) = (x.f().unwrap_or(0.0), y.f().unwrap_or(0.0));
            let r = x.powf(y);
            if r.is_finite() {
                return E::Flt(r);
            }
            if x < 0.0 {
                let (m, a) = ((-x).powf(y), std::f64::consts::PI * y);
                return add(vec![E::Flt(m * a.cos()), mul(vec![E::Flt(m * a.sin()), E::I])]);
            }
            return if r.is_infinite() { E::Undef } else { E::Flt(r) };
        }
        (E::I, k) if k.entero().is_some() => {
            return match k.entero().unwrap_or(0).rem_euclid(4) {
                0 => n(1),
                1 => E::I,
                2 => n(-1),
                _ => E::Mul(vec![n(-1), E::I]),
            };
        }
        (E::Inf, k) if k.es_num() => return if k.negativo() { n(0) } else { E::Inf },
        (E::Eul, E::Inf) => return E::Inf,
        (E::Eul, E::Mul(v)) if v.len() == 2 && v[1] == E::Inf && v[0].es_num() => return if v[0].negativo() { n(0) } else { E::Inf },
        // e^(k·iπ) exacto y e^(ln x) = x.
        (E::Eul, E::Fn(f, a)) if f == "ln" => return a[0].clone(),
        (E::Eul, E::Mul(v)) if v.len() == 2 && matches!(&v[1],E::Fn(f,_) if f=="ln") => {
            if let E::Fn(_, a) = &v[1] {
                return pow(a[0].clone(), v[0].clone());
            }
        }
        (E::Eul, _) if e.alguno(&|x| *x == E::I) => {
            let k = div(e.clone(), mul(vec![E::I, E::Pi]));
            if k.es_num() {
                let a = mul(vec![k, E::Pi]);
                let (c, s) = (func("cos", vec![a.clone()]), func("sin", vec![a]));
                if !matches!(c, E::Fn(..)) && !matches!(s, E::Fn(..)) {
                    return add(vec![c, mul(vec![E::I, s])]);
                }
            }
        }
        (E::Mat(..), k) => {
            return match k.entero() {
                Some(k) => crate::matriz::potencia(&b, k).unwrap_or(E::Undef),
                None => E::Undef,
            };
        }
        _ => {}
    }
    match b {
        E::Pow(x, k) => {
            if e.entero().is_some() || x.positivo() {
                return pow(*x, mul(vec![*k, e]));
            }
            // √(x²) = |x|
            if let (Some(k), E::Num(r)) = (k.entero(), &e)
                && k % 2 == 0
            {
                let t = Q::from_integer(k.into()) * r;
                return pow(func("abs", vec![*x]), E::Num(t));
            }
            E::Pow(E::Pow(x, k).into(), e.into())
        }
        E::Mul(v) if e.entero().is_some() => mul(v.into_iter().map(|x| pow(x, e.clone())).collect()),
        E::Mul(v) if e.es_num() => {
            let (mut fuera, mut dentro) = (vec![], vec![]);
            for x in v {
                let par = matches!(&x,E::Pow(_,k) if k.entero().is_some_and(|k|k%2==0));
                if x.positivo() || par {
                    fuera.push(pow(x, e.clone()))
                } else if x.negativo() && !x.es_uno() && x != n(-1) {
                    dentro.push(n(-1));
                    fuera.push(pow(neg(x), e.clone()));
                } else {
                    dentro.push(x)
                }
            }
            if fuera.is_empty() {
                return E::Pow(E::Mul(dentro).into(), e.into());
            }
            let d = mul(dentro);
            if d.es_uno() {
                return mul(fuera);
            }
            fuera.push(if d.es_num() { pow(d, e) } else { E::Pow(d.into(), e.into()) });
            mul(fuera)
        }
        E::Add(v) if e == n(-1) || e.es_num() => {
            // Contenido numérico fuera: 1/(2x+2) = 1/2 · 1/(x+1).
            let c = contenido(&v);
            if !c.is_one() && (e.entero().is_some() || c.is_positive()) {
                let r = add(v.into_iter().map(|t| mul(vec![E::Num(c.recip()), t])).collect());
                return mul(vec![pow(E::Num(c), e.clone()), E::Pow(r.into(), e.into())]);
            }
            E::Pow(E::Add(v).into(), e.into())
        }
        b => E::Pow(b.into(), e.into()),
    }
}
/// Mayor racional positivo que divide a todos los coeficientes.
pub fn contenido(v: &[E]) -> Q {
    let (mut a, mut b) = (BigInt::zero(), BigInt::one());
    for t in v {
        let E::Num(c) = coef(t).0 else { return Q::one() };
        a = num_integer::Integer::gcd(&a, c.numer());
        b = num_integer::Integer::lcm(&b, c.denom());
    }
    if a.is_zero() { Q::one() } else { Q::new(a, b) }
}

pub fn sqrt(e: E) -> E {
    pow(e, q(1, 2))
}
pub fn exp(e: E) -> E {
    pow(E::Eul, e)
}
pub fn ln(e: E) -> E {
    func("ln", vec![e])
}
pub fn rel(op: Op, a: E, b: E) -> E {
    if a == b && !a.alguno(&|e| matches!(e, E::Undef)) {
        return E::Bool(matches!(op, Op::Ig | Op::MenIg | Op::MayIg));
    }
    if let (E::Str(_), E::Str(_)) = (&a, &b) {
        return E::Bool(op == Op::Dist);
    }
    if let (E::Mat(r, c, v), E::Mat(s, d, w)) = (&a, &b)
        && op == Op::Ig
    {
        return if (r, c) != (s, d) { E::Bool(false) } else { y(v.iter().zip(w).map(|(x, z)| rel(op, x.clone(), z.clone())).collect()) };
    }
    let d = sub(a.clone(), b.clone());
    if d.simbolos().is_empty() && !matches!(d, E::Mat(..) | E::Undef) {
        if let Some(x) = crate::numerico::real_si(&d) {
            let escala = crate::numerico::real_si(&a).unwrap_or(0.0).abs().max(crate::numerico::real_si(&b).unwrap_or(0.0).abs());
            let exacto = matches!((&a, &b), (E::Num(_), E::Num(_)));
            let x = if !exacto && x.abs() <= 1e-12 * escala { 0.0 } else { x };
            return E::Bool(op.cumple(x.partial_cmp(&0.0).unwrap_or(Ordering::Equal)));
        }
        if matches!(op, Op::Ig | Op::Dist)
            && let Some(z) = crate::numerico::complejo(&d)
        {
            return E::Bool((z.abs() < 1e-12) == (op == Op::Ig));
        }
    }
    E::Rel(op, a.into(), b.into())
}
pub fn y(v: Vec<E>) -> E {
    let mut r = vec![];
    for e in v {
        match e {
            E::Bool(false) => return E::Bool(false),
            E::Bool(true) => {}
            E::And(w) => r.extend(w),
            e => {
                if !r.contains(&e) {
                    r.push(e)
                }
            }
        }
    }
    match r.len() {
        0 => E::Bool(true),
        1 => r.remove(0),
        _ => E::And(r),
    }
}
pub fn o(v: Vec<E>) -> E {
    let mut r = vec![];
    for e in v {
        match e {
            E::Bool(true) => return E::Bool(true),
            E::Bool(false) => {}
            E::Or(w) => r.extend(w),
            e => {
                if !r.contains(&e) {
                    r.push(e)
                }
            }
        }
    }
    match r.len() {
        0 => E::Bool(false),
        1 => r.remove(0),
        _ => E::Or(r),
    }
}
pub fn no(e: E) -> E {
    match e {
        E::Bool(b) => E::Bool(!b),
        E::Rel(o, a, b) => E::Rel(o.negado(), a, b),
        E::Not(a) => *a,
        E::And(v) => o(v.into_iter().map(no).collect()),
        E::Or(v) => y(v.into_iter().map(no).collect()),
        e => E::Not(e.into()),
    }
}
pub fn casos(v: Vec<(E, E)>) -> E {
    let mut r = vec![];
    for (a, c) in v {
        match c {
            E::Bool(false) => {}
            E::Bool(true) => {
                if r.is_empty() {
                    return a;
                }
                r.push((a, c));
                break;
            }
            c => r.push((a, c)),
        }
    }
    if r.is_empty() { E::Undef } else { E::Cases(r) }
}

/// sen(k·π/12) exacto para k entero.
fn seno12(k: i64) -> E {
    let k = k.rem_euclid(24);
    if k > 12 {
        return neg(seno12(k - 12));
    }
    let k = if k > 6 { 12 - k } else { k };
    let (r2, r6) = (sqrt(n(2)), sqrt(n(6)));
    match k {
        0 => n(0),
        1 => mul(vec![q(1, 4), sub(r6, r2)]),
        2 => q(1, 2),
        3 => mul(vec![q(1, 2), r2]),
        4 => mul(vec![q(1, 2), sqrt(n(3))]),
        5 => mul(vec![q(1, 4), add(vec![r6, r2])]),
        _ => n(1),
    }
}

pub fn func(f: &str, mut a: Vec<E>) -> E {
    if a.iter().any(|e| matches!(e, E::Undef)) {
        return E::Undef;
    }
    if a.len() != 1 {
        return E::Fn(f.into(), a);
    }
    let x = a.remove(0);
    if let E::Flt(v) = x
        && let Some(z) = crate::numerico::funcion(f, crate::numerico::C::r(v))
    {
        return crate::numerico::de_c(z);
    }
    if let E::List(v) = x {
        return E::List(v.into_iter().map(|e| func(f, vec![e])).collect());
    }
    // Las funciones escalares se aplican elemento a elemento a los vectores.
    if let E::Mat(r, c, v) = &x
        && matches!(f, "sin" | "cos" | "tan" | "ln" | "abs" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "floor" | "ceil" | "sign")
    {
        return E::Mat(*r, *c, v.iter().map(|e| func(f, vec![e.clone()])).collect());
    }
    let k12 = |x: &E| div(mul(vec![n(12), x.clone()]), E::Pi).entero();
    match f {
        "sin" => {
            if let Some(k) = k12(&x) {
                return seno12(k);
            }
            if x.negativo() {
                return neg(func("sin", vec![neg(x)]));
            }
            if let E::Fn(g, b) = &x {
                match g.as_str() {
                    "asin" => return b[0].clone(),
                    "acos" => return sqrt(sub(n(1), pow(b[0].clone(), n(2)))),
                    _ => {}
                }
            }
        }
        "cos" => {
            if let Some(k) = k12(&x) {
                return seno12(k + 6);
            }
            if x.negativo() {
                return func("cos", vec![neg(x)]);
            }
            if let E::Fn(g, b) = &x {
                match g.as_str() {
                    "acos" => return b[0].clone(),
                    "asin" => return sqrt(sub(n(1), pow(b[0].clone(), n(2)))),
                    _ => {}
                }
            }
        }
        "tan" => {
            if let Some(k) = k12(&x) {
                let c = seno12(k + 6);
                return if c.es_cero() { E::Undef } else { crate::polinomio::racionaliza(&div(seno12(k), c)) };
            }
            if x.negativo() {
                return neg(func("tan", vec![neg(x)]));
            }
            if let E::Fn(g, b) = &x
                && g == "atan"
            {
                return b[0].clone();
            }
        }
        "asin" | "acos" => {
            for k in -6..=6i64 {
                if seno12(k) == x {
                    let a = mul(vec![q(k, 12), E::Pi]);
                    return if f == "asin" { a } else { sub(mul(vec![q(1, 2), E::Pi]), a) };
                }
            }
        }
        "atan" => {
            if x == E::Inf {
                return mul(vec![q(1, 2), E::Pi]);
            }
            if x.negativo() {
                return neg(func("atan", vec![neg(x)]));
            }
            for k in 0..6 {
                if func("tan", vec![mul(vec![q(k, 12), E::Pi])]) == x {
                    return mul(vec![q(k, 12), E::Pi]);
                }
            }
        }
        "sinh" | "tanh" | "asinh" | "atanh" | "erf" if x.es_cero() => return n(0),
        "sinh" | "tanh" | "asinh" | "atanh" | "erf" if x.negativo() => return neg(func(f, vec![neg(x)])),
        "tanh" | "erf" if x == E::Inf => return n(1),
        "sinh" | "cosh" if x == E::Inf => return E::Inf,
        "cosh" if x.es_cero() => return n(1),
        "cosh" if x.negativo() => return func("cosh", vec![neg(x)]),
        "ln" => {
            match &x {
                e if e.es_uno() => return n(0),
                e if e.es_cero() => return E::Mul(vec![n(-1), E::Inf]),
                E::Eul => return n(1),
                E::Inf => return E::Inf,
                E::Pow(b, k) if b.positivo() => return mul(vec![(**k).clone(), ln((**b).clone())]),
                E::Num(v) if v.numer().is_one() && v.is_positive() => return neg(ln(E::Num(v.recip()))),
                E::Num(v) if v.is_negative() => return add(vec![ln(neg(x)), mul(vec![E::I, E::Pi])]),
                E::Mul(v) if v.iter().all(E::positivo) && !x.con_unidades() => return add(v.iter().map(|e| ln(e.clone())).collect()),
                _ => {}
            }
        }
        "abs" => {
            if x == E::I {
                return n(1);
            }
            if x.positivo() || x.es_cero() {
                return x;
            }
            if x.negativo() && x.simbolos().is_empty() {
                return neg(x);
            }
            if matches!(&x,E::Fn(g,_) if g=="abs") {
                return x;
            }
            if x.alguno(&|e| *e == E::I)
                && x.simbolos().is_empty()
                && let Some((r, i)) = crate::funciones::partes(&x)
            {
                return sqrt(add(vec![pow(r, n(2)), pow(i, n(2))]));
            }
            if x.simbolos().is_empty()
                && !matches!(x, E::Mat(..))
                && let Some(v) = crate::numerico::real_si(&x)
            {
                return if v < 0.0 { neg(x) } else { x };
            }
            if let E::Mul(v) = &x {
                let (p, r): (Vec<E>, Vec<E>) = v.iter().cloned().partition(|e| e.positivo() || e.es_num());
                if !p.is_empty() {
                    let mut p: Vec<E> = p.into_iter().map(|e| if e.negativo() { neg(e) } else { e }).collect();
                    p.push(E::Fn("abs".into(), vec![mul(r)]));
                    return mul(p);
                }
            }
            if let E::Pow(b, k) = &x
                && k.entero().is_some_and(|k| k % 2 == 0)
            {
                return E::Pow(b.clone(), k.clone());
            }
        }
        "sign" => {
            if let Some(v) = crate::numerico::real_si(&x) {
                return n(if v > 0.0 { 1 } else if v < 0.0 { -1 } else { 0 });
            }
        }
        "floor" | "ceil" | "round" | "trunc" => {
            if let E::Num(v) = &x {
                return E::Num(match f {
                    "floor" => v.floor(),
                    "ceil" => v.ceil(),
                    "round" => v.round(),
                    _ => v.trunc(),
                });
            }
            if !x.con_unidades()
                && let Some(v) = crate::numerico::real_si(&x)
            {
                let v = match f {
                    "floor" => v.floor(),
                    "ceil" => v.ceil(),
                    "round" => v.round(),
                    _ => v.trunc(),
                };
                return if v.abs() < 1e15 { n(v as i64) } else { E::Flt(v) };
            }
        }
        "factorial" => {
            if let Some(k) = x.entero()
                && (0..=2000).contains(&k)
            {
                let mut r = BigInt::one();
                for i in 2..=k {
                    r *= i;
                }
                return E::Num(Q::from_integer(r));
            }
            if x.entero().is_some_and(|k| k < 0) {
                return E::Undef;
            }
        }
        "gamma" => {
            if let Some(k) = x.entero() {
                return if k > 0 { func("factorial", vec![n(k - 1)]) } else { E::Undef };
            }
            // Γ(1/2) = √π y Γ(x) = (x−1)·Γ(x−1).
            if let E::Num(v) = &x
                && v.denom() == &BigInt::from(2)
                && v.abs() < Q::from_integer(60.into())
            {
                if x == q(1, 2) {
                    return sqrt(E::Pi);
                }
                return if v.is_positive() {
                    let m = sub(x, n(1));
                    mul(vec![m.clone(), func("gamma", vec![m])])
                } else {
                    div(func("gamma", vec![add(vec![x.clone(), n(1)])]), x)
                };
            }
        }
        _ => {}
    }
    E::Fn(f.into(), vec![x])
}
