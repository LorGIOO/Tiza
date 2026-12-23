//! Escribe expresiones en LaTeX, tanto las calculadas como las leídas.
use crate::expr::*;
use crate::unidades;

#[derive(Clone, Debug, PartialEq)]
pub struct Formato {
    /// Decimales como máximo.
    pub dec: usize,
    /// Coma decimal en vez de punto.
    pub coma: bool,
    /// Separador de miles.
    pub miles: Miles,
    /// «sen» en vez de «sin».
    pub sen: bool,
    /// Mantiene los ceros finales.
    pub fijos: bool,
    /// Sumandos de menor a mayor grado (desarrollos en serie).
    pub asc: bool,
    pub modo: Modo,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Miles {
    #[default]
    Nada,
    Espacio,
    Punto,
    Coma,
}
/// Pone los separadores a un número ya escrito con punto decimal y sin nada más.
fn separa(s: &str, f: &Formato) -> String {
    let (ent, frac) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    // El mismo signo no puede hacer de las dos cosas.
    let sep = match f.miles {
        Miles::Espacio => "\\,",
        Miles::Punto if f.coma => ".",
        Miles::Coma if !f.coma => "{,}",
        _ => "",
    };
    let (sg, cifras) = ent.strip_prefix('-').map_or(("", ent), |x| ("-", x));
    let n = cifras.len();
    let mut o = String::from(sg);
    for (i, c) in cifras.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            o.push_str(sep);
        }
        o.push(c);
    }
    if let Some(b) = frac {
        o.push_str(if f.coma { "{,}" } else { "." });
        o.push_str(b);
    }
    o
}
/// Cómo se escribe un número.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Modo {
    #[default]
    Normal,
    Cientifico,
    /// Exponentes múltiplos de tres.
    Ingenieria,
    Porcentaje,
    Fraccion,
    /// Entero más fracción: 2 1/3.
    Mixta,
    /// Raíces, π y fracciones sin pasar a decimales.
    Exacto,
    /// Grados, minutos y segundos.
    Gms,
    Hex,
    Binario,
}
impl Default for Formato {
    fn default() -> Self {
        Formato { dec: 4, coma: true, miles: Miles::Nada, sen: true, fijos: false, asc: false, modo: Modo::Normal }
    }
}

pub fn numero(v: f64, f: &Formato) -> String {
    if v.is_nan() {
        return "?".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "\\infty ".into() } else { "-\\infty ".into() };
    }
    let a = v.abs();
    let recorta = |s: String| -> String {
        if f.fijos || !s.contains('.') { s } else { s.trim_end_matches('0').trim_end_matches('.').to_string() }
    };
    let pinta = |s: String| separa(&s, f);
    let pot = |m: f64, e: i32| {
        let m = recorta(format!("{:.*}", f.dec, m));
        if e == 0 { pinta(m) } else { format!("{}\\cdot 10^{{{e}}}", pinta(m)) }
    };
    match f.modo {
        Modo::Cientifico if a != 0.0 => {
            let s = format!("{:.*e}", f.dec, v);
            let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
            return format!("{}\\cdot 10^{{{e}}}", pinta(recorta(m.to_string())));
        }
        Modo::Ingenieria if a != 0.0 => {
            let e = (a.log10().floor() as i32).div_euclid(3) * 3;
            return pot(v / 10f64.powi(e), e);
        }
        Modo::Porcentaje => return format!("{}\\,\\%", numero(v * 100.0, &Formato { modo: Modo::Normal, ..f.clone() })),
        Modo::Fraccion | Modo::Exacto | Modo::Mixta => {
            if let Some((p, q)) = fraccion(a) {
                let sg = if v < 0.0 { "-" } else { "" };
                return match (q, f.modo) {
                    (1, _) => format!("{sg}{p}"),
                    (_, Modo::Mixta) if p > q => format!("{sg}{}\\,\\frac{{{}}}{{{q}}}", p / q, p % q),
                    _ => format!("{sg}\\frac{{{p}}}{{{q}}}"),
                };
            }
        }
        Modo::Gms => {
            let seg = 10f64.powi(f.dec as i32);
            let t = (a * 3600.0 * seg).round() / seg;
            let (g, r) = ((t / 3600.0).floor(), t % 3600.0);
            return format!("{}{g}^{{\\circ }}\\,{}'\\,{}''", if v < 0.0 { "-" } else { "" }, (r / 60.0).floor(), pinta(recorta(format!("{:.*}", f.dec, r % 60.0))));
        }
        Modo::Hex | Modo::Binario if v.fract() == 0.0 && a < 9e15 => {
            let k = a as u64;
            let (s, b) = if f.modo == Modo::Hex { (format!("{k:X}"), 16) } else { (format!("{k:b}"), 2) };
            return format!("{}\\mathrm{{{s}}}_{{{b}}}", if v < 0.0 { "-" } else { "" });
        }
        _ => {}
    }
    // Cifras que se perderían con tan pocos decimales.
    let peq = 10f64.powi(-(f.dec as i32).max(1));
    if a != 0.0 && (a >= 1e9 || a < peq) {
        let s = format!("{:.*e}", f.dec, v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = recorta(m.to_string());
        let p = format!("10^{{{e}}}");
        return if m == "1" { p } else if m == "-1" { format!("-{p}") } else { format!("{}\\cdot {p}", pinta(m)) };
    }
    let s = recorta(format!("{:.*}", f.dec, v));
    pinta(if s == "-0" { "0".into() } else { s })
}
/// Fracción sencilla que da ese valor, si la hay.
fn fraccion(a: f64) -> Option<(u64, u64)> {
    if a > 1e12 {
        return None;
    }
    let (mut h0, mut h1, mut k0, mut k1) = (0u64, 1u64, 1u64, 0u64);
    let mut x = a;
    for _ in 0..24 {
        let t = x.floor();
        let (h, k) = (h1.checked_mul(t as u64)?.checked_add(h0)?, k1.checked_mul(t as u64)?.checked_add(k0)?);
        if k > 100_000 {
            return None;
        }
        (h0, h1, k0, k1) = (h1, h, k1, k);
        if (a - h as f64 / k as f64).abs() <= 1e-12 * (1.0 + a) {
            return Some((h, k));
        }
        x = 1.0 / (x - t);
    }
    None
}
fn exacto(x: &Q, f: &Formato) -> String {
    if x.is_integer() {
        return separa(&x.to_integer().to_string(), f);
    }
    let neg = x < &Q::default();
    let a = if neg { -x.clone() } else { x.clone() };
    format!("{}\\frac{{{}}}{{{}}}", if neg { "-" } else { "" }, a.numer(), a.denom())
}
/// Número tal como se escribió: decimal si tiene desarrollo finito corto.
fn escrito(x: &Q, f: &Formato) -> String {
    if x.is_integer() {
        let s = x.to_integer().to_string();
        return if s.len() > 12 { numero(qf(x), f) } else { s };
    }
    let mut d = x.denom().clone();
    for p in [2u32, 5] {
        while (&d % p) == 0.into() {
            d /= p;
        }
    }
    if d == 1.into() {
        let v = qf(x);
        let s = format!("{v}");
        if s.len() < 12 {
            return if f.coma { s.replace('.', "{,}") } else { s };
        }
        return numero(v, f);
    }
    exacto(x, f)
}

/// Nombre de variable con griegas, subíndices y marcas.
pub fn nombre(s: &str) -> String {
    let primas = s.chars().rev().take_while(|c| *c == '\'').count();
    let s = &s[..s.len() - primas];
    let cola = "'".repeat(primas);
    let (b, sub) = s.split_once('_').map_or((s, None), |(a, b)| (a, Some(b)));
    let base = uno(b);
    match sub {
        Some(t) => format!("{base}_{{{}}}{cola}", if t.chars().count() > 1 && t.chars().all(|c| c.is_alphabetic() || c == '_') { format!("\\text{{{}}}", t.replace('_', " ")) } else { t.replace('_', "\\_") }),
        None => format!("{base}{cola}"),
    }
}
fn uno(b: &str) -> String {
    if let Some(m) = b.chars().last().and_then(crate::lector::marca) {
        let r: String = b.chars().take(b.chars().count() - 1).collect();
        return format!("\\{m}{{{}}}", uno(&r));
    }
    if let Some(g) = crate::lector::griega(b) {
        return format!("\\{g} ");
    }
    let mut c = b.chars();
    if let Some(p) = c.next()
        && let Some(g) = crate::lector::griega(&p.to_string())
    {
        return format!("\\{g} {}", c.as_str());
    }
    b.to_string()
}
fn func_tex(f: &str, x: &Formato) -> String {
    match f {
        "sin" if x.sen => "\\operatorname{sen}".into(),
        "tan" if x.sen => "\\operatorname{tan}".into(),
        "asin" => format!("\\operatorname{{{}}}", if x.sen { "arcsen" } else { "arcsin" }),
        "acos" => "\\arccos ".into(),
        "atan" => "\\arctan ".into(),
        "sinh" if x.sen => "\\operatorname{senh}".into(),
        "sin" | "cos" | "tan" | "ln" | "sinh" | "cosh" | "tanh" | "det" | "max" | "min" | "log" | "arg" | "sec" | "csc" | "cot" | "coth" => format!("\\{f} "),
        f => format!("\\operatorname{{{f}}}"),
    }
}

/// Unidades como \frac{kN}{m^{2}}.
pub fn unidades_tex(v: &[(String, i64)]) -> String {
    let u = |s: &str| if s == "%" { "\\%".to_string() } else if s.starts_with('°') { format!("^{{\\circ }}{}", if s.len() > 2 { format!("\\mathrm{{{}}}", &s[2..]) } else { String::new() }) } else if let Some(r) = s.strip_prefix('μ') { format!("\\mu \\mathrm{{{r}}}") } else if s == "Ω" { "\\Omega ".into() } else if let Some(r) = s.strip_suffix('Ω') { format!("\\mathrm{{{r}}}\\Omega ") } else { format!("\\mathrm{{{s}}}") };
    let p = |v: Vec<&(String, i64)>, sg: i64| v.iter().map(|(s, k)| if k * sg == 1 { u(s) } else { format!("{}^{{{}}}", u(s), k * sg) }).collect::<Vec<_>>().join("\\cdot ");
    let (a, b): (Vec<_>, Vec<_>) = v.iter().partition(|x| x.1 > 0);
    match (a.is_empty(), b.is_empty()) {
        (true, true) => String::new(),
        (false, true) => p(a, 1),
        (true, false) => p(b, 1),
        _ => format!("\\frac{{{}}}{{{}}}", p(a, 1), p(b, -1)),
    }
}

fn par(s: String) -> String {
    format!("\\left({s}\\right)")
}
fn prod_tex(v: &[(String, bool)]) -> String {
    // (texto, empieza por cifra): entre dos números hace falta el punto.
    let mut s = String::new();
    for (i, (t, cifra)) in v.iter().enumerate() {
        if i > 0 {
            s.push_str(if *cifra { "\\cdot " } else { "\\," });
        }
        s.push_str(t);
    }
    s
}
/// Grado total, para ordenar los sumandos de mayor a menor.
fn grado(e: &E) -> f64 {
    match e {
        E::Sym(_) => 1.0,
        E::Pow(b, k) => {
            if matches!(**b, E::Sym(_)) {
                k.f().unwrap_or(0.5)
            } else {
                grado(b) * k.f().unwrap_or(1.0)
            }
        }
        E::Mul(v) => v.iter().map(grado).sum(),
        E::Fn(..) => 0.4,
        E::Add(v) => v.iter().map(grado).fold(0.0, f64::max),
        _ => 0.0,
    }
}

pub fn tex(e: &E, f: &Formato) -> String {
    nivel(e, f, 0)
}
fn nivel(e: &E, f: &Formato, min: u8) -> String {
    let (s, p) = pinta(e, f);
    if p < min { par(s) } else { s }
}
const SUMA: u8 = 3;
const PROD: u8 = 4;
const POT: u8 = 5;
const AT: u8 = 6;

fn pinta(e: &E, f: &Formato) -> (String, u8) {
    let t = |e: &E| tex(e, f);
    match e {
        E::Num(x) => {
            let neg = x < &Q::default();
            (exacto(x, f), if neg { SUMA } else if x.is_integer() { AT } else { PROD })
        }
        E::Flt(v) => {
            let s = numero(*v, f);
            let p = if *v < 0.0 { SUMA } else if s.contains("\\cdot") { PROD } else { AT };
            (s, p)
        }
        E::Base(i) => (format!("\\mathrm{{{}}}", ["m", "kg", "s", "A", "K", "mol", "cd"].get(*i as usize).unwrap_or(&"?")), AT),
        E::Pi => ("\\pi ".into(), AT),
        E::Eul => ("e".into(), AT),
        E::I => ("i".into(), AT),
        E::Inf => ("\\infty ".into(), AT),
        E::Sym(s) => (nombre(s), AT),
        E::Str(s) => (format!("\\text{{{s}}}"), AT),
        E::Bool(b) => (format!("\\text{{{}}}", if *b { "True" } else { "False" }), AT),
        E::Undef => ("\\text{no definido}".into(), AT),
        E::Pow(b, k) => {
            if let E::Num(q) = &**k {
                if *q.numer() == 1.into() && !q.is_integer() {
                    return (if *q.denom() == 2.into() { format!("\\sqrt{{{}}}", t(b)) } else { format!("\\sqrt[{}]{{{}}}", q.denom(), t(b)) }, AT);
                }
                if q < &Q::default() {
                    let d = pow((**b).clone(), E::Num(-q.clone()));
                    return (format!("\\frac{{1}}{{{}}}", t(&d)), PROD);
                }
            }
            // sen²x
            if let (E::Fn(g, a), Some(m)) = (&**b, k.entero())
                && m > 1
                && matches!(g.as_str(), "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh" | "ln")
            {
                return (format!("{}^{{{m}}}\\left({}\\right)", func_tex(g, f).trim_end(), t(&a[0])), AT);
            }
            // (x) escrito entre paréntesis no se repite.
            let b = nivel(b, f, AT);
            (format!("{b}^{{{}}}", t(k)), POT)
        }
        E::Mul(v) => producto(v, f),
        E::Add(v) => {
            let mut v: Vec<&E> = v.iter().collect();
            if v.iter().any(|e| grado(e) > 0.0) && !v.iter().any(|e| matches!(e, E::Fn(g, _) if g == "neg" || g == "val" || g == "ud" || g == "par" || g == "div")) {
                v.sort_by(|a, b| if f.asc { grado(a).total_cmp(&grado(b)) } else { grado(b).total_cmp(&grado(a)) });
                // Un sumando positivo delante evita empezar por un signo menos.
                if !f.asc
                    && v[0].negativo()
                    && grado(v[0]) < 1.0
                    && let Some(i) = v.iter().position(|e| !e.negativo())
                {
                    let x = v.remove(i);
                    v.insert(0, x);
                }
            }
            (sumandos(&v, f), SUMA)
        }
        E::Rel(o, a, b) => {
            let s = match o {
                Op::Ig => "=",
                Op::Dist => "\\neq ",
                Op::Men => "<",
                Op::MenIg => "\\leq ",
                Op::May => ">",
                Op::MayIg => "\\geq ",
            };
            (format!("{}{s}{}", t(a), t(b)), 2)
        }
        E::And(v) => {
            // a < x ∧ x ≤ b se escribe seguido.
            if let [E::Rel(o, a, x), E::Rel(p, y, b)] = v.as_slice()
                && x == y
                && !matches!(o, Op::Ig | Op::Dist)
                && !matches!(p, Op::Ig | Op::Dist)
            {
                let s = pinta(&E::Rel(*p, x.clone(), b.clone()), f).0;
                let r = pinta(&E::Rel(*o, a.clone(), E::Str(String::new()).into()), f).0;
                return (format!("{}{s}", r.trim_end_matches("\\text{}")), 2);
            }
            (v.iter().map(|e| nivel(e, f, 2)).collect::<Vec<_>>().join("\\,\\land \\,"), 1)
        }
        E::Or(v) => (v.iter().map(|e| nivel(e, f, 1)).collect::<Vec<_>>().join("\\,\\lor \\,"), 0),
        E::Not(a) => (format!("\\neg {}", nivel(a, f, AT)), 2),
        E::Cases(v) => {
            let k = v.len();
            let fil: Vec<String> = v
                .iter()
                .enumerate()
                .map(|(i, (a, c))| if *c == E::Bool(true) && i + 1 == k { format!("{}&\\text{{else}}", t(a)) } else { format!("{}&\\text{{if }}{}", t(a), t(c)) })
                .collect();
            (format!("\\begin{{cases}}{}\\end{{cases}}", fil.join("\\\\")), AT)
        }
        E::Mat(_, c, v) => {
            let fil: Vec<String> = v.chunks((*c).max(1)).map(|r| r.iter().map(t).collect::<Vec<_>>().join("&")).collect();
            (format!("\\begin{{bmatrix}}{}\\end{{bmatrix}}", fil.join("\\\\")), AT)
        }
        E::List(v) => (format!("\\left\\{{{}\\right\\}}", v.iter().map(t).collect::<Vec<_>>().join(";\\,")), AT),
        E::Prog(_) => ("\\text{programa}".into(), AT),
        E::Fn(g, a) => funcion(g, a, f),
    }
}
fn sumandos(v: &[&E], f: &Formato) -> String {
    let mut s = String::new();
    for (i, e) in v.iter().enumerate() {
        let (mut x, p) = pinta(e, f);
        if p < SUMA || p == SUMA && matches!(e, E::Add(_)) {
            x = par(x);
        }
        if i > 0 && !x.starts_with('-') {
            s.push('+');
        }
        s.push_str(&x);
    }
    s
}
fn producto(v: &[E], f: &Formato) -> (String, u8) {
    let crudo = v.iter().any(|e| matches!(e,E::Fn(g,_) if matches!(g.as_str(),"val"|"ud"|"par"|"div"|"neg"|"sqrt"|"llama"|"idx")));
    if crudo {
        // Tal como se escribió.
        let mut s = String::new();
        for (i, e) in v.iter().enumerate() {
            let ud = matches!(e,E::Fn(g,_) if g=="ud");
            if i > 0 {
                s.push_str(if ud && !matches!(&v[i-1],E::Fn(g,_) if g=="ud") { "\\," } else { "\\cdot " });
            }
            let (x, p) = pinta(e, f);
            s.push_str(&if p < PROD { par(x) } else { x });
        }
        return (s, PROD);
    }
    let (mut num, mut den, mut neg) = (vec![], vec![], false);
    let mut cn = n(1);
    let mut cd = n(1);
    for e in v {
        match e {
            E::Num(q) => {
                let mut q = q.clone();
                if q < Q::default() {
                    neg = !neg;
                    q = -q;
                }
                cn = E::Num(Q::from_integer(q.numer().clone()));
                cd = E::Num(Q::from_integer(q.denom().clone()));
            }
            E::Flt(x) => {
                if *x < 0.0 {
                    neg = !neg;
                }
                cn = E::Flt(x.abs());
            }
            E::Pow(b, k) if k.es_num() && k.negativo() => den.push(crate::expr::pow((**b).clone(), crate::expr::neg((**k).clone()))),
            e => num.push(e.clone()),
        }
    }
    // En un producto simbólico cada factor va por nombre; los números delante.
    num.sort_by_key(|e| match e {
        E::Pi | E::Pow(_, _) if e.simbolos().is_empty() => 0,
        E::Add(_) => 3,
        E::Fn(..) => 4,
        E::I => 2,
        _ => 1,
    });
    let lado = |c: &E, w: &[E]| -> String {
        let solo = w.is_empty();
        let mut r: Vec<(String, bool)> = vec![];
        if !c.es_uno() || solo {
            r.push((tex(c, f), true));
        }
        for e in w {
            let (s, p) = pinta(e, f);
            let s = if p < PROD || p == PROD && w.len() + r.len() > 1 && !s.starts_with("\\frac") { par(s) } else { s };
            let cifra = s.starts_with(|c: char| c.is_ascii_digit()) || s.starts_with("\\frac");
            r.push((s, cifra));
        }
        if r.len() == 1 {
            // Un solo factor dentro de la fracción no necesita paréntesis.
            if let [e] = w {
                return tex(e, f);
            }
        }
        prod_tex(&r)
    };
    let sg = if neg { "-" } else { "" };
    if den.is_empty() && cd.es_uno() {
        // Un único factor suma: -(a+b).
        let s = if cn.es_uno() && num.len() == 1 { nivel(&num[0], f, PROD) } else { lado(&cn, &num) };
        return (format!("{sg}{s}"), if neg { SUMA } else { PROD });
    }
    // 1/2·x se escribe x/2 si el resto es sencillo.
    let a = lado(&cn, &num);
    (format!("{sg}\\frac{{{a}}}{{{}}}", lado(&cd, &den)), if neg { SUMA } else { PROD })
}
fn funcion(g: &str, a: &[E], f: &Formato) -> (String, u8) {
    let t = |e: &E| tex(e, f);
    let lista = |a: &[E]| a.iter().map(t).collect::<Vec<_>>().join(";\\,");
    let s = match (g, a) {
        ("val", [v]) => {
            let s = valor(v, &[], f);
            // Los negativos sustituidos van entre paréntesis.
            let p = if s.starts_with('-') { SUMA } else if s.contains("\\,") || s.contains("\\cdot") { PROD } else { AT };
            return (s, p);
        }
        ("val", [v, E::List(us)]) => {
            let us: Vec<String> = us.iter().filter_map(|u| if let E::Str(s) = u { Some(s.clone()) } else { None }).collect();
            let s = valor(v, &us, f);
            let p = if s.starts_with('-') { SUMA } else if s.contains("\\,") { PROD } else { AT };
            return (s, p);
        }
        ("lit", [E::Num(x)]) => return (escrito(x, f), AT),
        ("ud", [E::Str(s)]) => return (unidades_tex(&[(s.clone(), 1)]), AT),
        ("par", [x]) => {
            // Un paréntesis alrededor de un solo valor sobra.
            let (s, p) = pinta(x, f);
            return if p >= AT { (s, p) } else { (par(s), AT) };
        }
        ("neg", [x]) => return (format!("-{}", nivel(x, f, PROD)), SUMA),
        ("div", [x, y]) => return (format!("\\frac{{{}}}{{{}}}", t(x), t(y)), PROD),
        ("aspa", [x, y]) => return (format!("{}\\times {}", nivel(x, f, PROD), nivel(y, f, POT)), PROD),
        ("sqrt", [x]) => format!("\\sqrt{{{}}}", t(x)),
        ("nthroot", [x, k]) => format!("\\sqrt[{}]{{{}}}", t(k), t(x)),
        ("abs" | "barras", [x]) => format!("\\left|{}\\right|", t(x)),
        ("norm", [x]) => format!("\\left\\|{}\\right\\|", t(x)).replace("\\left\\|", "\\left\\Vert ").replace("\\right\\|", "\\right\\Vert "),
        ("floor", [x]) => format!("\\left\\lfloor {}\\right\\rfloor ", t(x)),
        ("ceil", [x]) => format!("\\left\\lceil {}\\right\\rceil ", t(x)),
        ("factorial", [x]) => format!("{}!", nivel(x, f, AT)),
        ("transpose", [x]) => return (format!("{}^{{T}}", nivel(x, f, AT)), POT),
        ("conj", [x]) => format!("\\overline{{{}}}", t(x)),
        ("binomial", [x, y]) => format!("\\binom{{{}}}{{{}}}", t(x), t(y)),
        ("idx", [v, ix @ ..]) => format!("{}_{{{}}}", nivel(v, f, AT), ix.iter().map(t).collect::<Vec<_>>().join(",")),
        ("doble", [k, ..]) => t(k),
        ("range", [x, y]) => format!("{}..{}", t(x), t(y)),
        ("logb", [x, b]) => format!("\\log _{{{}}}\\left({}\\right)", t(b), t(x)),
        ("Int", [e, x]) => return (format!("\\int {}\\,d{}", nivel(e, f, SUMA), t(x)), PROD),
        ("Int", [e, x, p, q]) => return (format!("\\int _{{{}}}^{{{}}}{}\\,d{}", t(p), t(q), nivel(e, f, SUMA), t(x)), PROD),
        ("Sum" | "Prod", [e, x, p, q]) => return (format!("\\{} _{{{}={}}}^{{{}}}{}", if g == "Sum" { "sum" } else { "prod" }, t(x), t(p), t(q), nivel(e, f, PROD)), PROD),
        ("Sum" | "Prod", [e, x, l]) => return (format!("\\{} _{{{}\\in {}}}{}", if g == "Sum" { "sum" } else { "prod" }, t(x), t(l), nivel(e, f, PROD)), PROD),
        ("Lim", [e, x, p, ..]) => return (format!("\\lim _{{{}\\to {}}}{}", t(x), t(p), nivel(e, f, PROD)), PROD),
        ("Diff", [e, x, k]) if !k.es_uno() => return (format!("\\frac{{d^{{{0}}}}}{{d{1}^{{{0}}}}}{2}", t(k), t(x), nivel(e, f, AT)), PROD),
        ("Diff", [e, x, ..]) => return (format!("\\frac{{d}}{{d{}}}{}", t(x), nivel(e, f, AT)), PROD),
        ("llama", [E::Str(h), r @ ..]) => format!("{}\\left({}\\right)", nombre(h), lista(r)),
        ("prima", [E::Str(h), k, r @ ..]) => format!("{}{}\\left({}\\right)", nombre(h), "'".repeat(k.entero().unwrap_or(1) as usize), lista(r)),
        ("fila", v) => lista(v),
        _ => format!("{}\\left({}\\right)", func_tex(g, f), lista(a)),
    };
    (s, AT)
}

/// Resultado numérico con sus unidades más legibles.
pub fn valor(e: &E, usadas: &[String], f: &Formato) -> String {
    match e {
        E::Mat(r, c, v) => {
            // Unidad común fuera de la matriz.
            let u = unidades::parte(e);
            if !u.es_uno() && v.iter().all(|x| x.es_cero() || unidades::parte(x) == u) {
                let mayor = v.iter().filter_map(|x| crate::numerico::real_si(x)).map(f64::abs).fold(0.0, f64::max);
                let us = unidades::elige(&u, mayor, usadas);
                if let Some(k) = factor(&us) {
                    let m = E::Mat(*r, *c, v.iter().map(|x| crate::numerico::real_si(x).map_or(E::Undef, |x| E::Flt(x / k))).collect());
                    return format!("{}\\,{}", tex(&m, f), unidades_tex(&us));
                }
            }
            let fil: Vec<String> = v.chunks((*c).max(1)).map(|r| r.iter().map(|x| valor(x, usadas, f)).collect::<Vec<_>>().join("&")).collect();
            format!("\\begin{{bmatrix}}{}\\end{{bmatrix}}", fil.join("\\\\"))
        }
        E::List(v) => format!("\\left\\{{{}\\right\\}}", v.iter().map(|x| valor(x, usadas, f)).collect::<Vec<_>>().join(";\\,")),
        E::Rel(o, a, b) if a.simbolos().len() == 1 => tex(&E::Rel(*o, a.clone(), E::Fn("val".into(), vec![(**b).clone()]).into()), f),
        E::Num(x) if x.is_integer() && matches!(f.modo, Modo::Normal | Modo::Exacto | Modo::Fraccion | Modo::Mixta) => {
            let s = x.to_integer().to_string();
            if s.len() > 15 { numero(qf(x), f) } else { separa(&s, f) }
        }
        e if e.simbolos().is_empty() => {
            let u = unidades::parte(e);
            if f.modo == Modo::Exacto && u.es_uno() {
                return tex(e, f);
            }
            if let Some(z) = crate::numerico::complejo(e) {
                if u.es_uno() {
                    if z.real() {
                        return numero(z.re, f);
                    }
                    return tex(&crate::numerico::de_c(limpia(z)), f);
                }
                if z.real() {
                    let us = unidades::elige(&u, z.re, usadas);
                    if let Some(k) = factor(&us)
                        && !us.is_empty()
                    {
                        return format!("{}\\,{}", numero(z.re / k, f), unidades_tex(&us));
                    }
                }
            }
            tex(&decimales(e), f)
        }
        e => tex(&decimales(e), f),
    }
}
fn limpia(z: crate::numerico::C) -> crate::numerico::C {
    let m = z.abs() * 1e-14;
    crate::numerico::C::new(if z.re.abs() < m { 0.0 } else { z.re }, if z.im.abs() < m { 0.0 } else { z.im })
}
pub fn factor(us: &[(String, i64)]) -> Option<f64> {
    let mut k = 1.0;
    for (s, p) in us {
        k *= crate::numerico::real_si(&unidades::unidad(s)?)?.powi(*p as i32);
    }
    Some(k)
}
/// Cambia los racionales no enteros por decimales en una expresión con símbolos.
pub fn decimales(e: &E) -> E {
    if e.simbolos().is_empty()
        && !e.con_unidades()
        && !matches!(e, E::Num(_) | E::Mat(..) | E::List(_) | E::Bool(_) | E::Str(_))
        && let Some(z) = crate::numerico::complejo(e)
        && z.finito()
    {
        return crate::numerico::de_c(limpia(z));
    }
    match e {
        E::Num(x) if !x.is_integer() => E::Flt(qf(x)),
        // e^x se queda como está: 2,718^x no dice nada.
        E::Pow(b, k) if matches!(**b, E::Eul) && !k.es_num() => pow(E::Eul, decimales(k)),
        E::Pow(b, k) if k.es_num() => pow(decimales(b), (**k).clone()),
        e => e.mapa(&mut decimales),
    }
}
