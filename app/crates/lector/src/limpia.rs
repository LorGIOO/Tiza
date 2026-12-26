//! El reconocedor escribe pieza a pieza («1 2 . 5 \, { b }») y con órdenes de maquetación. Aquí queda como lo
//! escribiría una persona.

#[derive(Clone, Debug, PartialEq)]
enum N {
    /// Un signo, una letra o un número entero.
    A(String),
    /// Orden con lo que lleve entre corchetes y entre llaves.
    C(String, Option<Vec<N>>, Vec<Vec<N>>),
    G(Vec<N>),
    /// Índice (`_`) o exponente (`^`).
    S(char, Vec<N>),
    /// `\left` … `\right`.
    L(String, Vec<N>, String),
    /// Matriz o parecido: nombre, columnas y contenido.
    E(String, String, Vec<N>),
    /// `&`
    Celda,
    /// `\\`
    Fila,
    Hueco,
}
use N::{A, C, Celda, E, Fila, G, Hueco, L, S};

const HONDO: usize = 60;
const FUNCIONES: [&str; 33] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "sen", "tg", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "coth", "ln", "log", "lg", "exp", "lim", "max", "min", "sup", "inf", "det", "gcd", "arg", "dim", "ker", "deg", "hom", "liminf", "limsup",
];
/// Signos con límites encima y debajo.
const GRANDES: [&str; 17] = ["sum", "prod", "coprod", "int", "iint", "iiint", "oint", "bigcup", "bigcap", "bigvee", "bigwedge", "bigoplus", "bigotimes", "lim", "max", "min", "sup"];
const LETRAS: [&str; 18] = ["mathrm", "mathbf", "mathit", "mathcal", "mathscr", "mathbb", "mathfrak", "mathsf", "mathtt", "boldsymbol", "text", "textrm", "textbf", "textit", "textsf", "texttt", "mbox", "operatorname"];

/// Cuántos grupos entre llaves lleva una orden.
fn lleva(o: &str) -> usize {
    match o {
        "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" | "dbinom" | "tbinom" | "underset" | "overset" | "stackrel" | "raisebox" => 2,
        "sqrt" | "hat" | "widehat" | "bar" | "vec" | "dot" | "ddot" | "dddot" | "tilde" | "widetilde" | "acute" | "grave" | "check" | "breve" | "mathring" | "overline" | "underline" | "overrightarrow" | "overleftarrow" | "overbrace" | "underbrace" | "boxed" | "fbox" | "cancel"
        | "bcancel" | "xcancel" | "phantom" | "hphantom" | "vphantom" | "mathop" | "mathrel" | "mathbin" | "mathord" | "mathopen" | "mathclose" | "mathpunct" | "mathinner" | "substack" | "hspace" | "vspace" | "mspace" | "hskip" | "tag" | "label" | "bm" | "pmb" | "textup" | "textnormal"
        | "xrightarrow" | "xleftarrow" | "ensuremath" | "smash" | "operatorname*" => 1,
        _ if LETRAS.contains(&o) => 1,
        _ => 0,
    }
}
struct Lee<'a> {
    s: &'a [char],
    i: usize,
    hondo: usize,
}
impl Lee<'_> {
    fn mira(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn blancos(&mut self) {
        while self.mira().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }
    /// Orden que empieza aquí, sin la barra. No avanza.
    fn orden(&self) -> Option<String> {
        if self.mira() != Some('\\') {
            return None;
        }
        let c = *self.s.get(self.i + 1)?;
        if !c.is_ascii_alphabetic() {
            return Some(c.to_string());
        }
        let mut o: String = self.s[self.i + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
        if o == "operatorname" && self.s.get(self.i + 1 + o.len()) == Some(&'*') {
            o.push('*');
        }
        Some(o)
    }
    /// Texto entre llaves, tal cual.
    fn crudo(&mut self) -> String {
        self.blancos();
        if self.mira() != Some('{') {
            return String::new();
        }
        let (mut p, st) = (0, self.i + 1);
        while let Some(c) = self.mira() {
            self.i += 1;
            p += i32::from(c == '{') - i32::from(c == '}');
            if p == 0 {
                return self.s[st..self.i - 1].iter().collect();
            }
        }
        self.s[st.min(self.i)..self.i].iter().collect()
    }
    fn uno(&mut self) -> Vec<N> {
        self.blancos();
        match self.mira() {
            None | Some('}' | '&') => vec![],
            Some('{') => {
                self.i += 1;
                let v = self.lista();
                if self.mira() == Some('}') {
                    self.i += 1;
                }
                v
            }
            _ => self.nodo().into_iter().collect(),
        }
    }
    fn delimitador(&mut self) -> String {
        self.blancos();
        if let Some(o) = self.orden() {
            self.i += 1 + o.len();
            return match o.as_str() {
                "{" | "}" | "|" => format!("\\{o}"),
                "lbrack" => "[".into(),
                "rbrack" => "]".into(),
                "vert" | "lvert" | "rvert" => "|".into(),
                _ => format!("\\{o} "),
            };
        }
        let c = self.mira().unwrap_or('.');
        self.i += 1;
        c.to_string()
    }
    /// Hasta la llave, el `\right` o el `\end` que cierra, sin pasarlo.
    fn lista(&mut self) -> Vec<N> {
        let mut v = vec![];
        self.hondo += 1;
        loop {
            self.blancos();
            if self.mira().is_none_or(|c| c == '}') || self.hondo > HONDO || matches!(self.orden().as_deref(), Some("right" | "end")) {
                break;
            }
            let antes = self.i;
            v.extend(self.nodo());
            if self.i == antes {
                self.i += 1;
            }
        }
        // Pasado de hondo se salta lo que quede del grupo.
        if self.hondo > HONDO {
            self.i = self.s.len();
        }
        self.hondo -= 1;
        v
    }
    fn nodo(&mut self) -> Option<N> {
        let c = self.mira()?;
        if let Some(o) = self.orden() {
            self.i += 1 + o.chars().count();
            return match o.as_str() {
                "\\" => Some(Fila),
                "," | ":" | ";" | ">" | " " | "quad" | "qquad" | "thinspace" | "enspace" | "medspace" | "thickspace" => Some(Hueco),
                "!" => None,
                "left" => {
                    let a = self.delimitador();
                    let v = self.lista();
                    let b = if self.orden().as_deref() == Some("right") {
                        self.i += 6;
                        self.delimitador()
                    } else {
                        ".".into()
                    };
                    Some(L(a, v, b))
                }
                // Un cierre sin su apertura.
                "right" | "end" => {
                    if o == "end" {
                        self.crudo();
                    }
                    None
                }
                "begin" => {
                    let e: String = self.crudo().chars().filter(|c| !c.is_whitespace()).collect();
                    let cols: String = if e == "array" { self.crudo().chars().filter(|c| !c.is_whitespace()).collect() } else { String::new() };
                    let v = self.lista();
                    if self.orden().as_deref() == Some("end") {
                        self.i += 4;
                        self.crudo();
                    }
                    Some(E(e, cols, v))
                }
                "operatorname" | "operatorname*" | "text" | "textrm" | "mbox" | "textup" | "textnormal" => {
                    let t = self.crudo();
                    Some(palabra(if o.starts_with("op") { "operatorname" } else { "text" }, &t))
                }
                _ => {
                    self.blancos();
                    let opcion = if matches!(o.as_str(), "sqrt" | "xrightarrow" | "xleftarrow") && self.mira() == Some('[') {
                        let st = self.i + 1;
                        while self.mira().is_some_and(|c| c != ']') {
                            self.i += 1;
                        }
                        let dentro = &self.s[st..self.i];
                        self.i += 1;
                        Some(Lee { s: dentro, i: 0, hondo: self.hondo }.lista())
                    } else {
                        None
                    };
                    let args = (0..lleva(&o)).map(|_| self.uno()).collect();
                    Some(C(o, opcion, args))
                }
            };
        }
        match c {
            '{' => Some(G(self.uno())),
            '^' | '_' => {
                self.i += 1;
                Some(S(c, self.uno()))
            }
            '&' => {
                self.i += 1;
                Some(Celda)
            }
            '~' => {
                self.i += 1;
                Some(Hueco)
            }
            _ => {
                self.i += 1;
                Some(A(c.to_string()))
            }
        }
    }
}
/// Nombre de función o texto, que llegan con las letras sueltas.
fn palabra(o: &str, t: &str) -> N {
    let junto: String = t.replace('~', " ").replace("\\,", " ").replace("\\ ", " ");
    // Letras sueltas separadas por espacios: se juntan, y dos espacios o más separan palabras.
    let sueltas = junto.split_whitespace().all(|p| p.chars().count() == 1);
    let s: String = if sueltas && o == "operatorname" { junto.split_whitespace().collect() } else { junto.split_whitespace().collect::<Vec<_>>().join(if sueltas { "" } else { " " }) };
    if FUNCIONES.contains(&s.as_str()) { C(s, None, vec![]) } else { C(o.into(), None, vec![vec![A(s)]]) }
}
fn letra(n: &N) -> bool {
    matches!(n, A(s) if s.chars().all(char::is_alphabetic) && !s.is_empty())
}
fn cifras(n: &N) -> bool {
    matches!(n, A(s) if s.ends_with(|c: char| c.is_ascii_digit()) && s.starts_with(|c: char| c.is_ascii_digit() || c == '.'))
}
/// Lo que obliga a que un paréntesis crezca.
fn alto(v: &[N]) -> bool {
    v.iter().any(|n| match n {
        C(o, _, a) => matches!(o.as_str(), "frac" | "dfrac" | "cfrac" | "tfrac" | "binom" | "sum" | "prod" | "int" | "iint" | "iiint" | "oint") || a.iter().any(|v| alto(v)),
        E(..) => true,
        L(_, v, _) | G(v) => alto(v),
        _ => false,
    })
}
/// Arregla una lista: une cifras, quita llaves de más y cambia las órdenes de maquetación.
fn arregla(v: Vec<N>, indice: bool) -> Vec<N> {
    // `a \over b`, y `\bf` y compañía, que valen para todo lo que las sigue.
    if let Some(k) = v.iter().position(|n| matches!(n, C(o, ..) if o == "over")) {
        let mut a = v;
        let b = a.split_off(k + 1);
        a.pop();
        return vec![C("frac".into(), None, vec![arregla(a, indice), arregla(b, indice)])];
    }
    let mut o: Vec<N> = vec![];
    let mut resto = v.into_iter();
    while let Some(n) = resto.next() {
        match n {
            C(c, _, _) if matches!(c.as_str(), "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" | "limits" | "nolimits" | "nonumber" | "notag" | "hfill" | "hspace" | "vspace" | "mspace" | "hskip" | "label" | "tag" | "strut" | "null" | "it" | "normalsize" | "large" | "small" | "tiny") => {}
            C(c, _, _) if matches!(c.as_str(), "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" | "Biggl" | "Biggr" | "bigm" | "middle") => {}
            C(c, _, _) if matches!(c.as_str(), "bf" | "rm" | "cal" | "sf" | "tt" | "mit") => {
                let q = match c.as_str() {
                    "bf" => "mathbf",
                    "cal" => "mathcal",
                    "sf" => "mathsf",
                    "tt" => "mathtt",
                    _ => "mathrm",
                };
                let r = arregla(vec![C(q.into(), None, vec![resto.by_ref().collect()])], indice);
                o.extend(r);
            }
            C(c, _, mut a) if matches!(c.as_str(), "mathop" | "mathrel" | "mathbin" | "mathord" | "mathopen" | "mathclose" | "mathpunct" | "mathinner" | "ensuremath" | "smash" | "substack" | "raisebox") => o.extend(arregla(a.pop().unwrap_or_default(), indice)),
            // Lo que va encima o debajo de un signo.
            C(c, _, a) if matches!(c.as_str(), "underset" | "overset" | "stackrel") => {
                let mut a = a.into_iter();
                let (marca, base) = (arregla(a.next().unwrap_or_default(), true), arregla(a.next().unwrap_or_default(), indice));
                let grande = matches!(base.first(), Some(C(o, ..)) if GRANDES.contains(&o.as_str()));
                let s = S(if c == "underset" { '_' } else { '^' }, marca);
                // Primero el de abajo: \sum_{n=1}^{\infty}.
                let mut base = base;
                if grande && c == "underset" { base.insert(1, s) } else { base.push(s) }
                o.extend(base);
            }
            C(c, _, a) if LETRAS.contains(&c.as_str()) => {
                let q = a.into_iter().next().unwrap_or_default();
                if matches!(c.as_str(), "text" | "operatorname") {
                    o.push(C(c, None, vec![q]));
                    continue;
                }
                let q: Vec<N> = arregla(q, true).into_iter().filter(|n| *n != Hueco).collect();
                let junto: Option<String> = q.iter().map(|n| if let A(s) = n { Some(s.as_str()) } else { None }).collect();
                match junto {
                    Some(s) if c == "mathrm" && FUNCIONES.contains(&s.as_str()) => o.push(C(s, None, vec![])),
                    // La d de un diferencial, el número e, las cifras y los signos no necesitan letra recta.
                    Some(s) if c == "mathrm" && (s == "d" || s == "e" || !s.contains(char::is_alphabetic)) => o.extend(q),
                    _ if q.is_empty() => {}
                    _ => o.push(C(c, None, vec![q])),
                }
            }
            C(c, op, a) => {
                let c = match c.as_str() {
                    "leqslant" | "le" => "leq".to_string(),
                    "geqslant" | "ge" => "geq".to_string(),
                    "lbrack" | "rbrack" | "lvert" | "rvert" | "vert" => {
                        o.push(A(if c == "lbrack" { "[" } else if c == "rbrack" { "]" } else { "|" }.into()));
                        continue;
                    }
                    "bm" | "pmb" => "boldsymbol".into(),
                    "ldotp" | "cdotp" => "cdot".into(),
                    _ => c,
                };
                o.push(C(c, op.map(|v| arregla(v, true)), a.into_iter().map(|v| arregla(v, false)).collect()));
            }
            S(c, v) => {
                let mut v = arregla(v, true);
                // Un índice de otro índice suelto, como en b^{^2}.
                while let [S(_, d)] = v.as_slice() {
                    v = d.clone();
                }
                if c == '^' && !v.is_empty() && v.iter().all(|n| matches!(n, C(o, ..) if o == "prime")) {
                    o.extend(v.iter().map(|_| A("'".into())));
                } else if !v.is_empty() {
                    o.push(S(c, v));
                }
            }
            G(v) => {
                let v = arregla(v, indice);
                o.push(G(v));
            }
            L(a, v, b) => {
                let v = arregla(v, indice);
                match (a.as_str(), v.as_slice(), b.as_str()) {
                    (a, [E(e, _, d)], b) if e == "array" && matches!((a, b), ("(", ")") | ("[", "]") | ("|", "|") | ("\\{", "." | "\\}")) => {
                        let e = match (a, b) {
                            ("(", _) => "pmatrix",
                            ("[", _) => "bmatrix",
                            ("|", _) => "vmatrix",
                            (_, ".") => "cases",
                            _ => "Bmatrix",
                        };
                        o.push(E(e.into(), String::new(), d.clone()));
                    }
                    ("(" | "[", _, ")" | "]") if !alto(&v) => {
                        o.push(A(a));
                        o.extend(v);
                        o.push(A(b));
                    }
                    _ => o.push(L(a, v, b)),
                }
            }
            E(e, c, v) => {
                let mut v = arregla(v, false);
                while matches!(v.last(), Some(Fila | Hueco)) {
                    v.pop();
                }
                // Una tabla de una sola casilla no es una tabla.
                if e == "array" && !v.iter().any(|n| matches!(n, Fila | Celda)) { o.extend(v) } else { o.push(E(e, c, v)) }
            }
            // Las cifras sueltas forman un número, con su punto o su coma.
            A(s) => {
                let cifra = s.starts_with(|c: char| c.is_ascii_digit());
                match o.as_mut_slice() {
                    [.., A(a)] if cifra && a.ends_with(|c: char| c.is_ascii_digit() || c == '.') && a.starts_with(|c: char| c.is_ascii_digit() || c == '.') => a.push_str(&s),
                    [.., A(a)] if s == "." && a.starts_with(|c: char| c.is_ascii_digit()) && !a.contains('.') => a.push('.'),
                    _ => o.push(A(s)),
                }
            }
            n => o.push(n),
        }
    }
    // Llaves que no hacen falta: sólo cuentan delante de un índice.
    let mut r: Vec<N> = vec![];
    let mut it = o.into_iter().peekable();
    while let Some(n) = it.next() {
        match n {
            G(v) => {
                let entero = matches!((v.first(), v.last()), (Some(A(a)), Some(A(b))) if a == "(" && b == ")");
                let derivada = matches!(v.as_slice(), [C(o, ..), _] if o == "partial");
                if matches!(it.peek(), Some(S(..))) && v.len() > 1 && !entero && !derivada { r.push(G(v)) } else { r.extend(v) }
            }
            // El espacio sólo se guarda entre un número y su unidad, o junto a un texto.
            Hueco => {
                let texto = |n: Option<&N>| matches!(n, Some(C(o, ..)) if o == "text");
                let unidad = r.last().is_some_and(cifras) && matches!(it.peek(), Some(C(o, ..)) if o == "mathrm");
                if !indice && r.last() != Some(&Hueco) && (unidad || texto(r.last()) || texto(it.peek())) {
                    r.push(Hueco);
                }
            }
            n => r.push(n),
        }
    }
    while r.last() == Some(&Hueco) {
        r.pop();
    }
    r
}
fn grupo(v: &[N]) -> String {
    format!("{{{}}}", escribe(v, false))
}
fn escribe(v: &[N], indice: bool) -> String {
    let mut o = String::new();
    let integral = v.iter().any(|n| matches!(n, C(c, ..) if c.ends_with("int")));
    for (k, n) in v.iter().enumerate() {
        let antes = k.checked_sub(1).and_then(|k| v.get(k));
        let s = match n {
            A(s) => s.clone(),
            C(c, op, a) => {
                let mut s = format!("\\{c}");
                if let Some(v) = op {
                    s += &format!("[{}]", escribe(v, false));
                }
                for v in a {
                    s += &if LETRAS.contains(&c.as_str()) { format!("{{{}}}", escribe(v, true)) } else { grupo(v) };
                }
                s
            }
            G(v) => grupo(v),
            S(c, v) => match v.as_slice() {
                [A(s)] if s.chars().count() == 1 => format!("{c}{s}"),
                _ => format!("{c}{{{}}}", escribe(v, true)),
            },
            L(a, v, b) => format!("\\left{a}{}\\right{b}", escribe(v, false)).trim_end().to_string(),
            E(e, c, v) => format!("\\begin{{{e}}}{}{}\\end{{{e}}}", if c.is_empty() { String::new() } else { format!("{{{c}}}") }, escribe(v, false)),
            Celda => " & ".into(),
            Fila => " \\\\ ".into(),
            Hueco => "\\,".into(),
        };
        // Dos letras seguidas se separan, para que no parezcan un solo nombre. En los índices van juntas: f_{ck}.
        // `dx` se escribe junto al final de una integral.
        let diferencial = integral && antes == Some(&A("d".into())) && !k.checked_sub(2).and_then(|k| v.get(k)).is_some_and(|n| matches!(n, C(c, ..) if c == "frac"));
        let orden = o.rfind('\\').is_some_and(|i| o.len() > i + 1 && o[i + 1..].chars().all(|c| c.is_ascii_alphabetic()));
        let empieza = s.starts_with(char::is_alphanumeric);
        if s.starts_with(|c: char| c.is_alphabetic()) && orden || letra(n) && !indice && !diferencial && antes.is_some_and(|a| letra(a) || matches!(a, S(..) | A(_)) && o.ends_with(char::is_alphanumeric) && !cifras(a)) || empieza && cifras(n) && matches!(antes, Some(S(..))) {
            o.push(' ');
        }
        // Los signos de relación y de suma respiran.
        let signo = matches!(n, A(s) if matches!(s.as_str(), "=" | "+" | "-" | "<" | ">")) && !indice;
        let unario = !matches!(n, A(s) if s == "=") && antes.is_none_or(|a| matches!(a, Celda | Fila) || matches!(a, A(s) if matches!(s.as_str(), "=" | "(" | "[" | "," | "<" | ">" | "+" | "-" | "/")));
        if signo && !unario {
            o = format!("{} {s} ", o.trim_end());
        } else {
            o.push_str(&s);
        }
    }
    o.trim().to_string()
}
pub fn limpia(s: &str) -> String {
    let c: Vec<char> = s.chars().take(20_000).collect();
    let mut l = Lee { s: &c, i: 0, hondo: 0 };
    let mut v = vec![];
    while l.i < c.len() {
        v.extend(l.lista());
        // Un cierre de más se salta.
        if l.i < c.len() {
            l.i += if l.mira() == Some('\\') { l.orden().map_or(1, |o| 1 + o.len()) } else { 1 };
        }
    }
    let t = escribe(&arregla(v, false), false);
    let mut o = String::with_capacity(t.len());
    for c in t.chars() {
        if c != ' ' || !o.ends_with(' ') {
            o.push(c);
        }
    }
    o
}

#[cfg(test)]
mod pruebas {
    use super::limpia;
    #[test]
    fn queda_como_lo_escribiria_una_persona() {
        let mut mal = vec![];
        for (a, b) in [
            (r"M \! = \! \frac { q L ^ { 2 } } { 8 }", r"M = \frac{q L^2}{8}"),
            (r"\sigma = \frac { N } { A } + \frac { M y } { I }", r"\sigma = \frac{N}{A} + \frac{M y}{I}"),
            (r"\int _ { 0 } ^ { \infty } e ^ { \, - x ^ { \, 2 } } d x = \frac { \sqrt { \pi } } { 2 }", r"\int_0^{\infty}e^{-x^2}dx = \frac{\sqrt{\pi}}{2}"),
            (r"V _ { R d , \, c } = 0 . 1 2 \, k \, { ( 1 0 0 \rho _ { l } f _ { c k } ) } ^ { 1 / 3 } b _ { w } d", r"V_{Rd,c} = 0.12k(100\rho_l f_{ck})^{1/3}b_w d"),
            (r"\underset { n = 1 } { \overset { \infty } { \sum } } \frac { 1 } { n ^ { 2 } } \! = \! \frac { \pi ^ { 2 } } { 6 }", r"\sum_{n=1}^{\infty}\frac{1}{n^2} = \frac{\pi^2}{6}"),
            (r"x = \frac { - b \pm \sqrt { b ^ { ^ 2 } - 4 a c } } { 2 a }", r"x = \frac{-b\pm\sqrt{b^2 - 4a c}}{2a}"),
            (r"\frac { { \partial } ^ { 2 } { u } } { { \partial { t } } ^ { 2 } } = c ^ { \, 2 } { \nabla } ^ { 2 } { u }", r"\frac{\partial^2 u}{\partial t^2} = c^2\nabla^2 u"),
            (r"N _ { c r } = { \frac { \pi ^ { 2 } E I } { \left( k L \right) ^ { 2 } } }", r"N_{cr} = \frac{\pi^2 E I}{(k L)^2}"),
            (r"\underset { x \to 0 } { \operatorname* { l i m } } \, \frac { \operatorname { s i n } x } { x } = 1", r"\lim_{x\to0}\frac{\sin x}{x} = 1"),
            (r"q \! = \! 1 2 . 5 ~ \mathrm { k N / m }", r"q = 12.5\,\mathrm{kN/m}"),
            (r"\left( \begin{array} { c c } { a } & { b } \\ { c } & { d } \\ \end{array} \right)", r"\begin{pmatrix}a & b \\ c & d\end{pmatrix}"),
            (r"f ^ { \prime } ( x ) = { a \over b }", r"f'(x) = \frac{a}{b}"),
            (r"{ \bf F } = m { \bf a }", r"\mathbf{F} = m\mathbf{a}"),
            (r"x < - 3 , y = \left\{ \begin{array} { l } 1 \\ 2 \end{array} \right.", r"x < -3,y = \begin{cases}1 \\ 2\end{cases}"),
        ] {
            if limpia(a) != b || limpia(b) != b {
                mal.push(format!("\n{b}\n{}\n{}", limpia(a), limpia(b)));
            }
        }
        assert!(mal.is_empty(), "{}", mal.concat());
    }
    #[test]
    fn lo_roto_no_rompe() {
        for s in ["", "}", "{", r"\", r"\frac", r"\left(", r"\right)", r"\begin{array}", r"\end{x} a", "a^", "^", r"\sqrt[", r"\underset{a}", "&&\\\\", r"\over"] {
            limpia(s);
        }
        limpia(&"{".repeat(9000));
        limpia(&r"\frac{".repeat(3000));
        limpia(&r"\left(^".repeat(3000));
    }
}
