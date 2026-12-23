//! Tablas de datos leídas de archivos: texto separado, hojas de cálculo y bases de datos SQLite.
//!
//! Todo se lee en memoria y sólo para leer: aquí nunca se escribe en el archivo de nadie.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
mod sqlite;
mod texto;

use std::collections::HashMap;
use std::sync::Arc;

/// Celdas que se guardan como mucho de un archivo.
const TOPE: usize = 40_000_000;

/// Una celda recién leída.
#[derive(Clone, Debug, PartialEq)]
pub enum Celda {
    Nada,
    Num(f64),
    /// Días desde el 1 de enero de 1970.
    Fecha(f64),
    Texto(String),
}
/// Columna de una tabla. Las filas de todas las columnas van a la par.
#[derive(Clone, Debug, Default)]
pub struct Columna {
    pub nombre: String,
    /// Número, días desde 1970 o, en una columna de texto, la posición en `textos` contada desde 1.
    pub v: Vec<f64>,
    pub fecha: bool,
    /// Textos distintos en el orden en que aparecen.
    pub textos: Option<Arc<Vec<String>>>,
}
#[derive(Clone, Debug, Default)]
pub struct Tabla {
    pub nombre: String,
    pub cols: Vec<Columna>,
    pub filas: usize,
}
impl Columna {
    /// Una columna es de números o de fechas si casi todo lo escrito lo es.
    fn de(nombre: String, v: Vec<Celda>) -> Columna {
        let (mut n, mut f, mut t) = (0usize, 0usize, 0usize);
        for c in &v {
            match c {
                Celda::Num(_) => n += 1,
                Celda::Fecha(_) => f += 1,
                Celda::Texto(_) => t += 1,
                Celda::Nada => {}
            }
        }
        if t > 0 && t * 5 > n + f || n + f == 0 {
            let mut o = Columna { nombre, ..Columna::default() };
            let (mut textos, mut donde): (Vec<String>, HashMap<String, usize>) = (vec![], HashMap::new());
            for c in v {
                let s = match c {
                    Celda::Nada => {
                        o.v.push(f64::NAN);
                        continue;
                    }
                    Celda::Texto(s) => s,
                    Celda::Num(x) => x.to_string(),
                    Celda::Fecha(x) => fecha(x),
                };
                let k = *donde.entry(s.clone()).or_insert_with(|| {
                    textos.push(s);
                    textos.len()
                });
                o.v.push(k as f64);
            }
            o.textos = Some(Arc::new(textos));
            return o;
        }
        let fecha = f > n;
        let v = v.into_iter().map(|c| match c { Celda::Num(x) if !fecha => x, Celda::Fecha(x) if fecha => x, _ => f64::NAN }).collect();
        Columna { nombre, v, fecha, textos: None }
    }
    pub fn numerica(&self) -> bool {
        self.textos.is_none() && !self.fecha
    }
    /// Lo que se lee en una fila.
    pub fn escrito(&self, i: usize) -> String {
        let x = self.v.get(i).copied().unwrap_or(f64::NAN);
        if !x.is_finite() {
            String::new()
        } else if let Some(t) = &self.textos {
            t.get((x as usize).wrapping_sub(1)).cloned().unwrap_or_default()
        } else if self.fecha {
            fecha(x)
        } else {
            x.to_string()
        }
    }
}
impl Tabla {
    /// Tabla a partir de sus filas. Si la primera es de rótulos, da nombre a las columnas.
    fn de(nombre: &str, filas: Vec<Vec<Celda>>, rotulos: Option<Vec<String>>) -> Tabla {
        let n = filas.iter().map(Vec::len).max().unwrap_or(0).max(rotulos.as_ref().map_or(0, Vec::len));
        let mut cols: Vec<Vec<Celda>> = (0..n).map(|_| Vec::with_capacity(filas.len())).collect();
        let mut filas = filas.into_iter().peekable();
        let cab = rotulos.or_else(|| {
            let f = filas.peek()?;
            // Es cabecera si son todo textos y debajo hay algo más.
            let si = f.iter().any(|c| matches!(c, Celda::Texto(_))) && f.iter().all(|c| matches!(c, Celda::Texto(_) | Celda::Nada));
            if !si {
                return None;
            }
            filas.next().map(|f| f.into_iter().map(|c| if let Celda::Texto(s) = c { s } else { String::new() }).collect())
        });
        let mut total = 0;
        for f in filas {
            let mut f = f.into_iter();
            for c in &mut cols {
                c.push(f.next().unwrap_or(Celda::Nada));
            }
            total += 1;
        }
        let mut puestos: HashMap<String, usize> = HashMap::new();
        let cols = cols
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let mut s: String = cab.as_ref().and_then(|c| c.get(i)).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
                s = s.chars().filter(|c| !matches!(c, '!' | '[' | ']' | ';')).take(60).collect();
                if s.is_empty() {
                    s = letras(i);
                }
                let k = puestos.entry(s.clone()).or_insert(0);
                *k += 1;
                Columna::de(if *k > 1 { format!("{s} {k}") } else { s }, v)
            })
            .filter(|c| c.v.iter().any(|x| x.is_finite()))
            .collect();
        Tabla { nombre: nombre.chars().filter(|c| !matches!(c, '!' | '[' | ']' | ';' | '/')).take(60).collect(), cols, filas: total }
    }
    pub fn col(&self, s: &str) -> Option<&Columna> {
        let s = s.trim();
        self.cols.iter().find(|c| c.nombre == s).or_else(|| self.cols.iter().find(|c| c.nombre.to_lowercase() == s.to_lowercase()))
    }
}
/// «A», «B»… «AA» para las columnas sin nombre.
fn letras(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, char::from(b'A' + (i % 26) as u8));
        if i < 26 {
            return s;
        }
        i = i / 26 - 1;
    }
}
/// Días desde 1970 de una fecha del calendario.
pub fn dias(a: i64, m: i64, d: i64) -> f64 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let y = a - era * 400;
    let x = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    (era * 146_097 + y * 365 + y / 4 - y / 100 + x - 719_468) as f64
}
/// Año, mes y día de unos días desde 1970.
pub fn calendario(x: f64) -> (i64, i64, i64) {
    let z = x.floor().clamp(-1e9, 1e9) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let d = z - era * 146_097;
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let n = d - (365 * y + y / 4 - y / 100);
    let m = (5 * n + 2) / 153;
    let mes = if m < 10 { m + 3 } else { m - 9 };
    (y + era * 400 + i64::from(mes <= 2), mes, n - (153 * m + 2) / 5 + 1)
}
/// «2025-03-14» o «2025-03-14 08:30».
pub fn fecha(x: f64) -> String {
    let s = ((x - x.floor()) * 86_400.0).round() as i64;
    let (x, s) = if s >= 86_400 { (x.floor() + 1.0, 0) } else { (x, s) };
    let (a, m, d) = calendario(x);
    let f = format!("{a:04}-{m:02}-{d:02}");
    match s {
        0 => f,
        s if s % 60 == 0 => format!("{f} {:02}:{:02}", s / 3600, s / 60 % 60),
        s => format!("{f} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
    }
}

/// Extensiones que se intentan leer como datos.
pub const EXTENSIONES: [&str; 14] = ["csv", "tsv", "txt", "dat", "xlsx", "xlsm", "xlsb", "xls", "ods", "db", "db3", "sqlite", "sqlite3", "gpkg"];

/// Lee todas las tablas de un archivo. El formato se reconoce por su contenido, no por su nombre.
pub fn lee(nombre: &str, b: &[u8]) -> Result<Vec<Tabla>, String> {
    let base = nombre.rsplit_once('.').map_or(nombre, |x| x.0);
    let v = if b.starts_with(b"SQLite format 3\0") {
        sqlite::lee(b)?
    } else if b.starts_with(b"PK\x03\x04") || b.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        libro(b)?
    } else if b.starts_with(b"\0\x01\0\0Standard ") {
        return Err("Las bases de datos de Access no se pueden leer: expórtala a Excel o a CSV".into());
    } else {
        vec![texto::lee(base, b)?]
    };
    let v: Vec<Tabla> = v.into_iter().filter(|t| t.filas > 0 && !t.cols.is_empty()).collect();
    if v.is_empty() { Err("El archivo no tiene ninguna tabla con datos".into()) } else { Ok(v) }
}
fn libro(b: &[u8]) -> Result<Vec<Tabla>, String> {
    use calamine::{Data, Reader as _};
    let mut l = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(b)).map_err(|_| "No se puede leer el libro: puede estar dañado o tener contraseña".to_string())?;
    let mut o = vec![];
    let mut total = 0;
    for n in l.sheet_names() {
        let Ok(r) = l.worksheet_range(&n) else { continue };
        total += r.width().saturating_mul(r.height());
        if total > TOPE {
            return Err("El archivo tiene demasiadas celdas".into());
        }
        let filas: Vec<Vec<Celda>> = r
            .rows()
            .map(|f| {
                f.iter()
                    .map(|c| match c {
                        Data::Empty | Data::Error(_) => Celda::Nada,
                        Data::Int(x) => Celda::Num(*x as f64),
                        Data::Float(x) => Celda::Num(*x),
                        Data::Bool(x) => Celda::Num(f64::from(u8::from(*x))),
                        // Los libros cuentan los días desde el 30 de diciembre de 1899.
                        Data::DateTime(d) if d.is_datetime() => Celda::Fecha(d.as_f64() - 25_569.0),
                        Data::DateTime(d) => Celda::Num(d.as_f64()),
                        Data::DateTimeIso(s) => texto::celda(s, ',', false),
                        Data::DurationIso(s) => Celda::Texto(s.clone()),
                        Data::String(s) if s.trim().is_empty() => Celda::Nada,
                        Data::String(s) => Celda::Texto(s.trim().to_string()),
                        #[allow(unreachable_patterns)]
                        _ => Celda::Nada,
                    })
                    .collect::<Vec<_>>()
            })
            // Los títulos sueltos de encima de la tabla no son datos.
            .skip_while(|f: &Vec<Celda>| f.iter().filter(|c| **c != Celda::Nada).count() < 2.min(f.len()))
            .filter(|f| f.iter().any(|c| *c != Celda::Nada))
            .collect();
        o.push(Tabla::de(&n, filas, None));
    }
    Ok(o)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn calendario_de_ida_y_vuelta() {
        assert_eq!(dias(1970, 1, 1), 0.0);
        assert_eq!(dias(2000, 3, 1), 11_017.0);
        for x in (-800_000..800_000).step_by(37) {
            let (a, m, d) = calendario(f64::from(x));
            assert_eq!(dias(a, m, d), f64::from(x));
        }
        assert_eq!(fecha(dias(2025, 2, 28) + 0.25), "2025-02-28 06:00");
    }
    #[test]
    fn texto_separado() {
        let t = &lee("v.csv", "\u{feff}Fecha;Zona;Ventas\n01/02/2025;Norte;1.234,5\n15/02/2025;Sur;\n28/02/2025;Norte;-3,25\n".as_bytes()).unwrap()[0];
        assert_eq!((t.nombre.as_str(), t.filas, t.cols.len()), ("v", 3, 3));
        assert!(t.cols[0].fecha && t.cols[0].v[0] == dias(2025, 2, 1));
        assert_eq!(t.cols[1].textos.as_ref().unwrap().as_slice(), ["Norte", "Sur"]);
        assert_eq!(t.cols[1].v, [1.0, 2.0, 1.0]);
        assert_eq!((t.cols[2].v[0], t.cols[2].v[2]), (1234.5, -3.25));
        assert!(t.cols[2].v[1].is_nan());
        let t = &lee("m.txt", b"# medidas\n0.0   1.5\n0.1   1e3\n0.2   -4\n").unwrap()[0];
        assert_eq!((t.cols[0].nombre.as_str(), t.cols[1].v.clone()), ("A", vec![1.5, 1000.0, -4.0]));
        let t = &lee("q.csv", b"n,\"a, b\"\n1,\"x \"\"y\"\"\"\n2,\"dos\nlineas\"\n").unwrap()[0];
        assert_eq!((t.cols[1].nombre.as_str(), t.cols[1].escrito(0)), ("a, b", "x \"y\"".to_string()));
        assert!(lee("carta.txt", b"Hola:\nesto es una carta, sin datos.\n").is_err());
    }
    #[test]
    fn archivos_rotos_no_fallan() {
        for b in [&b"SQLite format 3\0"[..], b"PK\x03\x04basura", b"", b"\0\0\0", &[0xD0, 0xCF, 0x11, 0xE0, 1]] {
            assert!(lee("x", b).is_err());
        }
        let mut b = b"SQLite format 3\0".to_vec();
        b.extend((0..5000u32).map(|i| (i * 7 % 251) as u8));
        let _ = lee("x.db", &b);
    }
}
