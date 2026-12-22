//! Álgebra lineal exacta o decimal sobre las mismas expresiones.
use crate::expr::*;
use crate::numerico::{self, C};
use crate::polinomio::simplifica;

pub fn identidad(k: usize) -> E {
    E::Mat(k, k, (0..k * k).map(|i| n(i64::from(i % (k + 1) == 0))).collect())
}
pub fn columna(v: Vec<E>) -> E {
    E::Mat(v.len(), 1, v)
}
pub fn vector(e: &E) -> Option<Vec<E>> {
    match e {
        E::Mat(r, c, v) if *r == 1 || *c == 1 => Some(v.clone()),
        E::List(v) => Some(v.clone()),
        _ => None,
    }
}
pub fn filas(e: &E) -> R<Vec<Vec<E>>> {
    match e {
        E::Mat(_, c, v) => Ok(v.chunks((*c).max(1)).map(<[E]>::to_vec).collect()),
        _ => Err("Se esperaba una matriz".into()),
    }
}
pub fn de_filas(v: Vec<Vec<E>>) -> E {
    let c = v.first().map_or(0, Vec::len);
    E::Mat(v.len(), c, v.into_iter().flatten().collect())
}
pub fn producto(a: &E, b: &E) -> Option<E> {
    let (E::Mat(r, k, x), E::Mat(s, c, y)) = (a, b) else { return None };
    if k == s {
        let v: Vec<E> = (0..r * c).map(|i| add((0..*k).map(|j| mul(vec![x[i / c * k + j].clone(), y[j * c + i % c].clone()])).collect())).collect();
        return Some(if v.len() == 1 { v.into_iter().next()? } else { E::Mat(*r, *c, v) });
    }
    // Dos vectores columna: producto escalar.
    if *k == 1 && *c == 1 && r == s {
        return Some(add(x.iter().zip(y).map(|(a, b)| mul(vec![a.clone(), b.clone()])).collect()));
    }
    None
}
pub fn traspuesta(e: &E) -> R<E> {
    match e {
        E::Mat(r, c, v) => Ok(E::Mat(*c, *r, (0..r * c).map(|i| v[(i % r) * c + i / r].clone()).collect())),
        e => Ok(e.clone()),
    }
}
pub fn potencia(m: &E, k: i64) -> Option<E> {
    let E::Mat(r, c, _) = m else { return None };
    if r != c || k.unsigned_abs() > 4096 {
        return None;
    }
    let mut b = if k < 0 { inversa(m).ok()? } else { m.clone() };
    let mut k = k.unsigned_abs();
    let mut a = identidad(*r);
    while k > 0 {
        if k & 1 == 1 {
            a = como_mat(producto(&a, &b)?);
        }
        b = como_mat(producto(&b, &b)?);
        k >>= 1;
    }
    Some(a)
}
fn como_mat(e: E) -> E {
    if matches!(e, E::Mat(..)) { e } else { E::Mat(1, 1, vec![e]) }
}
fn cuadrada(e: &E) -> R<(usize, Vec<Vec<E>>)> {
    let f = filas(e)?;
    if f.is_empty() || f.len() != f[0].len() {
        return Err("La matriz debe ser cuadrada".into());
    }
    Ok((f.len(), f))
}
/// Forma escalonada reducida. Devuelve la matriz, las columnas pivote y el factor del determinante.
fn escalona(mut a: Vec<Vec<E>>, hasta: usize) -> (Vec<Vec<E>>, Vec<usize>, E) {
    let mut piv = vec![];
    let mut det = n(1);
    let mut r = 0;
    let decimal = a.iter().flatten().any(|e| matches!(e, E::Flt(_)));
    let escala = a.iter().flatten().filter_map(|e| numerico::complejo(e).map(C::abs)).fold(0.0, f64::max);
    for c in 0..hasta {
        if r >= a.len() {
            break;
        }
        let nulo = |e: &E| e.es_cero() || decimal && numerico::complejo(e).is_some_and(|z| z.abs() <= 1e-13 * escala);
        // En decimal, el mayor pivote; en exacto, el más sencillo.
        let p = if decimal {
            (r..a.len()).filter(|&i| !nulo(&a[i][c])).max_by(|&i, &j| {
                let v = |i: usize| numerico::complejo(&a[i][c]).map_or(0.0, C::abs);
                v(i).total_cmp(&v(j))
            })
        } else {
            (r..a.len()).filter(|&i| !nulo(&a[i][c])).min_by_key(|&i| a[i][c].tam())
        };
        let Some(p) = p else {
            det = n(0);
            continue;
        };
        if p != r {
            a.swap(p, r);
            det = neg(det);
        }
        let v = a[r][c].clone();
        det = simplifica(&mul(vec![det, v.clone()]));
        let inv = pow(v, n(-1));
        for x in a[r].iter_mut() {
            *x = simplifica(&mul(vec![x.clone(), inv.clone()]));
        }
        let fila = a[r].clone();
        for (i, f) in a.iter_mut().enumerate() {
            if i != r && !f[c].es_cero() {
                let k = f[c].clone();
                for (x, y) in f.iter_mut().zip(&fila) {
                    if !y.es_cero() {
                        *x = simplifica(&sub(x.clone(), mul(vec![k.clone(), y.clone()])));
                    }
                }
                f[c] = n(0);
            }
        }
        piv.push(c);
        r += 1;
    }
    (a, piv, det)
}
pub fn rref(e: &E) -> R<E> {
    let f = filas(e)?;
    let c = f[0].len();
    Ok(de_filas(escalona(f, c).0))
}
pub fn rango(e: &E) -> R<usize> {
    let f = filas(e)?;
    let c = f[0].len();
    Ok(escalona(f, c).1.len())
}
pub fn det(e: &E) -> R<E> {
    let (k, f) = cuadrada(e)?;
    // Con símbolos, por menores queda más limpio que dividiendo.
    if k <= 4 && f.iter().flatten().any(|x| !x.simbolos().is_empty()) {
        return Ok(simplifica(&menores(&f)));
    }
    Ok(escalona(f, k).2)
}
fn menores(f: &[Vec<E>]) -> E {
    if f.len() == 1 {
        return f[0][0].clone();
    }
    add((0..f.len())
        .filter(|&j| !f[0][j].es_cero())
        .map(|j| {
            let m: Vec<Vec<E>> = f[1..].iter().map(|r| r.iter().enumerate().filter(|(i, _)| *i != j).map(|(_, x)| x.clone()).collect()).collect();
            mul(vec![n(if j % 2 == 0 { 1 } else { -1 }), f[0][j].clone(), crate::polinomio::expande(&menores(&m))])
        })
        .collect())
}
pub fn inversa(e: &E) -> R<E> {
    let (k, mut f) = cuadrada(e)?;
    for (i, r) in f.iter_mut().enumerate() {
        r.extend((0..k).map(|j| n(i64::from(i == j))));
    }
    let (a, p, _) = escalona(f, k);
    if p.len() < k {
        return Err("La matriz es singular: no tiene inversa".into());
    }
    Ok(de_filas(a.into_iter().map(|r| r[k..].to_vec()).collect()))
}
/// Resuelve A·x = b. Con infinitas soluciones usa parámetros t₁, t₂…
pub fn resuelve(a: &E, b: &E) -> R<E> {
    let mut f = filas(a)?;
    let g = filas(b)?;
    if f.len() != g.len() {
        return Err("A y b no tienen el mismo número de filas".into());
    }
    let (k, m) = (f[0].len(), g[0].len());
    for (r, s) in f.iter_mut().zip(g) {
        r.extend(s);
    }
    let (r, p, _) = escalona(f, k);
    if r.iter().skip(p.len()).any(|x| x[k..].iter().any(|e| !casi_nulo(e))) {
        return Err("El sistema es incompatible: no tiene solución".into());
    }
    let libres: Vec<usize> = (0..k).filter(|c| !p.contains(c)).collect();
    let par = |i: usize| sym(&format!("t_{}", i + 1));
    let mut x = vec![vec![n(0); m]; k];
    for (i, c) in libres.iter().enumerate() {
        for y in x[*c].iter_mut() {
            *y = par(i);
        }
    }
    for (i, c) in p.iter().enumerate() {
        for j in 0..m {
            let mut t = vec![r[i][k + j].clone()];
            for (l, u) in libres.iter().enumerate() {
                t.push(neg(mul(vec![r[i][*u].clone(), par(l)])));
            }
            x[*c][j] = add(t);
        }
    }
    Ok(de_filas(x))
}
fn casi_nulo(e: &E) -> bool {
    e.es_cero() || matches!(e,E::Flt(x) if x.abs()<1e-10)
}
pub fn nucleo(e: &E) -> R<Vec<E>> {
    let f = filas(e)?;
    let k = f[0].len();
    let (r, p, _) = escalona(f, k);
    Ok((0..k)
        .filter(|c| !p.contains(c))
        .map(|c| {
            let mut v = vec![n(0); k];
            v[c] = n(1);
            for (i, q) in p.iter().enumerate() {
                v[*q] = neg(r[i][c].clone());
            }
            columna(v)
        })
        .collect())
}
pub fn caracteristico(e: &E, x: &str) -> R<E> {
    let (k, _) = cuadrada(e)?;
    // Faddeev–LeVerrier: exacto y sin dividir por expresiones.
    let mut m = identidad(k);
    let mut c = vec![n(1)];
    for i in 1..=k {
        let am = como_mat(producto(e, &m).ok_or("Producto")?);
        let t = simplifica(&traza(&am)?);
        let ci = simplifica(&mul(vec![q(-1, i as i64), t]));
        m = add(vec![am, mul(vec![ci.clone(), identidad(k)])]);
        c.push(ci);
    }
    Ok(add(c.into_iter().enumerate().map(|(i, a)| mul(vec![a, pow(sym(x), n((k - i) as i64))])).collect()))
}
pub fn traza(e: &E) -> R<E> {
    let (_, f) = cuadrada(e)?;
    Ok(add(f.into_iter().enumerate().map(|(i, r)| r[i].clone()).collect()))
}
pub fn autovalores(e: &E) -> R<Vec<E>> {
    let (k, f) = cuadrada(e)?;
    let numerica = f.iter().flatten().all(|x| x.simbolos().is_empty());
    let exacta = !f.iter().flatten().any(|x| matches!(x, E::Flt(_)) || x.con_unidades());
    if k <= 4 && (exacta || !numerica) {
        let p = caracteristico(e, "λ")?;
        if let Ok(r) = crate::resolver::polinomica(&p, "λ", true)
            && r.len() == k
            && r.iter().all(|x| x.tam() < 60)
        {
            return Ok(r);
        }
    }
    if !numerica {
        return Err("Autovalores simbólicos: sólo hasta grado resoluble".into());
    }
    let a: Vec<Vec<f64>> = f.iter().map(|r| r.iter().map(|x| numerico::real_si(x).ok_or("Los elementos deben ser reales")).collect::<Result<_, _>>()).collect::<Result<_, _>>()?;
    let unidad = f.iter().flatten().find(|x| !x.es_cero()).map(|x| crate::unidades::parte(x)).unwrap_or(n(1));
    let simetrica = (0..k).all(|i| (0..i).all(|j| (a[i][j] - a[j][i]).abs() <= 1e-14 * (a[i][j].abs() + a[j][i].abs())));
    let v: Vec<C> = if simetrica { jacobi(a).0.into_iter().map(C::r).collect() } else { qr_complejo(a)? };
    Ok(v.into_iter().map(|z| mul(vec![numerico::de_c(z), unidad.clone()])).collect())
}
pub fn jacobi(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let k = a.len();
    let mut v: Vec<Vec<f64>> = (0..k).map(|i| (0..k).map(|j| f64::from(u8::from(i == j))).collect()).collect();
    for _ in 0..100 {
        let s: f64 = (0..k).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        let d: f64 = (0..k).map(|i| a[i][i] * a[i][i]).sum();
        if s <= 1e-32 * d || s == 0.0 {
            break;
        }
        for p in 0..k {
            for q in p + 1..k {
                if a[p][q] == 0.0 {
                    continue;
                }
                let t = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = if t == 0.0 { 1.0 } else { t.signum() / (t.abs() + (t * t + 1.0).sqrt()) };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for i in 0..k {
                    let (x, y) = (a[i][p], a[i][q]);
                    a[i][p] = c * x - s * y;
                    a[i][q] = s * x + c * y;
                }
                for i in 0..k {
                    let (x, y) = (a[p][i], a[q][i]);
                    a[p][i] = c * x - s * y;
                    a[q][i] = s * x + c * y;
                }
                for f in v.iter_mut() {
                    let (x, y) = (f[p], f[q]);
                    f[p] = c * x - s * y;
                    f[q] = s * x + c * y;
                }
            }
        }
    }
    let mut o: Vec<usize> = (0..k).collect();
    o.sort_by(|&i, &j| a[i][i].total_cmp(&a[j][j]));
    (o.iter().map(|&i| a[i][i]).collect(), o.iter().map(|&i| v.iter().map(|f| f[i]).collect()).collect())
}
/// QR con desplazamiento sobre complejos: válido para matrices no simétricas.
fn qr_complejo(a: Vec<Vec<f64>>) -> R<Vec<C>> {
    let mut a: Vec<Vec<C>> = a.into_iter().map(|r| r.into_iter().map(C::r).collect()).collect();
    let mut m = a.len();
    let mut out = vec![];
    let cj = |z: C| C::new(z.re, -z.im);
    let mut vueltas = 0;
    while m > 1 {
        let s = a[m - 1][m - 1].abs() + a[m - 2][m - 2].abs();
        if a[m - 1][..m - 1].iter().map(|z| z.abs()).sum::<f64>() <= 1e-15 * s.max(1e-300) {
            out.push(a[m - 1][m - 1]);
            m -= 1;
            vueltas = 0;
            continue;
        }
        vueltas += 1;
        if vueltas > 2000 {
            return Err("Los autovalores no convergen".into());
        }
        let (p, q, r, t) = (a[m - 2][m - 2], a[m - 2][m - 1], a[m - 1][m - 2], a[m - 1][m - 1]);
        let h = (p - t) / C::r(2.0);
        let d = (h * h + q * r).sqrt();
        let (u, v) = (t + h + d, t + h - d);
        let mut mu = if (u - t).abs() < (v - t).abs() { u } else { v };
        if vueltas % 13 == 0 {
            mu = mu + C::new(s * 0.37, s * 0.11);
        }
        for i in 0..m {
            a[i][i] = a[i][i] - mu;
        }
        let mut g = vec![];
        for k in 0..m {
            for i in k + 1..m {
                let (x, y) = (a[k][k], a[i][k]);
                let r = (x.abs() * x.abs() + y.abs() * y.abs()).sqrt();
                if y.abs() == 0.0 || r == 0.0 {
                    continue;
                }
                let (c, s) = (x / C::r(r), y / C::r(r));
                for j in 0..m {
                    let (x, y) = (a[k][j], a[i][j]);
                    a[k][j] = cj(c) * x + cj(s) * y;
                    a[i][j] = c * y - s * x;
                }
                g.push((k, i, c, s));
            }
        }
        for (k, i, c, s) in g {
            for f in a.iter_mut().take(m) {
                let (x, y) = (f[k], f[i]);
                f[k] = x * c + y * s;
                f[i] = y * cj(c) - x * cj(s);
            }
        }
        for i in 0..m {
            a[i][i] = a[i][i] + mu;
        }
    }
    out.push(a[0][0]);
    for z in &mut out {
        if z.im.abs() < 1e-11 * (1e-300 + z.abs()) {
            z.im = 0.0;
        }
    }
    out.sort_by(|x, y| x.re.total_cmp(&y.re).then(x.im.total_cmp(&y.im)));
    Ok(out)
}
pub fn autovectores(e: &E) -> R<E> {
    let (k, f) = cuadrada(e)?;
    let exacta = !f.iter().flatten().any(|x| matches!(x, E::Flt(_)));
    let mut cols: Vec<Vec<E>> = vec![];
    let va = autovalores(e)?;
    if exacta && !va.iter().any(|x| x.alguno(&|y| matches!(y, E::Flt(_)))) {
        let mut vistos: Vec<E> = vec![];
        for l in va {
            if vistos.contains(&l) {
                continue;
            }
            let m = sub(e.clone(), mul(vec![l.clone(), identidad(k)]));
            for v in nucleo(&m)? {
                cols.push(vector(&v).unwrap_or_default());
            }
            vistos.push(l);
        }
    } else {
        let a: Vec<Vec<f64>> = f.iter().map(|r| r.iter().map(|x| numerico::real_si(x).ok_or("Los elementos deben ser reales")).collect::<Result<_, _>>()).collect::<Result<_, _>>()?;
        if (0..k).all(|i| (0..i).all(|j| (a[i][j] - a[j][i]).abs() <= 1e-14 * (a[i][j].abs() + a[j][i].abs()))) {
            cols = jacobi(a).1.into_iter().map(|c| c.into_iter().map(E::Flt).collect()).collect();
        } else {
            for l in va {
                // Iteración inversa desde un desplazamiento mínimo.
                let l = numerico::real_si(&l).ok_or("Autovectores complejos: introduce los datos como fracciones exactas")?;
                let mut x = vec![1.0; k];
                for _ in 0..6 {
                    let m: Vec<Vec<f64>> = (0..k).map(|i| (0..k).map(|j| a[i][j] - if i == j { l * (1.0 + 1e-10) + 1e-13 } else { 0.0 }).collect()).collect();
                    x = numerico::lineal(m, x).ok_or("Autovectores: matriz defectuosa")?;
                    let s = x.iter().map(|t| t * t).sum::<f64>().sqrt();
                    x.iter_mut().for_each(|t| *t /= s);
                }
                cols.push(x.into_iter().map(E::Flt).collect());
            }
        }
    }
    if cols.is_empty() {
        return Err("Sin autovectores".into());
    }
    traspuesta(&de_filas(cols))
}
/// Factorización PA = LU.
pub fn lu(e: &E) -> R<(E, E, E)> {
    let (k, mut a) = cuadrada(e)?;
    let mut l = vec![vec![n(0); k]; k];
    let mut p: Vec<usize> = (0..k).collect();
    for c in 0..k {
        let v = |x: &E| numerico::complejo(x).map_or(1.0, C::abs);
        let i = (c..k).filter(|&i| !a[i][c].es_cero()).max_by(|&i, &j| v(&a[i][c]).total_cmp(&v(&a[j][c])));
        if let Some(i) = i {
            a.swap(i, c);
            l.swap(i, c);
            p.swap(i, c);
            for i in c + 1..k {
                let m = div(a[i][c].clone(), a[c][c].clone());
                for j in c..k {
                    a[i][j] = simplifica(&sub(a[i][j].clone(), mul(vec![m.clone(), a[c][j].clone()])));
                }
                l[i][c] = m;
            }
        }
        l[c][c] = n(1);
    }
    let pm = (0..k * k).map(|i| n(i64::from(p[i / k] == i % k))).collect();
    Ok((E::Mat(k, k, pm), de_filas(l), de_filas(a)))
}
pub fn cholesky(e: &E) -> R<E> {
    let (k, a) = cuadrada(e)?;
    let mut l = vec![vec![n(0); k]; k];
    for i in 0..k {
        for j in 0..=i {
            if simplifica(&sub(a[i][j].clone(), a[j][i].clone())) != n(0) {
                return Err("Cholesky necesita una matriz simétrica".into());
            }
            let s = add((0..j).map(|t| mul(vec![l[i][t].clone(), l[j][t].clone()])).collect());
            let d = simplifica(&sub(a[i][j].clone(), s));
            l[i][j] = if i == j {
                if numerico::real_si(&d).is_some_and(|x| x <= 0.0) {
                    return Err("La matriz no es definida positiva".into());
                }
                sqrt(d)
            } else {
                simplifica(&div(d, l[j][j].clone()))
            };
        }
    }
    Ok(de_filas(l))
}
/// Gram–Schmidt: Q ortonormal y R triangular superior.
pub fn qr(e: &E) -> R<(E, E)> {
    let cols = filas(&traspuesta(e)?)?;
    let mut qs: Vec<Vec<E>> = vec![];
    let k = cols.len();
    let mut r = vec![vec![n(0); k]; k];
    let punto = |a: &[E], b: &[E]| add(a.iter().zip(b).map(|(x, y)| mul(vec![x.clone(), y.clone()])).collect());
    for (j, c) in cols.iter().enumerate() {
        let mut v = c.clone();
        for (i, q) in qs.iter().enumerate() {
            let p = simplifica(&punto(q, &v));
            for (x, y) in v.iter_mut().zip(q) {
                *x = simplifica(&sub(x.clone(), mul(vec![p.clone(), y.clone()])));
            }
            r[i][j] = p;
        }
        let m = sqrt(simplifica(&punto(&v, &v)));
        if m.es_cero() {
            return Err("Las columnas son linealmente dependientes".into());
        }
        r[j][j] = m.clone();
        qs.push(v.into_iter().map(|x| simplifica(&div(x, m.clone()))).collect());
    }
    Ok((traspuesta(&de_filas(qs))?, de_filas(r)))
}
pub fn singulares(e: &E) -> R<E> {
    let t = traspuesta(e)?;
    let (E::Mat(r, c, _), true) = (e, true) else { return Err("Se esperaba una matriz".into()) };
    let g = if r < c { producto(e, &t) } else { producto(&t, e) }.map(como_mat).ok_or("Producto")?;
    let mut v: Vec<E> = autovalores(&g)?.into_iter().map(sqrt).collect();
    v.sort_by(|a, b| numerico::real_si(b).unwrap_or(0.0).total_cmp(&numerico::real_si(a).unwrap_or(0.0)));
    Ok(columna(v))
}
