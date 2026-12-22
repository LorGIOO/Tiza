//! Ajustes, puntos notables, corrientes y demás cálculos de apoyo de los gráficos.
use super::*;

/// Función ajustada a unos puntos, con su fórmula y su R².
pub(super) struct Ajuste {
    pub f: Box<dyn Fn(f64) -> f64>,
    pub texto: String,
}
/// Coeficientes de menor a mayor grado del polinomio de mínimos cuadrados.
fn polinomio(p: &[Pt], g: usize) -> Option<Vec<f64>> {
    let (a, b) = extremos(p.iter().map(|q| q.0))?;
    let (m, s) = ((a + b) / 2.0, ((b - a) / 2.0).max(1e-300));
    let n = g + 1;
    if p.len() < n || b <= a {
        return None;
    }
    // Con la abscisa entre −1 y 1 el sistema está bien condicionado.
    let mut mt = vec![vec![0.0; n + 1]; n];
    for q in p {
        let u = (q.0 - m) / s;
        for i in 0..n {
            for j in 0..n {
                mt[i][j] += u.powi((i + j) as i32);
            }
            mt[i][n] += u.powi(i as i32) * q.1;
        }
    }
    for i in 0..n {
        let k = (i..n).max_by(|a, b| mt[*a][i].abs().total_cmp(&mt[*b][i].abs()))?;
        mt.swap(i, k);
        if mt[i][i].abs() < 1e-12 {
            return None;
        }
        for r in 0..n {
            if r != i {
                let f = mt[r][i] / mt[i][i];
                for c in i..=n {
                    let v = mt[i][c];
                    mt[r][c] -= f * v;
                }
            }
        }
    }
    let u: Vec<f64> = (0..n).map(|i| mt[i][n] / mt[i][i]).collect();
    // De u = (x − m)/s a potencias de x.
    let mut o = vec![0.0; n];
    let mut pot = vec![1.0];
    for (i, c) in u.iter().enumerate() {
        for (k, v) in pot.iter().enumerate() {
            o[k] += c * v;
        }
        if i + 1 < n {
            let mut q = vec![0.0; pot.len() + 1];
            for (k, v) in pot.iter().enumerate() {
                q[k] -= v * m / s;
                q[k + 1] += v / s;
            }
            pot = q;
        }
    }
    Some(o)
}
fn corto(x: f64) -> String {
    cifra(red(x))
}
fn suma(v: &[(f64, String)]) -> String {
    let mut o = String::new();
    for (c, s) in v.iter().filter(|c| c.0 != 0.0) {
        let signo = match (o.is_empty(), *c < 0.0) {
            (true, true) => "−",
            (true, false) => "",
            (false, true) => " − ",
            (false, false) => " + ",
        };
        let _ = write!(o, "{signo}{}{s}", corto(c.abs()));
    }
    if o.is_empty() { "0".into() } else { o }
}
/// 1 recta, 2 a 4 polinomio, 5 exponencial, 6 logarítmica, 7 potencial.
pub(super) fn ajusta(k: u8, p: &[Pt]) -> Option<Ajuste> {
    let (f, texto): (Box<dyn Fn(f64) -> f64>, String) = match k {
        1..=4 => {
            let c = polinomio(p, usize::from(k))?;
            let sup = ["", "x", "x²", "x³", "x⁴"];
            let t = suma(&c.iter().enumerate().rev().map(|(i, c)| (*c, sup[i].to_string())).collect::<Vec<_>>());
            (Box::new(move |x| c.iter().rev().fold(0.0, |a, c| a * x + c)), t)
        }
        5 => {
            let q: Vec<Pt> = p.iter().filter(|q| q.1 > 0.0).map(|q| (q.0, q.1.ln())).collect();
            let c = polinomio(&q, 1)?;
            let (a, b) = (c[0].exp(), c[1]);
            (Box::new(move |x| a * (b * x).exp()), format!("{}·e^({}x)", corto(a), corto(b)))
        }
        6 => {
            let q: Vec<Pt> = p.iter().filter(|q| q.0 > 0.0).map(|q| (q.0.ln(), q.1)).collect();
            let c = polinomio(&q, 1)?;
            (Box::new({ let c = c.clone(); move |x: f64| if x > 0.0 { c[0] + c[1] * x.ln() } else { f64::NAN } }), suma(&[(c[1], "·ln x".into()), (c[0], String::new())]))
        }
        7 => {
            let q: Vec<Pt> = p.iter().filter(|q| q.0 > 0.0 && q.1 > 0.0).map(|q| (q.0.ln(), q.1.ln())).collect();
            let c = polinomio(&q, 1)?;
            let (a, b) = (c[0].exp(), c[1]);
            (Box::new(move |x: f64| if x > 0.0 { a * x.powf(b) } else { f64::NAN }), format!("{}·x^({})", corto(a), corto(b)))
        }
        _ => return None,
    };
    let v: Vec<Pt> = p.iter().map(|q| (q.1, f(q.0))).filter(|q| q.1.is_finite()).collect();
    let m = v.iter().map(|q| q.0).sum::<f64>() / v.len().max(1) as f64;
    let (e, t) = v.iter().fold((0.0, 0.0), |s, q| (s.0 + (q.0 - q.1).powi(2), s.1 + (q.0 - m).powi(2)));
    let r2 = if t > 0.0 { 1.0 - e / t } else { 1.0 };
    Some(Ajuste { f, texto: format!("y = {texto}     R² = {}", corto(r2)) })
}

fn biseca(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let s = f(a) < 0.0;
    for _ in 0..60 {
        let m = (a + b) / 2.0;
        if (f(m) < 0.0) == s { a = m } else { b = m }
    }
    let r = (a + b) / 2.0;
    // Un cero de verdad se lee «0», no 1e-17.
    if r.abs() < 1e-9 { 0.0 } else { r }
}
/// Ceros de `f` entre los puntos de una curva ya muestreada.
fn ceros(f: &dyn Fn(f64) -> f64, q: &[f64]) -> Vec<f64> {
    let v: Vec<Pt> = q.iter().map(|x| (*x, f(*x))).collect();
    let mut o: Vec<f64> = vec![];
    for w in v.windows(2) {
        let ((a, y), (b, z)) = (w[0], w[1]);
        if !(y.is_finite() && z.is_finite()) || b <= a {
            continue;
        }
        let r = if y == 0.0 {
            Some(a)
        } else if (y < 0.0) != (z < 0.0) && z != 0.0 {
            let r = biseca(f, a, b);
            // En un polo cambia el signo, pero la función no se acerca a cero.
            (f(r).abs() <= y.abs().min(z.abs()).max(1e-9)).then_some(r)
        } else {
            None
        };
        if let Some(r) = r
            && o.last().is_none_or(|u| (u - r).abs() > (b - a).abs() * 1e-3 + 1e-12)
        {
            o.push(r);
        }
    }
    o.truncate(16);
    o
}
/// Ceros, máximos y mínimos de una curva, y cortes con `otras`.
pub(super) fn notables(f: &dyn Fn(f64) -> f64, otras: &[&dyn Fn(f64) -> f64], x: [f64; 2]) -> Vec<Pt> {
    let n = 800;
    let q: Vec<f64> = (0..=n).map(|i| x[0] + (x[1] - x[0]) * f64::from(i) / f64::from(n)).collect();
    let h = (x[1] - x[0]) * 1e-5;
    let limpia = |y: f64| if y.abs() < 1e-9 { 0.0 } else { y };
    let mut o: Vec<Pt> = ceros(f, &q).into_iter().map(|r| (r, 0.0)).collect();
    o.extend(ceros(&|x| f(x + h) - f(x - h), &q).into_iter().filter(|r| *r > x[0] + 2.0 * h && *r < x[1] - 2.0 * h).map(|r| (r, limpia(f(r)))).filter(|p| p.1.is_finite()));
    for g in otras {
        o.extend(ceros(&|x| f(x) - g(x), &q).into_iter().map(|r| (r, limpia(f(r)))));
    }
    let tol = (x[1] - x[0]) * 1e-3;
    let mut v: Vec<Pt> = vec![];
    for p in o {
        if v.iter().all(|q| (q.0 - p.0).abs() > tol) && v.len() < 24 {
            v.push(p);
        }
    }
    v
}
/// Rótulos en múltiplos de π.
pub(super) fn marcas_pi(a: f64, b: f64, n: f64) -> Vec<f64> {
    use std::f64::consts::PI;
    let bruto = (b - a) / n / PI;
    let paso = [1.0 / 12.0, 1.0 / 6.0, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0].into_iter().find(|p| *p >= bruto * 0.8);
    let Some(paso) = paso else { return marcas(a, b, n) };
    let k0 = (a / PI / paso - 1e-9).ceil();
    (0..60).map(|i| (k0 + f64::from(i)) * paso * PI).take_while(|x| *x <= b + 1e-9).collect()
}
pub(super) fn cifra_pi(x: f64) -> String {
    let k = x / std::f64::consts::PI;
    for d in [1.0, 2.0, 3.0, 4.0, 6.0, 12.0] {
        let n = k * d;
        if (n - n.round()).abs() < 1e-6 {
            let n = n.round() as i64;
            let s = match n.abs() {
                0 => return "0".into(),
                1 => "π".to_string(),
                m => format!("{m}π"),
            };
            let s = if d > 1.0 { format!("{s}/{d}") } else { s };
            return if n < 0 { format!("−{s}") } else { s };
        }
    }
    cifra(x)
}
/// Densidad estimada con núcleos gaussianos.
pub(super) fn densidad(v: &[f64], n: usize) -> Vec<Pt> {
    let Some((a, b)) = extremos(v.iter().copied()) else { return vec![] };
    let k = v.len() as f64;
    let m = v.iter().sum::<f64>() / k;
    let s = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / k).sqrt();
    let h = if s > 0.0 { 1.06 * s * k.powf(-0.2) } else { 0.5 };
    let c = 1.0 / (k * h * (std::f64::consts::TAU).sqrt());
    (0..=n).map(|i| a - 2.5 * h + (b - a + 5.0 * h) * i as f64 / n as f64).map(|x| (x, v.iter().map(|q| (-0.5 * ((x - q) / h).powi(2)).exp()).sum::<f64>() * c)).collect()
}
/// Líneas de corriente repartidas por el recuadro.
pub(super) fn corrientes(f: &dyn Fn(f64, f64) -> Pt, x: [f64; 2], y: [f64; 2]) -> Vec<Vec<Pt>> {
    let n = 26usize;
    let (w, h) = (x[1] - x[0], y[1] - y[0]);
    let celda = |p: Pt| {
        let (i, j) = ((p.0 - x[0]) / w * n as f64, (p.1 - y[0]) / h * n as f64);
        (i >= 0.0 && j >= 0.0 && i < n as f64 && j < n as f64).then(|| j as usize * n + i as usize)
    };
    // Dirección con velocidad uniforme en el dibujo.
    let d = |p: Pt, s: f64| {
        let v = f(p.0, p.1);
        let l = (v.0 / w).hypot(v.1 / h);
        (l.is_finite() && l > 1e-12).then(|| (v.0 / l * s, v.1 / l * s))
    };
    let mut lleno = vec![false; n * n];
    let mut o = vec![];
    for k in 0..n * n {
        // Se empieza por todo el recuadro a saltos, no por filas.
        let k = k * 131 % (n * n);
        if lleno[k] {
            continue;
        }
        let ini = (x[0] + ((k % n) as f64 + 0.5) / n as f64 * w, y[0] + ((k / n) as f64 + 0.5) / n as f64 * h);
        let mut linea = vec![ini];
        let mut mias = vec![k];
        for s in [-0.006, 0.006] {
            let mut p = ini;
            for _ in 0..400 {
                let Some(a) = d(p, s) else { break };
                let Some(b) = d((p.0 + a.0 / 2.0, p.1 + a.1 / 2.0), s) else { break };
                p = (p.0 + b.0, p.1 + b.1);
                let Some(c) = celda(p) else { break };
                if lleno[c] {
                    break;
                }
                if mias.last() != Some(&c) {
                    if mias.len() > 12 && mias.contains(&c) {
                        break;
                    }
                    mias.push(c);
                }
                if s < 0.0 { linea.insert(0, p) } else { linea.push(p) }
            }
        }
        mias.into_iter().for_each(|c| lleno[c] = true);
        if linea.len() > 14 {
            o.push(linea);
        }
    }
    o
}
/// Parte una desigualdad: (izquierda − derecha, `true` si se cumple cuando es negativa).
pub(super) fn desigualdad(s: &str) -> Option<(String, bool)> {
    for (t, menor) in [("\\leq", true), ("\\le", true), ("\\geq", false), ("\\ge", false), ("<=", true), (">=", false), ("≤", true), ("≥", false), ("<", true), (">", false)] {
        if let Some((a, b)) = s.split_once(t)
            && !(t == "\\le" && b.starts_with("ft"))
        {
            return Some((format!("({a})-({b})"), menor));
        }
    }
    None
}
impl Fig {
    /// Variables sueltas de las expresiones: se les puede dar valor con un deslizador.
    pub fn sueltas(&self, h: &Hoja) -> Vec<String> {
        let mut o: Vec<String> = vec![];
        for c in self.capas.iter().filter(|c| !c.tipo.datos()) {
            let propias: &[&str] = match c.tipo {
                Tipo::Funcion | Tipo::Integral | Tipo::Tangente => &["x"],
                Tipo::Parametrica | Tipo::Curva3 => &["t"],
                Tipo::Polar => &["θ", "t"],
                Tipo::Superficie3 => &["u", "v"],
                _ => &["x", "y"],
            };
            for s in [&c.a, &c.b, &c.c] {
                for v in h.libres(s) {
                    if !propias.contains(&v.as_str()) && !o.contains(&v) && v.chars().count() < 12 {
                        o.push(v);
                    }
                }
            }
        }
        o.truncate(12);
        o
    }
    /// Gráfico circular.
    pub(super) fn tarta(&self, o: &mut PlotRendered, t: &Tema, v: &[(&Capa, C, Hecha)]) {
        let (w, h) = o.size;
        let z = t.letra;
        let Some((c, d)) = v.iter().find_map(|(c, _, d)| if let Hecha::Tarta(d) = d { Some((c, d)) } else { None }) else { return };
        let total: f64 = d.iter().map(|x| x.1).sum();
        let sup = if self.titulo.is_empty() { 4.0 } else { 7.0 + z * 1.4 };
        let r = ((h - sup - 4.0) / 2.0).min(w * 0.27) * 0.94;
        let (cx, cy) = (r + w * 0.05, (h + sup) / 2.0);
        let mut a = -std::f64::consts::FRAC_PI_2;
        let hueco = r * c.relleno.clamp(0.0, 0.85);
        for (i, (s, x)) in d.iter().enumerate() {
            let da = x / total * std::f64::consts::TAU;
            let col = PALETA[i % PALETA.len()];
            let n = ((da * 30.0).ceil() as usize).max(2);
            let en = |k: usize, r: f64| {
                let g = a + da * k as f64 / n as f64;
                (cx + r * g.cos(), cy + r * g.sin())
            };
            // Por trozos convexos, que es lo que sabe pintar la pantalla.
            for k in 0..n {
                let pts = if hueco > 0.1 { vec![en(k, hueco), en(k, r), en(k + 1, r), en(k + 1, hueco)] } else { vec![(cx, cy), en(k, r), en(k + 1, r)] };
                o.prims.push(P::Path { pts, closed: true, stroke: None, fill: Some(col), dash: vec![] });
            }
            let raya = |k: usize| P::Path { pts: vec![if hueco > 0.1 { en(k, hueco) } else { (cx, cy) }, en(k, r)], closed: false, stroke: Some((t.papel, 0.35)), fill: None, dash: vec![] };
            o.prims.push(raya(0));
            o.prims.push(raya(n));
            let g = a + da / 2.0;
            let k = if hueco > 0.1 { (r + hueco) / 2.0 } else { r * 0.66 };
            if x / total > 0.04 {
                let luz = f64::from(col[0]) * 0.3 + f64::from(col[1]) * 0.59 + f64::from(col[2]) * 0.11;
                o.prims.push(P::Text { at: (cx + k * g.cos(), cy + k * g.sin()), text: format!("{} %", cifra((x / total * 1000.0).round() / 10.0)), height: z, bold: false, anchor: A::Center, color: if luz > 140.0 { [25, 25, 25] } else { [255; 3] } });
            }
            let y = cy + (i as f64 - (d.len() as f64 - 1.0) / 2.0) * z * 1.7;
            let x0 = cx + r + w * 0.06;
            o.prims.push(P::Rect { rect: [x0, y - z * 0.4, z * 0.8, z * 0.8], fill: Some(col), stroke: None });
            o.prims.push(P::Text { at: (x0 + z * 1.4, y), text: if s.is_empty() { cifra(*x) } else { format!("{s}   {}", cifra(*x)) }, height: z, bold: false, anchor: A::Left, color: t.texto });
            o.prims.push(P::Path { pts: (0..=n).map(|k| en(k, r)).collect(), closed: false, stroke: Some((col, 0.25)), fill: None, dash: vec![] });
            a += da;
        }
        o.viewport = [cx - r, cy - r, 2.0 * r, 2.0 * r];
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn ajustes_exactos() {
        let p: Vec<Pt> = (1..9).map(|i| f64::from(i)).map(|x| (x, 2.0 * x * x - 3.0 * x + 1.0)).collect();
        let a = ajusta(2, &p).unwrap();
        assert!((( a.f)(20.0) - 741.0).abs() < 1e-6);
        assert_eq!(a.texto, "y = 2x² − 3x + 1     R² = 1");
        let e: Vec<Pt> = p.iter().map(|q| (q.0, 3.0 * (0.5 * q.0).exp())).collect();
        assert_eq!(ajusta(5, &e).unwrap().texto, "y = 3·e^(0.5x)     R² = 1");
        assert!(ajusta(3, &p[..2]).is_none() && ajusta(1, &[]).is_none());
    }
    #[test]
    fn puntos_notables() {
        let g = |x: f64| x;
        let v = notables(&|x| x * x - 2.0, &[&g], [-3.0, 3.0]);
        for (x, y) in [(2f64.sqrt(), 0.0), (0.0, -2.0), (2.0, 2.0), (-1.0, -1.0)] {
            assert!(v.iter().any(|p| (p.0 - x).abs() < 1e-6 && (p.1 - y).abs() < 1e-6), "{x} {v:?}");
        }
        // Un polo no es un cero.
        assert!(notables(&|x| 1.0 / x, &[], [-3.0, 3.01]).is_empty());
        assert_eq!([cifra_pi(-std::f64::consts::FRAC_PI_2), cifra_pi(std::f64::consts::PI * 1.5)], ["−π/2", "3π/2"]);
    }
}
