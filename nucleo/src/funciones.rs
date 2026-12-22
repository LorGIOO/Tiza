//! Funciones con argumentos ya calculados: listas, matrices, estadística, teoría de números…
use crate::expr::*;
use crate::matriz as mz;
use crate::numerico::{self as nu, real_si};
use crate::polinomio as po;

/// Parte real e imaginaria, tomando los símbolos como reales.
pub fn partes(e: &E) -> Option<(E, E)> {
    if !e.alguno(&|x| *x == E::I) {
        return Some((e.clone(), n(0)));
    }
    match e {
        E::I => Some((n(0), n(1))),
        E::Add(v) => {
            let p: Vec<(E, E)> = v.iter().map(partes).collect::<Option<_>>()?;
            let (a, b) = p.into_iter().unzip();
            Some((add(a), add(b)))
        }
        E::Mul(v) => {
            let mut r = (n(1), n(0));
            for x in v {
                let (c, d) = partes(x)?;
                r = (sub(mul(vec![r.0.clone(), c.clone()]), mul(vec![r.1.clone(), d.clone()])), add(vec![mul(vec![r.0, d]), mul(vec![r.1, c])]));
            }
            Some((po::expande(&r.0), po::expande(&r.1)))
        }
        E::Pow(b, k) => {
            if **b == E::Eul {
                let (a, c) = partes(k)?;
                let m = exp(a);
                return Some((mul(vec![m.clone(), func("cos", vec![c.clone()])]), mul(vec![m, func("sin", vec![c])])));
            }
            let m = k.entero().filter(|m| m.abs() <= 60)?;
            if m < 0 {
                let (a, c) = partes(&pow((**b).clone(), n(-m)))?;
                let d = po::simplifica(&add(vec![pow(a.clone(), n(2)), pow(c.clone(), n(2))]));
                return Some((div(a, d.clone()), neg(div(c, d))));
            }
            let (a, c) = partes(b)?;
            let mut r = (n(1), n(0));
            for _ in 0..m {
                r = (po::expande(&sub(mul(vec![r.0.clone(), a.clone()]), mul(vec![r.1.clone(), c.clone()]))), po::expande(&add(vec![mul(vec![r.0, c.clone()]), mul(vec![r.1, a.clone()])])));
            }
            Some(r)
        }
        e if e.simbolos().is_empty() => {
            let z = nu::complejo(e)?;
            Some((E::Flt(z.re), E::Flt(z.im)))
        }
        _ => None,
    }
}
/// Todos los valores de vectores, listas y escalares seguidos.
pub fn plano(a: &[E]) -> Vec<E> {
    a.iter()
        .flat_map(|e| match e {
            E::Mat(_, _, v) | E::List(v) => plano(v),
            e => vec![e.clone()],
        })
        .collect()
}
fn como(orig: &E, v: Vec<E>) -> E {
    if matches!(orig, E::List(_)) { E::List(v) } else { mz::columna(v) }
}
fn real(e: &E) -> R<f64> {
    if let Some(s) = e.simbolos().first() {
        return Err(format!("«{s}» no tiene valor"));
    }
    real_si(e).ok_or_else(|| "Se esperaba un número real".into())
}
fn mismas(v: &[E]) -> R<()> {
    crate::unidades::revisa(&E::Add(v.to_vec()))
}
fn k(e: &E) -> R<usize> {
    e.entero().filter(|k| (0..=100_000).contains(k)).map(|k| k as usize).ok_or_else(|| "Se esperaba un número entero positivo".into())
}
fn inversa_cdf(p: f64, cdf: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> R<E> {
    if !(0.0..=1.0).contains(&p) {
        return Err("La probabilidad debe estar entre 0 y 1".into());
    }
    for _ in 0..200 {
        if cdf(a) > p && a < 0.0 {
            a *= 2.0
        } else if cdf(b) < p {
            b *= 2.0
        } else {
            break;
        }
    }
    nu::brent(&|x| cdf(x) - p, a, b).map(E::Flt).ok_or_else(|| "No se ha podido invertir la distribución".into())
}
pub fn normal(x: f64) -> f64 {
    0.5 * (1.0 + nu::erf(x / std::f64::consts::SQRT_2))
}
fn t_cdf(t: f64, g: f64) -> f64 {
    let x = 0.5 * nu::beta_i(g / (g + t * t), g / 2.0, 0.5);
    if t > 0.0 { 1.0 - x } else { x }
}

/// Aplica una función a argumentos calculados. `None` si el nombre no es suyo.
pub fn aplica(f: &str, a: &[E]) -> Option<R<E>> {
    let quiere = |m: usize| -> R<()> { if a.len() == m { Ok(()) } else { Err(format!("{f} necesita {m} {}", if m == 1 { "argumento" } else { "argumentos" })) } };
    if a.is_empty() {
        return Some(Err(format!("{f} necesita argumentos")));
    }
    let v = || plano(a);
    let media = |v: &[E]| div(add(v.to_vec()), n(v.len() as i64));
    let varianza = |v: &[E], m: usize| -> R<E> {
        if v.len() <= m {
            return Err("Hacen falta más datos".into());
        }
        let x = media(v);
        Ok(div(add(v.iter().map(|e| pow(sub(e.clone(), x.clone()), n(2))).collect()), n((v.len() - m) as i64)))
    };
    let ordena = |mut v: Vec<E>| -> R<Vec<E>> {
        if v.iter().all(|e| matches!(e, E::Str(_))) {
            v.sort();
            return Ok(v);
        }
        mismas(&v)?;
        let mut w: Vec<(f64, E)> = v.into_iter().map(|e| Ok((real(&e)?, e))).collect::<R<_>>()?;
        w.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(w.into_iter().map(|x| x.1).collect())
    };
    Some((|| -> R<E> {
        let x = a[0].clone();
        Ok(match f {
            "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "ln" | "abs" | "sign" | "erf" | "heaviside" => {
                quiere(1)?;
                func(f, a.to_vec())
            }
            "gamma" | "factorial" => {
                quiere(1)?;
                func(f, a.to_vec())
            }
            "sec" => pow(func("cos", vec![x]), n(-1)),
            "csc" => pow(func("sin", vec![x]), n(-1)),
            "cot" => div(func("cos", vec![x.clone()]), func("sin", vec![x])),
            "coth" => pow(func("tanh", vec![x]), n(-1)),
            "erfc" => sub(n(1), func("erf", vec![x])),
            "exp" => match &x {
                E::Mat(r, c, w) => E::Mat(*r, *c, w.iter().map(|e| exp(e.clone())).collect()),
                _ => exp(x),
            },
            "log" => {
                if a.len() == 2 {
                    return Ok(div(ln(x), ln(a[1].clone())));
                }
                if let E::Num(q) = &x
                    && let Some(m) = exacto_log(q, 10)
                {
                    return Ok(n(m));
                }
                div(ln(x), ln(n(10)))
            }
            "log2" => {
                if let E::Num(q) = &x
                    && let Some(m) = exacto_log(q, 2)
                {
                    return Ok(n(m));
                }
                div(ln(x), ln(n(2)))
            }
            "logb" => {
                quiere(2)?;
                if let (E::Num(q), Some(b)) = (&x, a[1].entero())
                    && b > 1
                    && let Some(m) = exacto_log(q, b)
                {
                    return Ok(n(m));
                }
                div(ln(x), ln(a[1].clone()))
            }
            "sqrt" => {
                quiere(1)?;
                match &x {
                    E::Mat(r, c, w) => E::Mat(*r, *c, w.iter().map(|e| sqrt(e.clone())).collect()),
                    _ => sqrt(x),
                }
            }
            "nthroot" => {
                quiere(2)?;
                // La raíz impar de un negativo es real.
                if x.negativo() && a[1].entero().is_some_and(|k| k % 2 != 0) { neg(pow(neg(x), pow(a[1].clone(), n(-1)))) } else { pow(x, pow(a[1].clone(), n(-1))) }
            }
            "atan2" => {
                quiere(2)?;
                let (y, z) = (real(&a[0])?, real(&a[1])?);
                if z > 0.0 { func("atan", vec![div(a[0].clone(), a[1].clone())]) } else { E::Flt(y.atan2(z)) }
            }
            "floor" | "ceil" | "round" | "trunc" => {
                if a.len() == 2 {
                    let p = match a[1].entero() {
                        // redondea(x; 2) son dos decimales.
                        Some(d) if !a[1].con_unidades() && f == "round" => pow(n(10), n(-d)),
                        _ => a[1].clone(),
                    };
                    let u = div(x, p.clone());
                    return Ok(mul(vec![func(f, vec![u]), p]));
                }
                func(f, vec![x])
            }
            "max" | "min" => {
                let v = v();
                if v.iter().any(|e| !e.simbolos().is_empty()) {
                    return Ok(E::Fn(f.into(), v));
                }
                let o = ordena(v)?;
                (if f == "max" { o.last() } else { o.first() }).cloned().ok_or("Lista vacía")?
            }
            "mod" => {
                quiere(2)?;
                if a[1].es_cero() {
                    return Err("División entre cero".into());
                }
                let c = func("floor", vec![div(x.clone(), a[1].clone())]);
                sub(x, mul(vec![a[1].clone(), c]))
            }
            "quot" => {
                quiere(2)?;
                func("floor", vec![div(x, a[1].clone())])
            }
            "Re" => partes(&x).ok_or("No se ha podido separar la parte real")?.0,
            "Im" => partes(&x).ok_or("No se ha podido separar la parte imaginaria")?.1,
            "conj" => {
                if let E::Mat(r, c, w) = &x {
                    return Ok(E::Mat(*r, *c, w.iter().map(|e| e.cambia_e(&E::I, &neg(E::I))).collect()));
                }
                x.cambia_e(&E::I, &neg(E::I))
            }
            "arg" => {
                let (r, i) = partes(&x).ok_or("No se ha podido calcular el argumento")?;
                if i.es_cero() {
                    return Ok(if real(&r)? < 0.0 { E::Pi } else { n(0) });
                }
                let (rr, ii) = (real(&r)?, real(&i)?);
                if rr == 0.0 {
                    mul(vec![q(if ii > 0.0 { 1 } else { -1 }, 2), E::Pi])
                } else {
                    let t = func("atan", vec![div(i, r)]);
                    if rr > 0.0 { t } else { add(vec![t, mul(vec![n(if ii > 0.0 { 1 } else { -1 }), E::Pi])]) }
                }
            }
            "beta" => {
                quiere(2)?;
                div(mul(vec![func("gamma", vec![x.clone()]), func("gamma", vec![a[1].clone()])]), func("gamma", vec![add(vec![x, a[1].clone()])]))
            }
            "binomial" | "perm" => {
                quiere(2)?;
                let m = k(&a[1])? as i64;
                let r = mul((0..m).map(|i| sub(x.clone(), n(i))).collect());
                if f == "perm" { r } else { div(r, func("factorial", vec![n(m)])) }
            }
            "gcd" | "lcm" => {
                let mut r = num_bigint::BigInt::from(if f == "gcd" { 0 } else { 1 });
                for e in v() {
                    let b = po::entero_grande(&e)?;
                    r = if f == "gcd" { num_integer::Integer::gcd(&r, &b) } else { num_integer::Integer::lcm(&r, &b) };
                }
                E::Num(Q::from_integer(r))
            }
            "isprime" => E::Bool(po::es_primo(&po::entero_grande(&x)?)),
            "primes" => {
                let f = po::primos(&po::entero_grande(&x)?);
                E::Mul(f.into_iter().map(|(p, k)| if k == 1 { E::Num(Q::from_integer(p)) } else { E::Pow(E::Num(Q::from_integer(p)).into(), n(k).into()) }).collect())
            }
            "divisors" => {
                let b = po::entero_grande(&x)?;
                let mut d = vec![num_bigint::BigInt::from(1)];
                for (p, k) in po::primos(&b) {
                    let base = d.clone();
                    let mut m = p.clone();
                    for _ in 0..k {
                        d.extend(base.iter().map(|x| x * &m));
                        m *= &p;
                    }
                }
                d.sort();
                E::List(d.into_iter().map(|x| E::Num(Q::from_integer(x))).collect())
            }
            // Matrices.
            "det" => mz::det(&x)?,
            "inv" => {
                if matches!(x, E::Mat(..)) { mz::inversa(&x)? } else { pow(x, n(-1)) }
            }
            "transpose" => match x {
                E::Mat(..) => mz::traspuesta(&x)?,
                E::List(v) => E::Mat(1, v.len(), v),
                x => x,
            },
            "tr" => mz::traza(&x)?,
            "rank" => n(mz::rango(&x)? as i64),
            "rref" => mz::rref(&x)?,
            "ker" => {
                let b = mz::nucleo(&x)?;
                if b.is_empty() { E::Str("sólo el vector nulo".into()) } else { E::List(b) }
            }
            "eigenvals" => mz::columna(mz::autovalores(&x)?),
            "eigenvecs" => mz::autovectores(&x)?,
            "charpoly" => mz::caracteristico(&x, &if let Some(E::Sym(s)) = a.get(1) { s.clone() } else { "λ".into() })?,
            "lu" => {
                let (p, l, u) = mz::lu(&x)?;
                E::List(vec![p, l, u])
            }
            "chol" => mz::cholesky(&x)?,
            "qr" => {
                let (q, r) = mz::qr(&x)?;
                E::List(vec![q, r])
            }
            "svd" => mz::singulares(&x)?,
            "norm" => match &x {
                E::Mat(..) | E::List(_) => sqrt(add(v().iter().map(|e| pow(func("abs", vec![e.clone()]), n(2))).collect())),
                _ => func("abs", vec![x]),
            },
            "cross" => {
                quiere(2)?;
                let (p, r) = (plano(&a[..1]), plano(&a[1..]));
                if p.len() != 3 || r.len() != 3 {
                    return Err("El producto vectorial necesita dos vectores de tres componentes".into());
                }
                let c = |i: usize, j: usize| sub(mul(vec![p[i].clone(), r[j].clone()]), mul(vec![p[j].clone(), r[i].clone()]));
                mz::columna(vec![c(1, 2), c(2, 0), c(0, 1)])
            }
            "dot" => {
                quiere(2)?;
                let (p, r) = (plano(&a[..1]), plano(&a[1..]));
                if p.len() != r.len() {
                    return Err("Los vectores tienen distinta longitud".into());
                }
                add(p.into_iter().zip(r).map(|(x, y)| mul(vec![x, y])).collect())
            }
            "identity" => mz::identidad(k(&x)?.min(200)),
            "zeros" | "ones" => {
                let (r, c) = (k(&x)?, a.get(1).map_or(Ok(1), k)?);
                if r * c > 100_000 {
                    return Err("Matriz demasiado grande".into());
                }
                E::Mat(r, c, vec![n(i64::from(f == "ones")); r * c])
            }
            "diag" => {
                if let E::Mat(r, c, w) = &x
                    && r == c
                    && *r > 1
                {
                    return Ok(mz::columna((0..*r).map(|i| w[i * c + i].clone()).collect()));
                }
                let v = v();
                let m = v.len();
                E::Mat(m, m, (0..m * m).map(|i| if i / m == i % m { v[i / m].clone() } else { n(0) }).collect())
            }
            "rows" => n(if let E::Mat(r, ..) = x { r as i64 } else { 1 }),
            "cols" => n(if let E::Mat(_, c, _) = x { c as i64 } else { 1 }),
            "length" => n(v().len() as i64),
            "last" => v().last().cloned().ok_or("Lista vacía")?,
            "row" | "col" => {
                quiere(2)?;
                let (m, i) = (mz::filas(&x)?, k(&a[1])?);
                if f == "row" {
                    let r = m.get(i.wrapping_sub(1)).cloned().ok_or("No existe esa fila")?;
                    E::Mat(1, r.len(), r)
                } else {
                    mz::columna(m.into_iter().map(|r| r.get(i.wrapping_sub(1)).cloned().ok_or_else(|| "No existe esa columna".to_string())).collect::<R<_>>()?)
                }
            }
            "submatrix" => {
                quiere(5)?;
                let m = mz::filas(&x)?;
                let i: Vec<usize> = a[1..].iter().map(k).collect::<R<_>>()?;
                if i[0] < 1 || i[2] < 1 || i[1] > m.len() || i[3] > m[0].len() || i[0] > i[1] || i[2] > i[3] {
                    return Err("Índices fuera de la matriz".into());
                }
                mz::de_filas(m[i[0] - 1..i[1]].iter().map(|r| r[i[2] - 1..i[3]].to_vec()).collect())
            }
            "augment" => {
                let m: Vec<Vec<Vec<E>>> = a.iter().map(mz::filas).collect::<R<_>>()?;
                if m.iter().any(|x| x.len() != m[0].len()) {
                    return Err("Las matrices tienen distinto número de filas".into());
                }
                mz::de_filas((0..m[0].len()).map(|i| m.iter().flat_map(|x| x[i].clone()).collect()).collect())
            }
            "stack" => {
                let m: Vec<Vec<E>> = a.iter().map(|e| if matches!(e, E::Mat(..)) { mz::filas(e) } else { Ok(plano(std::slice::from_ref(e)).into_iter().map(|x| vec![x]).collect()) }).collect::<R<Vec<_>>>()?.into_iter().flatten().collect();
                if m.iter().any(|x| x.len() != m[0].len()) {
                    return Err("Las matrices tienen distinto número de columnas".into());
                }
                mz::de_filas(m)
            }
            "lsolve" => {
                quiere(2)?;
                mz::resuelve(&x, &a[1])?
            }
            // Estadística.
            "mean" => media(&v()),
            "median" => {
                let o = ordena(v())?;
                let m = o.len();
                if m == 0 {
                    return Err("Lista vacía".into());
                }
                if m % 2 == 1 { o[m / 2].clone() } else { mul(vec![q(1, 2), add(vec![o[m / 2 - 1].clone(), o[m / 2].clone()])]) }
            }
            "mode" => {
                let v = v();
                let m = |e: &E| v.iter().filter(|x| *x == e).count();
                let t = v.iter().map(m).max().ok_or("Lista vacía")?;
                let mut r: Vec<E> = vec![];
                for e in &v {
                    if m(e) == t && !r.contains(e) {
                        r.push(e.clone());
                    }
                }
                if r.len() == 1 { r.remove(0) } else { E::List(r) }
            }
            "var" => varianza(&v(), 1)?,
            "varp" => varianza(&v(), 0)?,
            "stdev" => sqrt(varianza(&v(), 1)?),
            "stdevp" => sqrt(varianza(&v(), 0)?),
            "percentile" => {
                quiere(2)?;
                let o = ordena(plano(&a[..1]))?;
                let p = if real(&a[1])? > 1.0 { div(a[1].clone(), n(100)) } else { a[1].clone() };
                if o.is_empty() || real(&p)? < 0.0 {
                    return Err("Percentil no válido".into());
                }
                let h = mul(vec![p, n(o.len() as i64 - 1)]);
                let i = (real(&h)?.floor() as usize).min(o.len() - 1);
                let j = (i + 1).min(o.len() - 1);
                add(vec![o[i].clone(), mul(vec![sub(h, n(i as i64)), sub(o[j].clone(), o[i].clone())])])
            }
            "corr" | "covar" | "slope" | "intercept" => {
                quiere(2)?;
                let (p, r) = (plano(&a[..1]), plano(&a[1..]));
                if p.len() != r.len() || p.len() < 2 {
                    return Err("Hacen falta dos listas de la misma longitud".into());
                }
                let (mp, mr) = (media(&p), media(&r));
                let sxy = add(p.iter().zip(&r).map(|(x, y)| mul(vec![sub(x.clone(), mp.clone()), sub(y.clone(), mr.clone())])).collect());
                let sq = |v: &[E], m: &E| add(v.iter().map(|x| pow(sub(x.clone(), m.clone()), n(2))).collect());
                match f {
                    "corr" => div(sxy, sqrt(mul(vec![sq(&p, &mp), sq(&r, &mr)]))),
                    "covar" => div(sxy, n(p.len() as i64 - 1)),
                    "slope" => div(sxy, sq(&p, &mp)),
                    _ => sub(mr, mul(vec![div(sxy, sq(&p, &mp)), mp])),
                }
            }
            "sum" => add(v()),
            "product" => mul(v()),
            "cumsum" => {
                let mut s = n(0);
                como(&x, plano(&a[..1]).into_iter().map(|e| {
                    s = add(vec![s.clone(), e]);
                    s.clone()
                }).collect())
            }
            "sort" => como(&x, ordena(v())?),
            "reverse" => como(&x, v().into_iter().rev().collect()),
            "unique" => {
                let mut r: Vec<E> = vec![];
                for e in v() {
                    if !r.contains(&e) {
                        r.push(e);
                    }
                }
                como(&x, r)
            }
            "linspace" => {
                quiere(3)?;
                let m = k(&a[2])?.max(2) as i64;
                let d = div(sub(a[1].clone(), x.clone()), n(m - 1));
                mz::columna((0..m).map(|i| add(vec![x.clone(), mul(vec![n(i), d.clone()])])).collect())
            }
            "range" => {
                if a.len() < 2 {
                    return Err("El rango necesita principio y fin".into());
                }
                let p = a.get(2).cloned().unwrap_or(if real(&a[1])? < real(&x)? { mul(vec![n(-1), un(&x)]) } else { un(&x) });
                rango(&x, &a[1], &p)?
            }
            "interp" | "spline" => {
                quiere(3)?;
                let (p, r) = (plano(&a[..1]), plano(&a[1..2]));
                if p.len() != r.len() || p.len() < 2 {
                    return Err("Hacen falta dos listas de la misma longitud".into());
                }
                let mut z: Vec<(f64, E, E)> = p.into_iter().zip(r).map(|(x, y)| Ok((real(&x)?, x, y))).collect::<R<_>>()?;
                z.sort_by(|a, b| a.0.total_cmp(&b.0));
                if z.windows(2).any(|w| w[0].0 == w[1].0) {
                    return Err("Hay valores de x repetidos".into());
                }
                let en = |t: &E| -> R<E> {
                    let v = real(t)?;
                    let i = z.partition_point(|p| p.0 <= v).clamp(1, z.len() - 1);
                    if f == "spline" {
                        let u = crate::unidades::parte(&z[0].2);
                        let (xs, ys): (Vec<f64>, Vec<f64>) = (z.iter().map(|p| p.0).collect(), z.iter().map(|p| real(&p.2)).collect::<R<_>>()?);
                        return Ok(mul(vec![E::Flt(spline(&xs, &ys, i, v)?), u]));
                    }
                    let (p, r) = (&z[i - 1], &z[i]);
                    Ok(add(vec![p.2.clone(), mul(vec![sub(r.2.clone(), p.2.clone()), div(sub(t.clone(), p.1.clone()), sub(r.1.clone(), p.1.clone()))])]))
                };
                match &a[2] {
                    t @ (E::Mat(..) | E::List(_)) => como(t, plano(std::slice::from_ref(t)).iter().map(en).collect::<R<_>>()?),
                    t => en(t)?,
                }
            }
            "polyfit" => {
                let (p, r) = (plano(&a[..1]), plano(a.get(1..2).ok_or("Faltan los valores de y")?));
                let g = a.get(2).map_or(Ok(1), k)?;
                if p.len() != r.len() || p.len() <= g || g > 12 {
                    return Err("Faltan puntos para ese grado".into());
                }
                let c = g + 1;
                let m = E::Mat(p.len(), c, p.iter().flat_map(|x| (0..c).map(move |i| pow(x.clone(), n(i as i64)))).collect());
                let t = mz::traspuesta(&m)?;
                let ma = mz::producto(&t, &m).ok_or("Dimensiones incompatibles")?;
                let mb = mz::producto(&t, &mz::columna(r)).ok_or("Dimensiones incompatibles")?;
                let s = mz::resuelve(&ma, &mb)?;
                match a.get(3) {
                    Some(x) => add(plano(&[s]).into_iter().enumerate().map(|(i, c)| mul(vec![c, pow(x.clone(), n(i as i64))])).collect()),
                    None => s,
                }
            }
            // Distribuciones.
            "dnorm" | "pnorm" | "qnorm" => {
                let m = a.get(1).cloned().unwrap_or(n(0));
                let s = a.get(2).cloned().unwrap_or(n(1));
                if f == "qnorm" {
                    return Ok(add(vec![m, mul(vec![s, inversa_cdf(real(&x)?, &normal, -8.0, 8.0)?])]));
                }
                let z = div(sub(x, m), s.clone());
                if f == "dnorm" {
                    div(exp(mul(vec![q(-1, 2), pow(z, n(2))])), mul(vec![s, sqrt(mul(vec![n(2), E::Pi]))]))
                } else {
                    mul(vec![q(1, 2), add(vec![n(1), func("erf", vec![div(z, sqrt(n(2)))])])])
                }
            }
            "pt" => {
                quiere(2)?;
                E::Flt(t_cdf(real(&x)?, real(&a[1])?))
            }
            "qt" => {
                quiere(2)?;
                let g = real(&a[1])?;
                inversa_cdf(real(&x)?, &|t| t_cdf(t, g), -50.0, 50.0)?
            }
            "pchisq" | "qchisq" => {
                quiere(2)?;
                let g = real(&a[1])?;
                let c = |t: f64| nu::gamma_p(g / 2.0, t / 2.0);
                if f == "pchisq" { E::Flt(c(real(&x)?)) } else { inversa_cdf(real(&x)?, &c, 0.0, 10.0 + 4.0 * g)? }
            }
            "pf" | "qf" => {
                quiere(3)?;
                let (g, h) = (real(&a[1])?, real(&a[2])?);
                let c = |t: f64| if t <= 0.0 { 0.0 } else { nu::beta_i(g * t / (g * t + h), g / 2.0, h / 2.0) };
                if f == "pf" { E::Flt(c(real(&x)?)) } else { inversa_cdf(real(&x)?, &c, 0.0, 100.0)? }
            }
            "dbinom" | "pbinom" => {
                quiere(3)?;
                let (i, m) = (k(&x)? as i64, k(&a[1])? as i64);
                let p = a[2].clone();
                let t = |j: i64| -> E { mul(vec![div(mul((0..j).map(|i| n(m - i)).collect()), func("factorial", vec![n(j)])), pow(p.clone(), n(j)), pow(sub(n(1), p.clone()), n(m - j))]) };
                if f == "dbinom" { t(i) } else { add((0..=i.min(m)).map(t).collect()) }
            }
            "dpois" | "ppois" => {
                quiere(2)?;
                let i = k(&x)? as i64;
                let t = |j: i64| div(mul(vec![pow(a[1].clone(), n(j)), exp(neg(a[1].clone()))]), func("factorial", vec![n(j)]));
                if f == "dpois" { t(i) } else { add((0..=i).map(t).collect()) }
            }
            "dexp" => {
                quiere(2)?;
                mul(vec![a[1].clone(), exp(neg(mul(vec![a[1].clone(), x])))])
            }
            "pexp" => {
                quiere(2)?;
                sub(n(1), exp(neg(mul(vec![a[1].clone(), x]))))
            }
            // Álgebra.
            "simplify" => cada(&x, &po::simplifica),
            "expand" => cada(&x, &po::expande),
            "factor" => {
                if x.entero().is_some_and(|k| k.abs() > 1) {
                    return aplica("primes", a).unwrap_or(Ok(E::Undef));
                }
                cada(&x, &po::factoriza)
            }
            "SI" => {
                let u = crate::unidades::parte(&x);
                div(x, u)
            }
            "concat" => E::Str(v().iter().map(|e| if let E::Str(s) = e { s.clone() } else { real_si(e).map_or_else(String::new, |v| format!("{}", (v * 1e6).round() / 1e6)) }).collect()),
            "lookup" => {
                // buscarv(valor; tabla; columna)
                quiere(3)?;
                let m = mz::filas(&a[1])?;
                let c = k(&a[2])?;
                let r = m.iter().find(|r| rel(Op::Ig, r[0].clone(), x.clone()) == E::Bool(true)).ok_or("No se ha encontrado el valor en la primera columna")?;
                r.get(c.wrapping_sub(1)).cloned().ok_or("No existe esa columna")?
            }
            "match" => {
                quiere(2)?;
                let i = plano(&a[1..]).iter().position(|e| rel(Op::Ig, e.clone(), x.clone()) == E::Bool(true)).ok_or("No se ha encontrado el valor")?;
                n(i as i64 + 1)
            }
            "polyroots" => {
                // Coeficientes de mayor a menor, o un polinomio con una variable.
                if let [s] = x.simbolos().as_slice() {
                    let r = crate::resolver::polinomica(&x, s, true)?;
                    return Ok(mz::columna(r));
                }
                let c = v();
                let m = c.len();
                let p = add(c.into_iter().enumerate().map(|(i, c)| mul(vec![c, pow(sym("x\u{1}"), n((m - 1 - i) as i64))])).collect());
                mz::columna(crate::resolver::polinomica(&p, "x\u{1}", true)?)
            }
            _ => return Err(String::new()),
        })
    })())
    .filter(|r| !matches!(r,Err(e) if e.is_empty()))
}
fn cada(e: &E, f: &dyn Fn(&E) -> E) -> E {
    match e {
        E::Mat(r, c, v) => E::Mat(*r, *c, v.iter().map(|x| cada(x, f)).collect()),
        E::List(v) => E::List(v.iter().map(|x| cada(x, f)).collect()),
        E::Rel(o, a, b) => E::Rel(*o, f(a).into(), f(b).into()),
        E::Cases(v) => E::Cases(v.iter().map(|(a, c)| (f(a), c.clone())).collect()),
        e => f(e),
    }
}
fn un(e: &E) -> E {
    crate::unidades::parte(e)
}
pub fn rango(a: &E, b: &E, p: &E) -> R<E> {
    let (x, y, z) = (real(a)?, real(b)?, real(p)?);
    if z == 0.0 {
        return Err("El paso no puede ser cero".into());
    }
    let m = ((y - x) / z + 1e-9).floor();
    if m > 200_000.0 {
        return Err("El rango tiene demasiados valores".into());
    }
    Ok(mz::columna((0..=m.max(-1.0) as i64).map(|i| add(vec![a.clone(), mul(vec![n(i), p.clone()])])).collect()))
}
fn exacto_log(q: &Q, b: i64) -> Option<i64> {
    let v = qf(q);
    if v <= 0.0 {
        return None;
    }
    let k = v.ln() / (b as f64).ln();
    let r = k.round();
    if (k - r).abs() > 1e-9 {
        return None;
    }
    (pow(n(b), n(r as i64)) == E::Num(q.clone())).then_some(r as i64)
}
fn spline(x: &[f64], y: &[f64], i: usize, t: f64) -> R<f64> {
    let m = x.len();
    let mut a = vec![vec![0.0; m]; m];
    let mut b = vec![0.0; m];
    a[0][0] = 1.0;
    a[m - 1][m - 1] = 1.0;
    for j in 1..m - 1 {
        let (h, g) = (x[j] - x[j - 1], x[j + 1] - x[j]);
        a[j][j - 1] = h;
        a[j][j] = 2.0 * (h + g);
        a[j][j + 1] = g;
        b[j] = 6.0 * ((y[j + 1] - y[j]) / g - (y[j] - y[j - 1]) / h);
    }
    let s = nu::lineal(a, b).ok_or("No se ha podido interpolar")?;
    let h = x[i] - x[i - 1];
    let (p, r) = ((x[i] - t) / h, (t - x[i - 1]) / h);
    Ok(p * y[i - 1] + r * y[i] + ((p.powi(3) - p) * s[i - 1] + (r.powi(3) - r) * s[i]) * h * h / 6.0)
}
