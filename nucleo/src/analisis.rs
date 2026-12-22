//! Derivadas, integrales, límites, series, sumas y ecuaciones diferenciales.
use crate::expr::*;
use crate::numerico::{self, C};
use crate::polinomio::*;

pub fn deriva(e: &E, x: &str) -> E {
    if !e.tiene(x) {
        return n(0);
    }
    let d = |e: &E| deriva(e, x);
    match e {
        E::Sym(_) => n(1),
        E::Add(v) => add(v.iter().map(d).collect()),
        E::Mul(v) => add((0..v.len()).filter(|i| v[*i].tiene(x)).map(|i| mul(v.iter().enumerate().map(|(j, f)| if i == j { d(f) } else { f.clone() }).collect())).collect()),
        E::Pow(b, k) => {
            if !k.tiene(x) {
                mul(vec![(**k).clone(), pow((**b).clone(), sub((**k).clone(), n(1))), d(b)])
            } else if !b.tiene(x) {
                mul(vec![e.clone(), ln((**b).clone()), d(k)])
            } else {
                mul(vec![e.clone(), d(&mul(vec![(**k).clone(), ln((**b).clone())]))])
            }
        }
        E::Fn(f, a) if a.len() == 1 => {
            let u = a[0].clone();
            let g = |s: &str| func(s, vec![u.clone()]);
            let u2 = pow(u.clone(), n(2));
            let k = match f.as_str() {
                "sin" => g("cos"),
                "cos" => neg(g("sin")),
                "tan" => add(vec![n(1), pow(g("tan"), n(2))]),
                "asin" => pow(sub(n(1), u2), q(-1, 2)),
                "acos" => neg(pow(sub(n(1), u2), q(-1, 2))),
                "atan" => pow(add(vec![n(1), u2]), n(-1)),
                "sinh" => g("cosh"),
                "cosh" => g("sinh"),
                "tanh" => sub(n(1), pow(g("tanh"), n(2))),
                "asinh" => pow(add(vec![u2, n(1)]), q(-1, 2)),
                "acosh" => pow(sub(u2, n(1)), q(-1, 2)),
                "atanh" => pow(sub(n(1), u2), n(-1)),
                "ln" => pow(u.clone(), n(-1)),
                "abs" => g("sign"),
                "sign" | "heaviside" | "floor" | "ceil" | "round" => n(0),
                "erf" => mul(vec![n(2), pow(E::Pi, q(-1, 2)), exp(neg(u2))]),
                _ => return E::Fn("Diff".into(), vec![e.clone(), sym(x)]),
            };
            mul(vec![k, d(&u)])
        }
        E::Fn(f, a) if f == "Int" && a.len() == 4 => {
            // Leibniz.
            let E::Sym(t) = &a[1] else { return E::Undef };
            let en = |v: &E| a[0].cambia(t, v);
            let mut r = vec![mul(vec![en(&a[3]), d(&a[3])]), neg(mul(vec![en(&a[2]), d(&a[2])]))];
            if a[0].tiene(x) && t != x {
                r.push(E::Fn("Int".into(), vec![d(&a[0]), a[1].clone(), a[2].clone(), a[3].clone()]));
            }
            add(r)
        }
        E::Fn(f, a) if f == "atan2" => {
            let s = add(vec![pow(a[0].clone(), n(2)), pow(a[1].clone(), n(2))]);
            div(sub(mul(vec![a[1].clone(), d(&a[0])]), mul(vec![a[0].clone(), d(&a[1])])), s)
        }
        E::Mat(..) | E::List(_) => e.mapa(&mut |h| d(h)),
        E::Cases(v) => E::Cases(v.iter().map(|(a, c)| (d(a), c.clone())).collect()),
        _ => E::Fn("Diff".into(), vec![e.clone(), sym(x)]),
    }
}
pub fn deriva_n(e: &E, x: &str, k: usize) -> E {
    let mut r = e.clone();
    for _ in 0..k {
        r = deriva(&r, x);
        if r.tam() > 200 {
            r = simplifica(&r);
        }
    }
    r
}

/// Primitiva comprobada: se deriva y se compara con el integrando antes de darla por buena.
pub fn primitiva(f: &E, x: &str) -> Option<E> {
    if let E::Cases(v) = f {
        return Some(E::Cases(v.iter().map(|(a, c)| Some((primitiva(a, x)?, c.clone()))).collect::<Option<_>>()?));
    }
    if let E::Mat(r, c, v) = f {
        return Some(E::Mat(*r, *c, v.iter().map(|a| primitiva(a, x)).collect::<Option<_>>()?));
    }
    let mut tope = 400;
    for g in [f.clone(), simplifica(f), expande(f)] {
        if let Some(r) = prim(&g, x, 0, &mut tope) {
            let r = simplifica(&r);
            if verifica(f, &r, x) {
                return Some(sin_constante(r, x));
            }
        }
    }
    None
}
fn sin_constante(e: E, x: &str) -> E {
    match e {
        E::Add(v) => add(v.into_iter().filter(|t| t.tiene(x)).collect()),
        e => e,
    }
}
fn verifica(f: &E, r: &E, x: &str) -> bool {
    let d = sub(deriva(r, x), f.clone());
    if d.es_cero() {
        return true;
    }
    let mut s = d.simbolos();
    s.retain(|v| v != x);
    let val = |e: &E, t: f64| numerico::cev(e, &|v| Some(C::r(if v == x { t } else { 0.7 + 0.31 * s.iter().position(|u| u == v)? as f64 })));
    let (mut bien, mut mal) = (0, 0);
    for t in [0.137, 0.412, 0.731, 1.234, 2.17, 3.61, -0.283, -1.57, -2.9, 7.3] {
        if let (Some(a), Some(b)) = (val(&d, t), val(f, t))
            && a.finito()
            && b.finito()
        {
            // Las ramas de |x| o √ pueden diferir en el lado negativo.
            if a.abs() <= 1e-6 * (1.0 + b.abs()) { bien += 1 } else { mal += 1 }
        }
    }
    bien >= 2 && mal == 0
}
fn lineal_en(u: &E, x: &str) -> Option<(E, E)> {
    let c = coefs(u, x)?;
    (c.len() == 2).then(|| (c[1].clone(), c[0].clone()))
}
fn prim(f: &E, x: &str, prof: usize, tope: &mut i32) -> Option<E> {
    *tope -= 1;
    if prof > 9 || *tope < 0 || matches!(f, E::Undef) {
        return None;
    }
    let v = sym(x);
    if !f.tiene(x) {
        return Some(mul(vec![f.clone(), v]));
    }
    if let E::Add(t) = f {
        return Some(add(t.iter().map(|t| prim(t, x, prof + 1, tope)).collect::<Option<Vec<_>>>()?));
    }
    // Constantes fuera.
    let fs = if let E::Mul(t) = f { t.clone() } else { vec![f.clone()] };
    let (dep, cte): (Vec<E>, Vec<E>) = fs.into_iter().partition(|e| e.tiene(x));
    if !cte.is_empty() {
        let mut r = cte;
        r.push(prim(&mul(dep), x, prof, tope)?);
        return Some(mul(r));
    }
    if let Some(r) = tabla(f, x) {
        return Some(r);
    }
    // Polinomio por exponencial, seno, coseno o logaritmo.
    if let Some(r) = por_partes(&dep, x, prof, tope) {
        return Some(r);
    }
    if let Some(r) = racional_en(f, x) {
        return Some(r);
    }
    if let Some(r) = potencias_trig(&dep, x, prof, tope) {
        return Some(r);
    }
    // Cambio de variable u = g(x) con g' presente.
    let mut cand: Vec<E> = vec![];
    fn junta(e: &E, x: &str, out: &mut Vec<E>) {
        for h in e.hijos() {
            if h.tiene(x) && !matches!(h, E::Sym(_)) && !out.contains(h) {
                out.push(h.clone());
            }
            junta(h, x, out);
        }
    }
    junta(f, x, &mut cand);
    cand.sort_by_key(|c| std::cmp::Reverse(c.tam()));
    let u = format!("{x}\u{1}");
    for g in cand.into_iter().take(12) {
        let d = simplifica(&deriva(&g, x));
        if d.es_cero() {
            continue;
        }
        let c = simplifica(&div(f.clone(), d));
        let mut c = c.cambia_e(&g, &sym(&u));
        if c.tiene(x)
            && let Some((a, b)) = lineal_en(&g, x)
        {
            c = simplifica(&c.cambia(x, &div(sub(sym(&u), b), a)));
        }
        if c.tiene(x) || c.tam() > f.tam() + 12 {
            continue;
        }
        if let Some(r) = prim(&c, &u, prof + 2, tope) {
            return Some(r.cambia(&u, &g));
        }
    }
    // √(a+bx) y similares: u = raíz.
    if let Some((r, k, a, b)) = raiz_lineal(f, x) {
        let w = format!("{x}\u{2}");
        let s = sym(&w);
        let xu = div(sub(pow(s.clone(), n(k)), b), a.clone());
        let g = f.cambia_e(&r, &s).cambia(x, &xu);
        let g = simplifica(&mul(vec![g, div(mul(vec![n(k), pow(s, n(k - 1))]), a)]));
        if !g.tiene(x)
            && let Some(p) = prim(&g, &w, prof + 3, tope)
        {
            return Some(p.cambia(&w, &r));
        }
    }
    let g = expande(f);
    if g != *f && matches!(g, E::Add(_)) {
        return prim(&g, x, prof + 1, tope);
    }
    None
}
fn raiz_lineal(f: &E, x: &str) -> Option<(E, i64, E, E)> {
    if let E::Pow(b, k) = f
        && let E::Num(v) = &**k
        && !v.is_integer()
        && let Some((a, c)) = lineal_en(b, x)
    {
        let d = i64::try_from(v.denom()).ok()?;
        return Some((pow((**b).clone(), q(1, d)), d, a, c));
    }
    f.hijos().into_iter().find_map(|h| raiz_lineal(h, x))
}
fn tabla(f: &E, x: &str) -> Option<E> {
    let v = sym(x);
    match f {
        E::Sym(_) => Some(mul(vec![q(1, 2), pow(v, n(2))])),
        E::Pow(b, k) if !k.tiene(x) => {
            if let Some((a, _)) = lineal_en(b, x) {
                return Some(if **k == n(-1) {
                    div(ln(func("abs", vec![(**b).clone()])), a)
                } else {
                    let m = add(vec![(**k).clone(), n(1)]);
                    div(pow((**b).clone(), m.clone()), mul(vec![m, a]))
                });
            }
            let c = coefs(b, x)?;
            // (p + r·x²)^(±1/2)
            if c.len() == 3 && c[1].es_cero() {
                let (p, r) = (c[0].clone(), c[2].clone());
                let raiz = E::Pow(b.clone(), q(1, 2).into());
                let base = |p: &E, r: &E| -> Option<E> {
                    if r.negativo() {
                        let m = sqrt(neg(r.clone()));
                        Some(div(func("asin", vec![div(mul(vec![m.clone(), sym(x)]), sqrt(p.clone()))]), m))
                    } else {
                        let m = sqrt(r.clone());
                        Some(div(ln(func("abs", vec![add(vec![mul(vec![m.clone(), sym(x)]), raiz.clone()])])), m))
                    }
                };
                if **k == q(-1, 2) {
                    return base(&p, &r);
                }
                if **k == q(1, 2) {
                    return Some(mul(vec![q(1, 2), add(vec![mul(vec![v, raiz.clone()]), mul(vec![p.clone(), base(&p, &r)?])])]));
                }
            }
            if let E::Fn(g, a) = &**b
                && let Some((c, _)) = lineal_en(&a[0], x)
            {
                let t = |s: &str| func(s, a.clone());
                let r = match (g.as_str(), k.entero()?) {
                    ("cos", -2) => t("tan"),
                    ("sin", -2) => neg(pow(t("tan"), n(-1))),
                    ("cosh", -2) => t("tanh"),
                    ("cos", -1) => ln(func("abs", vec![add(vec![pow(t("cos"), n(-1)), t("tan")])])),
                    ("sin", -1) => ln(func("abs", vec![func("tan", vec![mul(vec![q(1, 2), a[0].clone()])])])),
                    ("tan", -1) => ln(func("abs", vec![t("sin")])),
                    ("tan", 2) => sub(t("tan"), a[0].clone()),
                    _ => return None,
                };
                return Some(div(r, c));
            }
            None
        }
        E::Pow(b, k) if !b.tiene(x) => {
            if let Some((a, _)) = lineal_en(k, x) {
                return Some(div(f.clone(), mul(vec![a, ln((**b).clone())])));
            }
            // e^{ax²+bx+c}
            let c = coefs(k, x)?;
            if **b == E::Eul && c.len() == 3 {
                let (a, m, p) = (c[2].clone(), c[1].clone(), c[0].clone());
                if a.negativo() {
                    let s = sqrt(neg(a.clone()));
                    let t = sub(mul(vec![s.clone(), v]), div(m.clone(), mul(vec![n(2), s.clone()])));
                    let k = exp(sub(p, div(pow(m, n(2)), mul(vec![n(4), a]))));
                    return Some(mul(vec![q(1, 2), sqrt(E::Pi), pow(s, n(-1)), k, func("erf", vec![t])]));
                }
            }
            None
        }
        E::Fn(g, a) if a.len() == 1 => {
            let (c, _) = lineal_en(&a[0], x)?;
            let u = a[0].clone();
            let w = u.clone();
            let t = |s: &str| func(s, vec![w.clone()]);
            let u2 = pow(u.clone(), n(2));
            let r = match g.as_str() {
                "sin" => neg(t("cos")),
                "cos" => t("sin"),
                "tan" => neg(ln(func("abs", vec![t("cos")]))),
                "sinh" => t("cosh"),
                "cosh" => t("sinh"),
                "tanh" => ln(t("cosh")),
                "ln" => sub(mul(vec![u.clone(), t("ln")]), u),
                "asin" => add(vec![mul(vec![u, t("asin")]), sqrt(sub(n(1), u2))]),
                "acos" => sub(mul(vec![u, t("acos")]), sqrt(sub(n(1), u2))),
                "atan" => sub(mul(vec![u, t("atan")]), mul(vec![q(1, 2), ln(add(vec![n(1), u2]))])),
                "abs" => mul(vec![q(1, 2), u, t("abs")]),
                "erf" => add(vec![mul(vec![u, t("erf")]), mul(vec![exp(neg(u2)), pow(E::Pi, q(-1, 2))])]),
                _ => return None,
            };
            Some(div(r, c))
        }
        _ => None,
    }
}
fn es_oscilante(e: &E, x: &str) -> bool {
    match e {
        E::Pow(b, k) => **b == E::Eul && lineal_en(k, x).is_some() || !b.tiene(x) && lineal_en(k, x).is_some(),
        E::Fn(f, a) => matches!(f.as_str(), "sin" | "cos" | "sinh" | "cosh") && lineal_en(&a[0], x).is_some(),
        _ => false,
    }
}
fn por_partes(dep: &[E], x: &str, prof: usize, tope: &mut i32) -> Option<E> {
    let (osc, resto): (Vec<E>, Vec<E>) = dep.iter().cloned().partition(|e| es_oscilante(e, x));
    // e^{ax}·sen(bx)
    if osc.len() == 2 && resto.is_empty() {
        for (e, t) in [(&osc[0], &osc[1]), (&osc[1], &osc[0])] {
            if let (E::Pow(b, k), E::Fn(g, w)) = (e, t)
                && (g == "sin" || g == "cos")
            {
                let a = mul(vec![lineal_en(k, x)?.0, ln((**b).clone())]);
                let c = lineal_en(&w[0], x)?.0;
                let d = add(vec![pow(a.clone(), n(2)), pow(c.clone(), n(2))]);
                let (s, co) = (func("sin", w.clone()), func("cos", w.clone()));
                let t = if g == "sin" { sub(mul(vec![a, s]), mul(vec![c, co])) } else { add(vec![mul(vec![a, co]), mul(vec![c, s])]) };
                return Some(div(mul(vec![e.clone(), t]), d));
            }
        }
    }
    // sen(ax)·cos(bx): productos a sumas.
    if osc.len() >= 2 {
        for i in 0..osc.len() {
            for j in 0..osc.len() {
                if i == j {
                    continue;
                }
                let (E::Fn(f, a), E::Fn(g, b)) = (&osc[i], &osc[j]) else { continue };
                let (s, d) = (add(vec![a[0].clone(), b[0].clone()]), sub(a[0].clone(), b[0].clone()));
                let h = |n: &str, u: &E| func(n, vec![u.clone()]);
                let r = match (f.as_str(), g.as_str()) {
                    ("sin", "cos") => add(vec![h("sin", &s), h("sin", &d)]),
                    ("sin", "sin") => sub(h("cos", &d), h("cos", &s)),
                    ("cos", "cos") => add(vec![h("cos", &d), h("cos", &s)]),
                    _ => continue,
                };
                let otros: Vec<E> = osc.iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, e)| e.clone()).chain(resto.iter().cloned()).chain([q(1, 2), r]).collect();
                return prim(&expande(&mul(otros)), x, prof + 1, tope);
            }
        }
    }
    if osc.len() == 1 {
        let p = mul(resto);
        let c = coefs(&p, x)?;
        if c.len() > 24 {
            return None;
        }
        // Integración tabular.
        let (mut u, mut dv, mut s, mut out) = (p, osc[0].clone(), 1, vec![]);
        while !u.es_cero() {
            dv = tabla(&dv, x).or_else(|| prim(&dv, x, prof + 1, tope))?;
            out.push(mul(vec![n(s), u.clone(), dv.clone()]));
            u = expande(&deriva(&u, x));
            s = -s;
        }
        return Some(add(out));
    }
    // Polinomio o potencia por ln, atan, asin.
    let (tr, resto): (Vec<E>, Vec<E>) = dep.iter().cloned().partition(|e| {
        let b = if let E::Pow(b, k) = e && k.entero().is_some_and(|k| k > 0) { b } else { e };
        matches!(b,E::Fn(f,_) if matches!(f.as_str(),"ln"|"atan"|"asin"|"acos"))
    });
    if tr.len() == 1 {
        let g = mul(resto);
        let v = if g.es_uno() { sym(x) } else { prim(&g, x, prof + 3, tope)? };
        if v.alguno(&|e| matches!(e,E::Fn(f,_) if f=="ln")) {
            return None;
        }
        let w = simplifica(&mul(vec![v.clone(), deriva(&tr[0], x)]));
        return Some(sub(mul(vec![tr[0].clone(), v]), prim(&w, x, prof + 1, tope)?));
    }
    None
}
fn racional_en(f: &E, x: &str) -> Option<E> {
    let (a, b) = numden(f);
    let pb = racional(&coefs(&b, x)?)?;
    racional(&coefs(&a, x)?)?;
    if pb.len() < 2 {
        return None;
    }
    let s = parciales(f, x).ok()?;
    let t = if let E::Add(t) = s { t } else { vec![s] };
    let mut out = vec![];
    for t in t {
        let (a, b) = numden0(&t);
        if !b.tiene(x) {
            out.push(prim(&t, x, 1, &mut 50)?);
            continue;
        }
        let (d, k) = if let E::Pow(d, k) = &b { ((**d).clone(), k.entero()?) } else { (b.clone(), 1) };
        // El denominador puede llevar constante delante.
        let (cte, d, k) = if let E::Mul(v) = &d {
            let (p, r): (Vec<E>, Vec<E>) = v.iter().cloned().partition(|e| !e.tiene(x));
            let r = mul(r);
            if let E::Pow(d, m) = r { (mul(p), *d, m.entero()? * k) } else { (pow(mul(p), n(k)), r, k) }
        } else {
            (n(1), d, k)
        };
        let c = coefs(&d, x)?;
        let nn = coefs(&a, x)?;
        let k_ = pow(cte, n(-1));
        if c.len() == 2 {
            let r = tabla(&pow(d, n(-k)), x)?;
            out.push(mul(vec![k_, a, r]));
        } else if c.len() == 3 {
            // (p·x+q)/(a·x²+b·x+c)^k
            let (qa, qb, qc) = (c[2].clone(), c[1].clone(), c[0].clone());
            let p1 = nn.get(1).cloned().unwrap_or(n(0));
            let p0 = nn[0].clone();
            let m = div(p1, mul(vec![n(2), qa.clone()]));
            let r0 = sub(p0, mul(vec![m.clone(), qb.clone()]));
            let l = if k == 1 { ln(if definida(&c) { d.clone() } else { func("abs", vec![d.clone()]) }) } else { div(pow(d.clone(), n(1 - k)), n(1 - k)) };
            out.push(mul(vec![k_.clone(), m, l]));
            out.push(mul(vec![k_, r0, inv_cuad(&qa, &qb, &qc, &d, x, k)?]));
        } else {
            return None;
        }
    }
    Some(add(out))
}
fn definida(c: &[E]) -> bool {
    numerico::real_si(&sub(pow(c[1].clone(), n(2)), mul(vec![n(4), c[2].clone(), c[0].clone()]))).is_some_and(|v| v < 0.0) && c[2].positivo()
}
fn inv_cuad(a: &E, b: &E, c: &E, d: &E, x: &str, k: i64) -> Option<E> {
    let disc = sub(mul(vec![n(4), a.clone(), c.clone()]), pow(b.clone(), n(2)));
    let t = add(vec![mul(vec![n(2), a.clone(), sym(x)]), b.clone()]);
    if k == 1 {
        return Some(if disc.positivo() {
            let r = sqrt(disc);
            mul(vec![n(2), pow(r.clone(), n(-1)), func("atan", vec![racionaliza(&div(t, r))])])
        } else {
            let r = sqrt(neg(disc));
            div(ln(func("abs", vec![div(sub(t.clone(), r.clone()), add(vec![t, r.clone()]))])), r)
        });
    }
    let m = mul(vec![n(k - 1), disc.clone()]);
    Some(add(vec![div(t, mul(vec![m.clone(), pow(d.clone(), n(k - 1))])), mul(vec![div(mul(vec![n(2 * (2 * k - 3)), a.clone()]), m), inv_cuad(a, b, c, d, x, k - 1)?])]))
}
fn potencias_trig(dep: &[E], x: &str, prof: usize, tope: &mut i32) -> Option<E> {
    let (mut s, mut c, mut arg) = (0i64, 0i64, None);
    for f in dep {
        let (b, k) = if let E::Pow(b, k) = f { (&**b, k.entero()?) } else { (f, 1) };
        let E::Fn(g, a) = b else { return None };
        if arg.as_ref().is_some_and(|x| *x != a[0]) {
            return None;
        }
        arg = Some(a[0].clone());
        match g.as_str() {
            "sin" => s += k,
            "cos" => c += k,
            "tan" => {
                s += k;
                c -= k
            }
            _ => return None,
        }
    }
    let a = arg?;
    let (m, _) = lineal_en(&a, x)?;
    let u = format!("{x}\u{3}");
    let v = sym(&u);
    let uno = |k: i64| pow(sub(n(1), pow(v.clone(), n(2))), n(k));
    if s > 0 && s % 2 == 1 {
        let g = expande(&neg(mul(vec![uno((s - 1) / 2), pow(v.clone(), n(c))])));
        return Some(div(prim(&g, &u, prof + 1, tope)?.cambia(&u, &func("cos", vec![a])), m));
    }
    if c > 0 && c % 2 == 1 {
        let g = expande(&mul(vec![uno((c - 1) / 2), pow(v.clone(), n(s))]));
        return Some(div(prim(&g, &u, prof + 1, tope)?.cambia(&u, &func("sin", vec![a])), m));
    }
    if s >= 0 && c >= 0 && s % 2 == 0 && c % 2 == 0 && s + c > 0 && s + c <= 24 {
        let c2 = func("cos", vec![mul(vec![n(2), a])]);
        let g = mul(vec![pow(mul(vec![q(1, 2), sub(n(1), c2.clone())]), n(s / 2)), pow(mul(vec![q(1, 2), add(vec![n(1), c2])]), n(c / 2))]);
        return prim(&expande(&g), x, prof + 1, tope);
    }
    // u = tan
    if (s + c) % 2 == 0 && s + c <= 0 {
        let g = mul(vec![pow(v.clone(), n(s)), pow(add(vec![n(1), pow(v.clone(), n(2))]), n(-(s + c) / 2 - 1))]);
        return Some(div(prim(&expande(&g), &u, prof + 1, tope)?.cambia(&u, &func("tan", vec![a])), m));
    }
    None
}

/// Integral definida. Usa la primitiva cuando es continua en el intervalo y la contrasta con la cuadratura.
pub fn definida_en(f: &E, x: &str, a: &E, b: &E) -> R<E> {
    if a == b {
        return Ok(n(0));
    }
    if let E::Mat(r, c, v) = f {
        return Ok(E::Mat(*r, *c, v.iter().map(|e| definida_en(e, x, a, b)).collect::<R<_>>()?));
    }
    let unidad = crate::unidades::parte(b);
    let unidad = if unidad.es_uno() { crate::unidades::parte(a) } else { unidad };
    let magnitudes = !unidad.es_uno();
    // Con límites dimensionales se integra en la variable sin unidades.
    let (f, a, b) = if magnitudes {
        (mul(vec![f.cambia(x, &mul(vec![sym(x), unidad.clone()])), unidad.clone()]), div(a.clone(), unidad.clone()), div(b.clone(), unidad))
    } else {
        (f.clone(), a.clone(), b.clone())
    };
    let libre = {
        let mut s = f.simbolos();
        s.retain(|v| v != x);
        s.extend(a.simbolos());
        s.extend(b.simbolos());
        !s.is_empty()
    };
    let (u, g) = if f.con_unidades() { crate::unidades::separa(&expande(&f)).unwrap_or((n(1), f.clone())) } else { (n(1), f.clone()) };
    let num = if libre {
        None
    } else {
        let (Some(p), Some(q)) = (numerico::real_si(&a), numerico::real_si(&b)) else { return Err("Los límites deben ser reales".into()) };
        let h = numerico::real_en(&g, x);
        // Si el integrando salta dentro del intervalo, se parte por los cortes.
        let mut cortes = vec![p.min(q)];
        if g.alguno(&|e| matches!(e, E::Cases(_)) || matches!(e,E::Fn(f,_) if matches!(f.as_str(),"abs"|"sign"|"heaviside"|"floor"|"ceil"))) && p.is_finite() && q.is_finite() {
            let (lo, hi) = (p.min(q), p.max(q));
            let mut ant = h(lo + (hi - lo) * 1e-9);
            for i in 1..=2000 {
                let t = lo + (hi - lo) * i as f64 / 2000.0;
                let v = h(t);
                if (v - ant).abs() > 0.02 * (1e-9 + v.abs().max(ant.abs())) {
                    let (mut l, mut r) = (t - (hi - lo) / 2000.0, t);
                    for _ in 0..60 {
                        let m = (l + r) / 2.0;
                        if (h(m) - h(l)).abs() > (h(r) - h(m)).abs() { r = m } else { l = m }
                    }
                    if (h(r) - h(l)).abs() > 1e-6 * (v.abs().max(ant.abs())) {
                        cortes.push(l);
                    }
                }
                ant = v;
            }
        }
        cortes.push(p.max(q));
        cortes
            .windows(2)
            .map(|w| numerico::cuadratura(&h, w[0], w[1]).map(|r| r.0))
            .sum::<Option<f64>>()
            .map(|v| if p > q { -v } else { v })
    };
    if !g.alguno(&|e| matches!(e, E::Cases(_) | E::Flt(_)))
        && let Some(pr) = primitiva(&g, x)
    {
        let en = |v: &E, lado: i32| -> Option<E> {
            let r = pr.cambia(x, v);
            if matches!(r, E::Undef) || *v == E::Inf || *v == neg(E::Inf) || numerico::complejo(&r).is_some_and(|z| !z.finito()) { limite(&pr, x, v, lado).ok() } else { Some(r) }
        };
        if let (Some(s), Some(t)) = (en(&b, -1), en(&a, 1)) {
            let r = simplifica(&sub(s, t));
            match (num, numerico::real_si(&r)) {
                (Some(v), Some(w)) if (v - w).abs() <= 1e-6 * (1e-3 + v.abs()) => return Ok(mul(vec![r, u])),
                (None, _) if libre => return Ok(mul(vec![r, u])),
                _ => {}
            }
        }
    }
    match num {
        Some(v) => Ok(mul(vec![E::Flt(v), u])),
        None if libre => Err("No se ha encontrado una primitiva. Da valores a los parámetros para integrar numéricamente".into()),
        None => Err("La integral diverge o el integrando no es real en el intervalo".into()),
    }
}

/// Límite de e cuando x → a. `lado`: −1 por la izquierda, 1 por la derecha, 0 por ambos.
pub fn limite(e: &E, x: &str, a: &E, lado: i32) -> R<E> {
    if !e.tiene(x) {
        return Ok(e.clone());
    }
    let menos = neg(E::Inf);
    let infinito = *a == E::Inf || *a == menos;
    if !infinito {
        let v = simplifica(e).cambia(x, a);
        let ok = !v.alguno(&|t| matches!(t, E::Undef | E::Inf)) && numerico::complejo(&v).is_none_or(C::finito);
        if ok && !e.alguno(&|t| matches!(t, E::Cases(_)) || matches!(t,E::Fn(f,_) if matches!(f.as_str(),"abs"|"sign"|"floor"|"ceil"|"heaviside"))) {
            return Ok(simplifica(&v));
        }
    }
    let otros = e.simbolos().iter().any(|s| s != x) || !a.simbolos().is_empty();
    // Comportamiento numérico al acercarse por un lado.
    let f = numerico::real_en(e, x);
    let va = numerico::real_si(a).unwrap_or(0.0);
    let mira = |s: f64| -> Option<Vec<f64>> {
        let v: Vec<f64> = (2..12).map(|k| if infinito { f(if *a == E::Inf { 1.0 } else { -1.0 } * 4f64.powi(k + 2)) } else { f(va + s * (1.0 + va.abs()) * 4f64.powi(-k)) }).collect();
        (v.iter().filter(|t| t.is_nan()).count() < 5).then_some(v)
    };
    let valor = |s: f64| -> Option<E> {
        let v: Vec<f64> = mira(s)?.into_iter().filter(|t| !t.is_nan()).collect();
        let k = v.len();
        let (p, r) = (v[k - 1], v[k - 2]);
        if p.abs() > 1e5 && p.abs() > 1.5 * r.abs() || p.is_infinite() {
            return Some(if p > 0.0 { E::Inf } else { neg(E::Inf) });
        }
        // Crecimiento lento (logaritmos): sigue aumentando sin frenarse.
        let d: Vec<f64> = v.windows(2).map(|w| w[1] - w[0]).collect();
        let (d1, d2) = (d[d.len() - 1], d[d.len() - 3]);
        if d1.abs() > 0.05 * (1.0 + 0.02 * p.abs()) && d1 * d2 > 0.0 && d1.abs() > 0.7 * d2.abs() {
            return Some(if d1 > 0.0 { E::Inf } else { neg(E::Inf) });
        }
        // Aitken.
        let mut m = p;
        for w in v.windows(3) {
            let den = w[2] - 2.0 * w[1] + w[0];
            if den.abs() > 1e-13 * (1.0 + w[2].abs()) {
                m = w[2] - (w[2] - w[1]).powi(2) / den;
            } else {
                m = w[2];
                if (w[2] - w[1]).abs() < 1e-9 * (1.0 + m.abs()) {
                    break;
                }
            }
        }
        ((m - p).abs() < 1e-3 * (1.0 + m.abs())).then_some(E::Flt(m))
    };
    if !otros {
        let (p, r) = (valor(1.0), valor(-1.0));
        let v = if infinito || lado > 0 {
            p
        } else if lado < 0 {
            r
        } else {
            match (p, r) {
                (Some(p), Some(r)) => {
                    let igual = p == r || matches!((p.f(),r.f()),(Some(a),Some(b)) if (a-b).abs()<1e-4*(1.0+a.abs()));
                    if !igual {
                        return Err("El límite no existe: los laterales son distintos".into());
                    }
                    Some(p)
                }
                (p, r) => p.or(r),
            }
        };
        if let Some(v) = &v
            && !v.es_num()
        {
            return Ok(v.clone());
        }
        // Exacto por L'Hôpital, aceptado sólo si coincide con el valor observado.
        if let Some(r) = exacto_lim(e, x, a, 0) {
            match (v.as_ref().and_then(E::f), numerico::real_si(&r)) {
                (Some(v), Some(w)) if (v - w).abs() < 1e-3 * (1.0 + w.abs()) => return Ok(r),
                (None, Some(_)) => return Ok(r),
                _ => {}
            }
        }
        return v.map(|v| if let E::Flt(t) = v && t.abs() < 1e-9 { n(0) } else { v }).ok_or_else(|| "El límite no existe o no se ha podido determinar".into());
    }
    exacto_lim(e, x, a, 0).ok_or_else(|| "No se ha podido determinar el límite con parámetros".into())
}
fn exacto_lim(e: &E, x: &str, a: &E, prof: usize) -> Option<E> {
    if prof > 8 {
        return None;
    }
    if !e.tiene(x) {
        return Some(e.clone());
    }
    let en = |t: &E| {
        let v = t.cambia(x, a);
        if v.alguno(&|t| matches!(t, E::Undef)) { None } else { Some(v) }
    };
    let inf = |t: &E| *t == E::Inf || *t == neg(E::Inf);
    // Cociente de polinomios en el infinito.
    let (p, r) = numden(e);
    if inf(a)
        && let (Some(c), Some(d)) = (coefs(&p, x), coefs(&r, x))
        && c.len() <= d.len()
    {
        return Some(if c.len() < d.len() { n(0) } else { simplifica(&div(c.last()?.clone(), d.last()?.clone())) });
    }
    // f^g → exp(g·ln f)
    if let E::Pow(b, k) = e
        && k.tiene(x)
        && **b != E::Eul
    {
        return Some(exp(exacto_lim(&mul(vec![(**k).clone(), ln((**b).clone())]), x, a, prof + 1)?));
    }
    if let E::Pow(b, k) = e
        && **b == E::Eul
    {
        return Some(exp(exacto_lim(k, x, a, prof + 1)?));
    }
    if let E::Pow(b, k) = e
        && !k.tiene(x)
        && let Some(v) = exacto_lim(b, x, a, prof + 1)
        && !v.es_cero()
    {
        return Some(pow(v, (**k).clone()));
    }
    let v = en(&simplifica(e));
    if let Some(v) = &v
        && !v.alguno(&inf)
    {
        return Some(simplifica(v));
    }
    let (np, nr) = (exacto_o(&p, x, a, prof), exacto_o(&r, x, a, prof));
    if let (Some(u), Some(w)) = (np, nr) {
        if !u.es_cero() && !inf(&u) && inf(&w) {
            return Some(n(0));
        }
        if !w.es_cero() && !inf(&w) {
            return Some(simplifica(&div(u, w)));
        }
        if u.es_cero() && w.es_cero() || inf(&u) && inf(&w) {
            let (d1, d2) = (deriva(&p, x), deriva(&r, x));
            return exacto_lim(&simplifica(&div(d1, d2)), x, a, prof + 1);
        }
    }
    // 0·∞: se escribe como cociente.
    if let E::Mul(v) = e {
        for i in 0..v.len() {
            if let Some(w) = exacto_o(&v[i], x, a, prof + 1)
                && inf(&w)
            {
                let r = mul(v.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, f)| f.clone()).collect());
                // La forma ln(…)/(1/x) se resuelve; la contraria se complica: se prueban ambas.
                for (p, r) in [(r.clone(), v[i].clone()), (v[i].clone(), r)] {
                    let c = div(deriva(&p, x), deriva(&pow(r, n(-1)), x));
                    if let Some(l) = exacto_lim(&simplifica(&c), x, a, prof + 3) {
                        return Some(l);
                    }
                }
                return None;
            }
        }
    }
    None
}
fn exacto_o(e: &E, x: &str, a: &E, prof: usize) -> Option<E> {
    let v = e.cambia(x, a);
    if !v.alguno(&|t| matches!(t, E::Undef)) && (v == E::Inf || v == neg(E::Inf) || !v.alguno(&|t| *t == E::Inf)) {
        return Some(simplifica(&v));
    }
    if prof > 5 { None } else { exacto_lim(e, x, a, prof + 3) }
}
pub fn taylor(e: &E, x: &str, a: &E, orden: usize) -> R<E> {
    let mut d = e.clone();
    let mut t = vec![];
    let mut fac = n(1);
    let paso = sub(sym(x), a.clone());
    for k in 0..=orden {
        if k > 0 {
            d = simplifica(&deriva(&d, x));
            fac = mul(vec![fac, n(k as i64)]);
        }
        let v = limite(&d, x, a, 0)?;
        if v.es_cero() {
            continue;
        }
        t.push(mul(vec![div(v, fac.clone()), pow(paso.clone(), n(k as i64))]));
        if d.tam() > 5000 {
            return Err("La serie crece demasiado: pide menos orden".into());
        }
    }
    // Orden creciente, como se escribe un desarrollo.
    Ok(match t.len() {
        0 => n(0),
        1 => t.remove(0),
        _ => E::Add(t),
    })
}
/// Σ f(k), k = a…b: exacta término a término, en forma cerrada o numérica.
pub fn suma(f: &E, k: &str, a: &E, b: &E, prod: bool) -> R<E> {
    let junta = |v: Vec<E>| if prod { mul(v) } else { add(v) };
    if let (Some(p), Some(q)) = (a.entero(), b.entero()) {
        if q < p {
            return Ok(n(if prod { 1 } else { 0 }));
        }
        if q - p < 3000 {
            let mut out = vec![];
            for i in p..=q {
                out.push(f.cambia(k, &n(i)));
            }
            return Ok(junta(out));
        }
    }
    if prod {
        return if *f == sym(k) && a.es_uno() { Ok(func("factorial", vec![b.clone()])) } else { Err("Producto sin forma cerrada conocida".into()) };
    }
    let g = expande(f);
    let t = if let E::Add(v) = &g { v.clone() } else { vec![g] };
    let mut r = vec![];
    for t in t {
        match termino(&t, k, a, b) {
            Some(v) => r.push(v),
            None => return suma_num(f, k, a, b),
        }
    }
    Ok(simplifica(&factoriza(&add(r))))
}
fn termino(t: &E, k: &str, a: &E, b: &E) -> Option<E> {
    let fs = if let E::Mul(v) = t { v.clone() } else { vec![t.clone()] };
    let (d, c): (Vec<E>, Vec<E>) = fs.into_iter().partition(|e| e.tiene(k));
    let c = mul(c);
    let g = mul(d);
    if g.es_uno() {
        return (*b != E::Inf).then(|| mul(vec![c, add(vec![b.clone(), neg(a.clone()), n(1)])]));
    }
    // Potencias de k: polinomio de Faulhaber por interpolación exacta.
    let m = if g == sym(k) { Some(1) } else if let E::Pow(b, e) = &g { if **b == sym(k) { e.entero() } else { None } } else { None };
    if let Some(m) = m {
        if (1..=12).contains(&m) && *b != E::Inf {
            let s = |x: &E| -> Option<E> {
                let l = m + 2;
                let mt = E::Mat(l as usize, l as usize, (0..l * l).map(|i| pow(n(i / l), n(i % l))).map(|e| if e.es_uno() { n(1) } else { e }).collect());
                let mut ac = n(0);
                let mut vs = vec![];
                for i in 0..l {
                    if i > 0 {
                        ac = add(vec![ac, pow(n(i), n(m))]);
                    }
                    vs.push(ac.clone());
                }
                let c = crate::matriz::vector(&crate::matriz::resuelve(&mt, &crate::matriz::columna(vs)).ok()?)?;
                Some(add(c.into_iter().enumerate().map(|(i, c)| mul(vec![c, pow(x.clone(), n(i as i64))])).collect()))
            };
            return Some(mul(vec![c, sub(s(b)?, s(&sub(a.clone(), n(1)))?)]));
        }
        // ζ(2m)
        if m < -1 && m % 2 == 0 && *b == E::Inf && a.es_uno() {
            let z = [q(1, 6), q(1, 90), q(1, 945), q(1, 9450), q(1, 93555)];
            return Some(mul(vec![c, z.get((-m / 2 - 1) as usize)?.clone(), pow(E::Pi, n(-m))]));
        }
        if m == -1 && *b == E::Inf {
            return Some(E::Inf);
        }
        return None;
    }
    // Geométrica r^k.
    if let E::Pow(r, e) = &g
        && !r.tiene(k)
        && let Some((p, s)) = lineal_en(e, k)
    {
        let r = pow((**r).clone(), p);
        let c = mul(vec![c, pow(if let E::Pow(r, _) = &g { (**r).clone() } else { n(1) }, s)]);
        let den = sub(n(1), r.clone());
        if *b == E::Inf {
            let v = numerico::real_si(&r)?;
            return (v.abs() < 1.0).then(|| div(mul(vec![c, pow(r, a.clone())]), den));
        }
        return Some(div(mul(vec![c, sub(pow(r.clone(), a.clone()), pow(r, add(vec![b.clone(), n(1)])))]), den));
    }
    None
}
fn suma_num(f: &E, k: &str, a: &E, b: &E) -> R<E> {
    let (Some(p), Some(q)) = (numerico::real_si(a), numerico::real_si(b)) else { return Err("Suma sin forma cerrada conocida: da valores a los límites".into()) };
    let g = numerico::real_en(f, k);
    if q.is_finite() {
        if q - p > 2e7 {
            return Err("La suma tiene demasiados términos".into());
        }
        let (mut s, mut c, mut i) = (0.0, 0.0, p);
        while i <= q {
            let y = g(i) - c;
            let t = s + y;
            c = (t - s) - y;
            s = t;
            i += 1.0;
        }
        return if s.is_finite() { Ok(E::Flt(s)) } else { Err("Algún término no está definido".into()) };
    }
    // Serie infinita: sumas parciales en 2^m aceleradas con Richardson.
    let (mut s, mut i, mut par) = (0.0, p, vec![]);
    for m in 4..18 {
        let fin = p + f64::from(1u32 << m);
        while i < fin {
            s += g(i);
            i += 1.0;
        }
        par.push(s);
        if !s.is_finite() {
            return Err("La serie diverge".into());
        }
    }
    let k = par.len();
    if (par[k - 1] - par[k - 2]).abs() < 1e-14 * (1.0 + s.abs()) {
        return Ok(E::Flt(s));
    }
    if (par[k - 1] - par[k - 2]).abs() > 0.8 * (par[k - 2] - par[k - 3]).abs() {
        return Err("La serie diverge o converge demasiado despacio".into());
    }
    // Restas sucesivas según el orden observado.
    let mut t = par;
    let mut ult = s;
    for _ in 0..5 {
        let l = t.len();
        if l < 4 {
            break;
        }
        let r = (t[l - 1] - t[l - 2]) / (t[l - 2] - t[l - 3]);
        if !r.is_finite() || r.abs() > 0.9 {
            break;
        }
        t = t.windows(2).map(|w| w[1] + (w[1] - w[0]) * r / (1.0 - r)).collect();
        let v = t[t.len() - 1];
        if (v - ult).abs() < 1e-13 * (1.0 + v.abs()) {
            ult = v;
            break;
        }
        ult = v;
    }
    Ok(E::Flt(ult))
}

/// EDO lineal: a·y'' + b·y' + c·y = g. Devuelve y(x) con C₁, C₂ o ajustada a las condiciones.
pub fn edo(e: &E, y0: &str, x: &str, cond: &[(usize, E, E)]) -> R<E> {
    let d1 = format!("{y0}'");
    let d2 = format!("{y0}''");
    let (y, y1, y2) = (sym(y0), sym(&d1), sym(&d2));
    let orden = if e.tiene(&d2) { 2 } else { 1 };
    let c1 = sym("C_1");
    let c2 = sym("C_2");
    let alta = if orden == 2 { &d2 } else { &d1 };
    let gen_: E;
    let lin = |v: &str| coefs(e, v).filter(|c| c.len() <= 2).map(|c| c.get(1).cloned().unwrap_or(n(0)));
    let es_lineal = |v: &E| ![y0, d1.as_str(), d2.as_str()].iter().any(|s| v.tiene(s));
    let cs: Option<(E, E, E)> = (|| Some((lin(&d2)?, lin(&d1)?, lin(y0)?)))();
    let resto = simplifica(&neg(e.cambia(&d2, &n(0)).cambia(&d1, &n(0)).cambia(y0, &n(0))));
    match cs.filter(|(a, b, c)| es_lineal(a) && es_lineal(b) && es_lineal(c)) {
        Some((_, b, c)) if orden == 1 => {
            let (p, g) = (simplifica(&div(c, b.clone())), simplifica(&div(resto, b)));
            // Con las barras quitadas, el factor integrante vale en cada intervalo.
            let ip = quita_abs(&primitiva(&p, x).ok_or("No se ha podido integrar el factor integrante")?);
            let mu = simplifica(&exp(ip.clone()));
            let i = if g.es_cero() { n(0) } else { primitiva(&simplifica(&mul(vec![mu.clone(), g])), x).ok_or("No se ha podido integrar el término independiente")? };
            gen_ = add(vec![simplifica(&expande(&div(i, mu.clone()))), mul(vec![c1.clone(), simplifica(&exp(neg(ip)))])]);
        }
        Some((a, b, c)) if ![&a, &b, &c].iter().any(|k| k.tiene(x)) => {
            let r = polinomica(&add(vec![mul(vec![a.clone(), pow(sym("r\u{1}"), n(2))]), mul(vec![b, sym("r\u{1}")]), c]), "r\u{1}")?;
            let v = sym(x);
            let (f1, f2) = if r.len() == 1 {
                let h = exp(mul(vec![r[0].clone(), v.clone()]));
                (h.clone(), mul(vec![v, h]))
            } else if r[0].alguno(&|e| *e == E::I) {
                let (re, im) = crate::funciones::partes(&r[0]).ok_or("Raíces complejas")?;
                let im = func("abs", vec![im]);
                let h = exp(mul(vec![re, v.clone()]));
                let w = mul(vec![im, v]);
                (mul(vec![h.clone(), func("cos", vec![w.clone()])]), mul(vec![h, func("sin", vec![w])]))
            } else {
                (exp(mul(vec![r[0].clone(), v.clone()])), exp(mul(vec![r[1].clone(), v])))
            };
            let mut t = vec![mul(vec![c1.clone(), f1.clone()]), mul(vec![c2.clone(), f2.clone()])];
            if !resto.es_cero() {
                // Variación de los parámetros.
                let g = div(resto, a);
                let w = simplifica(&sub(mul(vec![f1.clone(), deriva(&f2, x)]), mul(vec![f2.clone(), deriva(&f1, x)])));
                let i = |f: &E| primitiva(&simplifica(&expande(&div(mul(vec![f.clone(), g.clone()]), w.clone()))), x).ok_or("No se ha podido integrar la solución particular");
                let p = simplifica(&expande(&sub(mul(vec![f2.clone(), i(&f1)?]), mul(vec![f1.clone(), i(&f2)?]))));
                // Lo que ya es solución homogénea se absorbe en las constantes.
                let p = if let E::Add(v) = p { add(v.into_iter().filter(|t| ![&f1, &f2].iter().any(|f| !simplifica(&div(t.clone(), (*f).clone())).tiene(x))).collect()) } else { p };
                t.push(p);
            }
            gen_ = add(t);
        }
        Some(_) => return Err("EDO de segundo orden con coeficientes variables: usa la solución numérica edonum".into()),
        None if orden == 1 => {
            // Variables separables: y' = f(x)·g(y).
            let s = ecuacion_y(e, alta)?;
            let f = factoriza(&s);
            let fs = if let E::Mul(v) = f { v } else { vec![f] };
            let (mut fx, mut fy) = (vec![], vec![]);
            for t in fs {
                match (t.tiene(x), t.tiene(y0)) {
                    (true, true) => return Err("EDO no lineal ni separable: usa la solución numérica edonum".into()),
                    (_, true) => fy.push(t),
                    _ => fx.push(t),
                }
            }
            let a = primitiva(&pow(mul(fy), n(-1)), y0).ok_or("No se ha podido integrar en y")?;
            let b = primitiva(&mul(fx), x).ok_or("No se ha podido integrar en x")?;
            let ec = sub(quita_abs(&a), add(vec![b, c1.clone()]));
            let mut sols = crate::resolver::ecuacion(&ec, y0)?;
            if let Some((_, xa, ya)) = cond.first() {
                // Se elige la rama que pasa por la condición inicial.
                for s in &sols {
                    if let Ok(cs) = crate::resolver::ecuacion(&sub(s.cambia(x, xa), ya.clone()), "C_1")
                        && let Some(c) = cs.first()
                    {
                        return Ok(simplifica(&s.cambia("C_1", c)));
                    }
                }
            }
            gen_ = if sols.is_empty() { return Err("La solución queda implícita".into()) } else { sols.remove(sols.len() - 1) };
        }
        None => return Err("EDO no lineal de segundo orden: usa la solución numérica edonum".into()),
    }
    let _ = (y, y1, y2);
    if cond.is_empty() {
        return Ok(gen_);
    }
    let ecs: Vec<E> = cond.iter().map(|(k, a, b)| simplifica(&sub(deriva_n(&gen_, x, *k).cambia(x, a), b.clone()))).collect();
    let xs: Vec<String> = ["C_1", "C_2"].iter().take(orden).map(|s| (*s).to_string()).collect();
    let s = crate::resolver::sistema(&ecs, &xs, None)?;
    let mut r = gen_;
    for (v, e) in s.into_iter().next().ok_or("Condiciones incompatibles")? {
        r = r.cambia(&v, &e);
    }
    Ok(simplifica(&r))
}
fn ecuacion_y(e: &E, alta: &str) -> R<E> {
    crate::resolver::ecuacion(e, alta)?.into_iter().next().ok_or_else(|| "No se puede despejar la derivada".into())
}
fn quita_abs(e: &E) -> E {
    if let E::Fn(f, a) = e
        && f == "abs"
    {
        return quita_abs(&a[0]);
    }
    e.mapa(&mut quita_abs)
}
fn polinomica(e: &E, x: &str) -> R<Vec<E>> {
    crate::resolver::polinomica(e, x, false)
}

/// Transformada de Laplace de sumas de tᵏ·e^{at}·{1, sen, cos}.
pub fn laplace(f: &E, t: &str, s: &str) -> R<E> {
    let f = expande(f);
    if let E::Add(v) = &f {
        return Ok(add(v.iter().map(|e| laplace(e, t, s)).collect::<R<_>>()?));
    }
    let fs = if let E::Mul(v) = &f { v.clone() } else { vec![f.clone()] };
    let (mut c, mut k, mut a, mut osc) = (vec![], 0i64, n(0), None);
    for e in fs {
        let lin = |u: &E| lineal_en(u, t);
        match &e {
            e if !e.tiene(t) => c.push(e.clone()),
            E::Sym(_) => k += 1,
            E::Pow(b, m) if **b == sym(t) => k += m.entero().filter(|m| *m > 0).ok_or("Laplace: potencia no admitida")?,
            E::Pow(b, m) if **b == E::Eul => {
                let (p, r) = lin(m).ok_or("Laplace: exponente no lineal")?;
                a = add(vec![a, p]);
                c.push(exp(r));
            }
            E::Fn(g, u) if osc.is_none() && matches!(g.as_str(), "sin" | "cos" | "sinh" | "cosh") => {
                let (w, r) = lin(&u[0]).ok_or("Laplace: argumento no lineal")?;
                if !r.es_cero() {
                    return Err("Laplace: desarrolla primero el desfase".into());
                }
                osc = Some((g.clone(), w));
            }
            _ => return Err("Laplace: función sin transformada en la tabla".into()),
        }
    }
    let p = sub(sym(s), a);
    let w2 = |w: &E| pow(w.clone(), n(2));
    let mut r = match osc {
        None => {
            let r = div(func("factorial", vec![n(k)]), pow(p, n(k + 1)));
            k = 0;
            r
        }
        Some((g, w)) => {
            let sg = if g.ends_with('h') { neg(w2(&w)) } else { w2(&w) };
            let den = add(vec![pow(p.clone(), n(2)), sg]);
            div(if g.starts_with("sin") { w } else { p }, den)
        }
    };
    for _ in 0..k {
        r = simplifica(&neg(deriva(&r, s)));
    }
    c.push(r);
    Ok(mul(c))
}
pub fn laplace_inversa(f: &E, s: &str, t: &str) -> R<E> {
    let p = parciales(f, s)?;
    let v = if let E::Add(v) = p { v } else { vec![p] };
    let mut out = vec![];
    for e in v {
        let (a, b) = numden0(&e);
        let (d, k) = if let E::Pow(d, k) = &b { ((**d).clone(), k.entero().unwrap_or(1)) } else { (b.clone(), 1) };
        let (cte, d, k) = if let E::Mul(v) = &d {
            let (p, r): (Vec<E>, Vec<E>) = v.iter().cloned().partition(|e| !e.tiene(s));
            let r = mul(r);
            if let E::Pow(d, m) = r { (mul(p), *d, m.entero().unwrap_or(1)) } else { (mul(p), r, k) }
        } else {
            (n(1), d, k)
        };
        let c = coefs(&d, s).ok_or("Laplace inversa: denominador no admitido")?;
        let m = coefs(&a, s).unwrap_or(vec![n(0)]);
        let tt = sym(t);
        if c.len() == 2 {
            let r = neg(div(c[0].clone(), c[1].clone()));
            let g = div(mul(vec![a, pow(tt.clone(), n(k - 1)), exp(mul(vec![r, tt]))]), mul(vec![cte, func("factorial", vec![n(k - 1)]), pow(c[1].clone(), n(k))]));
            out.push(g);
        } else if c.len() == 3 && k == 1 {
            let (qa, h) = (c[2].clone(), div(c[1].clone(), mul(vec![n(2), c[2].clone()])));
            let w2 = simplifica(&sub(div(c[0].clone(), qa.clone()), pow(h.clone(), n(2))));
            let (p1, p0) = (m.get(1).cloned().unwrap_or(n(0)), m[0].clone());
            let (co, se, w) = if w2.positivo() { ("cos", "sin", sqrt(w2)) } else { ("cosh", "sinh", sqrt(neg(w2))) };
            let u = mul(vec![w.clone(), tt.clone()]);
            let r = add(vec![mul(vec![p1.clone(), func(co, vec![u.clone()])]), mul(vec![div(sub(p0, mul(vec![p1, h.clone()])), w), func(se, vec![u])])]);
            out.push(div(mul(vec![exp(neg(mul(vec![h, tt]))), r]), mul(vec![cte, qa])));
        } else {
            return Err("Laplace inversa: factor cuadrático repetido no admitido".into());
        }
    }
    Ok(simplifica(&add(out)))
}
