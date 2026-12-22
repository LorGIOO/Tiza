//! Unidades: cada una es un número por potencias de las magnitudes básicas.
use crate::expr::*;

/// (símbolo, factor racional, dims m kg s A K mol cd, admite prefijos)
type U = (&'static str, &'static str, [i8; 7], bool);
const L: [i8; 7] = [1, 0, 0, 0, 0, 0, 0];
const UD: &[U] = &[
    ("m", "1", L, true),
    ("g", "1/1000", [0, 1, 0, 0, 0, 0, 0], true),
    ("s", "1", [0, 0, 1, 0, 0, 0, 0], true),
    ("A", "1", [0, 0, 0, 1, 0, 0, 0], true),
    ("K", "1", [0, 0, 0, 0, 1, 0, 0], true),
    ("mol", "1", [0, 0, 0, 0, 0, 1, 0], true),
    ("cd", "1", [0, 0, 0, 0, 0, 0, 1], true),
    ("N", "1", [1, 1, -2, 0, 0, 0, 0], true),
    ("Pa", "1", [-1, 1, -2, 0, 0, 0, 0], true),
    ("J", "1", [2, 1, -2, 0, 0, 0, 0], true),
    ("W", "1", [2, 1, -3, 0, 0, 0, 0], true),
    ("Wh", "3600", [2, 1, -2, 0, 0, 0, 0], true),
    ("Hz", "1", [0, 0, -1, 0, 0, 0, 0], true),
    ("C", "1", [0, 0, 1, 1, 0, 0, 0], true),
    ("V", "1", [2, 1, -3, -1, 0, 0, 0], true),
    ("Ω", "1", [2, 1, -3, -2, 0, 0, 0], true),
    ("ohm", "1", [2, 1, -3, -2, 0, 0, 0], true),
    ("S", "1", [-2, -1, 3, 2, 0, 0, 0], true),
    ("F", "1", [-2, -1, 4, 2, 0, 0, 0], true),
    ("H", "1", [2, 1, -2, -2, 0, 0, 0], true),
    ("Wb", "1", [2, 1, -2, -1, 0, 0, 0], true),
    ("T", "1", [0, 1, -2, -1, 0, 0, 0], true),
    ("lm", "1", [0, 0, 0, 0, 0, 0, 1], true),
    ("lx", "1", [-2, 0, 0, 0, 0, 0, 1], true),
    ("Bq", "1", [0, 0, -1, 0, 0, 0, 0], true),
    ("Gy", "1", [2, 0, -2, 0, 0, 0, 0], true),
    ("Sv", "1", [2, 0, -2, 0, 0, 0, 0], true),
    ("L", "1/1000", [3, 0, 0, 0, 0, 0, 0], true),
    ("l", "1/1000", [3, 0, 0, 0, 0, 0, 0], true),
    ("t", "1000", [0, 1, 0, 0, 0, 0, 0], false),
    ("bar", "100000", [-1, 1, -2, 0, 0, 0, 0], true),
    ("atm", "101325", [-1, 1, -2, 0, 0, 0, 0], false),
    ("mmHg", "133322387415/1000000000", [-1, 1, -2, 0, 0, 0, 0], false),
    ("min", "60", [0, 0, 1, 0, 0, 0, 0], false),
    ("h", "3600", [0, 0, 1, 0, 0, 0, 0], false),
    ("d", "86400", [0, 0, 1, 0, 0, 0, 0], false),
    ("día", "86400", [0, 0, 1, 0, 0, 0, 0], false),
    ("año", "31557600", [0, 0, 1, 0, 0, 0, 0], false),
    ("ha", "10000", [2, 0, 0, 0, 0, 0, 0], false),
    ("kgf", "980665/100000", [1, 1, -2, 0, 0, 0, 0], false),
    ("kp", "980665/100000", [1, 1, -2, 0, 0, 0, 0], false),
    ("tf", "980665/100", [1, 1, -2, 0, 0, 0, 0], false),
    ("cal", "4184/1000", [2, 1, -2, 0, 0, 0, 0], true),
    ("eV", "1602176634/10000000000000000000000000000", [2, 1, -2, 0, 0, 0, 0], true),
    ("CV", "73549875/100000", [2, 1, -3, 0, 0, 0, 0], false),
    ("hp", "7456998715822702/10000000000000", [2, 1, -3, 0, 0, 0, 0], false),
    ("in", "254/10000", L, false),
    ("ft", "3048/10000", L, false),
    ("yd", "9144/10000", L, false),
    ("mi", "1609344/1000", L, false),
    ("nmi", "1852", L, false),
    ("Å", "1/10000000000", L, false),
    ("ly", "9460730472580800", L, false),
    ("ua", "149597870700", L, false),
    ("lb", "45359237/100000000", [0, 1, 0, 0, 0, 0, 0], false),
    ("oz", "45359237/1600000000", [0, 1, 0, 0, 0, 0, 0], false),
    ("u", "166053906660/100000000000000000000000000000000000000", [0, 1, 0, 0, 0, 0, 0], false),
    ("lbf", "44482216152605/10000000000000", [1, 1, -2, 0, 0, 0, 0], false),
    ("kip", "44482216152605/10000000000", [1, 1, -2, 0, 0, 0, 0], false),
    ("psi", "6894757293168361/1000000000000", [-1, 1, -2, 0, 0, 0, 0], false),
    ("ksi", "6894757293168361/1000000000", [-1, 1, -2, 0, 0, 0, 0], false),
    ("BTU", "105505585262/100000000", [2, 1, -2, 0, 0, 0, 0], false),
    ("gal", "3785411784/1000000000000", [3, 0, 0, 0, 0, 0, 0], false),
    ("kph", "5/18", [1, 0, -1, 0, 0, 0, 0], false),
    ("mph", "44704/100000", [1, 0, -1, 0, 0, 0, 0], false),
    ("nudo", "1852/3600", [1, 0, -1, 0, 0, 0, 0], false),
    ("rad", "1", [0; 7], false),
    ("sr", "1", [0; 7], false),
    ("VA", "1", [2, 1, -3, 0, 0, 0, 0], true),
    ("rpm", "1/60", [0, 0, -1, 0, 0, 0, 0], false),
];
const PRE: &[(&str, i32)] =
    &[("da", 1), ("k", 3), ("M", 6), ("G", 9), ("T", 12), ("P", 15), ("E", 18), ("h", 2), ("d", -1), ("c", -2), ("m", -3), ("μ", -6), ("µ", -6), ("n", -9), ("p", -12), ("f", -15), ("a", -18)];

pub type Dim = [Q; 7];
fn lee(s: &str) -> E {
    let mut p = s.split('/').map(|x| x.parse::<num_bigint::BigInt>().unwrap_or_default());
    let a = p.next().unwrap_or_default();
    E::Num(Q::new(a, p.next().unwrap_or_else(|| 1.into())))
}
fn dims(d: &[i8; 7]) -> E {
    mul(d.iter().enumerate().map(|(i, k)| pow(E::Base(i as u8), n(i64::from(*k)))).collect())
}
/// Valor de una unidad en magnitudes básicas.
pub fn unidad(s: &str) -> Option<E> {
    match s {
        "°" | "grado" | "deg" => return Some(mul(vec![q(1, 180), E::Pi])),
        "gon" => return Some(mul(vec![q(1, 200), E::Pi])),
        "%" => return Some(q(1, 100)),
        "‰" => return Some(q(1, 1000)),
        "°C" | "ºC" | "°F" => return Some(E::Base(4)),
        "kg" => return Some(E::Base(1)),
        _ => {}
    }
    if let Some(u) = UD.iter().find(|u| u.0 == s) {
        return Some(mul(vec![lee(u.1), dims(&u.2)]));
    }
    for (p, k) in PRE {
        if let Some(r) = s.strip_prefix(p)
            && let Some(u) = UD.iter().find(|u| u.0 == r && u.3)
        {
            return Some(mul(vec![pow(n(10), n(i64::from(*k))), lee(u.1), dims(&u.2)]));
        }
    }
    None
}
/// Constantes físicas y matemáticas con nombre propio.
pub fn constante(s: &str) -> Option<E> {
    let u = |v: &str, un: &[(&str, i64)]| Some(mul(std::iter::once(lee(v)).chain(un.iter().map(|(s, k)| pow(unidad(s).unwrap_or(E::Undef), n(*k)))).collect()));
    match s {
        "π" | "pi" => Some(E::Pi),
        "e" => Some(E::Eul),
        "i" | "j" => Some(E::I),
        "∞" | "inf" | "infinito" => Some(E::Inf),
        "g_0" | "g_n" => u("980665/100000", &[("m", 1), ("s", -2)]),
        "c_0" => u("299792458", &[("m", 1), ("s", -1)]),
        "N_A" => u("602214076000000000000000", &[("mol", -1)]),
        "k_B" => u("1380649/100000000000000000000000000000", &[("J", 1), ("K", -1)]),
        "h_P" => u("662607015/1000000000000000000000000000000000000000000", &[("J", 1), ("s", 1)]),
        "R_g" => u("831446261815324/100000000000000", &[("J", 1), ("mol", -1), ("K", -1)]),
        "G_N" => u("667430/10000000000000000", &[("m", 3), ("kg", -1), ("s", -2)]),
        "q_e" => u("1602176634/10000000000000000000000000000", &[("C", 1)]),
        _ => None,
    }
}
/// Unidades de base que multiplican a la expresión (con sus exponentes); 1 si no lleva.
pub fn parte(e: &E) -> E {
    match e {
        E::Base(_) => e.clone(),
        E::Pow(b, _) if matches!(**b, E::Base(_)) => e.clone(),
        E::Mul(v) => mul(v.iter().map(parte).collect()),
        E::Add(v) => v.iter().map(parte).find(|u| !u.es_uno()).unwrap_or(n(1)),
        E::Mat(_, _, v) | E::List(v) => v.iter().map(parte).find(|u| !u.es_uno()).unwrap_or(n(1)),
        _ => n(1),
    }
}
/// Separa e = unidad · magnitud, si todos los sumandos comparten la misma.
pub fn separa(e: &E) -> Option<(E, E)> {
    let u = parte(e);
    let m = expande_u(&div(e.clone(), u.clone()));
    (!m.con_unidades()).then_some((u, m))
}
fn expande_u(e: &E) -> E {
    if e.con_unidades() { crate::polinomio::expande(e) } else { e.clone() }
}
pub fn dim_de(u: &E) -> Option<Dim> {
    let mut d: Dim = Default::default();
    let mut pon = |b: &E, k: &E| -> Option<()> {
        if let (E::Base(i), E::Num(k)) = (b, k) {
            d[*i as usize] += k;
            Some(())
        } else {
            None
        }
    };
    let v = if let E::Mul(v) = u { v.clone() } else { vec![u.clone()] };
    for f in v {
        match &f {
            f if f.es_num() => {}
            E::Base(_) => pon(&f, &n(1))?,
            E::Pow(b, k) => pon(b, k)?,
            _ => return None,
        }
    }
    Some(d)
}
const NOM: [(&str, &str); 7] = [("longitud", "m"), ("masa", "kg"), ("tiempo", "s"), ("corriente", "A"), ("temperatura", "K"), ("cantidad", "mol"), ("intensidad luminosa", "cd")];
pub fn describe(u: &E) -> String {
    let Some(d) = dim_de(u) else { return "?".into() };
    let t: Vec<String> = d.iter().enumerate().filter(|(_, k)| **k != Q::default()).map(|(i, k)| if *k == Q::from_integer(1.into()) { NOM[i].1.to_string() } else { format!("{}^{}", NOM[i].1, k) }).collect();
    if t.is_empty() { "un número sin unidades".into() } else { t.join("·") }
}
/// Comprueba que no se sumen magnitudes distintas ni se metan unidades en funciones que no las admiten.
pub fn revisa(e: &E) -> R<()> {
    for h in e.hijos() {
        revisa(h)?;
    }
    match e {
        E::Add(v) => {
            let mut ref_: Option<E> = None;
            for t in v {
                if !t.simbolos().is_empty() || *t == E::Inf || t.alguno(&|x| matches!(x, E::Mat(..))) {
                    continue;
                }
                let u = parte(t);
                match &ref_ {
                    None => ref_ = Some(u),
                    Some(r) if *r != u => return Err(format!("Unidades incompatibles: no se puede sumar {} con {}", describe(r), describe(&u))),
                    _ => {}
                }
            }
            Ok(())
        }
        E::Fn(f, a)
            if a.len() == 1
                && matches!(f.as_str(), "sin" | "cos" | "tan" | "ln" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "erf" | "gamma" | "factorial" | "floor" | "ceil" | "round")
                && a[0].con_unidades() =>
        {
            Err(format!("El argumento de {f} no puede tener unidades ({})", describe(&parte(&a[0]))))
        }
        E::Pow(_, k) if k.con_unidades() => Err(format!("El exponente no puede tener unidades ({})", describe(&parte(k)))),
        E::Rel(_, a, b) if a.simbolos().is_empty() && b.simbolos().is_empty() && !a.es_cero() && !b.es_cero() && parte(a) != parte(b) => {
            Err(format!("No se pueden comparar {} y {}", describe(&parte(a)), describe(&parte(b))))
        }
        _ => Ok(()),
    }
}
/// Unidad con la que se lee mejor una magnitud. `usadas` son las que ha escrito el usuario.
pub fn elige(u: &E, v: f64, usadas: &[String]) -> Vec<(String, i64)> {
    let Some(d) = dim_de(u) else { return vec![] };
    let di: Vec<i64> = d.iter().map(|k| if k.is_integer() { i64::try_from(k.to_integer()).unwrap_or(99) } else { 99 }).collect();
    let v = v.abs();
    let usa = |s: &str| usadas.iter().any(|x| x == s);
    // Manda lo que ha escrito el usuario: la mayor de sus unidades de esa magnitud.
    let suyas = usadas.iter().filter(|s| !matches!(s.as_str(), "°C" | "°F" | "ºC")).filter_map(|s| {
        let (p, m) = separa(&unidad(s)?)?;
        (p == *u).then_some((s, crate::numerico::real_si(&m)?))
    });
    if let Some((s, _)) = suyas.filter(|x| v == 0.0 || v / x.1 >= 1e-3).max_by(|a, b| a.1.total_cmp(&b.1)) {
        return vec![(s.clone(), 1)];
    }
    let fuerza = usadas.iter().any(|s| s.ends_with('N') || matches!(s.as_str(), "kgf" | "kp" | "tf" | "lbf" | "kip" | "Pa" | "kPa" | "MPa" | "GPa"));
    let energia = usadas.iter().any(|s| s.ends_with('J') || s.ends_with("Wh") || s.ends_with("cal") || s.ends_with("eV") || matches!(s.as_str(), "s" | "h" | "W" | "kW" | "V" | "A" | "K"));
    // Entre los múltiplos disponibles, el que deja la cifra entre 1 y 1000.
    let mejor = |ops: &[(&str, f64)]| -> String {
        if v == 0.0 || !v.is_finite() {
            return ops.iter().find(|o| usa(o.0)).or(ops.iter().find(|o| o.1 == 1.0)).unwrap_or(&ops[0]).0.to_string();
        }
        if let Some(o) = ops.iter().filter(|o| usa(o.0) && (1e-3..1e7).contains(&(v / o.1))).max_by(|a, b| a.1.total_cmp(&b.1)) {
            return o.0.into();
        }
        ops.iter().filter(|o| v / o.1 >= 0.999_999).max_by(|a, b| a.1.total_cmp(&b.1)).or_else(|| ops.iter().min_by(|a, b| a.1.total_cmp(&b.1))).map(|o| o.0.to_string()).unwrap_or_default()
    };
    let uno = |s: String| vec![(s, 1)];
    let si = |s: &str, ks: &[(&'static str, f64)]| -> Vec<(String, f64)> { ks.iter().map(|(p, k)| (format!("{p}{s}"), *k)).collect() };
    let con = |s: &str, ks: &[(&'static str, f64)]| {
        let v = si(s, ks);
        let r: Vec<(&str, f64)> = v.iter().map(|(a, b)| (a.as_str(), *b)).collect();
        mejor(&r)
    };
    const MK: [(&str, f64); 3] = [("", 1.0), ("k", 1e3), ("M", 1e6)];
    const EL: [(&str, f64); 7] = [("", 1.0), ("k", 1e3), ("M", 1e6), ("m", 1e-3), ("μ", 1e-6), ("n", 1e-9), ("p", 1e-12)];
    match di.as_slice() {
        [1, 0, 0, 0, 0, 0, 0] => uno(mejor(&[("mm", 1e-3), ("m", 1.0), ("km", 1e3), ("cm", 1.001e-2)])).into_iter().map(|(s, k)| (if s == "cm" && !usa("cm") { if v < 1.0 && !usa("m") { "mm".into() } else { "m".into() } } else { s }, k)).collect(),
        [2, 0, 0, 0, 0, 0, 0] | [3, 0, 0, 0, 0, 0, 0] | [4, 0, 0, 0, 0, 0, 0] => {
            let k = di[0];
            let en = |s: &str, f: f64| (s.to_string(), v / f.powi(k as i32));
            let c = [en("mm", 1e-3), en("cm", 1e-2), en("m", 1.0)];
            if k == 3 && (usa("L") || usa("l") || usa("mL")) {
                return uno(mejor(&[("mL", 1e-6), ("L", 1e-3)]));
            }
            let r = c.iter().rev().find(|x| usa(&x.0) && (0.001..1e7).contains(&x.1)).or_else(|| if c[2].1 >= 0.01 { Some(&c[2]) } else if c[1].1 >= 1.0 { Some(&c[1]) } else { Some(&c[0]) });
            vec![(r.map_or("m".into(), |x| x.0.clone()), k)]
        }
        [0, 1, 0, 0, 0, 0, 0] => uno(mejor(&[("kg", 1.0), ("g", 1e-3), ("mg", 1e-6), ("t", 1e4)])).into_iter().map(|(s, k)| (if s == "t" && !usa("t") { "kg".into() } else { s }, k)).collect(),
        [0, 0, 1, 0, 0, 0, 0] => uno(if usa("h") || usa("min") { mejor(&[("s", 1.0), ("min", 60.0), ("h", 3600.0)]) } else { mejor(&[("s", 1.0), ("ms", 1e-3), ("μs", 1e-6), ("ns", 1e-9)]) }),
        [1, 0, -1, 0, 0, 0, 0] if usa("h") && usa("km") => vec![("km".into(), 1), ("h".into(), -1)],
        [1, 1, -2, 0, 0, 0, 0] => uno(con("N", &MK)),
        [-1, 1, -2, 0, 0, 0, 0] => {
            if usa("bar") {
                return uno("bar".into());
            }
            uno(con("Pa", &[("", 1.0), ("k", 1e3), ("M", 1e6), ("G", 1e10)]))
        }
        [0, 1, -2, 0, 0, 0, 0] => vec![(con("N", &MK), 1), ("m".into(), -1)],
        [-2, 1, -2, 0, 0, 0, 0] => vec![(con("N", &MK), 1), ("m".into(), -3)],
        [2, 1, -2, 0, 0, 0, 0] if fuerza && !energia => vec![(con("N", &MK), 1), ("m".into(), 1)],
        [2, 1, -2, 0, 0, 0, 0] => {
            if usa("kWh") {
                return uno("kWh".into());
            }
            uno(con("J", &[("", 1.0), ("k", 1e3), ("M", 1e6), ("G", 1e9)]))
        }
        [3, 1, -2, 0, 0, 0, 0] => vec![(con("N", &MK), 1), ("m".into(), 2)],
        [2, 1, -3, 0, 0, 0, 0] => uno(con("W", &[("", 1.0), ("k", 1e3), ("M", 1e6), ("m", 1e-3)])),
        [0, 0, -1, 0, 0, 0, 0] if usadas.iter().any(|s| s.ends_with("Hz")) => uno(con("Hz", &[("", 1.0), ("k", 1e3), ("M", 1e6), ("G", 1e9)])),
        [0, 0, 0, 1, 0, 0, 0] => uno(con("A", &EL)),
        [0, 0, 1, 1, 0, 0, 0] => uno(con("C", &EL)),
        [2, 1, -3, -1, 0, 0, 0] => uno(con("V", &EL)),
        [2, 1, -3, -2, 0, 0, 0] => uno(con("Ω", &EL)),
        [-2, -1, 4, 2, 0, 0, 0] => uno(con("F", &EL)),
        [2, 1, -2, -2, 0, 0, 0] => uno(con("H", &EL)),
        [0, 1, -2, -1, 0, 0, 0] => uno(con("T", &EL)),
        [2, 1, -2, -1, 0, 0, 0] => uno("Wb".into()),
        _ => {
            // Sin nombre propio: se extrae una unidad derivada si acorta, y el resto en básicas.
            let base = |d: &[i64]| -> Vec<(String, i64)> { d.iter().enumerate().filter(|(_, k)| **k != 0).map(|(i, k)| (NOM[i].1.to_string(), *k)).collect() };
            let mut r = base(&di);
            r.sort_by_key(|x| std::cmp::Reverse(x.1.signum()));
            if di.contains(&99) {
                return vec![];
            }
            for (nom, dd) in [("N", [1, 1, -2, 0, 0, 0, 0]), ("J", [2, 1, -2, 0, 0, 0, 0]), ("W", [2, 1, -3, 0, 0, 0, 0]), ("V", [2, 1, -3, -1, 0, 0, 0]), ("Pa", [-1, 1, -2, 0, 0, 0, 0])] {
                for s in [1i64, -1] {
                    let resto: Vec<i64> = di.iter().zip(dd).map(|(a, b)| a - s * b).collect();
                    let mut b = base(&resto);
                    if b.len() + 1 < r.len() || b.len() + 1 == r.len() && resto.iter().map(|k| k.abs()).sum::<i64>() + 1 < di.iter().map(|k| k.abs()).sum() {
                        b.insert(0, (nom.to_string(), s));
                        b.sort_by_key(|x| std::cmp::Reverse(x.1.signum()));
                        r = b;
                    }
                }
            }
            r
        }
    }
}
