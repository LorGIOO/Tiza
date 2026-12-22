//! Desarrollar, factorizar, simplificar fracciones y polinomios con coeficientes exactos.
use crate::expr::*;
use crate::numerico::C;
use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub fn expande(e: &E) -> E {
    match e {
        E::Add(v) => add(v.iter().map(expande).collect()),
        E::Mul(v) => {
            let mut r = vec![n(1)];
            for f in v {
                let f = expande(f);
                let t = if let E::Add(t) = f { t } else { vec![f] };
                if r.len() * t.len() > 4000 {
                    return e.clone();
                }
                let p: Vec<E> = r.iter().flat_map(|a| t.iter().map(move |b| mul(vec![a.clone(), b.clone()]))).collect();
                r = if let E::Add(v) = add(p) { v } else { vec![add(r.iter().flat_map(|a| t.iter().map(move |b| mul(vec![a.clone(), b.clone()]))).collect())] };
            }
            add(r)
        }
        E::Pow(b, k) => {
            let b = expande(b);
            match k.entero() {
                Some(k) if (2..=64).contains(&k) && matches!(b, E::Add(_)) => {
                    let mut r = b.clone();
                    for _ in 1..k {
                        r = expande(&E::Mul(vec![r, b.clone()]));
                    }
                    r
                }
                Some(k) if k < -1 && matches!(b, E::Add(_)) => pow(expande(&pow(b, n(-k))), n(-1)),
                _ => pow(b, expande(k)),
            }
        }
        E::Fn(..) | E::Mat(..) | E::List(_) | E::Rel(..) | E::Cases(_) => e.mapa(&mut expande),
        _ => e.clone(),
    }
}
/// Coeficientes de un polinomio en x (de menor a mayor grado), o None si no lo es.
pub fn coefs(e: &E, x: &str) -> Option<Vec<E>> {
    let e = expande(e);
    let t = if let E::Add(v) = e { v } else { vec![e] };
    let mut c: Vec<Vec<E>> = vec![vec![]];
    for t in t {
        let f = if let E::Mul(v) = t { v } else { vec![t] };
        let (mut g, mut r) = (0usize, vec![]);
        for f in f {
            match &f {
                E::Sym(s) if s == x => g += 1,
                E::Pow(b, k) if **b == sym(x) => g += usize::try_from(k.entero()?).ok().filter(|k| *k <= 400)?,
                f if f.tiene(x) => return None,
                _ => r.push(f),
            }
        }
        if c.len() <= g {
            c.resize(g + 1, vec![]);
        }
        c[g].push(mul(r));
    }
    let mut c: Vec<E> = c.into_iter().map(add).collect();
    while c.len() > 1 && c.last().is_some_and(E::es_cero) {
        c.pop();
    }
    Some(c)
}
pub fn de_coefs(c: &[E], x: &str) -> E {
    add(c.iter().enumerate().map(|(i, a)| mul(vec![a.clone(), pow(sym(x), n(i as i64))])).collect())
}
pub fn racional(c: &[E]) -> Option<Vec<Q>> {
    c.iter().map(|e| if let E::Num(v) = e { Some(v.clone()) } else { None }).collect()
}
pub fn qpoly(c: &[Q], x: &str) -> E {
    de_coefs(&c.iter().cloned().map(E::Num).collect::<Vec<_>>(), x)
}
fn limpia(c: &mut Vec<Q>) {
    while c.len() > 1 && c.last().is_some_and(Zero::is_zero) {
        c.pop();
    }
}
pub fn qdiv(a: &[Q], b: &[Q]) -> (Vec<Q>, Vec<Q>) {
    let mut r = a.to_vec();
    limpia(&mut r);
    let l = b.len();
    if r.len() < l {
        return (vec![Q::zero()], r);
    }
    let mut c = vec![Q::zero(); r.len() - l + 1];
    for i in (0..c.len()).rev() {
        let k = &r[i + l - 1] / &b[l - 1];
        for j in 0..l {
            let t = &k * &b[j];
            r[i + j] -= t;
        }
        c[i] = k;
    }
    r.truncate((l - 1).max(1));
    if l == 1 {
        r = vec![Q::zero()];
    }
    limpia(&mut r);
    (c, r)
}
fn nulo(a: &[Q]) -> bool {
    a.iter().all(Zero::is_zero)
}
pub fn qgcd(a: &[Q], b: &[Q]) -> Vec<Q> {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    limpia(&mut a);
    limpia(&mut b);
    while !nulo(&b) {
        let r = qdiv(&a, &b).1;
        a = b;
        b = r;
        if let Some(l) = b.last().cloned().filter(|l| !l.is_zero()) {
            b.iter_mut().for_each(|x| *x /= &l);
        }
    }
    if let Some(l) = a.last().cloned().filter(|l| !l.is_zero()) {
        a.iter_mut().for_each(|x| *x /= &l);
    }
    a
}
pub fn qmul(a: &[Q], b: &[Q]) -> Vec<Q> {
    let mut r = vec![Q::zero(); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            r[i + j] += x * y;
        }
    }
    r
}
pub fn qderiva(a: &[Q]) -> Vec<Q> {
    if a.len() < 2 { vec![Q::zero()] } else { a.iter().enumerate().skip(1).map(|(i, x)| x * Q::from_integer(i.into())).collect() }
}
/// Raíces complejas numéricas (Aberth) pulidas con Newton.
pub fn raices_c(c: &[f64]) -> Vec<C> {
    let g = c.len() - 1;
    if g == 0 {
        return vec![];
    }
    let l = c[g];
    let a: Vec<f64> = c.iter().map(|x| x / l).collect();
    let eval = |z: C| a.iter().rev().fold((C::r(0.0), C::r(0.0)), |(p, d), k| (p * z + C::r(*k), d * z + p));
    let radio = a[..g].iter().enumerate().map(|(i, x)| x.abs().powf(1.0 / (g - i) as f64)).fold(0.0, f64::max).max(1e-3);
    let mut z: Vec<C> = (0..g).map(|i| C::new(0.0, 0.7 + std::f64::consts::TAU * i as f64 / g as f64).exp() * C::r(radio)).collect();
    for _ in 0..500 {
        let mut m = 0f64;
        for i in 0..g {
            let (p, d) = eval(z[i]);
            if p.abs() == 0.0 {
                continue;
            }
            let k = p / d;
            let s = (0..g).filter(|j| *j != i).fold(C::r(0.0), |s, j| s + C::r(1.0) / (z[i] - z[j]));
            let w = k / (C::r(1.0) - k * s);
            if w.finito() {
                z[i] = z[i] - w;
                m = m.max(w.abs() / (1e-300 + z[i].abs()));
            }
        }
        if m < 1e-15 {
            break;
        }
    }
    for z in &mut z {
        if z.im.abs() < 1e-9 * (1e-3 * radio + z.re.abs()) {
            // Real: Newton en la recta para dejarlo limpio.
            let mut x = z.re;
            for _ in 0..3 {
                let (p, d) = eval(C::r(x));
                if d.re.abs() > 1e-9 {
                    x -= p.re / d.re;
                }
            }
            *z = C::r(x);
        } else if z.re.abs() < 1e-14 * z.im.abs() {
            z.re = 0.0;
        }
    }
    z.sort_by(|a, b| a.re.total_cmp(&b.re).then(a.im.total_cmp(&b.im)));
    z
}
fn a_racional(x: f64, max: i64) -> Option<Q> {
    let (mut h, mut k) = ((1i64, 0i64), (0i64, 1i64));
    let mut y = x;
    for _ in 0..30 {
        let a = y.floor();
        if a.abs() > 1e12 {
            return None;
        }
        let a = a as i64;
        h = (a.checked_mul(h.0)?.checked_add(h.1)?, h.0);
        k = (a.checked_mul(k.0)?.checked_add(k.1)?, k.0);
        if k.0 > max {
            return None;
        }
        if (h.0 as f64 / k.0 as f64 - x).abs() <= 1e-9 * (1.0 + x.abs()) {
            return Some(Q::new(h.0.into(), k.0.into()));
        }
        y = 1.0 / (y - a as f64);
    }
    None
}
/// Factores irreducibles sobre Q con su multiplicidad. El primero es la constante.
pub fn qfactores(p: &[Q]) -> (Q, Vec<(Vec<Q>, usize)>) {
    let mut p = p.to_vec();
    limpia(&mut p);
    let l = p.last().cloned().unwrap_or_else(Q::one);
    p.iter_mut().for_each(|x| *x /= &l);
    let mut out: Vec<(Vec<Q>, usize)> = vec![];
    let mut cte = l;
    if p.len() < 2 {
        return (cte, out);
    }
    // Parte libre de cuadrados: p / mcd(p, p').
    let g = qgcd(&p, &qderiva(&p));
    let mut s = qdiv(&p, &g).0;
    let mut fs: Vec<Vec<Q>> = vec![];
    while s.len() > 2 {
        let r = raices_c(&s.iter().map(qf).collect::<Vec<_>>());
        let k = r.len();
        let mut hallado = None;
        'busca: for t in 1..=k / 2 {
            if k > 14 && t > 2 {
                break;
            }
            let mut ix: Vec<usize> = (0..t).collect();
            loop {
                // Producto de (x − r) para el subconjunto; si sale racional se comprueba dividiendo.
                let mut c = vec![C::r(1.0)];
                for i in &ix {
                    let mut d = vec![C::r(0.0); c.len() + 1];
                    for (j, a) in c.iter().enumerate() {
                        d[j + 1] = d[j + 1] + *a;
                        d[j] = d[j] - *a * r[*i];
                    }
                    c = d;
                }
                if c.iter().all(|z| z.im.abs() < 1e-7 * (1.0 + z.re.abs()))
                    && let Some(c) = c.iter().map(|z| a_racional(z.re, 1_000_000)).collect::<Option<Vec<Q>>>()
                    && nulo(&qdiv(&s, &c).1)
                {
                    hallado = Some(c);
                    break 'busca;
                }
                let Some(i) = (0..t).rev().find(|&i| ix[i] < k - t + i) else { break };
                ix[i] += 1;
                for j in i + 1..t {
                    ix[j] = ix[j - 1] + 1;
                }
            }
        }
        let Some(f) = hallado else { break };
        s = qdiv(&s, &f).0;
        fs.push(f);
    }
    if s.len() > 1 {
        fs.push(s);
    }
    for f in fs {
        let mut k = 0;
        loop {
            let (c, r) = qdiv(&p, &f);
            if !nulo(&r) || p.len() < f.len() {
                break;
            }
            p = c;
            k += 1;
        }
        // Coeficientes enteros: (x − 1/2) se escribe (2x − 1)/2.
        let m = f.iter().fold(BigInt::one(), |a, x| num_integer::Integer::lcm(&a, x.denom()));
        let m = Q::from_integer(m);
        let f: Vec<Q> = f.iter().map(|x| x * &m).collect();
        cte /= num_traits::Pow::pow(m, k as i32);
        out.push((f, k));
    }
    out.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| b.0.cmp(&a.0)));
    (cte, out)
}
pub fn factoriza(e: &E) -> E {
    match e {
        E::Mat(..) | E::List(_) | E::Rel(..) | E::Cases(_) => return e.mapa(&mut factoriza),
        E::Num(v) if v.is_integer() && v.abs() > Q::one() => return factores_enteros(&v.to_integer()),
        _ => {}
    }
    let (a, b) = numden(e);
    if !b.es_uno() {
        return producto_libre(vec![factoriza(&a), inverso(factoriza(&b))]);
    }
    let a = expande(&a);
    let s = a.simbolos();
    if s.is_empty() {
        return e.clone();
    }
    // Factor común de todos los sumandos.
    if let E::Add(v) = &a {
        let c = contenido(v);
        let mut com = vec![E::Num(c.clone())];
        let partes = |t: &E| -> Vec<(E, i64)> {
            let f = if let E::Mul(w) = t { w.clone() } else { vec![t.clone()] };
            f.into_iter()
                .filter(|x| !x.es_num())
                .map(|x| if let E::Pow(b, k) = &x && let Some(k) = k.entero().filter(|k| *k > 0) { ((**b).clone(), k) } else { (x, 1) })
                .collect()
        };
        for (b, k) in partes(&v[0]) {
            let k = v.iter().map(|t| partes(t).into_iter().find(|(c, _)| *c == b).map_or(0, |x| x.1)).min().unwrap_or(0).min(k);
            if k > 0 {
                com.push(pow(b, n(k)));
            }
        }
        let com = if v.iter().all(E::negativo) { neg(mul(com)) } else { mul(com) };
        if !com.es_uno() {
            let r = expande(&add(v.iter().map(|t| div(t.clone(), com.clone())).collect()));
            return producto_libre(vec![com, factoriza(&r)]);
        }
    }
    if s.len() == 1
        && let Some(c) = coefs(&a, &s[0]).and_then(|c| racional(&c))
        && c.len() > 1
    {
        let (k, f) = qfactores(&c);
        return producto_libre(std::iter::once(E::Num(k)).chain(f.into_iter().map(|(f, k)| potencia_libre(qpoly(&f, &s[0]), k))).collect());
    }
    // Varias variables: raíces en una de ellas cuando son racionales en las demás.
    for x in &s {
        if let Some(c) = coefs(&a, x).filter(|c| c.len() == 3) {
            let d = expande(&sub(pow(c[1].clone(), n(2)), mul(vec![n(4), c[2].clone(), c[0].clone()])));
            if let Some(r) = raiz_cuadrada(&d) {
                let f = |s: i64| {
                    let (p, q) = numden(&simplifica(&div(add(vec![neg(c[1].clone()), mul(vec![n(s), r.clone()])]), mul(vec![n(2), c[2].clone()]))));
                    expande(&sub(mul(vec![q, sym(x)]), p))
                };
                let (f1, f2) = (f(1), f(-1));
                let k = simplifica(&div(a.clone(), expande(&mul(vec![f1.clone(), f2.clone()]))));
                if !k.tiene(x) {
                    let v = if f1 == f2 { potencia_libre(f1, 2) } else { producto_libre(vec![f1, f2]) };
                    return producto_libre(vec![factoriza(&k), v]);
                }
            }
        }
    }
    a
}
fn raiz_cuadrada(d: &E) -> Option<E> {
    if let E::Add(_) = d {
        let s = d.simbolos();
        for x in &s {
            let c = coefs(d, x)?;
            if c.len() == 3 {
                let disc = expande(&sub(pow(c[1].clone(), n(2)), mul(vec![n(4), c[2].clone(), c[0].clone()])));
                if disc.es_cero() {
                    let r = raiz_cuadrada(&c[2])?;
                    return Some(add(vec![mul(vec![r.clone(), sym(x)]), simplifica(&div(c[1].clone(), mul(vec![n(2), r])))]));
                }
            }
        }
        return None;
    }
    let f = if let E::Mul(v) = d { v.clone() } else { vec![d.clone()] };
    let mut r = vec![];
    for x in f {
        r.push(match &x {
            E::Num(v) => {
                let s = pow(E::Num(v.clone()), q(1, 2));
                if let E::Num(_) = s { s } else { return None }
            }
            E::Pow(b, k) => pow((**b).clone(), n(k.entero().filter(|k| k % 2 == 0)? / 2)),
            _ => return None,
        });
    }
    Some(mul(r))
}
fn factores_enteros(v: &BigInt) -> E {
    let mut out = vec![];
    if v.is_negative() {
        out.push(n(-1));
    }
    for (p, k) in primos(&v.abs()) {
        let b = E::Num(Q::from_integer(p));
        out.push(if k == 1 { b } else { E::Pow(b.into(), n(k).into()) });
    }
    if out.len() == 1 { out.remove(0) } else { E::Mul(out) }
}
pub fn es_primo(a: &BigInt) -> bool {
    let dos = BigInt::from(2);
    if *a < dos {
        return false;
    }
    let bases = [2u32, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    for p in bases {
        if (a % p).is_zero() {
            return *a == BigInt::from(p);
        }
    }
    let m: BigInt = a - 1;
    let s = m.trailing_zeros().unwrap_or(0);
    let d = &m >> s;
    bases.iter().all(|p| {
        let mut x = BigInt::from(*p).modpow(&d, a);
        if x.is_one() || x == m {
            return true;
        }
        for _ in 1..s {
            x = x.modpow(&dos, a);
            if x == m {
                return true;
            }
        }
        false
    })
}
pub fn primos(v: &BigInt) -> Vec<(BigInt, i64)> {
    let mut v = v.clone();
    let mut r: Vec<(BigInt, i64)> = vec![];
    let mut mete = |p: BigInt| match r.iter_mut().find(|x| x.0 == p) {
        Some(x) => x.1 += 1,
        None => r.push((p, 1)),
    };
    let mut p = 2u32;
    while p < 100_000 && BigInt::from(p) * p <= v {
        while (&v % p).is_zero() {
            v /= p;
            mete(p.into());
        }
        p += if p == 2 { 1 } else { 2 };
    }
    let mut cola = vec![v];
    while let Some(m) = cola.pop() {
        if m.is_one() {
            continue;
        }
        if es_primo(&m) || m.bits() > 110 {
            mete(m);
            continue;
        }
        // Pollard rho.
        let mut d = m.clone();
        let mut c = 1u32;
        while d == m {
            let g = |x: &BigInt| (x * x + c) % &m;
            let (mut a, mut b) = (BigInt::from(2), BigInt::from(2));
            d = BigInt::one();
            while d.is_one() {
                a = g(&a);
                b = g(&g(&b));
                d = num_integer::Integer::gcd(&(&a - &b).abs(), &m);
            }
            c += 1;
        }
        cola.push(&m / &d);
        cola.push(d);
    }
    r.sort();
    r
}
/// Producto que se deja escrito por factores, sin repartir la constante.
fn producto_libre(v: Vec<E>) -> E {
    let mut c = n(1);
    let mut r: Vec<E> = vec![];
    for e in v {
        for f in if let E::Mul(w) = e { w } else { vec![e] } {
            if f.es_num() {
                c = mul(vec![c, f]);
            } else {
                let (b, k) = if let E::Pow(b, k) = &f { ((**b).clone(), (**k).clone()) } else { (f, n(1)) };
                let ya = r.iter().position(|x| if let E::Pow(a, _) = x { **a == b } else { *x == b });
                if let Some(i) = ya {
                    let k0 = if let E::Pow(_, k) = &r[i] { (**k).clone() } else { n(1) };
                    r[i] = pow(b, add(vec![k0, k]));
                } else {
                    r.push(if k.es_uno() { b } else { E::Pow(b.into(), k.into()) });
                }
            }
        }
    }
    r.retain(|x| !x.es_uno());
    if !c.es_uno() || r.is_empty() {
        r.insert(0, c);
    }
    if r.len() == 1 { r.remove(0) } else { E::Mul(r) }
}
fn potencia_libre(b: E, k: usize) -> E {
    if k == 1 { b } else { E::Pow(b.into(), n(k as i64).into()) }
}
fn inverso(e: E) -> E {
    match e {
        E::Mul(v) => E::Mul(v.into_iter().map(inverso).collect()),
        E::Pow(b, k) => E::Pow(b, neg(*k).into()),
        E::Num(v) => E::Num(v.recip()),
        e => E::Pow(e.into(), n(-1).into()),
    }
}
/// Numerador y denominador sin combinar sumas.
pub fn numden0(e: &E) -> (E, E) {
    let f = if let E::Mul(v) = e { v.clone() } else { vec![e.clone()] };
    let (mut a, mut b) = (vec![], vec![]);
    for x in f {
        match &x {
            E::Num(v) => {
                a.push(E::Num(Q::from_integer(v.numer().clone())));
                b.push(E::Num(Q::from_integer(v.denom().clone())));
            }
            E::Pow(c, k) if k.negativo() && !matches!(**c, E::Base(_)) => b.push(pow((**c).clone(), neg((**k).clone()))),
            _ => a.push(x),
        }
    }
    (mul(a), mul(b))
}
/// Una sola fracción: numerador y denominador comunes.
pub fn numden(e: &E) -> (E, E) {
    match e {
        E::Add(v) => {
            let f: Vec<(E, E)> = v.iter().map(numden).collect();
            let mut m = n(1);
            for (_, d) in &f {
                if !d.es_uno() {
                    m = mcm(&m, d);
                }
            }
            if m.es_uno() {
                return (e.clone(), m);
            }
            let a = add(f.into_iter().map(|(a, d)| mul(vec![a, cancela(&m, &d).0])).collect());
            (a, m)
        }
        E::Mul(v) => {
            let f: Vec<(E, E)> = v.iter().map(numden).collect();
            (mul(f.iter().map(|x| x.0.clone()).collect()), mul(f.into_iter().map(|x| x.1).collect()))
        }
        E::Pow(b, k) if k.entero().is_some() && !matches!(**b, E::Base(_)) => {
            let (p, q) = numden(b);
            let m = k.entero().unwrap_or(1).abs();
            let (p, q) = (pow(p, n(m)), pow(q, n(m)));
            if k.negativo() { (q, p) } else { (p, q) }
        }
        _ => numden0(e),
    }
}
fn mcm(a: &E, b: &E) -> E {
    let fs = |e: &E| -> Vec<(E, E)> {
        let v = if let E::Mul(v) = e { v.clone() } else { vec![e.clone()] };
        v.into_iter().map(|x| if let E::Pow(b, k) = &x && k.es_num() { ((**b).clone(), (**k).clone()) } else { (x, n(1)) }).collect()
    };
    let (mut c, mut r) = (BigInt::one(), Vec::<(E, E)>::new());
    for (x, k) in fs(a).into_iter().chain(fs(b)) {
        if let E::Num(v) = &x
            && k.es_uno()
        {
            c = num_integer::Integer::lcm(&c, &v.to_integer());
        } else if let Some(y) = r.iter_mut().find(|y| y.0 == x) {
            y.1 = y.1.clone().max(k);
        } else {
            r.push((x, k));
        }
    }
    mul(std::iter::once(E::Num(Q::from_integer(c))).chain(r.into_iter().map(|(b, k)| pow(b, k))).collect())
}
/// Simplifica a/b dividiendo por el máximo común divisor cuando es un polinomio.
pub fn cancela(a: &E, b: &E) -> (E, E) {
    let d = div(a.clone(), b.clone());
    let (a, b) = numden0(&d);
    if b.simbolos().is_empty() {
        return (a, b);
    }
    let (p, r) = (expande(&a), expande(&b));
    let mut s = r.simbolos();
    for x in p.simbolos() {
        if !s.contains(&x) {
            s.push(x)
        }
    }
    if s.len() == 1
        && let (Some(x), Some(y)) = (coefs(&p, &s[0]).and_then(|c| racional(&c)), coefs(&r, &s[0]).and_then(|c| racional(&c)))
    {
        let g = qgcd(&x, &y);
        if g.len() > 1 {
            let (u, v) = (qpoly(&qdiv(&x, &g).0, &s[0]), qpoly(&qdiv(&y, &g).0, &s[0]));
            return numden0(&div(u, v));
        }
        return (a, b);
    }
    for x in &s {
        if let (Some(u), Some(v)) = (coefs(&p, x), coefs(&r, x)) {
            for (u, v, alto) in [(&u, &v, true), (&v, &u, false)] {
                if v.len() > 1
                    && u.len() >= v.len()
                    && let Some(c) = divide_exacto(u, v)
                {
                    let c = de_coefs(&c, x);
                    return if alto { numden0(&c) } else { (n(1), c) };
                }
            }
        }
    }
    (a, b)
}
fn divide_exacto(a: &[E], b: &[E]) -> Option<Vec<E>> {
    let mut r = a.to_vec();
    let l = b.len();
    let mut c = vec![n(0); r.len() - l + 1];
    for i in (0..c.len()).rev() {
        let k = cancela_simple(&r[i + l - 1], &b[l - 1])?;
        for j in 0..l {
            r[i + j] = expande(&sub(r[i + j].clone(), mul(vec![k.clone(), b[j].clone()])));
        }
        c[i] = k;
    }
    r.iter().all(E::es_cero).then_some(c)
}
fn cancela_simple(a: &E, b: &E) -> Option<E> {
    if a.es_cero() {
        return Some(n(0));
    }
    let d = expande(&div(a.clone(), b.clone()));
    if d.alguno(&|e| matches!(e,E::Pow(b,k) if k.negativo()&&matches!(**b,E::Add(_)))) { None } else { Some(d) }
}
/// Quita raíces y números complejos del denominador.
pub fn racionaliza(e: &E) -> E {
    let (a, b) = numden0(e);
    if let E::Add(v) = &b
        && v.len() == 2
        && v.iter().any(|t| t.alguno(&|x| *x == E::I || matches!(x,E::Pow(_,k) if **k==q(1,2))))
    {
        let c = add(vec![v[0].clone(), neg(v[1].clone())]);
        let d = expande(&mul(vec![b.clone(), c.clone()]));
        if d.tam() < b.tam() && !d.es_cero() {
            return expande(&div(expande(&mul(vec![a, c])), d));
        }
    }
    e.clone()
}
fn peso(e: &E) -> usize {
    match e {
        E::Num(v) => 1 + usize::from(!v.is_integer()) + (v.numer().bits() / 24) as usize,
        E::Fn(_, v) => 2 + v.iter().map(peso).sum::<usize>(),
        _ => 1 + e.hijos().into_iter().map(peso).sum::<usize>(),
    }
}
/// La forma equivalente más corta de las que se conocen.
pub fn simplifica(e: &E) -> E {
    match e {
        E::Mat(..) | E::List(_) | E::Rel(..) | E::Cases(_) | E::And(_) | E::Or(_) => return e.mapa(&mut simplifica),
        E::Num(_) | E::Flt(_) | E::Sym(_) | E::Base(_) => return e.clone(),
        _ => {}
    }
    if e.tam() > 3000 {
        return e.clone();
    }
    let e = e.mapa(&mut |h| if matches!(h, E::Fn(..)) { h.mapa(&mut simplifica) } else { h.clone() });
    let mut mejor = e.clone();
    let prueba_en = |mejor: &mut E, c: E| {
        if !matches!(c, E::Undef) && peso(&c) < peso(mejor) {
            *mejor = c;
        }
    };
    macro_rules! prueba {
        ($c:expr) => {
            prueba_en(&mut mejor, $c)
        };
    }
    prueba!(racionaliza(&e));
    let x = expande(&e);
    prueba!(x.clone());
    prueba!(trig(&x));
    let (a, b) = numden(&e);
    if !b.es_uno() {
        let (a, b) = cancela(&trig(&expande(&a)), &trig(&expande(&b)));
        prueba!(div(a.clone(), b.clone()));
        prueba!(div(a, factoriza_si(&b)));
    }
    prueba!(logaritmos(&e));
    if mejor.tam() > 6 && !mejor.con_unidades() {
        {
            let f = factoriza_si(&mejor);
            prueba!(f)
        };
    }
    mejor
}
fn factoriza_si(e: &E) -> E {
    if e.tam() < 400 && e.simbolos().len() == 1 && !e.alguno(&|x| matches!(x, E::Fn(..) | E::Flt(_))) { factoriza(e) } else { e.clone() }
}
/// sen·cos = sen(2x)/2, tan = sen/cos y potencias pares.
fn trig(e: &E) -> E {
    let e = e.mapa(&mut trig);
    if let E::Mul(v) = &e {
        for (i, a) in v.iter().enumerate() {
            let (b, k) = if let E::Pow(b, k) = a { (&**b, (**k).clone()) } else { (a, n(1)) };
            let E::Fn(f, x) = b else { continue };
            for (j, c) in v.iter().enumerate() {
                let (d, m) = if let E::Pow(b, k) = c { (&**b, (**k).clone()) } else { (c, n(1)) };
                let E::Fn(g, y) = d else { continue };
                if i == j || x != y {
                    continue;
                }
                let r = match (f.as_str(), g.as_str()) {
                    ("sin", "cos") if m == neg(k.clone()) => pow(func("tan", x.clone()), k.clone()),
                    ("sinh", "cosh") if m == neg(k.clone()) => pow(func("tanh", x.clone()), k.clone()),
                    ("tan", "cos") if m == k => pow(func("sin", x.clone()), k.clone()),
                    ("sin", "cos") if k.es_uno() && m.es_uno() => mul(vec![q(1, 2), func("sin", vec![mul(vec![n(2), x[0].clone()])])]),
                    _ => continue,
                };
                let resto: Vec<E> = v.iter().enumerate().filter(|(t, _)| *t != i && *t != j).map(|(_, e)| e.clone()).chain([r]).collect();
                return mul(resto);
            }
        }
    }
    e
}
fn logaritmos(e: &E) -> E {
    if let E::Add(v) = e {
        let (mut l, mut r) = (vec![], vec![]);
        for t in v {
            let (c, x) = coef(t);
            if let E::Fn(f, a) = &x
                && f == "ln"
                && c.entero().is_some()
            {
                l.push(pow(a[0].clone(), c));
            } else {
                r.push(t.clone());
            }
        }
        if l.len() > 1 {
            r.push(E::Fn("ln".into(), vec![mul(l)]));
            return add(r);
        }
    }
    e.clone()
}
/// Fracciones simples en x.
pub fn parciales(e: &E, x: &str) -> R<E> {
    let (a, b) = numden(e);
    let pq = |e: &E| coefs(e, x).and_then(|c| racional(&c)).ok_or("Fracciones simples: se necesita un cociente de polinomios con coeficientes numéricos");
    let (a, b) = (pq(&a)?, pq(&b)?);
    let (c, r) = qdiv(&a, &b);
    let mut out = vec![qpoly(&c, x)];
    let (k, f) = qfactores(&b);
    // Incógnitas: un numerador de grado menor que cada factor por cada potencia.
    let mut base: Vec<(Vec<Q>, E)> = vec![];
    for (p, m) in &f {
        for j in 1..=*m {
            let mut resto = vec![k.clone()];
            for (p2, m2) in &f {
                for _ in 0..(if p2 == p { m - j } else { *m2 }) {
                    resto = qmul(&resto, p2);
                }
            }
            for g in 0..p.len() - 1 {
                let mut t = vec![Q::zero(); g];
                t.extend(resto.iter().cloned());
                base.push((t, mul(vec![pow(sym(x), n(g as i64)), pow(qpoly(p, x), n(-(j as i64)))])));
            }
        }
    }
    let g = b.len() - 1;
    let m = E::Mat(g, base.len(), (0..g * base.len()).map(|i| E::Num(base[i % base.len()].0.get(i / base.len()).cloned().unwrap_or_default())).collect());
    let v = crate::matriz::columna((0..g).map(|i| E::Num(r.get(i).cloned().unwrap_or_default())).collect());
    let s = crate::matriz::vector(&crate::matriz::resuelve(&m, &v)?).unwrap_or_default();
    // Los sumandos del mismo denominador quedan juntos: (2x+1)/(x²+1).
    let mut por: Vec<(E, Vec<E>)> = vec![];
    for (c, (_, t)) in s.into_iter().zip(base) {
        let (a, d) = numden0(&t);
        let a = mul(vec![c, a]);
        match por.iter_mut().find(|p| p.0 == d) {
            Some(p) => p.1.push(a),
            None => por.push((d, vec![a])),
        }
    }
    out.extend(por.into_iter().map(|(d, a)| div(add(a), d)));
    Ok(add(out))
}
/// Agrupa por potencias de x.
pub fn agrupa(e: &E, x: &str) -> E {
    match coefs(e, x) {
        Some(c) => E::Add(
            c.into_iter()
                .enumerate()
                .rev()
                .filter(|(_, a)| !a.es_cero())
                .map(|(i, a)| {
                    let p = pow(sym(x), n(i as i64));
                    if i == 0 || a.es_uno() || !matches!(a, E::Add(_)) { mul(vec![a, p]) } else { E::Mul(vec![a, p]) }
                })
                .collect(),
        ),
        None => e.clone(),
    }
}
pub fn entero_grande(e: &E) -> R<BigInt> {
    match e {
        E::Num(v) if v.is_integer() => Ok(v.to_integer()),
        E::Flt(v) if v.fract() == 0.0 && v.abs() < 1e15 => Ok(BigInt::from(*v as i64)),
        _ => Err("Se esperaba un número entero".into()),
    }
}
pub fn i64_de(e: &E) -> R<i64> {
    entero_grande(e)?.to_i64().ok_or_else(|| "Entero demasiado grande".into())
}
