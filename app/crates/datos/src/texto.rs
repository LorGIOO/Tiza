//! Texto separado por comas, puntos y coma, tabuladores o espacios.
use crate::{Celda, TOPE, Tabla, dias};

fn decodifica(b: &[u8]) -> String {
    let dos = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    match b {
        [0xFF, 0xFE, ..] => dos(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => dos(u16::from_be_bytes),
        _ => {
            let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
            // Lo que no es UTF-8 suele venir de un programa antiguo, en Latin-1.
            std::str::from_utf8(b).map_or_else(|_| b.iter().map(|c| char::from(*c)).collect(), str::to_string)
        }
    }
}
/// Parte el texto en filas y casillas, con las comillas de los CSV.
fn trocea(s: &str, sep: char) -> Vec<Vec<String>> {
    let (mut filas, mut f, mut c) = (vec![], vec![], String::new());
    let (mut dentro, mut total) = (false, 0usize);
    let mut it = s.chars().peekable();
    while let Some(x) = it.next() {
        if dentro {
            match x {
                '"' if it.peek() == Some(&'"') => {
                    it.next();
                    c.push('"');
                }
                '"' => dentro = false,
                x => c.push(x),
            }
            continue;
        }
        match x {
            '"' if c.trim().is_empty() => {
                c.clear();
                dentro = true;
            }
            '\r' => {}
            '\n' => {
                f.push(std::mem::take(&mut c));
                filas.push(std::mem::take(&mut f));
            }
            // Varios espacios seguidos son una sola separación.
            x if sep == ' ' && x.is_whitespace() => {
                if !c.is_empty() {
                    f.push(std::mem::take(&mut c));
                }
            }
            x if x == sep => f.push(std::mem::take(&mut c)),
            x => {
                c.push(x);
                continue;
            }
        }
        total += 1;
        if total > TOPE {
            break;
        }
    }
    if !c.is_empty() || !f.is_empty() {
        f.push(c);
        filas.push(f);
    }
    if sep == ' ' {
        filas.iter_mut().for_each(|f| {
            if f.last().is_some_and(String::is_empty) {
                f.pop();
            }
        });
    }
    filas.retain(|f| f.iter().any(|c| !c.trim().is_empty()));
    filas
}
/// Número con cualquiera de las dos comas: «1.234,5», «1,234.5», «12 %», «3 €».
fn numero(s: &str, dec: char) -> Option<f64> {
    let s = s.trim().trim_start_matches(['€', '$', '£']).trim_end_matches(['€', '$', '£']).trim();
    let (s, k) = s.strip_suffix('%').map_or((s, 1.0), |s| (s.trim_end(), 0.01));
    if !s.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | ',' | '−')) {
        return None;
    }
    let miles = if dec == ',' { '.' } else { ',' };
    let cabeza = s.split(['e', 'E', dec]).next().unwrap_or("");
    if cabeza.contains(miles) {
        // Los grupos de miles son de tres; si no, es otra cosa, como una versión o una hora.
        let g: Vec<&str> = cabeza.trim_start_matches(['-', '+']).split(miles).collect();
        if g[0].is_empty() || g[0].len() > 3 || g[1..].iter().any(|x| x.len() != 3) {
            return None;
        }
    }
    let t: String = s.chars().filter(|c| *c != miles && !matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\'')).map(|c| if c == dec { '.' } else if c == '−' { '-' } else { c }).collect();
    t.parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x * k)
}
/// Fecha con o sin hora, en orden año-mes-día o día-mes-año (o mes-día si `mes`).
fn fecha(s: &str, mes: bool) -> Option<f64> {
    let s = s.trim().trim_end_matches('Z');
    let (d, h) = s.split_once(['T', ' ']).map_or((s, ""), |(a, b)| (a, b.trim()));
    let sep = d.chars().find(|c| !c.is_ascii_digit()).filter(|c| matches!(c, '-' | '/' | '.'))?;
    let p: Vec<&str> = d.split(sep).collect();
    let [a, b, c] = p.as_slice() else { return None };
    let n = |s: &str| s.parse::<i64>().ok();
    let (a, m, d) = if a.len() == 4 { (n(a)?, n(b)?, n(c)?) } else if c.len() == 4 || sep == '/' && c.len() == 2 { let y = n(c)?; (if y < 100 { 2000 + y } else { y }, if mes { n(a)? } else { n(b)? }, if mes { n(b)? } else { n(a)? }) } else { return None };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut seg = 0.0;
    if !h.is_empty() {
        let h = h.split(['+', ' ']).next().unwrap_or("");
        for (k, x) in h.split(':').enumerate().take(3) {
            seg += x.parse::<f64>().ok()? * [3600.0, 60.0, 1.0][k];
        }
    }
    Some(dias(a, m, d) + seg / 86_400.0)
}
pub(crate) fn celda(s: &str, dec: char, mes: bool) -> Celda {
    let s = s.trim();
    if s.is_empty() || matches!(s, "NA" | "N/A" | "NaN" | "nan" | "null" | "NULL" | "-" | "—") {
        return Celda::Nada;
    }
    if let Some(x) = fecha(s, mes) {
        return Celda::Fecha(x);
    }
    numero(s, dec).map_or_else(|| Celda::Texto(s.chars().take(500).collect()), Celda::Num)
}
pub(crate) fn lee(nombre: &str, b: &[u8]) -> Result<Tabla, String> {
    let s = decodifica(b);
    if s.chars().take(4000).any(|c| c == '\0') {
        return Err("No es un archivo de texto".into());
    }
    let limpio: String;
    let s = if s.lines().any(|l| l.starts_with(['#', '%'])) {
        limpio = s.lines().filter(|l| !l.starts_with(['#', '%'])).collect::<Vec<_>>().join("\n");
        &limpio
    } else {
        &s
    };
    // El separador es el que parte las primeras líneas en el mismo número de casillas, y en más.
    let muestra: String = s.lines().take(60).collect::<Vec<_>>().join("\n");
    let nota = |sep: char| {
        let f = trocea(&muestra, sep);
        let mut n: Vec<usize> = f.iter().map(Vec::len).collect();
        n.sort_unstable();
        let m = n.get(n.len() / 2).copied().unwrap_or(0);
        let iguales = n.iter().filter(|x| **x == m).count() as f64 / n.len().max(1) as f64;
        if m < 2 { 0.0 } else { iguales * iguales * (1.0 + (m as f64).ln() * 0.1) }
    };
    let (sep, k) = ['\t', ';', ',', '|', ' '].into_iter().map(|c| (c, nota(c))).fold((' ', 0.0), |m, x| if x.1 > m.1 + 1e-9 { x } else { m });
    let sep = if k > 0.0 { sep } else { '\u{1}' };
    let filas = trocea(s, sep);
    if filas.len() < 2 {
        return Err("El archivo no tiene una tabla de datos".into());
    }
    // Con la coma de separador, el decimal es el punto; si no, el que más se vea.
    let dec = if sep == ',' {
        '.'
    } else {
        let v: Vec<&String> = filas.iter().take(400).flatten().collect();
        let cuenta = |d: char| v.iter().filter(|c| c.rsplit_once(d).is_some_and(|(a, b)| !b.is_empty() && !b.contains(['.', ',']) && b.chars().all(|c| c.is_ascii_digit() || matches!(c, 'e' | 'E' | '-' | '+' | '%' | ' ')) && a.trim_start_matches(['-', '+']).chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',')) && (b.len() != 3 || a.contains(['.', ',']) || a.trim_start_matches('-') == "0"))).count();
        if cuenta(',') > cuenta('.') { ',' } else { '.' }
    };
    // Mes primero sólo si alguna fecha no se entiende de otra manera.
    let mes = {
        let par = |c: &String| -> Option<(u32, u32)> {
            let mut p = c.split('/');
            Some((p.next()?.trim().parse().ok()?, p.next()?.parse().ok()?))
        };
        let v: Vec<(u32, u32)> = filas.iter().take(5000).flatten().filter_map(par).collect();
        v.iter().any(|x| x.1 > 12) && !v.iter().any(|x| x.0 > 12)
    };
    let filas: Vec<Vec<Celda>> = filas.iter().map(|f| f.iter().map(|c| celda(c, dec, mes)).collect()).collect();
    let t = Tabla::de(nombre, filas, None);
    if t.cols.iter().any(|c| c.textos.is_none()) { Ok(t) } else { Err("El archivo no tiene columnas de números".into()) }
}
