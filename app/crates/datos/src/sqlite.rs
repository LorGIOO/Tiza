//! Lector del formato de archivo de SQLite: recorre los árboles de páginas de cada tabla.
//!
//! Sólo lee tablas. No hace consultas ni entiende vistas, y no toca el archivo.
use crate::{Celda, TOPE, Tabla};

struct Base<'a> {
    b: &'a [u8],
    pag: usize,
    /// Bytes aprovechables de cada página.
    util: usize,
    codif: u32,
}
enum Valor<'a> {
    Nulo,
    Entero(i64),
    Real(f64),
    Texto(&'a [u8]),
    Blob,
}
fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for k in 0..9 {
        let c = *b.get(*i)?;
        *i += 1;
        if k == 8 {
            return Some(v << 8 | u64::from(c));
        }
        v = v << 7 | u64::from(c & 0x7F);
        if c < 0x80 {
            break;
        }
    }
    Some(v)
}
fn u16be(b: &[u8], i: usize) -> Option<usize> {
    Some(usize::from(*b.get(i)?) << 8 | usize::from(*b.get(i + 1)?))
}
fn u32be(b: &[u8], i: usize) -> Option<usize> {
    Some(u16be(b, i)? << 16 | u16be(b, i + 2)?)
}
impl<'a> Base<'a> {
    fn pagina(&self, n: usize) -> Option<&'a [u8]> {
        let i = n.checked_sub(1)?.checked_mul(self.pag)?;
        self.b.get(i..i.checked_add(self.pag)?)
    }
    /// Contenido de una celda, juntando las páginas de desbordamiento.
    fn carga(&self, p: &'a [u8], i: usize, total: usize, tabla: bool) -> Option<std::borrow::Cow<'a, [u8]>> {
        let u = self.util;
        let max = if tabla { u - 35 } else { (u - 12) * 64 / 255 - 23 };
        if total <= max {
            return Some(p.get(i..i.checked_add(total)?)?.into());
        }
        if total > self.b.len() {
            return None;
        }
        let min = (u - 12) * 32 / 255 - 23;
        let k = min + (total - min) % (u - 4);
        let local = if k <= max { k } else { min };
        let mut o = p.get(i..i + local)?.to_vec();
        let mut sig = u32be(p, i + local)?;
        while o.len() < total && sig > 0 {
            let q = self.pagina(sig)?;
            sig = u32be(q, 0)?;
            let n = (total - o.len()).min(u - 4);
            o.extend_from_slice(q.get(4..4 + n)?);
            if n == 0 {
                break;
            }
        }
        (o.len() == total).then(|| o.into())
    }
    /// Llama a `f` con el número y el contenido de cada fila de un árbol.
    fn recorre(&self, raiz: usize, f: &mut dyn FnMut(i64, &[Valor<'_>]) -> bool) {
        let mut pila = vec![raiz];
        let mut vistas = 0usize;
        while let Some(n) = pila.pop() {
            vistas += 1;
            // Un archivo dañado podría apuntar en círculo.
            if vistas > self.b.len() / self.pag + 1 {
                return;
            }
            let Some(p) = self.pagina(n) else { continue };
            let h = if n == 1 { 100 } else { 0 };
            let (Some(&clase), Some(celdas)) = (p.get(h), u16be(p, h + 3)) else { continue };
            let interior = matches!(clase, 2 | 5);
            let tabla = matches!(clase, 5 | 13);
            if !matches!(clase, 2 | 5 | 10 | 13) {
                continue;
            }
            let cab = h + if interior { 12 } else { 8 };
            let en: Vec<usize> = (0..celdas).filter_map(|k| u16be(p, cab + 2 * k)).collect();
            if interior {
                if let Some(d) = u32be(p, h + 8) {
                    pila.push(d);
                }
                for i in en.iter().rev() {
                    if let Some(x) = u32be(p, *i) {
                        pila.push(x);
                    }
                }
                if tabla {
                    continue;
                }
            }
            for i in en {
                let mut i = if interior { i + 4 } else { i };
                let Some(total) = varint(p, &mut i) else { continue };
                let fila = if tabla { varint(p, &mut i).unwrap_or(0) as i64 } else { 0 };
                let Some(c) = self.carga(p, i, total as usize, tabla) else { continue };
                if let Some(v) = registro(&c)
                    && !f(fila, &v)
                {
                    return;
                }
            }
        }
    }
    fn texto(&self, b: &[u8]) -> String {
        let dos = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
        match self.codif {
            2 => dos(u16::from_le_bytes),
            3 => dos(u16::from_be_bytes),
            _ => String::from_utf8_lossy(b).into_owned(),
        }
    }
}
fn registro(b: &[u8]) -> Option<Vec<Valor<'_>>> {
    let mut i = 0;
    let cab = varint(b, &mut i)? as usize;
    let mut d = cab;
    let mut o = vec![];
    while i < cab {
        let t = varint(b, &mut i)?;
        let entero = |n: usize| -> Option<i64> {
            let s = b.get(d..d + n)?;
            let v = s.iter().fold(if s[0] & 0x80 > 0 { -1i64 } else { 0 }, |v, c| v << 8 | i64::from(*c));
            Some(v)
        };
        let (v, n) = match t {
            0 => (Valor::Nulo, 0),
            1..=4 => (Valor::Entero(entero(t as usize)?), t as usize),
            5 => (Valor::Entero(entero(6)?), 6),
            6 => (Valor::Entero(entero(8)?), 8),
            7 => (Valor::Real(f64::from_bits(entero(8)? as u64)), 8),
            8 => (Valor::Entero(0), 0),
            9 => (Valor::Entero(1), 0),
            t if t >= 12 => {
                let n = usize::try_from((t - 12) / 2).ok()?;
                let s = b.get(d..d.checked_add(n)?)?;
                (if t % 2 == 1 { Valor::Texto(s) } else { Valor::Blob }, n)
            }
            _ => return None,
        };
        d += n;
        o.push(v);
    }
    Some(o)
}
/// Columnas de un `CREATE TABLE`: nombre, tipo declarado y si es el número de fila.
fn columnas(sql: &str) -> Option<(Vec<(String, String, bool)>, bool)> {
    let i = sql.find('(')?;
    let fin = sql.rfind(')')?;
    let dentro = sql.get(i + 1..fin)?;
    let sin_fila = sql[fin..].to_uppercase().contains("WITHOUT");
    // Se parte por las comas de fuera de paréntesis y comillas, saltando comentarios.
    let (mut v, mut s, mut n, mut com) = (vec![], String::new(), 0, None);
    let mut it = dentro.chars().peekable();
    while let Some(c) = it.next() {
        if let Some(q) = com {
            s.push(c);
            if c == q {
                com = None;
            }
            continue;
        }
        match c {
            '-' if it.peek() == Some(&'-') => {
                for x in it.by_ref() {
                    if x == '\n' {
                        break;
                    }
                }
                s.push(' ');
                continue;
            }
            '/' if it.peek() == Some(&'*') => {
                let mut antes = ' ';
                for x in it.by_ref() {
                    if antes == '*' && x == '/' {
                        break;
                    }
                    antes = x;
                }
                s.push(' ');
                continue;
            }
            '"' | '\'' | '`' => com = Some(c),
            '[' => com = Some(']'),
            '(' => n += 1,
            ')' => n -= 1,
            ',' if n == 0 => {
                v.push(std::mem::take(&mut s));
                continue;
            }
            _ => {}
        }
        s.push(c);
    }
    v.push(s);
    let mut o: Vec<(String, String, bool)> = vec![];
    let mut clave: Vec<String> = vec![];
    for s in v {
        let s = s.trim();
        let (nom, resto) = match s.chars().next()? {
            q @ ('"' | '\'' | '`' | '[') => {
                let f = if q == '[' { ']' } else { q };
                let r = &s[1..];
                let k = r.find(f)?;
                (r[..k].to_string(), &r[k + 1..])
            }
            _ => {
                let k = s.find(|c: char| c.is_whitespace() || c == '(').unwrap_or(s.len());
                (s[..k].to_string(), &s[k..])
            }
        };
        let alto = resto.to_uppercase();
        if ["CONSTRAINT", "PRIMARY", "UNIQUE", "CHECK", "FOREIGN"].contains(&nom.to_uppercase().as_str()) && !s.starts_with(['"', '[', '`']) {
            let todo = s.to_uppercase();
            if let Some(k) = todo.find("PRIMARY KEY") {
                clave = s[k..].split_once('(').and_then(|x| x.1.split_once(')')).map(|x| x.0.split(',').map(|c| c.trim().trim_matches(['"', '`', '[', ']', '\'']).to_lowercase()).collect()).unwrap_or_default();
            }
            continue;
        }
        // Las columnas calculadas al vuelo no están en el archivo.
        if alto.contains(" AS ") && alto.contains("VIRTUAL") || alto.contains("GENERATED") && !alto.contains("STORED") {
            continue;
        }
        let tipo = alto.split_whitespace().next().unwrap_or("").to_string();
        let fila = tipo == "INTEGER" && alto.contains("PRIMARY KEY");
        o.push((nom, tipo, fila));
    }
    if let [k] = clave.as_slice() {
        o.iter_mut().filter(|c| c.0.to_lowercase() == *k && c.1 == "INTEGER").for_each(|c| c.2 = true);
    }
    if sin_fila {
        // Aquí la clave va delante en cada registro.
        o.sort_by_key(|c| clave.iter().position(|k| *k == c.0.to_lowercase()).unwrap_or(usize::MAX));
        o.iter_mut().for_each(|c| c.2 = false);
    }
    Some((o, sin_fila))
}
pub(crate) fn lee(b: &[u8]) -> Result<Vec<Tabla>, String> {
    let mal = || "La base de datos está dañada o cifrada".to_string();
    let pag = match u16be(b, 16).ok_or_else(mal)? {
        1 => 65_536,
        n => n,
    };
    let util = pag - usize::from(*b.get(20).ok_or_else(mal)?).min(pag);
    if pag < 512 || !pag.is_power_of_two() || util < 480 {
        return Err(mal());
    }
    let base = Base { b, pag, util, codif: u32be(b, 56).ok_or_else(mal)? as u32 };
    let mut tablas: Vec<(String, usize, String)> = vec![];
    base.recorre(1, &mut |_, v| {
        if let [Valor::Texto(t), Valor::Texto(n), _, Valor::Entero(r), Valor::Texto(s), ..] = v
            && base.texto(t) == "table"
        {
            let n = base.texto(n);
            if !n.starts_with("sqlite_") {
                tablas.push((n, usize::try_from(*r).unwrap_or(0), base.texto(s)));
            }
        }
        tablas.len() < 2000
    });
    let mut o = vec![];
    let mut total = 0usize;
    for (n, raiz, sql) in tablas {
        let Some((cols, _)) = columnas(&sql) else { continue };
        let mut filas: Vec<Vec<Celda>> = vec![];
        base.recorre(raiz, &mut |id, v| {
            filas.push(
                cols.iter()
                    .enumerate()
                    .map(|(i, c)| match v.get(i) {
                        // La clave entera se guarda como número de fila, no en el registro.
                        Some(Valor::Nulo) | None if c.2 => Celda::Num(id as f64),
                        Some(Valor::Entero(x)) => Celda::Num(*x as f64),
                        Some(Valor::Real(x)) => Celda::Num(*x),
                        Some(Valor::Texto(s)) => {
                            let s = base.texto(s);
                            match crate::texto::celda(&s, '.', false) {
                                // Un código postal escrito como texto sigue siendo texto.
                                Celda::Num(_) if !c.1.contains("INT") && !c.1.contains("REAL") && !c.1.contains("NUM") && !c.1.contains("DEC") => Celda::Texto(s),
                                x => x,
                            }
                        }
                        _ => Celda::Nada,
                    })
                    .collect(),
            );
            total += cols.len();
            total < TOPE
        });
        o.push(Tabla::de(&n, filas, Some(cols.into_iter().map(|c| c.0).collect())));
    }
    Ok(o)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn definiciones() {
        let (c, w) = columnas("CREATE TABLE \"a b\" (id INTEGER PRIMARY KEY, \"mi, col\" TEXT DEFAULT '(', x DECIMAL(10,2) -- nota, rara\n, UNIQUE(x))").unwrap();
        assert!(!w);
        assert_eq!(c.iter().map(|c| (c.0.as_str(), c.2)).collect::<Vec<_>>(), [("id", true), ("mi, col", false), ("x", false)]);
        let (c, w) = columnas("CREATE TABLE t (a TEXT, b TEXT, PRIMARY KEY (b)) WITHOUT ROWID").unwrap();
        assert!(w && c[0].0 == "b");
    }
    #[test]
    fn enteros_de_cualquier_ancho() {
        let mut i = 0;
        assert_eq!(varint(&[0x81, 0x00], &mut i), Some(128));
        let v = registro(&[3, 1, 9, 0xFE]).unwrap();
        assert!(matches!(v[..], [Valor::Entero(-2), Valor::Entero(1)]));
    }
}
