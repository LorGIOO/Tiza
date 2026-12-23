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
    let pocos: Vec<f64>;
    let v = if v.len() > 8000 {
        pocos = v.iter().step_by(v.len() / 4000).copied().collect();
        &pocos
    } else {
        v
    };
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
                Tipo::Sucesion => &["n", "k", "i", "x"],
                Tipo::Implicita3 | Tipo::Campo3 => &["x", "y", "z"],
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

// ---------------------------------------------------------------- datos de una capa
/// Columna de una referencia, una lista escrita a mano o una cuenta con columnas: «[Precio]*1,21».
pub(super) fn columna(s: &str, h: &Hoja, d: Datos<'_>) -> Result<Serie, String> {
    let s = s.trim();
    if let Some(m) = s.strip_prefix('\u{2}') {
        return Err(m.into());
    }
    if let Some(v) = d(s) {
        return Ok(v);
    }
    if s.contains('[') && s.contains(']') {
        let (mut e, mut nombres, mut cols, mut resto) = (String::new(), vec![], vec![], s);
        while let Some((a, b)) = resto.split_once('[') {
            let Some((n, r)) = b.split_once(']') else { break };
            let n = n.trim();
            let k = match nombres.iter().position(|x| x == n) {
                Some(k) => k,
                None => match d(n) {
                    Some(c) if cols.len() < VAR.len() => {
                        nombres.push(n.to_string());
                        cols.push(c.v);
                        cols.len() - 1
                    }
                    Some(_) => return Err("Demasiadas columnas en una cuenta".into()),
                    None => return h.datos(s).map_err(|_| format!("No está la columna «{n}»")).map(Serie::from),
                },
            };
            e.push_str(a);
            e.push('(');
            e.push_str(VAR[k]);
            e.push(')');
            resto = r;
        }
        e.push_str(resto);
        let f = h.campo(&e, &VAR[..cols.len()])?;
        let n = cols.iter().map(Vec::len).max().unwrap_or(0);
        return Ok((0..n).map(|i| f(&cols.iter().map(|c| c.get(i).copied().unwrap_or(f64::NAN)).collect::<Vec<_>>())).collect::<Vec<_>>().into());
    }
    h.datos(s).map(Serie::from)
}
const VAR: [&str; 6] = ["x", "y", "z", "u", "v", "w"];

/// Lo que se lee en el eje de abscisas.
#[derive(Clone, Debug, Default)]
pub(super) struct Eje {
    pub nombres: Vec<String>,
    pub fecha: bool,
    /// Las abscisas van en vertical, como en las barras tumbadas.
    pub tumbado: bool,
}
/// Filas que cumplen «Zona = Norte y Ventas > 100». Las columnas son de la misma tabla que `junto`.
fn cumple(s: &str, junto: &str, n: usize, h: &Hoja, d: Datos<'_>) -> Result<Vec<bool>, String> {
    let mut o = vec![true; n];
    let s = s.replace(" and ", " y ").replace('&', " y ");
    for c in s.split(" y ").map(str::trim).filter(|c| !c.is_empty()) {
        let Some((i, op)) = ["<=", ">=", "!=", "<>", "≤", "≥", "≠", "=", "<", ">", "~"].iter().filter_map(|o| c.find(o).map(|i| (i, *o))).min_by_key(|x| (x.0, usize::MAX - x.1.len())) else { return Err(format!("Condición sin comparar: «{c}»")) };
        let (a, b) = (c[..i].trim().trim_matches(['[', ']']), c[i + op.len()..].trim().trim_matches(['"', '«', '»', '\'']));
        let aqui = junto.split_once('!').map(|x| format!("{}!{a}", x.0));
        let col = aqui.and_then(|s| d(&s)).or_else(|| d(a)).map_or_else(|| columna(a, h, d), Ok).map_err(|_| format!("No está la columna «{a}»"))?;
        let num = b.replace(',', ".").parse::<f64>().ok();
        let dia = {
            let p: Vec<i64> = b.split(['-', '/']).filter_map(|x| x.trim().parse().ok()).collect();
            match p[..] {
                [y, m, d] if y > 31 => Some(datos::dias(y, m, d)),
                [d, m, y] if y > 31 => Some(datos::dias(y, m, d)),
                [y, m] if y > 31 => Some(datos::dias(y, m, 1)),
                [y] if y > 31 => Some(datos::dias(y, 1, 1)),
                _ => None,
            }
        };
        for (i, ok) in o.iter_mut().enumerate() {
            let x = col.v.get(i).copied().unwrap_or(f64::NAN);
            let r = if let Some(t) = &col.textos {
                let s = t.get((x as usize).wrapping_sub(1)).map(|s| s.to_lowercase()).unwrap_or_default();
                let b = b.to_lowercase();
                match op {
                    "~" => s.contains(&b),
                    "!=" | "<>" | "≠" => s != b,
                    "=" => s == b,
                    "<" | "<=" | "≤" => s <= b,
                    _ => s >= b,
                }
            } else {
                let Some(b) = (if col.fecha { dia } else { num }) else { return Err(format!("«{b}» no se puede comparar con la columna «{a}»")) };
                match op {
                    "=" | "~" => (x - b).abs() <= 1e-9 * b.abs().max(1.0),
                    "!=" | "<>" | "≠" => (x - b).abs() > 1e-9 * b.abs().max(1.0),
                    "<" => x < b,
                    ">" => x > b,
                    "<=" | "≤" => x <= b,
                    _ => x >= b,
                }
            };
            *ok &= r;
        }
    }
    Ok(o)
}
/// Una fecha llevada al principio de su día, semana, mes o año.
fn redondea(x: f64, cada: u8) -> f64 {
    let (a, m, _) = datos::calendario(x);
    match cada {
        1 => x.floor(),
        // El 1 de enero de 1970 fue jueves; las semanas empiezan en lunes.
        2 => ((x.floor() + 3.0) / 7.0).floor() * 7.0 - 3.0,
        3 => datos::dias(a, m, 1),
        4 => datos::dias(a, 1, 1),
        _ => x,
    }
}
fn resume(mut v: Vec<f64>, k: u8) -> f64 {
    v.retain(|x| x.is_finite());
    let n = v.len() as f64;
    match k {
        3 => n,
        _ if v.is_empty() => f64::NAN,
        2 => v.iter().sum::<f64>() / n,
        4 => v.iter().copied().fold(f64::INFINITY, f64::min),
        5 => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        6 => {
            v.sort_by(f64::total_cmp);
            let m = v.len() / 2;
            if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 }
        }
        _ => v.iter().sum(),
    }
}
/// Media móvil centrada.
fn suaviza(v: &[f64], k: usize) -> Vec<f64> {
    let (mut s, mut n) = (vec![0.0], vec![0usize]);
    for x in v {
        let f = x.is_finite();
        s.push(s.last().copied().unwrap_or(0.0) + if f { *x } else { 0.0 });
        n.push(n.last().copied().unwrap_or(0) + usize::from(f));
    }
    (0..v.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub((k - 1) / 2), (i + k / 2 + 1).min(v.len()));
            let c = n[b] - n[a];
            if c == 0 || !v[i].is_finite() { f64::NAN } else { (s[b] - s[a]) / c as f64 }
        })
        .collect()
}
/// Convierte las capas con filtro, grupos o resumen en capas corrientes. Sus columnas quedan en la
/// lista que se devuelve y se citan como «\u{1}n».
pub(super) fn despliega(f: &Fig, h: &Hoja, d: Datos<'_>) -> (Vec<Serie>, Vec<(usize, Capa)>, Eje) {
    let mut guarda: Vec<Serie> = vec![];
    let mut o: Vec<(usize, Capa)> = vec![];
    let mut eje: Option<Eje> = None;
    let mut extra = 0;
    for (i, c) in f.capas.iter().enumerate().filter(|c| c.1.visible).take(32) {
        let color = i + extra;
        let lleno = !(if c.tipo.una() { &c.a } else { &c.b }).trim().is_empty();
        if !c.tipo.datos() || !lleno {
            o.push((color, c.clone()));
            continue;
        }
        let x = if c.tipo.una() || c.a.trim().is_empty() || matches!(c.tipo, Tipo::Tarta | Tipo::Radar) { None } else { columna(&c.a, h, d).ok() };
        if let Some(x) = &x
            && eje.is_none()
            && !c.tipo.tres()
        {
            eje = Some(Eje { nombres: x.textos.as_ref().map(|t| t.iter().take(2000).cloned().collect()).unwrap_or_default(), fecha: x.fecha, tumbado: c.tipo == Tipo::BarrasH });
        }
        if c.tipo == Tipo::BarrasH && let Some(e) = &mut eje {
            e.tumbado = true;
        }
        if matches!(c.tipo, Tipo::Cajas | Tipo::Violin) && eje.is_none() && c.grupo.trim().is_empty() {
            let v: Vec<String> = listas(&c.a).iter().map(|s| s.split_once('!').filter(|_| !s.contains('{')).map(|x| x.1.trim().to_string()).unwrap_or_default()).collect();
            if v.iter().all(|s| !s.is_empty()) {
                eje = Some(Eje { nombres: v, ..Eje::default() });
            }
        }
        if c.filtro.trim().is_empty() && c.grupo.trim().is_empty() && c.resumen == 0 && !c.ordena && c.suaviza < 2 && c.cada == 0 {
            o.push((color, c.clone()));
            continue;
        }
        match transforma(c, x, h, d) {
            Err(m) => o.push((color, Capa { a: format!("\u{2}{m}"), ..c.clone() })),
            Ok(v) => {
                let cajas = matches!(c.tipo, Tipo::Cajas | Tipo::Violin);
                let mut juntas: Vec<String> = vec![];
                let n = v.len();
                for (k, (nom, cols)) in v.into_iter().enumerate() {
                    let mut q = Capa { filtro: String::new(), grupo: String::new(), ..c.clone() };
                    for (s, v) in [&mut q.a, &mut q.b, &mut q.c, &mut q.d, &mut q.e, &mut q.error].into_iter().zip(cols) {
                        if let Some(v) = v {
                            guarda.push(v);
                            *s = format!("\u{1}{}", guarda.len() - 1);
                        }
                    }
                    if let Some(s) = nom {
                        if cajas {
                            juntas.push(q.a.clone());
                            eje.get_or_insert_with(Eje::default).nombres.push(s);
                            continue;
                        }
                        q.nombre = if c.nombre.trim().is_empty() || n == 1 { s } else { format!("{} · {s}", c.nombre) };
                        if n > 1 {
                            q.color = None;
                        }
                    }
                    o.push((color + k, q));
                }
                if cajas && !juntas.is_empty() {
                    o.push((color, Capa { a: juntas.join(";"), ..c.clone() }));
                } else {
                    extra += n.saturating_sub(1);
                }
            }
        }
    }
    (guarda, o, eje.unwrap_or_default())
}
type Cols = [Option<Serie>; 6];
fn transforma(c: &Capa, x: Option<Serie>, h: &Hoja, d: Datos<'_>) -> Result<Vec<(Option<String>, Cols)>, String> {
    let una = c.tipo.una();
    let lee = |s: &str| if s.trim().is_empty() { Ok(None) } else { columna(s, h, d).map(Some) };
    let mut cols: Cols = [if una { Some(columna(&c.a, h, d)?) } else { x.or(lee(&c.a)?) }, if una { None } else { lee(&c.b)? }, lee(&c.c)?, lee(&c.d)?, lee(&c.e)?, lee(&c.error)?.filter(|e| e.v.len() > 1)];
    let n = cols.iter().flatten().map(|s| s.v.len()).max().unwrap_or(0);
    if !una && cols[0].is_none() {
        cols[0] = Some((1..=n).map(|i| i as f64).collect::<Vec<_>>().into());
    }
    let ok = cumple(&c.filtro, if una { &c.a } else { &c.b }, n, h, d)?;
    let mut grupos: Vec<(Option<String>, Vec<usize>)> = vec![];
    if c.grupo.trim().is_empty() {
        grupos.push((None, (0..n).filter(|i| ok[*i]).collect()));
    } else {
        let g = columna(&c.grupo, h, d)?;
        let mut m: std::collections::BTreeMap<u64, Vec<usize>> = Default::default();
        // El orden de los bits de un número positivo es el suyo; los textos ya están numerados.
        for i in (0..n).filter(|i| ok[*i]) {
            if let Some(k) = g.v.get(i).filter(|k| k.is_finite()) {
                m.entry(k.to_bits() ^ if *k < 0.0 { u64::MAX } else { 1 << 63 }).or_default().push(i);
            }
        }
        if m.len() > 24 {
            return Err(format!("La columna de grupos tiene {} valores distintos; caben 24", m.len()));
        }
        grupos.extend(m.into_values().map(|v| (Some(g.escrito(g.v[v[0]])), v)));
    }
    if grupos.iter().all(|g| g.1.is_empty()) {
        return Err("Ninguna fila cumple el filtro".into());
    }
    Ok(grupos
        .into_iter()
        .map(|(nom, mut ix)| {
            let en = |s: &Serie, i: usize| s.v.get(i).copied().unwrap_or(f64::NAN);
            if (c.ordena || c.resumen > 0 || c.cada > 0) && !una && let Some(x) = &cols[0] {
                ix.sort_by(|a, b| en(x, *a).total_cmp(&en(x, *b)));
            }
            let mut o: Cols = Default::default();
            if (c.resumen > 0 || c.cada > 0) && !una && let Some(x) = &cols[0] {
                let cada = if x.fecha { c.cada } else { 0 };
                let mut tramos: Vec<(f64, Vec<usize>)> = vec![];
                for i in ix {
                    let k = redondea(en(x, i), cada);
                    if !k.is_finite() {
                        continue;
                    }
                    match tramos.last_mut() {
                        Some(t) if t.0 == k => t.1.push(i),
                        _ => tramos.push((k, vec![i])),
                    }
                }
                o[0] = Some(Serie { v: tramos.iter().map(|t| t.0).collect(), fecha: x.fecha, textos: x.textos.clone() });
                for k in 1..6 {
                    o[k] = cols[k].as_ref().map(|s| tramos.iter().map(|t| resume(t.1.iter().map(|i| en(s, *i)).collect(), c.resumen.max(1))).collect::<Vec<_>>().into());
                }
            } else {
                for k in 0..6 {
                    o[k] = cols[k].as_ref().map(|s| Serie { v: ix.iter().map(|i| en(s, *i)).collect(), fecha: s.fecha, textos: s.textos.clone() });
                }
            }
            if c.suaviza > 1 && let Some(y) = &mut o[usize::from(!una)] {
                y.v = suaviza(&y.v, c.suaviza.min(100_000) as usize);
            }
            (nom, o)
        })
        .collect())
}
/// Nombre de cada valor de una tarta o un radar: una lista «Norte; Sur» o una columna.
pub(super) fn nombres(s: &str, n: usize, d: Datos<'_>) -> Vec<String> {
    let mut v: Vec<String> = match d(s) {
        Some(c) => c.v.iter().map(|x| c.escrito(*x)).collect(),
        None => s.split(';').map(|s| llano(s.trim())).collect(),
    };
    v.resize(n, String::new());
    v
}
/// Nombre de una capa en la leyenda.
pub(super) fn corto_de(c: &Capa) -> String {
    let s = if !c.nombre.is_empty() { &c.nombre } else if c.tipo.datos() && !c.b.is_empty() { &c.b } else { &c.a };
    if c.nombre.is_empty() && c.tipo.datos() && let Some((_, k)) = s.split_once('!') && !s.contains(':') {
        return llano(k);
    }
    if s.starts_with('\u{1}') { String::new() } else { llano(s) }
}
pub(super) fn recorta_texto(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n - 1).chain(['…']).collect() }
}
/// Posiciones 1, 2, 3… que caben en un eje con sitio para `n` rótulos.
pub(super) fn saltea(total: usize, r: [f64; 2], n: f64) -> Vec<f64> {
    let (a, b) = ((r[0].ceil().max(1.0)) as usize, (r[1].floor().min(total as f64).max(0.0)) as usize);
    if b < a {
        return vec![];
    }
    let paso = (((b - a + 1) as f64 / n.max(1.0)).ceil() as usize).max(1);
    (a..=b).step_by(paso).map(|i| i as f64).collect()
}
/// Quita de una curva con muchos puntos lo que no se vería.
pub(super) fn aligera(q: impl Iterator<Item = Pt>) -> Vec<Pt> {
    let mut o: Vec<Pt> = vec![];
    let mut act: Option<(i64, [Pt; 4])> = None;
    let mut suelta = |a: Option<(i64, [Pt; 4])>| {
        if let Some((_, [p, mi, ma, u])) = a {
            o.push(p);
            if mi.1 < p.1 {
                o.push(mi);
            }
            if ma.1 > p.1 {
                o.push(ma);
            }
            o.push(u);
        }
    };
    for p in q {
        if !(p.0.is_finite() && p.1.is_finite()) {
            suelta(act.take());
            suelta(Some((0, [(f64::NAN, f64::NAN); 4])));
            continue;
        }
        let k = (p.0 * 8.0) as i64;
        match &mut act {
            Some((j, a)) if *j == k => {
                if p.1 < a[1].1 {
                    a[1] = p;
                }
                if p.1 > a[2].1 {
                    a[2] = p;
                }
                a[3] = p;
            }
            _ => suelta(act.replace((k, [p; 4]))),
        }
    }
    suelta(act);
    o
}

// ---------------------------------------------------------------- fechas en un eje
/// Marcas redondas de un eje de fechas, y su separación en días.
pub(super) fn marcas_fecha(r: [f64; 2], n: f64) -> (Vec<f64>, f64) {
    const S: f64 = 1.0 / 86_400.0;
    let bruto = (r[1] - r[0]) / n;
    let cortos = [1.0, 5.0, 15.0, 30.0, 60.0, 300.0, 900.0, 1800.0, 3600.0, 10_800.0, 21_600.0, 43_200.0, 86_400.0, 172_800.0, 604_800.0, 1_209_600.0];
    if let Some(p) = cortos.iter().map(|s| s * S).find(|p| *p >= bruto) {
        // Las semanas, en lunes.
        let d = if p >= 7.0 { 4.0 } else { 0.0 };
        let i0 = ((r[0] - d) / p - 1e-9).ceil();
        return ((0..80).map(|i| (i0 + f64::from(i)) * p + d).take_while(|x| *x <= r[1]).collect(), p);
    }
    let (a0, m0, _) = datos::calendario(r[0]);
    if let Some(p) = [1i64, 2, 3, 6].into_iter().find(|p| *p as f64 * 30.4 >= bruto) {
        let k0 = (a0 * 12 + m0 - 1).div_euclid(p);
        return ((0..80).map(|i| (k0 + i) * p).map(|k| datos::dias(k.div_euclid(12), k.rem_euclid(12) + 1, 1)).filter(|x| *x >= r[0]).take_while(|x| *x <= r[1]).collect(), p as f64 * 30.4);
    }
    let p = marcas(0.0, bruto / 365.25 * 10.0, 10.0).get(1).copied().unwrap_or(1.0).max(1.0) as i64;
    let k0 = a0.div_euclid(p);
    ((0..80).map(|i| datos::dias((k0 + i) * p, 1, 1)).filter(|x| *x >= r[0]).take_while(|x| *x <= r[1]).collect(), p as f64 * 365.25)
}
pub(super) fn cifra_fecha(x: f64, paso: f64) -> String {
    let (a, m, d) = datos::calendario(x + 1e-7);
    if paso >= 365.0 {
        return a.to_string();
    }
    if paso >= 28.0 {
        return format!("{m:02}/{a}");
    }
    let s = ((x + 1e-7).fract() * 86_400.0).rem_euclid(86_400.0) as i64;
    if paso >= 0.99 || s == 0 {
        return format!("{d:02}/{m:02}/{:02}", a.rem_euclid(100));
    }
    if paso * 86_400.0 >= 59.0 { format!("{:02}:{:02}", s / 3600, s / 60 % 60) } else { format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
}

// ---------------------------------------------------------------- tipos nuevos
/// Solución de y′ = f(x, y) que pasa por `p`, hacia los dos lados.
pub(super) fn integra(f: &dyn Fn(f64, f64) -> f64, p: Pt, x: [f64; 2], alto: f64) -> Vec<Pt> {
    let lado = |fin: f64| {
        let n = 1500;
        let k = (fin - p.0) / f64::from(n);
        let (mut a, mut y, mut o) = (p.0, p.1, vec![]);
        for _ in 0..n {
            // Cada tramo, en cuatro pasos de Runge y Kutta.
            for _ in 0..4 {
                let h = k / 4.0;
                let k1 = f(a, y);
                let k2 = f(a + h / 2.0, y + h / 2.0 * k1);
                let k3 = f(a + h / 2.0, y + h / 2.0 * k2);
                let k4 = f(a + h, y + h * k3);
                y += h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
                a += h;
            }
            if !y.is_finite() || (y - p.1).abs() > alto * 50.0 {
                break;
            }
            o.push((a, y));
        }
        o
    };
    let mut o = lado(x[0]);
    o.reverse();
    o.push(p);
    o.extend(lado(x[1]));
    o
}
/// Casillas de un mapa de calor a partir de ternas: con sus propias divisiones si forman una
/// cuadrícula, y si no, repartidas y promediadas.
pub(super) fn casillas(p: &[[f64; 3]]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let ejes = [0, 1].map(|k| {
        let mut v: Vec<f64> = p.iter().map(|q| q[k]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        if v.len() <= 300 && v.len() * 2 <= p.len() || v.len() <= 24 {
            // Los bordes van a medio camino entre valores.
            let n = v.len();
            let paso = |i: usize| if n > 1 { v[(i + 1).min(n - 1)] - v[(i + 1).min(n - 1) - 1] } else { 1.0 };
            let mut b = vec![v[0] - paso(0) / 2.0];
            b.extend(v.windows(2).map(|w| (w[0] + w[1]) / 2.0));
            b.push(v[n - 1] + paso(n - 1) / 2.0);
            b
        } else {
            let n = ((p.len() as f64).sqrt() as usize).clamp(6, 60);
            let (a, b) = (v[0], v[v.len() - 1]);
            (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect()
        }
    });
    let n = ejes[0].len() - 1;
    let m = ejes[1].len() - 1;
    let mut s = vec![(0.0, 0.0); n * m];
    for q in p {
        let en = |k: usize, tope: usize| ejes[k].partition_point(|b| *b <= q[k]).saturating_sub(1).min(tope - 1);
        let c = &mut s[en(1, m) * n + en(0, n)];
        *c = (c.0 + q[2], c.1 + 1.0);
    }
    let [a, b] = ejes;
    (a, b, s.into_iter().map(|(s, k)| if k > 0.0 { s / k } else { f64::NAN }).collect())
}
/// Superficie por unos puntos sueltos, en una malla de `n` × `n`.
pub(super) fn interpola(p: &[[f64; 3]], n: usize) -> Vec<[f64; 3]> {
    let e = [0, 1].map(|k| extremos(p.iter().map(|q| q[k])).unwrap_or((0.0, 1.0)));
    let l = e.map(|e| (e.1 - e.0).max(1e-300));
    // Los puntos se reparten en casillas para mirar sólo los de cerca.
    let m = (((p.len() as f64) / 3.0).sqrt() as usize).clamp(1, 120);
    let cas = |x: f64, k: usize| (((x - e[k].0) / l[k] * m as f64) as usize).min(m - 1);
    let mut caja: Vec<Vec<usize>> = vec![vec![]; m * m];
    for (i, q) in p.iter().enumerate() {
        caja[cas(q[1], 1) * m + cas(q[0], 0)].push(i);
    }
    let mut o = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        for i in 0..=n {
            let (x, y) = (e[0].0 + l[0] * i as f64 / n as f64, e[1].0 + l[1] * j as f64 / n as f64);
            let (ci, cj) = (cas(x, 0), cas(y, 1));
            let mut cerca: Vec<(f64, f64)> = vec![];
            let mut r = 1;
            loop {
                cerca.clear();
                for a in cj.saturating_sub(r)..=(cj + r).min(m - 1) {
                    for b in ci.saturating_sub(r)..=(ci + r).min(m - 1) {
                        cerca.extend(caja[a * m + b].iter().map(|k| p[*k]).map(|q| (((q[0] - x) / l[0]).powi(2) + ((q[1] - y) / l[1]).powi(2), q[2])));
                    }
                }
                if cerca.len() >= 8.min(p.len()) || r >= m {
                    break;
                }
                r += 1;
            }
            cerca.sort_by(|a, b| a.0.total_cmp(&b.0));
            cerca.truncate(12);
            let z = if let Some(q) = cerca.first().filter(|q| q.0 < 1e-14) {
                q.1
            } else {
                let (s, w) = cerca.iter().fold((0.0, 0.0), |s, q| (s.0 + q.1 / (q.0 * q.0), s.1 + 1.0 / (q.0 * q.0)));
                s / w
            };
            o.push([x, y, z]);
        }
    }
    o
}
/// Superficie f(x, y, z) = 0 en triángulos, partiendo cada cubo en seis tetraedros.
pub(super) fn isosuperficie(f: &dyn Fn(&[f64]) -> f64, r: [[f64; 2]; 3], n: usize) -> Vec<[[f64; 3]; 3]> {
    let en = |k: usize, i: usize| r[k][0] + (r[k][1] - r[k][0]) * i as f64 / n as f64;
    let m = n + 1;
    let v: Vec<f64> = (0..m * m * m).map(|i| f(&[en(0, i % m), en(1, i / m % m), en(2, i / m / m)])).collect();
    const T: [[usize; 4]; 6] = [[0, 5, 1, 6], [0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6]];
    const E: [[usize; 3]; 8] = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], [0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]];
    let mut o = vec![];
    for i in 0..n * n * n {
        let c = [i % n, i / n % n, i / n / n];
        let q = E.map(|e| {
            let g = [c[0] + e[0], c[1] + e[1], c[2] + e[2]];
            ([en(0, g[0]), en(1, g[1]), en(2, g[2])], v[g[2] * m * m + g[1] * m + g[0]])
        });
        if q.iter().any(|q| !q.1.is_finite()) || q.iter().all(|q| q.1 > 0.0) || q.iter().all(|q| q.1 <= 0.0) {
            continue;
        }
        for t in T {
            let corte = |a: usize, b: usize| {
                let (p, q) = (q[t[a]], q[t[b]]);
                let k = p.1 / (p.1 - q.1);
                std::array::from_fn(|i| p.0[i] + (q.0[i] - p.0[i]) * k)
            };
            let (d, u): (Vec<usize>, Vec<usize>) = (0..4).partition(|k| q[t[*k]].1 > 0.0);
            match (d.as_slice(), u.as_slice()) {
                ([a], [b, c, d]) | ([b, c, d], [a]) => o.push([corte(*a, *b), corte(*a, *c), corte(*a, *d)]),
                ([a, b], [c, d]) => {
                    let p = [corte(*a, *c), corte(*a, *d), corte(*b, *d), corte(*b, *c)];
                    o.push([p[0], p[1], p[2]]);
                    o.push([p[0], p[2], p[3]]);
                }
                _ => {}
            }
        }
    }
    o
}
pub(super) fn campo3(f: &dyn Fn(&[f64]) -> [f64; 3], r: [[f64; 2]; 3], n: usize) -> Vec<([f64; 3], [f64; 3], f64)> {
    let l = r.map(|r| (r[1] - r[0]) / n as f64);
    let v: Vec<([f64; 3], [f64; 3])> = (0..n * n * n).map(|i| [i % n, i / n % n, i / n / n]).map(|c| std::array::from_fn(|k| r[k][0] + l[k] * (c[k] as f64 + 0.5))).map(|p: [f64; 3]| (p, f(&p))).filter(|q| q.1.iter().all(|x| x.is_finite())).collect();
    let largo = |u: &[f64; 3]| (0..3).map(|k| (u[k] / l[k]).powi(2)).sum::<f64>().sqrt();
    let m = v.iter().map(|q| largo(&q.1)).fold(0.0, f64::max).max(1e-300);
    v.into_iter()
        .filter(|q| largo(&q.1) > 0.0)
        .map(|(p, u)| {
            let k = largo(&u) / m;
            let s = k.sqrt() * 0.85 / largo(&u) / 2.0;
            (std::array::from_fn(|i| p[i] - u[i] * s), std::array::from_fn(|i| p[i] + u[i] * s), k)
        })
        .collect()
}
impl Fig {
    /// Gráfico de telaraña: cada nombre, un radio.
    pub(super) fn radar(&self, o: &mut PlotRendered, t: &Tema, v: &[(&Capa, C, Hecha)]) {
        let (w, h) = o.size;
        let z = t.letra;
        let series: Vec<(&Capa, C, &Vec<(String, f64)>)> = v.iter().filter_map(|(c, k, d)| if let Hecha::Radar(q) = d { Some((*c, *k, q)) } else { None }).collect();
        let Some(n) = series.iter().map(|s| s.2.len()).max().filter(|n| *n > 2) else {
            o.errors.push("Un radar necesita al menos tres valores".into());
            return;
        };
        let (_, tope) = extremos(series.iter().flat_map(|s| s.2.iter().map(|q| q.1))).unwrap_or((0.0, 1.0));
        let pasos = marcas(0.0, tope.max(1e-300), 5.0);
        let paso = pasos.get(1).copied().unwrap_or(1.0);
        let tope = (tope / paso - 1e-9).ceil().max(1.0) * paso;
        let sup = if self.titulo.is_empty() { 4.0 } else { 7.0 + z * 1.4 };
        let r = ((h - sup) / 2.0 - z * 2.4).min(w / 2.0 - z * 6.0).max(4.0);
        let (cx, cy) = (w / 2.0, (h + sup) / 2.0);
        let en = |k: usize, m: f64| {
            let a = std::f64::consts::TAU * k as f64 / n as f64 - std::f64::consts::FRAC_PI_2;
            let m = (m / tope).clamp(0.0, 1.0) * r;
            (cx + m * a.cos(), cy + m * a.sin())
        };
        let vuelta = |f: &dyn Fn(usize) -> Pt| (0..=n).map(|k| f(k % n)).collect::<Vec<_>>();
        let raya = |pts: Vec<Pt>, g: f64, c: C| P::Path { pts, closed: false, stroke: Some((c, g)), fill: None, dash: vec![] };
        for m in (1..=12).map(|i| f64::from(i) * paso).take_while(|m| *m <= tope * 1.000_001) {
            o.prims.push(raya(vuelta(&|k| en(k, m)), 0.14, t.guia));
        }
        for k in 0..n {
            o.prims.push(raya(vec![(cx, cy), en(k, tope)], 0.14, t.guia));
        }
        for (c, col, q) in &series {
            let q = |k: usize| en(k, q.get(k).map_or(0.0, |q| q.1));
            for k in 0..n {
                o.prims.push(P::Path { pts: vec![(cx, cy), q(k), q((k + 1) % n)], closed: true, stroke: None, fill: Some(mezcla(*col, t.papel, 1.0 - c.relleno * if series.len() > 1 { 0.5 } else { 1.0 })), dash: vec![] });
            }
        }
        for (c, col, d) in &series {
            let q = |k: usize| en(k, d.get(k).map_or(0.0, |q| q.1));
            o.prims.push(raya(vuelta(&q), c.grosor.clamp(0.1, 4.0), *col));
            for (k, e) in d.iter().enumerate() {
                o.prims.push(P::Dot { at: q(k), r: 0.5 + c.grosor * 0.5, fill: *col, stroke: Some((t.papel, 0.15)) });
                o.puntos.push((q(k), format!("{}\n{}", e.0, cifra(e.1))));
            }
        }
        for m in (1..=12).map(|i| f64::from(i) * paso).take_while(|m| *m <= tope * 1.000_001) {
            let q = en(0, m);
            o.prims.push(P::Text { at: (q.0 + 0.8, q.1 + z * 0.55), text: cifra(m), height: z * 0.8, bold: false, anchor: A::Left, color: t.numero });
        }
        if let Some(s) = series.iter().max_by_key(|s| s.2.len()) {
            for (k, q) in s.2.iter().enumerate() {
                let e = en(k, tope);
                let (dx, dy) = ((e.0 - cx) / r, (e.1 - cy) / r);
                let a = if dx > 0.2 { A::Left } else if dx < -0.2 { A::Right } else { A::Center };
                o.prims.push(P::Text { at: (e.0 + dx * z * 0.8, e.1 + dy * z * 1.1), text: recorta_texto(&q.0, 18), height: z, bold: false, anchor: a, color: t.texto });
            }
        }
        if series.len() > 1 {
            for (i, (c, col, _)) in series.iter().enumerate() {
                let y = sup + z * 1.6 * i as f64 + z;
                o.prims.push(P::Rect { rect: [3.0, y - z * 0.35, 3.0, z * 0.7], fill: Some(*col), stroke: None });
                o.prims.push(P::Text { at: (7.2, y), text: corto_de(c), height: z, bold: false, anchor: A::Left, color: t.texto });
            }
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
