//! Ecuaciones, sistemas e inecuaciones: primero exacto, después numérico comprobado.
use crate::expr::*;
use crate::numerico::{self, C};
use crate::polinomio::*;

/// Raíces de un polinomio en x. Con `todas` incluye las complejas y repite las múltiples.
pub fn polinomica(e: &E, x: &str, todas: bool) -> R<Vec<E>> {
    let c = coefs(e, x).ok_or("No es un polinomio")?;
    let mut r = vec![];
    if let Some(p) = racional(&c) {
        if p.len() < 2 {
            return Ok(r);
        }
        for (f, k) in qfactores(&p).1 {
            let v = irreducible(&f.into_iter().map(E::Num).collect::<Vec<_>>())?;
            for x in v {
                for _ in 0..if todas { k } else { 1 } {
                    r.push(x.clone());
                }
            }
        }
    } else {
        r = irreducible(&c)?;
    }
    if !todas {
        let mut u: Vec<E> = vec![];
        for x in r {
            if !u.contains(&x) {
                u.push(x)
            }
        }
        r = u;
    }
    ordena(&mut r);
    Ok(r)
}
pub fn ordena(r: &mut [E]) {
    if r.iter().all(|e| numerico::complejo(e).is_some()) {
        let k = |e: &E| numerico::complejo(e).unwrap_or(C::r(0.0));
        r.sort_by(|a, b| {
            let (a, b) = (k(a), k(b));
            b.real().cmp(&a.real()).then(a.re.total_cmp(&b.re)).then(b.im.total_cmp(&a.im))
        });
    }
}
fn irreducible(c: &[E]) -> R<Vec<E>> {
    let g = c.len() - 1;
    let s = |e: E| simplifica(&e);
    // x^k común.
    if g > 0 && c[0].es_cero() {
        let mut r = irreducible(&c[1..])?;
        if !r.contains(&n(0)) {
            r.insert(0, n(0));
        }
        return Ok(r);
    }
    Ok(match g {
        0 => vec![],
        1 => vec![s(neg(div(c[0].clone(), c[1].clone())))],
        2 => {
            let d = s(sub(pow(c[1].clone(), n(2)), mul(vec![n(4), c[2].clone(), c[0].clone()])));
            let den = mul(vec![n(2), c[2].clone()]);
            if d.es_cero() {
                return Ok(vec![s(neg(div(c[1].clone(), den)))]);
            }
            let r = sqrt(factoriza_num(&d));
            [-1, 1].iter().map(|k| s(expande(&div(add(vec![neg(c[1].clone()), mul(vec![n(*k), r.clone()])]), den.clone())))).collect()
        }
        _ => {
            // Sólo potencias múltiplos de k: x^k = u.
            let k = (2..=g).rev().find(|k| c.iter().enumerate().all(|(i, a)| i % k == 0 || a.es_cero()));
            if let Some(k) = k {
                let u: Vec<E> = c.iter().step_by(k).cloned().collect();
                let mut r = vec![];
                for u in irreducible(&u)? {
                    let z = numerico::complejo(&u);
                    let (m, base) = if z.is_some_and(|z| z.real() && z.re < 0.0) { (pow(neg(u.clone()), q(1, k as i64)), 1) } else { (pow(u.clone(), q(1, k as i64)), 0) };
                    for j in 0..k as i64 {
                        let a = mul(vec![q(2 * j + base, k as i64), E::Pi]);
                        let w = add(vec![func("cos", vec![a.clone()]), mul(vec![E::I, func("sin", vec![a])])]);
                        r.push(expande(&mul(vec![m.clone(), w])));
                    }
                }
                return Ok(r);
            }
            let f: Vec<f64> = c.iter().map(|a| numerico::real_si(a).ok_or("Ecuación de grado mayor que 2 con coeficientes simbólicos: da valores a los parámetros")).collect::<Result<_, _>>()?;
            // Cúbicas con una raíz real sencilla se dejan en decimales: es lo que se puede leer.
            raices_c(&f).into_iter().map(numerico::de_c).collect()
        }
    })
}
/// Prepara √(4a²−4b) = 2√(a²−b).
fn factoriza_num(e: &E) -> E {
    if let E::Add(v) = e {
        let c = contenido(v);
        if let r @ E::Num(_) = sqrt(E::Num(c.clone()))
            && !r.es_uno()
        {
            let d = add(v.iter().map(|t| mul(vec![E::Num(c.recip()), t.clone()])).collect());
            return E::Mul(vec![E::Num(c), d]);
        }
    }
    e.clone()
}

/// Despeja x en e = 0.
pub fn ecuacion(e: &E, x: &str) -> R<Vec<E>> {
    let e = if e.alguno(&|y| matches!(y, E::Cases(_))) { e.clone() } else { simplifica(e) };
    if !e.tiene(x) {
        return if e.es_cero() { Err(format!("Se cumple para cualquier {x}")) } else { Ok(vec![]) };
    }
    if let E::Cases(v) = &e {
        let mut r = vec![];
        for (i, (a, c)) in v.iter().enumerate() {
            let c = y(v[..i].iter().map(|(_, c)| no(c.clone())).chain([c.clone()]).collect());
            for s in ecuacion(a, x)? {
                if c.cambia(x, &s) == E::Bool(true) {
                    r.push(s);
                }
            }
        }
        return Ok(r);
    }
    let (a, b) = numden(&e);
    let a = expande(&a);
    let valida = |s: &E| {
        let d = b.cambia(x, s);
        !(d.es_cero() || matches!(d, E::Undef) || numerico::complejo(&d).is_some_and(|z| z.abs() < 1e-12))
    };
    if coefs(&a, x).is_some() {
        return Ok(polinomica(&a, x, false)?.into_iter().filter(|s| valida(s)).collect());
    }
    // Producto nulo.
    let f = factoriza_comun(&a);
    if f.len() > 1 {
        let mut r = vec![];
        for g in f {
            if g.tiene(x) {
                for s in ecuacion(&g, x)? {
                    if !r.contains(&s) && valida(&s) {
                        r.push(s)
                    }
                }
            }
        }
        ordena(&mut r);
        return Ok(r);
    }
    if let Some(r) = aisla(&a, x) {
        let r: Vec<E> = r.into_iter().filter(|s| valida(s) && comprueba(&a, x, s)).collect();
        if !r.is_empty() {
            return Ok(r);
        }
    }
    // Cambio u = g(x): polinomio en eˣ, sen x, ln x, √x…
    let mut cand: Vec<E> = vec![];
    fn busca(e: &E, x: &str, out: &mut Vec<E>) {
        if (matches!(e, E::Fn(..)) || matches!(e,E::Pow(_,k) if k.entero().is_none())) && e.tiene(x) && !out.contains(e) {
            out.push(e.clone());
        }
        for h in e.hijos() {
            busca(h, x, out);
        }
    }
    busca(&a, x, &mut cand);
    cand.sort_by_key(E::tam);
    for g in cand {
        let u = E::Sym("\u{1}u".into());
        let mut t = a.cambia_e(&g, &u);
        if let E::Pow(b, k) = &g
            && **b == E::Eul
        {
            // e^{2x} = u²
            t = a.mapa(&mut |h| exponenciales(h, k, &u));
            if let E::Pow(..) = a {
                t = exponenciales(&a, k, &u);
            }
        }
        if let E::Fn(f, z) = &g {
            let par = |f: &str, s: i64| (pow(E::Fn(f.into(), z.clone()), n(2)), add(vec![n(1), mul(vec![n(s), pow(u.clone(), n(2))])]));
            if f == "sin" || f == "cos" {
                let (d, h) = par(if f == "sin" { "cos" } else { "sin" }, -1);
                t = t.cambia_e(&d, &h);
            }
        }
        if t.tiene(x) {
            continue;
        }
        if let Ok(us) = polinomica(&numden(&t).0, "\u{1}u", false) {
            let mut r = vec![];
            for s in us {
                if let Ok(v) = ecuacion(&sub(g.clone(), s), x) {
                    r.extend(v.into_iter().filter(|s| valida(s) && comprueba(&a, x, s)));
                }
            }
            if !r.is_empty() {
                ordena(&mut r);
                r.dedup();
                return Ok(r);
            }
        }
    }
    numerica(&e, x, None)
}
fn exponenciales(e: &E, k: &E, u: &E) -> E {
    if let E::Pow(b, m) = e
        && **b == E::Eul
    {
        let r = simplifica(&div((**m).clone(), k.clone()));
        if r.es_num() {
            return pow(u.clone(), r);
        }
        let r = expande(&sub((**m).clone(), k.clone()));
        if r.simbolos().is_empty() {
            return mul(vec![exp(r), u.clone()]);
        }
    }
    e.mapa(&mut |h| exponenciales(h, k, u))
}
fn factoriza_comun(a: &E) -> Vec<E> {
    match a {
        E::Mul(v) => v.iter().map(|f| if let E::Pow(b, k) = f && k.positivo() { (**b).clone() } else { f.clone() }).filter(|f| !f.simbolos().is_empty()).collect(),
        E::Add(_) => match factoriza(a) {
            E::Mul(v) => factoriza_comun(&E::Mul(v)),
            _ => vec![a.clone()],
        },
        _ => vec![a.clone()],
    }
}
fn comprueba(a: &E, x: &str, s: &E) -> bool {
    let v = a.cambia(x, s);
    match numerico::complejo(&v) {
        Some(z) => z.abs() < 1e-7,
        None => !matches!(v, E::Undef),
    }
}
/// Deshace operaciones cuando x aparece una sola vez.
fn aisla(e: &E, x: &str) -> Option<Vec<E>> {
    let mut lados = vec![(e.clone(), n(0))];
    let mut r = vec![];
    let mut pasos = 0;
    while let Some((a, b)) = lados.pop() {
        pasos += 1;
        if pasos > 60 {
            return None;
        }
        match a {
            E::Sym(ref s) if s == x => r.push(simplifica(&b)),
            E::Add(v) => {
                let (p, q): (Vec<E>, Vec<E>) = v.into_iter().partition(|t| t.tiene(x));
                if p.len() != 1 {
                    return None;
                }
                lados.push((p.into_iter().next()?, sub(b, add(q))));
            }
            E::Mul(v) => {
                let (p, q): (Vec<E>, Vec<E>) = v.into_iter().partition(|t| t.tiene(x));
                if p.len() != 1 {
                    return None;
                }
                lados.push((p.into_iter().next()?, div(b, mul(q))));
            }
            E::Pow(c, k) if !k.tiene(x) => {
                let s = pow(b.clone(), pow((*k).clone(), n(-1)));
                if k.entero().is_some_and(|k| k % 2 == 0) {
                    lados.push(((*c).clone(), neg(s.clone())));
                }
                lados.push((*c, s));
            }
            E::Pow(c, k) if !c.tiene(x) => {
                if numerico::real_si(&b).is_some_and(|v| v <= 0.0) {
                    return Some(r);
                }
                lados.push((*k, div(ln(b), ln(*c))));
            }
            E::Fn(f, v) if v.len() == 1 => {
                let z = v.into_iter().next()?;
                let g = |s: &str| func(s, vec![b.clone()]);
                match f.as_str() {
                    "ln" => lados.push((z, exp(b))),
                    "sin" => {
                        lados.push((z.clone(), sub(E::Pi, g("asin"))));
                        lados.push((z, g("asin")));
                    }
                    "cos" => {
                        lados.push((z.clone(), neg(g("acos"))));
                        lados.push((z, g("acos")));
                    }
                    "tan" => lados.push((z, g("atan"))),
                    "asin" => lados.push((z, g("sin"))),
                    "acos" => lados.push((z, g("cos"))),
                    "atan" => lados.push((z, g("tan"))),
                    "sinh" => lados.push((z, g("asinh"))),
                    "tanh" => lados.push((z, g("atanh"))),
                    "cosh" => {
                        lados.push((z.clone(), neg(g("acosh"))));
                        lados.push((z, g("acosh")));
                    }
                    "abs" => {
                        if numerico::real_si(&b).is_some_and(|v| v < 0.0) {
                            continue;
                        }
                        lados.push((z.clone(), neg(b.clone())));
                        lados.push((z, b));
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    r.dedup();
    Some(r)
}
/// Barrido numérico. `cerca` acota la búsqueda alrededor de un valor.
pub fn numerica(e: &E, x: &str, cerca: Option<(f64, f64)>) -> R<Vec<E>> {
    let otros: Vec<String> = e.simbolos().into_iter().filter(|s| s != x).collect();
    if !otros.is_empty() {
        return Err(format!("No se puede despejar {x} de forma exacta. Da un valor a {}", otros.join(", ")));
    }
    let f = numerico::real_en(e, x);
    let mut r = vec![];
    let tramos: Vec<(f64, f64, usize)> = match cerca {
        Some((a, b)) => vec![(a, b, 4000)],
        None => vec![(-10.0, 10.0, 4001), (-1000.0, -10.0, 4000), (10.0, 1000.0, 4000), (-1e6, -1000.0, 2000), (1000.0, 1e6, 2000)],
    };
    for (i, (a, b, k)) in tramos.into_iter().enumerate() {
        for v in numerico::raices(&f, a, b, k) {
            if r.iter().all(|u: &f64| (u - v).abs() > 1e-9 * (1.0 + v.abs())) {
                r.push(v)
            }
        }
        // Una función periódica tiene infinitas raíces: bastan las del tramo central.
        if i == 0 && r.len() > 4 || r.len() > 24 {
            break;
        }
    }
    if r.is_empty() {
        return Err("No se han encontrado soluciones reales".into());
    }
    r.sort_by(f64::total_cmp);
    Ok(r.into_iter()
        .map(|v| {
            let k = v.round();
            if (v - k).abs() < 1e-9 && e.cambia(x, &n(k as i64)).es_cero() { n(k as i64) } else { E::Flt(v) }
        })
        .collect())
}

pub type Sol = Vec<(String, E)>;
/// Sistema de ecuaciones (cada una igualada a cero). Devuelve cada solución como lista de valores.
pub fn sistema(ecs: &[E], xs: &[String], inicio: Option<&[E]>) -> R<Vec<Sol>> {
    if xs.is_empty() || ecs.is_empty() {
        return Err("Faltan ecuaciones o incógnitas".into());
    }
    if let Some(ini) = inicio {
        return Ok(vec![sis_num(ecs, xs, Some(ini))?]);
    }
    if ecs.len() == 1 && xs.len() == 1 {
        return Ok(ecuacion(&ecs[0], &xs[0])?.into_iter().map(|s| vec![(xs[0].clone(), s)]).collect());
    }
    let nums: Vec<E> = ecs.iter().map(|e| expande(&numden(e).0)).collect();
    // Lineal.
    let mut a = vec![];
    let mut b = vec![];
    let lineal = nums.iter().all(|e| {
        let mut resto = e.clone();
        for x in xs {
            let Some(c) = coefs(&resto, x).filter(|c| c.len() <= 2) else { return false };
            let k = c.get(1).cloned().unwrap_or(n(0));
            if xs.iter().any(|y| k.tiene(y)) {
                return false;
            }
            a.push(k);
            resto = c[0].clone();
        }
        b.push(neg(resto));
        true
    });
    if lineal {
        let s = crate::matriz::resuelve(&E::Mat(ecs.len(), xs.len(), a), &crate::matriz::columna(b))?;
        let v = crate::matriz::vector(&s).unwrap_or_default();
        return Ok(vec![xs.iter().cloned().zip(v.into_iter().map(|e| simplifica(&e))).collect()]);
    }
    // Sustitución: despeja una incógnita en la ecuación más sencilla.
    if let Some(r) = sustituye(&nums, xs, 0)
        && !r.is_empty()
    {
        return Ok(r);
    }
    Ok(vec![sis_num(ecs, xs, None)?])
}
fn sustituye(ecs: &[E], xs: &[String], prof: usize) -> Option<Vec<Sol>> {
    if prof > 6 {
        return None;
    }
    if xs.is_empty() {
        let bien = ecs.iter().all(|e| e.es_cero() || numerico::complejo(&simplifica(e)).is_some_and(|z| z.abs() < 1e-8));
        return Some(if bien { vec![vec![]] } else { vec![] });
    }
    let ecs: Vec<E> = ecs.iter().filter(|e| !e.es_cero()).cloned().collect();
    let mut op: Vec<(usize, usize, usize)> = vec![];
    for (i, e) in ecs.iter().enumerate() {
        for (j, x) in xs.iter().enumerate() {
            if let Some(c) = coefs(e, x).filter(|c| c.len() > 1 && c.len() <= 3) {
                let k = c.last()?;
                let coste = c.len() * 100 + if xs.iter().any(|y| k.tiene(y)) { 1000 } else { 0 } + e.tam();
                op.push((coste, i, j));
            } else if e.tiene(x) && xs.iter().filter(|y| e.tiene(y)).count() == 1 {
                op.push((50 + e.tam(), i, j));
            }
        }
    }
    op.sort();
    let (_, i, j) = *op.first()?;
    let x = &xs[j];
    let sols = ecuacion(&ecs[i], x).ok()?;
    let quedan: Vec<String> = xs.iter().filter(|y| *y != x).cloned().collect();
    let mut out = vec![];
    for s in sols {
        let r: Vec<E> = ecs.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, e)| expande(&numden(&simplifica(&e.cambia(x, &s))).0)).collect();
        for mut t in sustituye(&r, &quedan, prof + 1)? {
            let mut v = s.clone();
            for (y, e) in &t {
                v = v.cambia(y, e);
            }
            t.push((x.clone(), simplifica(&v)));
            t.sort_by_key(|(y, _)| xs.iter().position(|z| z == y));
            if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    Some(out)
}
fn sis_num(ecs: &[E], xs: &[String], ini: Option<&[E]>) -> R<Sol> {
    for e in ecs {
        if let Some(s) = e.simbolos().iter().find(|s| !xs.contains(s)) {
            return Err(format!("«{s}» no tiene valor"));
        }
    }
    let unidades: Vec<E> = ini.map_or_else(|| vec![n(1); xs.len()], |v| v.iter().map(crate::unidades::parte).collect());
    let f: Vec<E> = ecs.iter().map(numerico::flotante).collect();
    let g = |v: &[f64]| -> Option<Vec<f64>> { f.iter().map(|e| numerico::cev(e, &|s| xs.iter().position(|x| x == s).map(|i| C::r(v[i]))).filter(|z| z.im.abs() < 1e-9 * (1.0 + z.re.abs())).map(|z| z.re)).collect() };
    let k = xs.len();
    let mut semillas: Vec<Vec<f64>> = vec![];
    if let Some(v) = ini {
        semillas.push(v.iter().map(|e| numerico::real_si(e).ok_or("El valor inicial debe ser un número")).collect::<Result<_, _>>()?);
    } else {
        for m in [1.0, 0.1, 10.0, 100.0] {
            for s in 0..(1usize << k.min(4)) {
                semillas.push((0..k).map(|i| if s >> (i % 4) & 1 == 0 { m } else { -m } * (1.0 + 0.17 * i as f64)).collect());
            }
        }
    }
    for s in semillas {
        if let Some(v) = numerico::newton(&g, &s) {
            return Ok(xs
                .iter()
                .cloned()
                .zip(v.into_iter().zip(unidades).map(|(x, u)| {
                    let r = x.round();
                    mul(vec![if (x - r).abs() < 1e-11 * (1.0 + r.abs()) && r.abs() < 1e12 { n(r as i64) } else { E::Flt(x) }, u])
                }))
                .collect());
        }
    }
    Err("El sistema no converge. Indica un valor inicial próximo a la solución".into())
}

/// Inecuación de una variable: conjunto solución por intervalos.
pub fn inecuacion(e: &E, x: &str) -> R<E> {
    // Puntos donde puede cambiar la verdad de la condición.
    let mut cortes: Vec<E> = vec![];
    fn atomos(e: &E, out: &mut Vec<E>) {
        match e {
            E::Rel(_, a, b) => out.push(sub((**a).clone(), (**b).clone())),
            e => {
                for h in e.hijos() {
                    atomos(h, out)
                }
            }
        }
    }
    let mut at = vec![];
    atomos(e, &mut at);
    for a in &at {
        let (p, d) = numden(&simplifica(a));
        for t in [p, d] {
            if t.tiene(x) {
                match ecuacion(&t, x) {
                    Ok(v) => cortes.extend(v.into_iter().filter(|s| numerico::real_si(s).is_some())),
                    Err(m) if m.starts_with("No se han") => {}
                    Err(m) => return Err(m),
                }
            }
        }
    }
    let val = |e: &E| numerico::real_si(e).unwrap_or(0.0);
    cortes.sort_by(|a, b| val(a).total_cmp(&val(b)));
    cortes.dedup_by(|a, b| (val(a) - val(b)).abs() < 1e-12);
    let cierto = |t: f64| numerico::verdad(e, &|s| (s == x).then_some(C::r(t))).unwrap_or(false);
    let en = |c: &E| e.cambia(x, c) == E::Bool(true);
    let mut r: Vec<E> = vec![];
    let v = sym(x);
    let k = cortes.len();
    if k == 0 {
        return Ok(E::Bool(cierto(0.123)));
    }
    let medio = |i: usize| if i == 0 { val(&cortes[0]) - 1.0 } else if i == k { val(&cortes[k - 1]) + 1.0 } else { (val(&cortes[i - 1]) + val(&cortes[i])) / 2.0 };
    let mut i = 0;
    while i <= k {
        if cierto(medio(i)) {
            let ini = (i > 0).then(|| (cortes[i - 1].clone(), en(&cortes[i - 1])));
            let mut j = i;
            while j < k && en(&cortes[j]) && cierto(medio(j + 1)) {
                j += 1;
            }
            let fin = (j < k).then(|| (cortes[j].clone(), en(&cortes[j])));
            let a = ini.map(|(c, d)| E::Rel(if d { Op::MayIg } else { Op::May }, v.clone().into(), c.into()));
            let b = fin.map(|(c, d)| E::Rel(if d { Op::MenIg } else { Op::Men }, v.clone().into(), c.into()));
            r.push(match (a, b) {
                (Some(E::Rel(o, _, c)), Some(b)) => E::And(vec![E::Rel(o.vuelta(), c, v.clone().into()), b]),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                _ => return Ok(E::Bool(true)),
            });
            i = j + 1;
        } else {
            // Punto aislado.
            if i < k && en(&cortes[i]) && !cierto(medio(i + 1)) {
                r.push(E::Rel(Op::Ig, v.clone().into(), cortes[i].clone().into()));
            }
            i += 1;
        }
    }
    Ok(match r.len() {
        0 => E::Bool(false),
        1 => r.remove(0),
        _ => E::Or(r),
    })
}
