//! Bloques con sangría al estilo de Python: if / elif / else, for, while, def.
//! Las expresiones de cada línea siguen siendo fórmulas, en LaTeX o escritas en línea.
use crate::expr::*;
use crate::lector::{self, Ctx, P, Que, T};

const CLAVES: [&str; 4] = ["if", "for", "while", "def"];
fn clave(l: &str) -> &str {
    let l = l.trim_start();
    &l[..l.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(l.len())]
}
/// ¿Es un bloque de varias líneas, o una línea «if x > 0: …»?
pub fn es_bloque(s: &str) -> bool {
    if s.contains("\\begin") {
        return false;
    }
    s.trim().contains('\n') || CLAVES.contains(&clave(s)) && s.contains(':')
}
pub(crate) struct Bloque {
    pub ordenes: Vec<Orden>,
    pub funciones: Vec<(String, Vec<String>, Vec<Orden>)>,
    /// Última función definida.
    pub nombre: Option<String>,
    pub asignadas: Vec<String>,
    pub contadores: Vec<String>,
}
struct L {
    num: usize,
    san: usize,
    t: Vec<T>,
}
pub(crate) fn lee(s: &str, ctx: Ctx) -> R<Bloque> {
    let mut v = vec![];
    for (i, l) in s.lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim_end();
        if l.trim().is_empty() {
            continue;
        }
        let san = l.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum();
        v.push(L { num: i + 1, san, t: lector::trocea(l).map_err(|e| format!("Línea {}: {e}", i + 1))? });
    }
    // Las funciones del bloque se conocen antes de leer sus cuerpos.
    let fs: Vec<String> = v.iter().filter_map(|l| if let [T::Id(d, _), T::Id(f, _), ..] = l.t.as_slice() && d == "def" { Some(f.clone()) } else { None }).collect();
    let c = |s: &str| if fs.iter().any(|f| f == s) { Que::Funcion } else { ctx(s) };
    let mut b = Bloque { ordenes: vec![], funciones: vec![], nombre: None, asignadas: vec![], contadores: vec![] };
    let mut p = P::new(vec![], &c);
    let mut i = 0;
    let base = v.first().map_or(0, |l| l.san);
    b.ordenes = cuerpo(&v, &mut i, base, &mut p, &mut b.funciones, true)?;
    b.nombre = fs.last().cloned();
    nombres(&b.ordenes, &mut b.asignadas, &mut b.contadores);
    Ok(b)
}
type Fs = Vec<(String, Vec<String>, Vec<Orden>)>;
fn cuerpo(v: &[L], i: &mut usize, san: usize, p: &mut P, fs: &mut Fs, fuera: bool) -> R<Vec<Orden>> {
    let mut out: Vec<Orden> = vec![];
    while let Some(l) = v.get(*i) {
        if l.san < san {
            break;
        }
        let en = |e: String| if e.starts_with("Línea ") { e } else { format!("Línea {}: {e}", l.num) };
        if l.san > san {
            return Err(en("sobra sangría".into()));
        }
        *i += 1;
        let k = match l.t.first() {
            Some(T::Id(s, _)) => s.as_str(),
            Some(T::Txt(s)) => s.trim(),
            _ => "",
        };
        if !matches!(k, "if" | "elif" | "else" | "for" | "while" | "def") {
            out.extend(p.linea(l.t.clone(), &mut || None, &mut []).map_err(en)?);
            continue;
        }
        let mut prof = 0;
        let fin = l
            .t
            .iter()
            .position(|t| {
                match t {
                    T::G | T::Abre(_) | T::Ini(_) => prof += 1,
                    T::Gf | T::Cierra(_) | T::Fin => prof -= 1,
                    _ => {}
                }
                prof == 0 && *t == T::Op(":")
            })
            .ok_or_else(|| en(format!("falta «:» al final de «{k}»")))?;
        let cab = l.t[1..fin].to_vec();
        let resto = l.t[fin + 1..].to_vec();
        if k == "def" {
            if !fuera {
                return Err(en("las funciones se definen fuera de otros bloques".into()));
            }
            let [T::Id(f, _), T::Abre('('), ps @ .., T::Cierra(')')] = cab.as_slice() else { return Err(en("se escribe «def f(x):»".into())) };
            let ps: Vec<String> = ps.split(|t| *t == T::Op(",") || *t == T::Op(";")).filter(|t| !t.is_empty()).map(|t| lector::objetivo(t, &mut P::new(vec![], &|_| Que::Nada)).map(|x| x.0)).collect::<R<_>>().map_err(en)?;
            let m = p.ligadas.len();
            p.ligadas.extend(ps.iter().cloned());
            let c = dentro(v, i, l, resto, p, fs)?;
            p.ligadas.truncate(m);
            fs.push((f.clone(), ps, c));
            continue;
        }
        if k == "else" {
            let c = dentro(v, i, l, resto, p, fs)?;
            match out.last_mut() {
                Some(Orden::Si(_, o)) if o.is_empty() => *o = c,
                _ => return Err(en("«else» sin un «if» delante".into())),
            }
            continue;
        }
        if cab.is_empty() {
            return Err(en(format!("falta la condición de «{k}»")));
        }
        if k == "for" {
            // La cabecera la entiende el lector; el cuerpo se cambia después.
            let mut t = vec![T::Id("for".into(), false)];
            t.extend(cab);
            t.push(T::Op(":"));
            t.push(T::Num(n(0)));
            let m = p.ligadas.len();
            let mut o = p.linea(t, &mut || None, &mut []).map_err(en)?;
            let c = dentro(v, i, l, resto, p, fs)?;
            if let Some(Orden::Para(.., b) | Orden::Recorre(.., b)) = o.first_mut() {
                *b = c;
            }
            let _ = m;
            out.extend(o);
            continue;
        }
        let e = p.dentro(cab).map_err(en)?;
        let c = dentro(v, i, l, resto, p, fs)?;
        match k {
            "while" => out.push(Orden::Mientras(e, c)),
            "if" => out.push(Orden::Si(vec![(e, c)], vec![])),
            _ => match out.last_mut() {
                Some(Orden::Si(r, o)) if o.is_empty() => r.push((e, c)),
                _ => return Err(en("«elif» sin un «if» delante".into())),
            },
        }
    }
    Ok(out)
}
fn dentro(v: &[L], i: &mut usize, l: &L, resto: Vec<T>, p: &mut P, fs: &mut Fs) -> R<Vec<Orden>> {
    if !resto.is_empty() {
        // if x > 0: y = 1; z = 2
        let mut o = vec![];
        for t in resto.split(|t| *t == T::Op(";")) {
            o.extend(p.linea(t.to_vec(), &mut || None, &mut []).map_err(|e| format!("Línea {}: {e}", l.num))?);
        }
        return Ok(o);
    }
    match v.get(*i) {
        Some(s) if s.san > l.san => cuerpo(v, i, s.san, p, fs, false),
        Some(s) => Err(format!("Línea {}: falta la sangría tras «:»", s.num)),
        None => Err(format!("Línea {}: falta el cuerpo del bloque", l.num)),
    }
}
fn nombres(v: &[Orden], a: &mut Vec<String>, c: &mut Vec<String>) {
    let pon = |v: &mut Vec<String>, s: &String| {
        if !v.contains(s) {
            v.push(s.clone());
        }
    };
    for o in v {
        match o {
            Orden::Asigna(E::Sym(s), _) => pon(a, s),
            Orden::Asigna(E::Fn(_, x), _) => {
                if let Some(E::Sym(s)) = x.first() {
                    pon(a, s);
                }
            }
            Orden::Para(s, .., b) | Orden::Recorre(s, _, b) => {
                pon(c, s);
                nombres(b, a, c);
            }
            Orden::Mientras(_, b) => nombres(b, a, c),
            Orden::Si(r, o) => {
                for (_, b) in r {
                    nombres(b, a, c);
                }
                nombres(o, a, c);
            }
            _ => {}
        }
    }
}
/// Recorre todas las expresiones de un bloque.
pub(crate) fn expresiones(v: &[Orden], f: &mut dyn FnMut(&E)) {
    for o in v {
        match o {
            Orden::Asigna(_, e) | Orden::Expr(e) | Orden::Devuelve(e) => f(e),
            Orden::Para(_, a, b, _, c) => {
                f(a);
                f(b);
                expresiones(c, f);
            }
            Orden::Recorre(_, a, c) | Orden::Mientras(a, c) => {
                f(a);
                expresiones(c, f);
            }
            Orden::Si(r, o) => {
                for (e, b) in r {
                    f(e);
                    expresiones(b, f);
                }
                expresiones(o, f);
            }
            _ => {}
        }
    }
}
