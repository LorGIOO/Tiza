//! Lee fórmulas en LaTeX o escritas en línea. El árbol que sale conserva la forma escrita:
//! nada se simplifica aquí, para poder enseñar después la sustitución de valores.
use crate::expr::*;

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Num(E),
    /// Nombre; `true` si está escrito en redonda (unidades).
    Id(String, bool),
    Txt(String),
    Str(String),
    /// Operadores y relaciones ya normalizados.
    Op(&'static str),
    Abre(char),
    Cierra(char),
    Barra,
    Norma,
    G,
    Gf,
    Sup,
    Sub,
    Amp,
    Fila,
    Prima,
    Cmd(String),
    Ini(String),
    Fin,
}

/// Qué se sabe de un nombre al leer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Que {
    Nada,
    Valor,
    Matriz,
    Funcion,
}
pub type Ctx<'a> = &'a dyn Fn(&str) -> Que;

const GRIEGAS: &[(&str, &str)] = &[
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ϵ"), ("varepsilon", "ε"), ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("vartheta", "ϑ"), ("iota", "ι"), ("kappa", "κ"),
    ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("varpi", "ϖ"), ("rho", "ρ"), ("varrho", "ϱ"), ("sigma", "σ"), ("varsigma", "ς"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "ϕ"),
    ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"), ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"), ("Upsilon", "Υ"), ("Phi", "Φ"),
    ("Psi", "Ψ"), ("Omega", "Ω"), ("partial", "∂"), ("infty", "∞"), ("ell", "ℓ"), ("hbar", "ℏ"),
];
pub fn griega(s: &str) -> Option<&'static str> {
    GRIEGAS.iter().find(|g| g.1 == s).map(|g| g.0)
}
/// Letra griega o símbolo de una orden de LaTeX: «alpha» → «α».
pub fn simbolo(s: &str) -> Option<&'static str> {
    GRIEGAS.iter().find(|g| g.0 == s).map(|g| g.1)
}
const OPS: &[(&str, &str)] = &[
    ("cdot", "·"), ("times", "×"), ("ast", "·"), ("div", "/"), ("pm", "±"), ("le", "≤"), ("leq", "≤"), ("ge", "≥"), ("geq", "≥"), ("ne", "≠"), ("neq", "≠"), ("to", "→"), ("rightarrow", "→"), ("longrightarrow", "→"),
    ("gets", "←"), ("leftarrow", "←"), ("land", "∧"), ("wedge", "∧"), ("lor", "∨"), ("vee", "∨"), ("neg", "¬"), ("lnot", "¬"), ("equiv", "≡"), ("in", "∈"), ("ldots", ".."), ("dots", ".."), ("cdots", ".."), ("approx", "="), ("colon", ":"),
    ("lt", "<"), ("gt", ">"),
];
const MARCAS: &[(&str, char)] = &[("bar", '\u{304}'), ("overline", '\u{304}'), ("vec", '\u{20d7}'), ("hat", '\u{302}'), ("widehat", '\u{302}'), ("tilde", '\u{303}'), ("dot", '\u{307}'), ("ddot", '\u{308}')];
pub fn marca(c: char) -> Option<&'static str> {
    MARCAS.iter().find(|m| m.1 == c).map(|m| m.0)
}
fn letra(c: char) -> bool {
    c.is_alphabetic() && !"²³¹⁰⁴⁵⁶⁷⁸⁹".contains(c)
}

const NO_ASIGNA: &str = "Para definir se escribe sólo «=»: a = 5";
pub fn trocea(s: &str) -> R<Vec<T>> {
    let c: Vec<char> = s.trim().trim_matches('$').chars().collect();
    let mut v: Vec<T> = vec![];
    let mut i = 0;
    let mut prof = 0i32;
    // Dentro de un subíndice la coma separa índices: A_{2,1}.
    let mut llaves: Vec<bool> = vec![];
    // Se puede unir con el nombre anterior sólo si no ha habido nada entre medias.
    let mut pega = false;
    while i < c.len() {
        let x = c[i];
        let sig = c.get(i + 1).copied().unwrap_or(' ');
        let era = pega;
        pega = false;
        if x.is_whitespace() || x == '\u{200b}' {
            i += 1;
            continue;
        }
        if x.is_ascii_digit() || (matches!(x, '.' | ',') && sig.is_ascii_digit() && x == '.' && !matches!(v.last(), Some(T::Num(_)))) {
            // Un índice pegado a un nombre forma parte de él: x1, A2.
            if era && let Some(T::Id(n, _)) = v.last_mut() {
                n.push(x);
                i += 1;
                pega = true;
                continue;
            }
            let mut t = String::new();
            let mut punto = false;
            while i < c.len() {
                let d = c[i];
                let g = c.get(i + 1).copied().unwrap_or(' ');
                if d.is_ascii_digit() {
                    t.push(d);
                } else if !punto && d == '{' && g == ',' && c.get(i + 2) == Some(&'}') && c.get(i + 3).is_some_and(char::is_ascii_digit) {
                    // 3{,}5: coma decimal en LaTeX.
                    t.push('.');
                    punto = true;
                    i += 2;
                } else if !punto && (d == '.' || d == ',' && prof == 0 && !llaves.contains(&true)) && g.is_ascii_digit() {
                    t.push('.');
                    punto = true;
                } else if !punto && d == '.' && g != '.' && !t.is_empty() {
                    punto = true;
                    t.push('.');
                } else {
                    break;
                }
                i += 1;
            }
            let mut k = 0i64;
            if i < c.len() && matches!(c[i], 'e' | 'E') {
                let mut j = i + 1;
                if j < c.len() && matches!(c[j], '+' | '-' | '−') {
                    j += 1;
                }
                if j < c.len() && c[j].is_ascii_digit() {
                    let neg = c[i + 1] == '-' || c[i + 1] == '−';
                    let mut m = String::new();
                    while j < c.len() && c[j].is_ascii_digit() {
                        m.push(c[j]);
                        j += 1;
                    }
                    k = m.parse::<i64>().map_err(|_| "Exponente demasiado grande")?;
                    if k > 5000 {
                        return Err("Exponente demasiado grande".into());
                    }
                    if neg {
                        k = -k;
                    }
                    i = j;
                }
            }
            v.push(T::Num(decimal(&t, k)?));
            continue;
        }
        if letra(x) {
            let mut t = String::new();
            while i < c.len() && letra(c[i]) {
                t.push(c[i]);
                i += 1;
            }
            // μ y Δ se unen al nombre que las sigue.
            if era && let Some(T::Id(n, false)) = v.last_mut() {
                n.push_str(&t);
            } else {
                v.push(T::Id(t, false));
            }
            pega = true;
            continue;
        }
        if x == '\\' {
            if sig == '\\' {
                v.push(T::Fila);
                i += 2;
                continue;
            }
            if !sig.is_ascii_alphabetic() {
                i += 2;
                match sig {
                    '{' => {
                        prof += 1;
                        v.push(T::Abre('{'))
                    }
                    '}' => {
                        prof -= 1;
                        v.push(T::Cierra('}'))
                    }
                    '%' => v.push(T::Id("%".into(), true)),
                    '|' => v.push(T::Norma),
                    '_' => v.push(T::Sub),
                    _ => {}
                }
                continue;
            }
            let st = i + 1;
            i += 1;
            while i < c.len() && c[i].is_ascii_alphabetic() {
                i += 1;
            }
            let cmd: String = c[st..i].iter().collect();
            let grupo = |i: &mut usize| -> String {
                while *i < c.len() && c[*i].is_whitespace() {
                    *i += 1;
                }
                if *i >= c.len() || c[*i] != '{' {
                    let r = c.get(*i).map(char::to_string).unwrap_or_default();
                    *i += 1;
                    return r;
                }
                let (mut p, st) = (0, *i + 1);
                while *i < c.len() {
                    match c[*i] {
                        '{' => p += 1,
                        '}' => p -= 1,
                        _ => {}
                    }
                    *i += 1;
                    if p == 0 {
                        break;
                    }
                }
                c[st..(*i - 1).max(st)].iter().collect()
            };
            if let Some(g) = GRIEGAS.iter().find(|g| g.0 == cmd) {
                v.push(T::Id(g.1.into(), false));
                pega = matches!(cmd.as_str(), "Delta" | "mu");
                if pega {
                    while i < c.len() && c[i] == ' ' {
                        i += 1;
                    }
                }
                continue;
            }
            if let Some(o) = OPS.iter().find(|o| o.0 == cmd) {
                v.push(T::Op(o.1));
                continue;
            }
            if MARCAS.iter().any(|m| m.0 == cmd) {
                let g = grupo(&mut i);
                let m = MARCAS.iter().find(|m| m.0 == cmd).map_or(' ', |m| m.1);
                match trocea(&g)?.as_slice() {
                    [T::Id(n, _)] => v.push(T::Id(format!("{n}{m}"), false)),
                    t => {
                        v.push(T::G);
                        v.extend(t.iter().cloned());
                        v.push(T::Gf);
                    }
                }
                continue;
            }
            match cmd.as_str() {
                "left" | "right" | "bigl" | "bigr" | "big" | "Big" | "Bigl" | "Bigr" | "biggl" | "biggr" | "middle" => {
                    while i < c.len() && c[i].is_whitespace() {
                        i += 1;
                    }
                    let abre = cmd == "left" || cmd.ends_with('l');
                    match c.get(i) {
                        Some('.') => {
                            i += 1;
                            v.push(if abre { T::Abre(' ') } else { T::Cierra(' ') });
                        }
                        Some('|') => {
                            i += 1;
                            v.push(if cmd == "middle" { T::Barra } else if abre { T::Abre('|') } else { T::Cierra('|') });
                        }
                        Some('‖') => {
                            i += 1;
                            v.push(if abre { T::Abre('‖') } else { T::Cierra('‖') });
                        }
                        Some('\\') if c.get(i + 1) == Some(&'V') || c.get(i + 1) == Some(&'|') => {
                            i += if c[i + 1] == '|' { 2 } else { 5 };
                            v.push(if abre { T::Abre('‖') } else { T::Cierra('‖') });
                        }
                        _ => {}
                    }
                }
                "lfloor" => v.push(T::Abre('⌊')),
                "rfloor" => v.push(T::Cierra('⌊')),
                "lceil" => v.push(T::Abre('⌈')),
                "rceil" => v.push(T::Cierra('⌈')),
                "lbrace" => v.push(T::Abre('{')),
                "rbrace" => v.push(T::Cierra('}')),
                "langle" => v.push(T::Abre('⟨')),
                "rangle" => v.push(T::Cierra('⟨')),
                "vert" | "mid" => v.push(T::Barra),
                "Vert" => v.push(T::Norma),
                "prime" => v.push(T::Prima),
                "degree" => v.push(T::Id("°".into(), true)),
                "text" | "textrm" | "mbox" | "textit" | "textbf" => {
                    let g = grupo(&mut i);
                    if let Some(T::Txt(t)) = v.last_mut() {
                        t.push_str(&g);
                    } else {
                        v.push(T::Txt(g));
                    }
                }
                "mathrm" | "mathbf" | "mathit" | "boldsymbol" | "mathsf" | "mathbb" | "mathcal" | "mathscr" | "mathfrak" | "mathtt" | "operatorname" => {
                    let g = grupo(&mut i);
                    let recto = cmd == "mathrm";
                    match trocea(&g)?.as_slice() {
                        [T::Id(n, _)] => {
                            if recto && era && let Some(T::Id(p, true)) = v.last_mut() {
                                p.push_str(n);
                            } else {
                                v.push(T::Id(n.clone(), recto));
                            }
                            pega = recto;
                        }
                        t if recto => v.extend(t.iter().map(|t| if let T::Id(n, _) = t { T::Id(n.clone(), true) } else { t.clone() })),
                        t => {
                            v.push(T::G);
                            v.extend(t.iter().cloned());
                            v.push(T::Gf);
                        }
                    }
                }
                "begin" => {
                    let e = grupo(&mut i);
                    if e == "array" {
                        grupo(&mut i);
                    }
                    prof += 1;
                    v.push(T::Ini(e.trim_end_matches('*').into()));
                }
                "end" => {
                    grupo(&mut i);
                    prof -= 1;
                    v.push(T::Fin);
                }
                "dfrac" | "tfrac" | "cfrac" => v.push(T::Cmd("frac".into())),
                "dbinom" | "tbinom" => v.push(T::Cmd("binom".into())),
                "quad" | "qquad" | "displaystyle" | "textstyle" | "limits" | "nolimits" | "thinspace" | "medspace" | "thickspace" => {}
                "boxed" | "cancel" | "phantom" => {}
                "Re" | "Im" => v.push(T::Id(cmd, false)),
                "top" => v.push(T::Id("T".into(), true)),
                "circ" => v.push(T::Id("°".into(), true)),
                "frac" | "sqrt" | "binom" | "int" | "iint" | "iiint" | "oint" | "sum" | "prod" | "nabla" => v.push(T::Cmd(cmd)),
                "ln" | "log" | "lg" | "exp" | "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "sen" | "tg" | "arcsin" | "arccos" | "arctan" | "sinh" | "cosh" | "tanh" | "coth" | "lim" | "max" | "min" | "det" | "gcd" | "arg" | "dim" | "ker" => v.push(T::Id(cmd, false)),
                _ => v.push(T::Id(cmd, false)),
            }
            continue;
        }
        i += 1;
        // Dos caracteres.
        let dos = match (x, sig) {
            (':', '=') => return Err(NO_ASIGNA.into()),
            ('/', '/') => "//",
            ('=', '=') => "≡",
            ('<', '=') => "≤",
            ('>', '=') => "≥",
            ('!', '=') if c[i + 1..].iter().any(|c| !c.is_whitespace()) => "≠",
            ('<', '>') => "≠",
            ('-', '>') => "→",
            ('<', '-') => "←",
            ('.', '.') => "..",
            ('*', '*') => "**",
            _ => "",
        };
        if !dos.is_empty() {
            i += 1;
            v.push(if dos == "**" { T::Sup } else { T::Op(dos) });
            continue;
        }
        let tk = match x {
            '{' => {
                llaves.push(v.last() == Some(&T::Sub));
                T::G
            }
            '}' => {
                llaves.pop();
                T::Gf
            }
            '(' | '[' => {
                prof += 1;
                T::Abre(x)
            }
            ')' | ']' => {
                prof -= 1;
                T::Cierra(x)
            }
            '^' => T::Sup,
            '_' => T::Sub,
            '&' => T::Amp,
            '\'' | '′' => T::Prima,
            '″' => {
                v.push(T::Prima);
                T::Prima
            }
            '|' => T::Barra,
            '‖' => T::Norma,
            '⌊' | '⌈' | '⟨' => T::Abre(x),
            '⌋' => T::Cierra('⌊'),
            '⌉' => T::Cierra('⌈'),
            '⟩' => T::Cierra('⟨'),
            '+' => T::Op("+"),
            '-' | '−' | '–' => T::Op("-"),
            '*' | '·' | '∗' | '⋅' | '∙' => T::Op("·"),
            '×' => T::Op("×"),
            '/' | '÷' => T::Op("/"),
            '±' => T::Op("±"),
            '=' | '≈' => T::Op("="),
            '≔' => return Err(NO_ASIGNA.into()),
            '≡' => T::Op("≡"),
            '<' => T::Op("<"),
            '>' => T::Op(">"),
            '≤' => T::Op("≤"),
            '≥' => T::Op("≥"),
            '≠' => T::Op("≠"),
            '→' | '⟶' => T::Op("→"),
            '←' | '⟵' => T::Op("←"),
            '∧' => T::Op("∧"),
            '∨' => T::Op("∨"),
            '¬' => T::Op("¬"),
            '∈' => T::Op("∈"),
            '…' | '⋯' => T::Op(".."),
            ',' => T::Op(","),
            ';' => T::Op(";"),
            ':' => T::Op(":"),
            '!' => T::Op("!"),
            '%' => T::Id("%".into(), true),
            '°' | '∘' => T::Id("°".into(), true),
            '∞' => T::Id("∞".into(), false),
            '∂' => T::Id("∂".into(), false),
            '√' => T::Cmd("sqrt".into()),
            '∑' => T::Cmd("sum".into()),
            '∏' => T::Cmd("prod".into()),
            '∫' => T::Cmd("int".into()),
            '∇' => T::Cmd("nabla".into()),
            '⊤' => T::Id("T".into(), true),
            '"' => {
                let st = i;
                while i < c.len() && c[i] != '"' {
                    i += 1;
                }
                let t = c[st..i].iter().collect();
                i += 1;
                T::Str(t)
            }
            '²' | '³' | '¹' | '⁰' | '⁴' | '⁵' | '⁶' | '⁷' | '⁸' | '⁹' => {
                v.push(T::Sup);
                T::Num(n("⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|d| d == x).unwrap_or(0) as i64))
            }
            '~' | '\u{2061}'..='\u{2064}' => continue,
            _ => return Err(format!("Símbolo no reconocido: {x}")),
        };
        v.push(tk);
    }
    // °C escrito como grado seguido de C.
    let mut r: Vec<T> = vec![];
    for t in v {
        if let (Some(T::Id(g, true)), T::Id(u, _)) = (r.last_mut(), &t)
            && g == "°"
            && (u == "C" || u == "F")
        {
            g.push_str(u);
            continue;
        }
        r.push(t);
    }
    Ok(r)
}
fn decimal(t: &str, k: i64) -> R<E> {
    let (a, b) = t.split_once('.').unwrap_or((t, ""));
    if t.len() > 4000 {
        return Err("Número demasiado largo".into());
    }
    let m: num_bigint::BigInt = format!("{a}{b}").parse().map_err(|_| "Número mal escrito")?;
    let e = k - b.len() as i64;
    let p = num_bigint::BigInt::from(10).pow(e.unsigned_abs() as u32);
    Ok(E::Num(if e < 0 { Q::new(m, p) } else { Q::from_integer(m * p) }))
}

/// Nombres de función en varios idiomas → el que usa el motor.
pub fn alias(s: &str) -> Option<&'static str> {
    const A: &[(&str, &[&str])] = &[
        ("sin", &["sen"]), ("cos", &[]), ("tan", &["tg"]), ("sec", &[]), ("csc", &["cosec"]), ("cot", &["cotg", "cotan"]),
        ("asin", &["arcsin", "arcsen", "asen"]), ("acos", &["arccos"]), ("atan", &["arctan", "arctg", "atg"]), ("atan2", &["arctan2"]),
        ("sinh", &["senh"]), ("cosh", &[]), ("tanh", &["tgh"]), ("coth", &[]), ("asinh", &["arcsinh", "asenh", "arsinh"]), ("acosh", &["arccosh", "arcosh"]), ("atanh", &["arctanh", "artanh"]),
        ("ln", &[]), ("log", &["lg", "log10"]), ("log2", &[]), ("exp", &[]), ("sqrt", &["raizc", "raíz"]), ("nthroot", &["raizn"]),
        ("abs", &[]), ("sign", &["signo", "sgn"]), ("floor", &["suelo", "ent"]), ("ceil", &["techo"]), ("round", &["redondea", "redondear"]), ("trunc", &["trunca", "truncar"]),
        ("max", &["máx", "maximo", "máximo"]), ("min", &["mín", "minimo", "mínimo"]), ("mod", &["resto"]), ("quot", &["cociente"]),
        ("factorial", &[]), ("gamma", &["Γ"]), ("beta", &[]), ("erf", &[]), ("erfc", &[]), ("heaviside", &["escalon", "escalón", "Φ_H"]),
        ("Re", &["re", "real"]), ("Im", &["im", "imag"]), ("arg", &["angulo", "ángulo"]), ("conj", &["conjugado"]),
        ("binomial", &["comb", "combin", "nCr"]), ("perm", &["permut", "nPr"]), ("gcd", &["mcd"]), ("lcm", &["mcm"]), ("isprime", &["primo", "esprimo"]), ("primes", &["primos", "factores"]), ("divisors", &["divisores"]),
        ("det", &["determinante"]), ("inv", &["inversa", "inverse"]), ("transpose", &["traspuesta", "transpuesta"]), ("tr", &["traza", "trace"]), ("rank", &["rango", "rg"]), ("rref", &["gauss", "escalonada"]), ("ker", &["nucleo", "núcleo", "nullspace"]),
        ("eigenvals", &["autovalores", "valprop"]), ("eigenvecs", &["autovectores", "vecprop"]), ("charpoly", &["caracteristico", "característico"]), ("lu", &["LU"]), ("chol", &["cholesky"]), ("qr", &["QR"]), ("svd", &["singulares", "SVD"]),
        ("norm", &["norma"]), ("cross", &["cruz", "vectorial"]), ("dot", &["punto", "escalar"]), ("identity", &["identidad", "eye"]), ("diag", &["diagonal"]), ("zeros", &["ceros"]), ("ones", &["unos"]),
        ("rows", &["filas"]), ("cols", &["columnas"]), ("length", &["longitud", "cuenta", "count", "len"]), ("row", &["fila"]), ("col", &["columna"]), ("submatrix", &["submatriz"]), ("augment", &["une", "unir"]), ("stack", &["apila", "apilar"]), ("last", &["ultimo", "último"]),
        ("mean", &["media", "promedio", "average"]), ("median", &["mediana"]), ("mode", &["moda"]), ("stdev", &["desv", "desvest"]), ("stdevp", &["desvp", "desvestp"]), ("var", &["varianza"]), ("varp", &["varianzap"]), ("percentile", &["percentil"]),
        ("corr", &["correlacion", "correlación"]), ("covar", &["covarianza"]), ("slope", &["pendiente"]), ("intercept", &["ordenada"]), ("sum", &["suma"]), ("product", &["producto"]), ("cumsum", &["acumula"]), ("sort", &["ordena", "ordenar"]), ("reverse", &["invierte"]), ("unique", &["unicos", "únicos"]),
        ("linspace", &["reparte"]), ("range", &["serie"]), ("interp", &["interpola", "interpolar", "linterp"]), ("spline", &["cspline"]), ("polyfit", &["ajuste", "ajustar", "regresion", "regresión"]),
        ("dnorm", &["normald"]), ("pnorm", &["normal"]), ("qnorm", &["normalinv"]), ("pt", &["tstudent"]), ("qt", &["tstudentinv"]), ("pchisq", &["chi2"]), ("qchisq", &["chi2inv"]), ("pf", &["fsnedecor"]), ("qf", &["fsnedecorinv"]),
        ("dbinom", &["binomd"]), ("pbinom", &["binomp"]), ("dpois", &["poissond"]), ("ppois", &["poissonp"]), ("dexp", &[]), ("pexp", &["exponencialp"]),
        ("solve", &["resolver", "resuelve"]), ("find", &["hallar", "halla", "encontrar"]), ("minimize", &["minimizar", "minimiza"]), ("maximize", &["maximizar", "maximiza"]), ("root", &["raiz"]), ("lsolve", &["reslineal"]), ("polyroots", &["raicespoli", "raices", "raíces"]),
        ("simplify", &["simplificar", "simplifica"]), ("expand", &["expandir", "desarrollar", "expande"]), ("factor", &["factorizar", "factoriza"]), ("apart", &["parciales", "fracciones"]), ("collect", &["agrupar", "agrupa"]), ("coeffs", &["coeficientes", "coefs"]), ("subs", &["sustituir", "sustituye"]),
        ("taylor", &["series"]), ("diff", &["derivar", "deriva", "derivada"]), ("integrate", &["integrar", "integra", "integral"]), ("limit", &["limite", "límite"]), ("grad", &["gradiente"]), ("jacobian", &["jacobiano", "jacobiana"]), ("hessian", &["hessiana", "hessiano"]),
        ("dsolve", &["edo"]), ("odesolve", &["edonum"]), ("laplace", &[]), ("invlaplace", &["laplaceinv", "ilaplace"]), ("if", &["si"]), ("float", &["decimal", "num"]), ("tail", &[]), ("concat", &["texto"]),
        ("lookup", &["buscarv", "vlookup"]), ("match", &["coincidir"]), ("filter", &["filtra", "filtrar"]), ("map", &["aplica"]), ("SI", &["valorSI"]), ("unit", &["unidad"]),
    ];
    A.iter().find(|(k, v)| *k == s || v.contains(&s)).map(|(k, _)| *k)
}
/// Funciones que se escriben sin paréntesis: sen x.
fn sin_parentesis(f: &str) -> bool {
    matches!(f, "sin" | "cos" | "tan" | "sec" | "csc" | "cot" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "coth" | "asinh" | "acosh" | "atanh" | "ln" | "log" | "log2" | "exp" | "det" | "tr" | "Re" | "Im" | "arg" | "rank" | "dim" | "erf")
}

pub fn f1(s: &str, a: Vec<E>) -> E {
    E::Fn(s.into(), a)
}

pub struct P<'a> {
    pub t: Vec<T>,
    pub i: usize,
    ctx: Ctx<'a>,
    pub(crate) ligadas: Vec<String>,
    /// Lo anterior era un número o una unidad: un nombre pegado se lee como unidad.
    ud: Prev,
    pub avisos: Vec<String>,
    prof: u32,
    /// Dentro de |…|: una barra cierra.
    en_barra: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Prev {
    No,
    Num,
    Ud,
}
type A = R<E>;
impl<'a> P<'a> {
    pub fn new(t: Vec<T>, ctx: Ctx<'a>) -> P<'a> {
        P { t, i: 0, ctx, ligadas: vec![], ud: Prev::No, avisos: vec![], prof: 0, en_barra: false }
    }
    pub fn liga(mut self, v: &[String]) -> P<'a> {
        self.ligadas.extend(v.iter().cloned());
        self
    }
    fn ve(&self) -> Option<&T> {
        self.t.get(self.i)
    }
    fn op(&self, s: &str) -> bool {
        matches!(self.ve(),Some(T::Op(o)) if *o==s)
    }
    fn come(&mut self, s: &str) -> bool {
        let r = self.op(s);
        if r {
            self.i += 1;
        }
        r
    }
    pub fn fin(&self) -> bool {
        self.i >= self.t.len()
    }
    fn sabe(&self, s: &str) -> Que {
        if self.ligadas.iter().any(|l| l == s) { Que::Valor } else { (self.ctx)(s) }
    }
    fn palabra(&self, ps: &[&str]) -> bool {
        match self.ve() {
            Some(T::Txt(t)) => ps.contains(&t.trim().to_lowercase().trim_end_matches(':').trim()),
            // En cursiva sólo se aceptan palabras largas: «y» y «o» son variables corrientes.
            Some(T::Id(t, _)) => t.chars().count() > 1 && ps.contains(&t.as_str()) && self.sabe(t) == Que::Nada,
            _ => false,
        }
    }
    fn come_palabra(&mut self, ps: &[&str]) -> bool {
        let r = self.palabra(ps);
        if r {
            self.i += 1;
        }
        r
    }

    pub fn todo(&mut self) -> A {
        if self.fin() {
            return Err("Falta una expresión".into());
        }
        let e = self.expr()?;
        // a, b, c sueltos forman una lista.
        if self.op(",") || self.op(";") {
            let mut v = vec![e];
            while self.come(",") || self.come(";") {
                self.ud = Prev::No;
                v.push(self.expr()?);
            }
            if !self.fin() {
                return Err(self.sobra());
            }
            return Ok(E::List(v));
        }
        if !self.fin() {
            return Err(self.sobra());
        }
        Ok(e)
    }
    fn sobra(&self) -> String {
        match self.ve() {
            Some(T::Cierra(c)) => format!("Sobra un cierre «{}»", cierre(*c)),
            Some(T::Op(o)) => format!("Falta un término junto a «{o}»"),
            Some(T::Txt(t)) => format!("Texto dentro de la fórmula: «{}»", t.trim()),
            _ => "No se entiende el final de la fórmula".into(),
        }
    }
    pub fn expr(&mut self) -> A {
        self.prof += 1;
        if self.prof > 120 {
            return Err("Fórmula con demasiados niveles".into());
        }
        let r = self.ternario();
        self.prof -= 1;
        r
    }
    /// «a if condición else b», como en Python.
    fn ternario(&mut self) -> A {
        let a = self.disy()?;
        if !self.come_palabra(&["if"]) {
            return Ok(a);
        }
        self.ud = Prev::No;
        let c = self.disy()?;
        let mut v = vec![(a, c)];
        if self.come_palabra(&["else"]) {
            self.ud = Prev::No;
            match self.ternario()? {
                E::Cases(w) => v.extend(w),
                b => v.push((b, E::Bool(true))),
            }
        }
        Ok(E::Cases(v))
    }
    fn disy(&mut self) -> A {
        let mut v = vec![self.conj()?];
        while self.come("∨") || self.come_palabra(&["o", "or", "ó"]) {
            self.ud = Prev::No;
            v.push(self.conj()?);
        }
        Ok(if v.len() == 1 { v.remove(0) } else { E::Or(v) })
    }
    fn conj(&mut self) -> A {
        let mut v = vec![self.nega()?];
        while self.come("∧") || self.come_palabra(&["y", "and", "e"]) {
            self.ud = Prev::No;
            v.push(self.nega()?);
        }
        Ok(if v.len() == 1 { v.remove(0) } else { E::And(v) })
    }
    fn nega(&mut self) -> A {
        if self.come("¬") || self.come_palabra(&["no", "not"]) {
            return Ok(E::Not(self.nega()?.into()));
        }
        self.compara()
    }
    fn compara(&mut self) -> A {
        let a = self.intervalo()?;
        let mut v = vec![];
        let mut izq = a.clone();
        loop {
            let o = match self.ve() {
                Some(T::Op("=" | "≡")) => Op::Ig,
                Some(T::Op("≠")) => Op::Dist,
                Some(T::Op("<")) => Op::Men,
                Some(T::Op("≤")) => Op::MenIg,
                Some(T::Op(">")) => Op::May,
                Some(T::Op("≥")) => Op::MayIg,
                _ => break,
            };
            self.i += 1;
            self.ud = Prev::No;
            let b = self.intervalo()?;
            v.push(E::Rel(o, izq.into(), b.clone().into()));
            izq = b;
        }
        Ok(match v.len() {
            0 => a,
            1 => v.remove(0),
            _ => E::And(v),
        })
    }
    /// a..b, y a, b..c con paso dentro de listas.
    fn intervalo(&mut self) -> A {
        let a = self.suma()?;
        if self.come("..") {
            self.ud = Prev::No;
            let b = self.suma()?;
            return Ok(f1("range", vec![a, b]));
        }
        Ok(a)
    }
    pub fn suma(&mut self) -> A {
        let mut v = vec![];
        let mut s = if self.come("-") {
            -1
        } else {
            self.come("+");
            1
        };
        loop {
            let t = self.producto()?;
            v.push(if s < 0 { f1("neg", vec![t]) } else { t });
            self.ud = Prev::No;
            if self.come("+") {
                s = 1;
            } else if self.come("-") {
                s = -1;
            } else if self.come("±") {
                let t = self.producto()?;
                let a = E::Add(v);
                return Ok(E::List(vec![E::Add(vec![a.clone(), t.clone()]), E::Add(vec![a, f1("neg", vec![t])])]));
            } else {
                break;
            }
        }
        Ok(if v.len() == 1 { v.remove(0) } else { E::Add(v) })
    }
    fn empieza(&self) -> bool {
        match self.ve() {
            Some(T::Num(_) | T::Str(_) | T::Abre(_) | T::G | T::Cmd(_) | T::Ini(_)) => true,
            // 2 in son pulgadas; en «for i in …», no.
            Some(T::Id(s, _)) if s == "in" && self.ud == Prev::Num => true,
            Some(T::Id(..)) => !self.palabra(&["o", "or", "y", "and", "si", "if", "otherwise", "in", "en", "sino", "else"]),
            Some(T::Barra | T::Norma) => !self.en_barra,
            _ => false,
        }
    }
    fn producto(&mut self) -> A {
        let mut r = self.implicito()?;
        loop {
            if self.come("·") {
                let b = self.signo()?;
                r = junta(r, b);
            } else if self.come("×") {
                let b = self.signo()?;
                r = f1("aspa", vec![r, b]);
            } else if self.come("//") {
                let b = self.signo()?;
                r = f1("floor", vec![f1("div", vec![r, b])]);
            } else if self.come("/") {
                let en_ud = self.ud != Prev::No;
                let b = if self.op("-") { self.signo()? } else if en_ud { self.unidad_sola()? } else { self.implicito()? };
                r = f1("div", vec![r, b]);
            } else if self.empieza() {
                // Tras un cociente de unidades puede seguir el producto: 3 kN/m b.
                let b = self.implicito()?;
                r = junta(r, b);
            } else {
                break;
            }
        }
        Ok(r)
    }
    fn signo(&mut self) -> A {
        if self.come("-") {
            return Ok(f1("neg", vec![self.implicito()?]));
        }
        self.come("+");
        self.implicito()
    }
    /// Denominador tras unidades: un solo factor.
    fn unidad_sola(&mut self) -> A {
        let ud = self.ud;
        if matches!(self.ve(), Some(T::Id(..))) { self.potencia() } else {
            self.ud = ud;
            self.implicito()
        }
    }
    fn implicito(&mut self) -> A {
        let mut r = self.potencia()?;
        while self.empieza() {
            let b = self.potencia()?;
            r = junta(r, b);
        }
        Ok(r)
    }
    fn potencia(&mut self) -> A {
        if self.come("-") {
            return Ok(f1("neg", vec![self.potencia()?]));
        }
        let i = self.i;
        let b = self.atomo()?;
        // (2+3) m, \sqrt{9} m, \frac12 m: tras un valor sólo con números también cabe una unidad.
        let cifras = self.ud == Prev::No && self.i > i + 1 && b.simbolos().is_empty() && !b.con_unidades() && self.t[i..self.i].iter().all(|t| !matches!(t, T::Id(..) | T::Ini(_)));
        let ud = if cifras { Prev::Num } else { self.ud };
        let r = self.sufijos(b)?;
        self.ud = ud;
        Ok(r)
    }
    fn sufijos(&mut self, mut b: E) -> A {
        loop {
            match self.ve() {
                Some(T::Sup) => {
                    self.i += 1;
                    // Traspuesta, grados y primas.
                    let t: Vec<T> = self.mira_grupo();
                    match t.as_slice() {
                        [T::Id(s, r)] if s == "T" && (*r || self.sabe("T") == Que::Nada) => {
                            self.salta_grupo();
                            b = f1("transpose", vec![b]);
                            continue;
                        }
                        [T::Id(s, true)] if s == "°" => {
                            self.salta_grupo();
                            if let Some(T::Id(u, _)) = self.ve()
                                && (u == "C" || u == "F")
                            {
                                let u = format!("°{u}");
                                self.i += 1;
                                b = junta(b, f1("ud", vec![E::Str(u)]));
                                continue;
                            }
                            b = junta(b, f1("ud", vec![E::Str("°".into())]));
                            continue;
                        }
                        [T::Op("·")] => {
                            self.salta_grupo();
                            b = f1("conj", vec![b]);
                            continue;
                        }
                        _ => {}
                    }
                    let k = self.exponente()?;
                    b = E::Pow(b.into(), k.into());
                }
                Some(T::Op("!")) => {
                    self.i += 1;
                    b = f1("factorial", vec![b]);
                }
                // v[i], como en Python.
                Some(T::Abre('[')) if matches!(&b, E::Sym(_)) && !matches!(&b, E::Sym(s) if self.sabe(s) == Que::Nada) => {
                    let ix = self.args()?;
                    let mut a = vec![b];
                    a.extend(ix);
                    b = f1("idx", a);
                }
                Some(T::Sub) => {
                    self.i += 1;
                    let ix = self.indices()?;
                    let mut a = vec![b];
                    a.extend(ix);
                    b = f1("idx", a);
                }
                _ => return Ok(b),
            }
        }
    }
    fn exponente(&mut self) -> A {
        let ud = std::mem::replace(&mut self.ud, Prev::No);
        let r = match self.ve() {
            Some(T::G) => self.grupo(),
            Some(T::Op("-")) => {
                self.i += 1;
                Ok(f1("neg", vec![self.exponente()?]))
            }
            Some(T::Op("+")) => {
                self.i += 1;
                self.exponente()
            }
            Some(_) => {
                let b = self.atomo()?;
                if matches!(self.ve(), Some(T::Sup)) { self.sufijos(b) } else { Ok(b) }
            }
            None => Err("Falta el exponente".into()),
        };
        self.ud = ud;
        r
    }
    fn mira_grupo(&self) -> Vec<T> {
        if self.ve() == Some(&T::G) {
            let f = self.cierre_de(self.i);
            self.t[self.i + 1..f].to_vec()
        } else {
            self.ve().cloned().into_iter().collect()
        }
    }
    fn salta_grupo(&mut self) {
        self.i = if self.ve() == Some(&T::G) { self.cierre_de(self.i) + 1 } else { self.i + 1 };
    }
    /// Posición del cierre que corresponde a la apertura en `i`.
    fn cierre_de(&self, i: usize) -> usize {
        let mut p = 0;
        for (j, t) in self.t.iter().enumerate().skip(i) {
            match t {
                T::G | T::Abre(_) | T::Ini(_) => p += 1,
                T::Gf | T::Cierra(_) | T::Fin => {
                    p -= 1;
                    if p <= 0 {
                        return j;
                    }
                }
                _ => {}
            }
        }
        self.t.len()
    }
    fn grupo(&mut self) -> A {
        if self.ve() != Some(&T::G) {
            return self.atomo();
        }
        let f = self.cierre_de(self.i);
        if f >= self.t.len() {
            return Err("Falta cerrar una llave".into());
        }
        if f == self.i + 1 {
            return Err("Hay un hueco vacío".into());
        }
        self.i += 1;
        let barra = std::mem::replace(&mut self.en_barra, false);
        let e = self.expr()?;
        let e = if self.op(",") || self.op(";") {
            let mut v = vec![e];
            while self.come(",") || self.come(";") {
                self.ud = Prev::No;
                v.push(self.expr()?);
            }
            E::List(v)
        } else {
            e
        };
        self.en_barra = barra;
        if self.i != f {
            return Err(self.sobra());
        }
        self.i += 1;
        Ok(e)
    }
    fn indices(&mut self) -> R<Vec<E>> {
        if self.ve() != Some(&T::G) {
            return Ok(vec![self.atomo()?]);
        }
        let f = self.cierre_de(self.i);
        // A_{12} con un solo número de dos cifras se entiende como fila y columna.
        if let [T::Num(k)] = &self.t[self.i + 1..f]
            && let Some(k) = k.entero()
            && (11..=99).contains(&k)
            && k % 10 != 0
        {
            self.i = f + 1;
            return Ok(vec![f1("doble", vec![n(k), n(k / 10), n(k % 10)])]);
        }
        match self.grupo()? {
            E::List(v) => Ok(v),
            e => Ok(vec![e]),
        }
    }
    /// Texto de un subíndice que forma parte del nombre.
    fn sub_nombre(&self) -> Option<(String, usize)> {
        let mut i = self.i + 1;
        let junta = |t: &T| -> Option<String> {
            Some(match t {
                T::Id(s, _) => s.clone(),
                T::Txt(s) | T::Str(s) => s.trim().replace(' ', "_"),
                T::Num(E::Num(q)) => q.to_string(),
                T::Op(",") => ",".into(),
                T::Op("·") => "*".into(),
                T::Op("+") => "+".into(),
                T::Op("-") => "-".into(),
                _ => return None,
            })
        };
        if self.t.get(i)? == &T::G {
            let f = self.cierre_de(i);
            i += 1;
            let mut s = String::new();
            while i < f {
                s.push_str(&junta(&self.t[i])?);
                i += 1;
            }
            return (!s.is_empty()).then_some((s, f + 1));
        }
        Some((junta(self.t.get(i)?)?, i + 1))
    }
    fn args(&mut self) -> R<Vec<E>> {
        let Some(T::Abre(c)) = self.ve().cloned() else { return Ok(vec![]) };
        self.i += 1;
        let barra = std::mem::replace(&mut self.en_barra, false);
        let mut v = vec![];
        if !matches!(self.ve(), Some(T::Cierra(_))) {
            loop {
                self.ud = Prev::No;
                v.push(self.expr()?);
                if !(self.come(",") || self.come(";")) {
                    break;
                }
            }
        }
        self.en_barra = barra;
        self.cierra(c)?;
        Ok(v)
    }
    fn cierra(&mut self, c: char) -> R<()> {
        match self.ve() {
            Some(T::Cierra(_)) => {
                self.i += 1;
                Ok(())
            }
            None => Err(format!("Falta cerrar «{c}»")),
            _ => Err(self.sobra()),
        }
    }
    fn atomo(&mut self) -> A {
        let Some(t) = self.ve().cloned() else { return Err("Falta un término".into()) };
        self.i += 1;
        let previo = std::mem::replace(&mut self.ud, Prev::No);
        match t {
            T::Num(e) => {
                self.ud = Prev::Num;
                Ok(e)
            }
            T::Str(s) => Ok(E::Str(s)),
            T::Id(s, recto) => self.nombre(s, recto, previo),
            T::G => {
                self.i -= 1;
                // {}^… vacío: prefijo sin base.
                if self.t.get(self.i + 1) == Some(&T::Gf) {
                    self.i += 2;
                    if self.empieza() {
                        return self.atomo();
                    }
                    return Err("Hay un hueco vacío".into());
                }
                self.ud = previo;
                let e = self.grupo()?;
                Ok(e)
            }
            T::Abre(c) => {
                self.i -= 1;
                if c == ' ' {
                    // \left. … \right.
                    let v = self.args()?;
                    return Ok(if v.len() == 1 { v.into_iter().next().unwrap_or(E::Undef) } else { E::List(v) });
                }
                if c == '|' {
                    if self.t.get(self.i + 1).is_some_and(|t| matches!(t,T::Ini(e) if matches!(e.as_str(),"matrix"|"array"|"aligned"))) && self.t.get(self.cierre_de(self.i)) == Some(&T::Cierra(' ')) {
                        self.i += 1;
                        let p = self.programa()?;
                        self.cierra(c)?;
                        return Ok(p);
                    }
                }
                // [1, 2; 3, 4]: matriz escrita por filas.
                let fin = self.cierre_de(self.i);
                if c == '[' && crate::hoja::en_nivel(&self.t[self.i + 1..fin.max(self.i + 1).min(self.t.len())], &|t| *t == T::Op(";")).len() > 0 {
                    self.i += 1;
                    let mut filas: Vec<Vec<E>> = vec![vec![]];
                    while self.i < fin {
                        let e = self.expr()?;
                        if let Some(f) = filas.last_mut() {
                            f.push(e);
                        }
                        if self.come(";") {
                            filas.push(vec![]);
                        } else if !self.come(",") && self.i < fin {
                            return Err("No se entiende la matriz".into());
                        }
                    }
                    self.i = fin + 1;
                    self.ud = Prev::No;
                    let n = filas[0].len();
                    if filas.iter().any(|f| f.len() != n) {
                        return Err("Las filas de la matriz no tienen el mismo número de elementos".into());
                    }
                    return Ok(E::Mat(filas.len(), n, filas.into_iter().flatten().collect()));
                }
                let v = self.args()?;
                let uno = v.len() == 1;
                let l = |v: Vec<E>| if uno { v.into_iter().next().unwrap_or(E::Undef) } else { E::List(v) };
                Ok(match c {
                    '|' => f1("barras", vec![l(v)]),
                    '‖' => f1("norm", vec![l(v)]),
                    '⌊' => f1("floor", vec![l(v)]),
                    '⌈' => f1("ceil", vec![l(v)]),
                    '⟨' if v.len() == 2 => f1("dot", v),
                    // [1, 2, 3] es un vector; {1, 2, 3} una lista.
                    '[' if !uno || !matches!(v[0], E::Add(_) | E::Mul(_) | E::Fn(..)) => E::Mat(v.len(), 1, v),
                    '{' => E::List(v),
                    _ if v.is_empty() => return Err("Paréntesis vacío".into()),
                    _ => f1("par", vec![l(v)]),
                })
            }
            T::Barra | T::Norma => {
                let barra = std::mem::replace(&mut self.en_barra, true);
                let e = self.expr()?;
                self.en_barra = barra;
                if self.ve() != Some(&t) {
                    return Err("Falta cerrar el valor absoluto".into());
                }
                self.i += 1;
                Ok(f1(if t == T::Barra { "barras" } else { "norm" }, vec![e]))
            }
            T::Ini(e) => {
                self.i -= 1;
                self.entorno(&e)
            }
            T::Cmd(c) => self.orden(&c, previo),
            T::Op("-") => Ok(f1("neg", vec![self.potencia()?])),
            T::Op(o) => Err(format!("Falta un término junto a «{o}»")),
            T::Txt(t) => Err(format!("Texto dentro de la fórmula: «{}»", t.trim())),
            T::Sup => Err("Falta la base de la potencia".into()),
            T::Cierra(c) => Err(format!("Sobra un cierre «{}»", cierre(c))),
            _ => Err("No se entiende la fórmula".into()),
        }
    }
    fn nombre(&mut self, s: String, recto: bool, previo: Prev) -> A {
        if matches!(s.as_str(), "True" | "False") {
            return Ok(E::Bool(s == "True"));
        }
        if s == "range" && self.sabe(&s) == Que::Nada && matches!(self.ve(), Some(T::Abre('('))) {
            return rango_py(self.args()?);
        }
        if s == "lim" {
            return self.limite();
        }
        // Tras un número, primero unidad: 3 m son tres metros aunque exista una variable m.
        let explicito = matches!(self.i.checked_sub(2).and_then(|i| self.t.get(i)), Some(T::Op(_)));
        let es_ud = crate::unidades::unidad(&s).is_some();
        let sub = self.ve() == Some(&T::Sub);
        if es_ud && !sub {
            let var = self.sabe(&s) != Que::Nada;
            let sola = recto || s.chars().count() > 1 && alias(&s).is_none() || matches!(s.as_str(), "%" | "°");
            // El argumento de una función o la variable de un bucle no son una unidad: sin(2t).
            let param = !recto && self.ligadas.contains(&s);
            let r = !param && match previo {
                Prev::Num if !explicito => true,
                // 12·m son doce metros mientras m no sea una variable.
                Prev::Num if !var => true,
                Prev::Ud if !explicito => true,
                Prev::Ud => recto || !var,
                _ => recto || sola && !var,
            };
            if r {
                if var && !recto {
                    self.avisos.push(format!("«{s}» se ha leído como unidad. Para usar la variable escribe el punto de multiplicar"));
                }
                self.ud = Prev::Ud;
                return Ok(f1("ud", vec![E::Str(s)]));
            }
            if previo == Prev::Ud && var {
                self.avisos.push(format!("«{s}» se ha leído como la variable, no como la unidad"));
            }
        }
        let mut nom = s;
        // Subíndice: parte del nombre, salvo que el nombre sea una matriz conocida.
        if sub && let Some((t, f)) = self.sub_nombre() {
            let todo = format!("{nom}_{t}");
            if nom == "log" {
                self.i += 1;
                let b = self.exponente()?;
                let a = self.argumento("log")?;
                return Ok(f1("logb", vec![a, b]));
            }
            // Dentro de un bloque, v_{i} con i variable del bloque es un elemento.
            let elem = self.ligadas.contains(&nom) && self.t[self.i..f].iter().any(|t| matches!(t, T::Id(x, _) if self.ligadas.contains(x)) || matches!(t, T::Num(_))) && !self.ligadas.contains(&todo);
            if !elem && (self.sabe(&todo) != Que::Nada || self.sabe(&nom) != Que::Matriz) {
                nom = todo;
                self.i = f;
            }
        }
        // Derivadas con prima: f'(x).
        let mut primas = 0;
        let i0 = self.i;
        while self.ve() == Some(&T::Prima) {
            self.i += 1;
            primas += 1;
        }
        if primas == 0 && self.ve() == Some(&T::Sup) {
            let g = {
                self.i += 1;
                let g = self.mira_grupo();
                self.i -= 1;
                g
            };
            if !g.is_empty() && g.iter().all(|t| *t == T::Prima) {
                self.i += 1;
                self.salta_grupo();
                primas = g.len();
            }
        }
        if primas > 0 {
            if self.sabe(&nom) == Que::Funcion && matches!(self.ve(), Some(T::Abre('('))) {
                let a = self.args()?;
                let mut v = vec![E::Str(nom), n(primas as i64)];
                v.extend(a);
                return Ok(f1("prima", v));
            }
            let _ = i0;
            // y', y'' como incógnitas de una ecuación diferencial.
            return Ok(E::Sym(format!("{nom}{}", "'".repeat(primas))));
        }
        let que = self.sabe(&nom);
        if que == Que::Funcion {
            if matches!(self.ve(), Some(T::Abre('('))) {
                let a = self.args()?;
                return Ok(f1("llama", std::iter::once(E::Str(nom)).chain(a).collect()));
            }
            return Ok(E::Sym(nom));
        }
        if que == Que::Nada
            && let Some(f) = alias(&nom)
            && (matches!(self.ve(), Some(T::Abre('('))) || sin_parentesis(f) || matches!(f, "max" | "min"))
        {
            // sen² x y sen⁻¹ x.
            let mut k = None;
            if self.ve() == Some(&T::Sup) {
                self.i += 1;
                k = Some(self.exponente()?);
            }
            if self.fin() && sin_parentesis(f) {
                return Err(format!("Falta el argumento de {nom}"));
            }
            let e = if matches!(self.ve(), Some(T::Abre('('))) { f1(f, self.args()?) } else { f1(f, vec![self.argumento(f)?]) };
            return Ok(match k {
                None => e,
                Some(E::Fn(m, a)) if m == "neg" && a[0].es_uno() && matches!(f, "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh") => {
                    let E::Fn(f, a) = e else { return Ok(E::Undef) };
                    f1(&format!("a{f}"), a)
                }
                Some(k) => E::Pow(e.into(), k.into()),
            });
        }
        if que == Que::Nada {
            if crate::unidades::constante(&nom).is_some() {
                return Ok(E::Sym(nom));
            }
            // Letras juntas: se separan si todas las partes se conocen (ab → a·b).
            if let Some(v) = self.separa(&nom) {
                return Ok(E::Mul(v));
            }
        }
        Ok(E::Sym(nom))
    }
    fn separa(&self, s: &str) -> Option<Vec<E>> {
        let c: Vec<String> = s.chars().map(String::from).collect();
        if !(2..=4).contains(&c.len()) || s.contains('_') {
            return None;
        }
        let ok = |x: &str| self.sabe(x) != Que::Nada || matches!(x, "π" | "e" | "i");
        let liga = c.iter().any(|x| self.ligadas.contains(x));
        (c.iter().all(|x| ok(x)) || liga && c.len() <= 3).then(|| c.iter().map(|x| sym(x)).collect())
    }
    /// Argumento sin paréntesis: llega hasta el siguiente operador o función.
    fn argumento(&mut self, _f: &str) -> A {
        self.ud = Prev::No;
        if self.come("-") {
            return Ok(f1("neg", vec![self.argumento(_f)?]));
        }
        if matches!(self.ve(), Some(T::Abre('('))) {
            let b = self.atomo()?;
            return Ok(if let E::Fn(f, mut a) = b { if f == "par" { a.remove(0) } else { E::Fn(f, a) } } else { b });
        }
        let mut r = self.potencia()?;
        while self.empieza() {
            if let Some(T::Id(s, _)) = self.ve()
                && self.sabe(s) == Que::Nada
                && alias(s).is_some()
            {
                break;
            }
            if self.differencial(self.i).is_some() || matches!(self.ve(), Some(T::Abre(_))) {
                break;
            }
            let b = self.potencia()?;
            r = junta(r, b);
        }
        Ok(r)
    }
    fn limites(&mut self) -> R<(Option<Vec<T>>, Option<E>)> {
        let (mut a, mut b) = (None, None);
        loop {
            if self.ve() == Some(&T::Sub) {
                self.i += 1;
                let g = self.mira_grupo();
                self.salta_grupo();
                if !g.is_empty() {
                    a = Some(g);
                }
            } else if self.ve() == Some(&T::Sup) {
                self.i += 1;
                if self.mira_grupo().is_empty() {
                    self.salta_grupo();
                } else {
                    b = Some(self.exponente()?);
                }
            } else {
                return Ok((a, b));
            }
        }
    }
    pub(crate) fn dentro(&mut self, t: Vec<T>) -> A {
        let mut p = P { t, i: 0, ctx: self.ctx, ligadas: self.ligadas.clone(), ud: Prev::No, avisos: vec![], prof: self.prof, en_barra: false };
        let r = p.todo()?;
        self.avisos.append(&mut p.avisos);
        Ok(r)
    }
    /// ¿Hay un diferencial en la posición `i`? Devuelve la variable y lo que quede delante de la «d».
    fn differencial(&self, i: usize) -> Option<(String, String, usize)> {
        let T::Id(s, _) = self.t.get(i)? else { return None };
        if s == "d" {
            if let Some(T::Id(v, _)) = self.t.get(i + 1) {
                return Some((v.clone(), String::new(), i + 2));
            }
            return None;
        }
        if (self.ctx)(s) != Que::Nada {
            return None;
        }
        let c: Vec<char> = s.chars().collect();
        let k = c.len();
        if k >= 2 && c[k - 2] == 'd' {
            return Some((c[k - 1].to_string(), c[..k - 2].iter().collect(), i + 1));
        }
        None
    }
    /// «xdydx» se parte en x, dy, dx.
    fn separa_diferenciales(&mut self) {
        let mut j = self.i;
        while j < self.t.len() {
            if let T::Id(s, r) = &self.t[j]
                && s.chars().count() > 2
                && self.sabe(s) == Que::Nada
                && crate::unidades::constante(s).is_none()
            {
                let c: Vec<char> = s.chars().collect();
                let mut k = c.len();
                let mut v = vec![];
                while k >= 2 && c[k - 2] == 'd' {
                    v.insert(0, T::Id(c[k - 2..k].iter().collect(), *r));
                    k -= 2;
                }
                if !v.is_empty() {
                    if k > 0 {
                        v.insert(0, T::Id(c[..k].iter().collect(), *r));
                    }
                    let m = v.len();
                    self.t.splice(j..=j, v);
                    j += m;
                    continue;
                }
            }
            j += 1;
        }
    }
    fn orden(&mut self, c: &str, previo: Prev) -> A {
        match c {
            "frac" => {
                if let Some(d) = self.derivada()? {
                    return Ok(d);
                }
                // Tras un número se prueba primero como cociente de unidades: 9,81 m/s².
                let i0 = self.i;
                let av = self.avisos.len();
                if previo != Prev::No {
                    self.ud = previo;
                    let a = self.grupo();
                    self.ud = Prev::Ud;
                    if let Ok(a) = a
                        && let Ok(b) = self.grupo()
                        && (solo_unidades(&a) || a.es_uno())
                        && solo_unidades(&b)
                    {
                        self.ud = Prev::Ud;
                        return Ok(f1("div", vec![a, b]));
                    }
                    self.i = i0;
                    self.avisos.truncate(av);
                }
                self.ud = Prev::No;
                let a = self.grupo()?;
                self.ud = if solo_unidades(&a) { Prev::Ud } else { Prev::No };
                let b = self.grupo()?;
                self.ud = if solo_unidades(&b) && solo_unidades(&a) { Prev::Ud } else { Prev::No };
                Ok(f1("div", vec![a, b]))
            }
            "binom" => {
                let a = self.grupo()?;
                let b = self.grupo()?;
                Ok(f1("binomial", vec![a, b]))
            }
            "sqrt" => {
                let mut k = None;
                if self.ve() == Some(&T::Abre('[')) {
                    let f = self.cierre_de(self.i);
                    let t = self.t[self.i + 1..f].to_vec();
                    self.i = f + 1;
                    if !t.is_empty() {
                        k = Some(self.dentro(t)?);
                    }
                }
                let a = if self.ve() == Some(&T::G) { self.grupo()? } else { self.potencia()? };
                self.ud = Prev::No;
                Ok(match k {
                    None => f1("sqrt", vec![a]),
                    Some(k) => f1("nthroot", vec![a, k]),
                })
            }
            "sum" | "prod" => {
                let (a, b) = self.limites()?;
                let a = a.ok_or("Falta el límite inferior")?;
                let k = a.iter().position(|t| *t == T::Op("=") || *t == T::Op("∈")).ok_or("El límite inferior se escribe i = 1")?;
                let [T::Id(v, _)] = &a[..k] else { return Err("El índice debe ser una variable".into()) };
                let v = v.clone();
                let ini = self.dentro(a[k + 1..].to_vec())?;
                self.ligadas.push(v.clone());
                let f = self.producto();
                self.ligadas.pop();
                let f = f?;
                let op = if c == "sum" { "Sum" } else { "Prod" };
                if a[k] == T::Op("∈") {
                    return Ok(f1(op, vec![f, sym(&v), ini]));
                }
                Ok(f1(op, vec![f, sym(&v), ini, b.ok_or("Falta el límite superior")?]))
            }
            "int" | "iint" | "iiint" | "oint" => {
                let (a, b) = self.limites()?;
                let veces = match c {
                    "iint" => 2,
                    "iiint" => 3,
                    _ => 1,
                };
                self.separa_diferenciales();
                // Busca el diferencial que cierra esta integral.
                let (mut p, mut anid, mut hallado) = (0, 0, None);
                for j in self.i..self.t.len() {
                    match &self.t[j] {
                        T::G | T::Abre(_) | T::Ini(_) => p += 1,
                        T::Gf | T::Cierra(_) | T::Fin => {
                            p -= 1;
                            if p < 0 {
                                break;
                            }
                        }
                        T::Cmd(c) if c == "int" && p == 0 => anid += 1,
                        T::Id(..) if p == 0 => {
                            if let Some(d) = self.differencial(j) {
                                if anid == 0 {
                                    hallado = Some((j, d));
                                    break;
                                }
                                anid -= 1;
                            }
                        }
                        _ => {}
                    }
                }
                let (f, vs) = if let Some((j, (v, resto, fin))) = hallado {
                    let mut t = self.t[self.i..j].to_vec();
                    if !resto.is_empty() {
                        t.push(T::Id(resto, false));
                    }
                    let mut vs = vec![v];
                    self.i = fin;
                    while vs.len() < veces
                        && let Some((v, _, fin)) = self.differencial(self.i)
                    {
                        vs.push(v);
                        self.i = fin;
                    }
                    let m = self.ligadas.len();
                    self.ligadas.extend(vs.iter().cloned());
                    let f = if t.is_empty() { Ok(n(1)) } else { self.dentro(t) };
                    self.ligadas.truncate(m);
                    (f?, vs)
                } else {
                    // ∫ dx/x: el diferencial está dentro de la fracción.
                    let mut v = None;
                    for j in self.i..self.t.len() {
                        if let Some((w, r, f)) = self.differencial(j)
                            && r.is_empty()
                        {
                            v = Some((w, j, f));
                            break;
                        }
                    }
                    let (w, j, f) = v.ok_or("Falta el diferencial, por ejemplo dx")?;
                    self.t.splice(j..f, [T::Num(n(1))]);
                    self.ligadas.push(w.clone());
                    let f = self.producto();
                    self.ligadas.pop();
                    (f?, vec![w])
                };
                self.ud = Prev::No;
                let mut r = f;
                let lim = match (a, b) {
                    (Some(a), Some(b)) => Some((self.dentro(a)?, b)),
                    (None, None) => None,
                    _ => return Err("Falta un límite de integración".into()),
                };
                for v in vs {
                    let mut x = vec![r, sym(&v)];
                    if let Some((a, b)) = &lim {
                        x.push(a.clone());
                        x.push(b.clone());
                    }
                    r = f1("Int", x);
                }
                Ok(r)
            }
            "nabla" => {
                let a = self.argumento("grad")?;
                Ok(f1("grad", vec![a]))
            }
            _ => Err(format!("No se puede calcular «{c}»")),
        }
    }
    /// \frac{d}{dx}, \frac{d^2 f}{dx^2}, \frac{\partial f}{\partial x}.
    fn derivada(&mut self) -> R<Option<E>> {
        if self.ve() != Some(&T::G) {
            return Ok(None);
        }
        let f1_ = self.cierre_de(self.i);
        let num = self.t[(self.i + 1).min(f1_)..f1_].to_vec();
        if self.t.get(f1_ + 1) != Some(&T::G) {
            return Ok(None);
        }
        let f2 = self.cierre_de(f1_ + 1);
        let den = self.t[(f1_ + 2).min(f2)..f2].to_vec();
        let mut resto: Vec<T>;
        match num.first() {
            Some(T::Id(s, _)) if s == "d" || s == "∂" => resto = num[1..].to_vec(),
            Some(T::Id(s, _)) if s.starts_with(['d', '∂']) && s.chars().count() > 1 && (self.ctx)(s) == Que::Nada => {
                resto = num.clone();
                resto[0] = T::Id(s.chars().skip(1).collect(), false);
            }
            _ => return Ok(None),
        }
        let pot = |t: &[T]| -> Option<(i64, usize)> {
            if t.first() != Some(&T::Sup) {
                return Some((1, 0));
            }
            match (t.get(1)?, t.get(2), t.get(3)) {
                (T::Num(k), _, _) => Some((k.entero()?, 2)),
                (T::G, Some(T::Num(k)), Some(T::Gf)) => Some((k.entero()?, 4)),
                _ => None,
            }
        };
        let Some((k, s)) = pot(&resto) else { return Ok(None) };
        resto.drain(..s);
        // Denominador: dx, dx^2, ∂x∂y.
        let mut vs: Vec<(String, i64)> = vec![];
        let mut j = 0;
        while j < den.len() {
            let v = match &den[j] {
                T::Id(s, _) if (s == "d" || s == "∂") && matches!(den.get(j + 1), Some(T::Id(..))) => {
                    j += 1;
                    let T::Id(v, _) = &den[j] else { return Ok(None) };
                    v.clone()
                }
                T::Id(s, _) if s.starts_with(['d', '∂']) && s.chars().count() > 1 => s.chars().skip(1).collect(),
                _ => return Ok(None),
            };
            j += 1;
            let Some((m, s)) = pot(&den[j..]) else { return Ok(None) };
            j += s;
            vs.push((v, m));
        }
        if vs.is_empty() || vs.iter().map(|v| v.1).sum::<i64>() != k {
            return Ok(None);
        }
        self.i = f2 + 1;
        let m = self.ligadas.len();
        self.ligadas.extend(vs.iter().map(|v| v.0.clone()));
        let f = if resto.is_empty() { self.producto() } else { self.dentro(resto) };
        self.ligadas.truncate(m);
        let mut r = f?;
        for (v, k) in vs {
            r = f1("Diff", vec![r, sym(&v), n(k)]);
        }
        Ok(Some(r))
    }
    fn limite(&mut self) -> A {
        let (a, _) = self.limites()?;
        let a = a.ok_or("Falta hacia dónde tiende la variable")?;
        let k = a.iter().position(|t| *t == T::Op("→")).ok_or("Escribe el límite como x → a")?;
        let [T::Id(v, _)] = &a[..k] else { return Err("El límite necesita una variable".into()) };
        let mut d = a[k + 1..].to_vec();
        // Lateral: 0^{+}, 0^-.
        let mut lado = 0;
        let sin_llaves: Vec<&T> = d.iter().filter(|t| !matches!(t, T::G | T::Gf)).collect();
        if let [.., T::Sup, T::Op(s)] = sin_llaves.as_slice()
            && (*s == "+" || *s == "-")
        {
            lado = if *s == "+" { 1 } else { -1 };
            let p = d.iter().rposition(|t| *t == T::Sup).unwrap_or(d.len());
            d.truncate(p);
        }
        let a = if d.first() == Some(&T::Op("+")) { self.dentro(d[1..].to_vec())? } else { self.dentro(d)? };
        self.ligadas.push(v.clone());
        let f = self.producto();
        self.ligadas.pop();
        Ok(f1("Lim", vec![f?, sym(v), a, n(lado)]))
    }
    fn entorno(&mut self, e: &str) -> A {
        self.i += 1;
        let mut fil: Vec<Vec<Vec<T>>> = vec![vec![vec![]]];
        let mut p = 0;
        loop {
            let Some(t) = self.ve().cloned() else { return Err("Falta cerrar la matriz".into()) };
            self.i += 1;
            match &t {
                T::G | T::Abre(_) | T::Ini(_) => p += 1,
                T::Gf | T::Cierra(_) => p -= 1,
                T::Fin if p == 0 => break,
                T::Fin => p -= 1,
                T::Amp if p == 0 => {
                    if let Some(f) = fil.last_mut() {
                        f.push(vec![]);
                    }
                    continue;
                }
                T::Fila if p == 0 => {
                    fil.push(vec![vec![]]);
                    continue;
                }
                _ => {}
            }
            if let Some(c) = fil.last_mut().and_then(|f| f.last_mut()) {
                c.push(t);
            }
        }
        fil.retain(|f| f.iter().any(|c| !c.is_empty()));
        if fil.is_empty() {
            return Err("La matriz está vacía".into());
        }
        if e == "prog" {
            return Ok(E::Prog(self.ordenes(fil.into_iter().map(|f| f.into_iter().flatten().collect()).collect())?));
        }
        if e == "cases" {
            let mut v = vec![];
            for f in fil {
                let mut c = f.into_iter();
                let val = c.next().unwrap_or_default();
                let mut cond: Vec<T> = c.flatten().collect();
                let mut val = val;
                // Sin columna de condición: «valor si condición» en la misma celda.
                if cond.is_empty()
                    && let Some(k) = val.iter().position(|t| matches!(t,T::Txt(s) if es_si(s)||es_otro(s)) || matches!(t,T::Id(s,_) if matches!(s.as_str(),"if"|"si"|"otherwise")))
                {
                    cond = val.split_off(k);
                }
                if matches!(val.last(), Some(T::Op("," | ";"))) {
                    val.pop();
                }
                let a = self.dentro(val)?;
                let otro = match cond.first() {
                    None => true,
                    Some(T::Txt(s)) if es_otro(s) => true,
                    Some(T::Id(s, _)) if matches!(s.as_str(), "otherwise" | "else" | "sino") => true,
                    _ => false,
                };
                if otro {
                    v.push((a, E::Bool(true)));
                    continue;
                }
                if matches!(cond.first(),Some(T::Txt(s)) if es_si(s)) || matches!(cond.first(),Some(T::Id(s,_)) if s=="if"||s=="si") {
                    cond.remove(0);
                }
                v.push((a, self.dentro(cond)?));
            }
            return Ok(E::Cases(v));
        }
        let c = fil.iter().map(Vec::len).max().unwrap_or(1);
        if fil.iter().any(|f| f.len() != c) {
            return Err("Las filas de la matriz tienen distinto número de columnas".into());
        }
        let r = fil.len();
        let mut v = vec![];
        for f in fil {
            for x in f {
                if x.is_empty() {
                    return Err("La matriz tiene huecos vacíos".into());
                }
                v.push(self.dentro(x)?);
            }
        }
        let m = E::Mat(r, c, v);
        Ok(match e {
            "vmatrix" => f1("det", vec![m]),
            "Vmatrix" => f1("norm", vec![m]),
            _ => m,
        })
    }
    fn programa(&mut self) -> A {
        self.t[self.i] = T::Ini("prog".into());
        self.entorno("prog")
    }
    fn ordenes(&mut self, filas: Vec<Vec<T>>) -> R<Vec<Orden>> {
        let mut out: Vec<Orden> = vec![];
        let mut it = filas.into_iter().filter(|f| !f.is_empty()).peekable();
        // Las variables que se asignan dentro quedan conocidas para el resto del bloque.
        let m = self.ligadas.len();
        while let Some(f) = it.next() {
            let o = self.linea(f, &mut || it.next(), &mut out)?;
            out.extend(o);
        }
        self.ligadas.truncate(m);
        Ok(out)
    }
    fn cuerpo(&mut self, t: Vec<T>, sig: &mut dyn FnMut() -> Option<Vec<T>>) -> R<Vec<Orden>> {
        let t = if matches!(t.first(), Some(T::Op(":" | ","))) { t[1..].to_vec() } else { t };
        let t = if t.is_empty() { sig().ok_or("Falta el cuerpo del bloque")? } else { t };
        // Bloque con barra propia.
        if let [T::Abre('|'), T::Ini(_), ..] = t.as_slice() {
            let mut p = P { t, i: 0, ctx: self.ctx, ligadas: self.ligadas.clone(), ud: Prev::No, avisos: vec![], prof: self.prof + 1, en_barra: false };
            let e = p.atomo()?;
            self.ligadas = p.ligadas;
            return Ok(if let E::Prog(v) = e { v } else { vec![Orden::Expr(e)] });
        }
        let mut otros = vec![];
        self.linea(t, sig, &mut otros)
    }
    pub(crate) fn linea(&mut self, t: Vec<T>, sig: &mut dyn FnMut() -> Option<Vec<T>>, antes: &mut [Orden]) -> R<Vec<Orden>> {
        let clave = match t.first() {
            Some(T::Txt(s)) => s.trim().trim_end_matches(':').to_lowercase(),
            Some(T::Id(s, _)) if matches!(s.as_str(), "for" | "while" | "if" | "return" | "break" | "continue" | "para" | "mientras" | "devolver" | "si" | "else" | "elif" | "sino" | "otherwise") && (self.ctx)(s) == Que::Nada => s.clone(),
            _ => String::new(),
        };
        let resto = |k: usize| t[k.min(t.len())..].to_vec();
        // La cabecera acaba en «:», en «&»… o donde empieza un bloque con barra.
        let corta = |t: Vec<T>| -> (Vec<T>, Vec<T>) {
            let mut p = 0;
            for (i, x) in t.iter().enumerate() {
                match x {
                    T::Op(":") if p == 0 => return (t[..i].to_vec(), t[i + 1..].to_vec()),
                    T::Abre('|') if p == 0 && matches!(t.get(i + 1), Some(T::Ini(_))) => return (t[..i].to_vec(), t[i..].to_vec()),
                    T::G | T::Abre(_) | T::Ini(_) => p += 1,
                    T::Gf | T::Cierra(_) | T::Fin => p -= 1,
                    _ => {}
                }
            }
            (t, vec![])
        };
        match clave.as_str() {
            "para" | "for" | "para cada" => {
                let (c, b) = corta(resto(1));
                let k = c.iter().position(|t| *t == T::Op("∈") || *t == T::Op("=") || matches!(t,T::Id(s,_) if s=="in"||s=="en")).ok_or("Escribe «for i in 1..n:»")?;
                let [T::Id(v, _)] = &c[..k] else { return Err("El contador debe ser una variable".into()) };
                let r = self.dentro(c[k + 1..].to_vec())?;
                self.ligadas.push(v.clone());
                let b = self.cuerpo(b, sig)?;
                Ok(vec![match r {
                    E::Fn(f, a) if f == "range" && a.len() == 2 => Orden::Para(v.clone(), a[0].clone(), a[1].clone(), n(1), b),
                    E::List(mut a) if a.len() == 2 && matches!(&a[1],E::Fn(f,_) if f=="range") => {
                        // 1, 3..9 da el paso con los dos primeros valores.
                        let E::Fn(_, g) = a.remove(1) else { return Err("Rango no válido".into()) };
                        let ini = a.remove(0);
                        let paso = E::Add(vec![g[0].clone(), f1("neg", vec![ini.clone()])]);
                        Orden::Para(v.clone(), ini, g[1].clone(), paso, b)
                    }
                    r => Orden::Recorre(v.clone(), r, b),
                }])
            }
            "mientras" | "while" => {
                let (c, b) = corta(resto(1));
                let c = self.dentro(c)?;
                Ok(vec![Orden::Mientras(c, self.cuerpo(b, sig)?)])
            }
            "si" | "if" => {
                let (c, b) = corta(resto(1));
                let c = self.dentro(c)?;
                Ok(vec![Orden::Si(vec![(c, self.cuerpo(b, sig)?)], vec![])])
            }
            "si no, si" | "sino si" | "si no si" | "elif" | "else if" => {
                let (c, b) = corta(resto(1));
                let c = self.dentro(c)?;
                let b = self.cuerpo(b, sig)?;
                match antes.last_mut() {
                    Some(Orden::Si(v, _)) => v.push((c, b)),
                    _ => return Err("«elif» sin un «if» delante".into()),
                }
                Ok(vec![])
            }
            "si no" | "sino" | "else" | "otherwise" | "en otro caso" => {
                let (_, b) = corta(resto(0));
                let b = if b.is_empty() { resto(1) } else { b };
                let b = self.cuerpo(b, sig)?;
                match antes.last_mut() {
                    Some(Orden::Si(_, o)) => *o = b,
                    _ => return Err("«else» sin un «if» delante".into()),
                }
                Ok(vec![])
            }
            "devolver" | "devuelve" | "return" => Ok(vec![Orden::Devuelve(self.dentro(resto(1))?)]),
            "salir" | "break" => Ok(vec![Orden::Corta]),
            "seguir" | "continue" | "continuar" => Ok(vec![Orden::Sigue]),
            _ => {
                let mut p = 0;
                for (i, x) in t.iter().enumerate() {
                    match x {
                        T::Op("←" | "=") if p == 0 => {
                            // x += 1, x *= 2…
                            let suma = match t.get(i.wrapping_sub(1)) {
                                Some(T::Op(o @ ("+" | "-" | "·" | "/"))) if i > 1 => Some(*o),
                                _ => None,
                            };
                            let l = &t[..i - usize::from(suma.is_some() && i > 0)];
                            // Nombre nuevo o elemento v_i.
                            let (nom, ix) = objetivo(l, self)?;
                            let mut b = self.dentro(t[i + 1..].to_vec())?;
                            if let Some(o) = suma {
                                let a = self.dentro(l.to_vec())?;
                                b = match o {
                                    "+" => E::Add(vec![a, b]),
                                    "-" => E::Add(vec![a, f1("neg", vec![b])]),
                                    "/" => f1("div", vec![a, b]),
                                    _ => junta(a, b),
                                };
                            }
                            if !self.ligadas.contains(&nom) {
                                self.ligadas.push(nom.clone());
                            }
                            let d = if ix.is_empty() { sym(&nom) } else { f1("idx", std::iter::once(sym(&nom)).chain(ix).collect()) };
                            return Ok(vec![Orden::Asigna(d, b)]);
                        }
                        // «valor si condición» en una línea.
                        T::Txt(s) if p == 0 && i > 0 && es_si(s) => {
                            let mut otros = vec![];
                            let a = self.linea(t[..i].to_vec(), sig, &mut otros)?;
                            let c = self.dentro(t[i + 1..].to_vec())?;
                            return Ok(vec![Orden::Si(vec![(c, a)], vec![])]);
                        }
                        T::G | T::Abre(_) | T::Ini(_) => p += 1,
                        T::Gf | T::Cierra(_) | T::Fin => p -= 1,
                        _ => {}
                    }
                }
                Ok(vec![Orden::Expr(self.dentro(t)?)])
            }
        }
    }
}
/// Lado izquierdo de una asignación: nombre e índices.
pub fn objetivo(l: &[T], p: &mut P) -> R<(String, Vec<E>)> {
    let Some(T::Id(s, _)) = l.first() else { return Err("A la izquierda va el nombre de una variable".into()) };
    if l.len() == 1 {
        return Ok((s.clone(), vec![]));
    }
    // v[i] = …
    if let [_, T::Abre('['), .., T::Cierra(']')] = l {
        let mut q = P { t: l.to_vec(), i: 1, ctx: p.ctx, ligadas: p.ligadas.clone(), ud: Prev::No, avisos: vec![], prof: 0, en_barra: false };
        let ix = q.args()?;
        if q.fin() {
            return Ok((s.clone(), ix));
        }
    }
    if l[1] == T::Sub {
        let mut q = P { t: l.to_vec(), i: 1, ctx: p.ctx, ligadas: p.ligadas.clone(), ud: Prev::No, avisos: vec![], prof: 0, en_barra: false };
        if let Some((t, f)) = q.sub_nombre()
            && f == l.len()
        {
            let todo = format!("{s}_{t}");
            let ligado = l[2..].iter().any(|t| matches!(t,T::Id(x,_) if p.ligadas.contains(x)));
            if !(p.ligadas.contains(s) || ligado || p.sabe(s) == Que::Matriz) {
                return Ok((todo, vec![]));
            }
        }
        q.i = 2;
        let ix = q.indices()?;
        if q.fin() {
            return Ok((s.clone(), ix.into_iter().flat_map(|e| if let E::Fn(f, a) = &e && f == "doble" { a[1..].to_vec() } else { vec![e] }).collect()));
        }
    }
    Err("A la izquierda va el nombre de una variable".into())
}
/// range(n), range(a, b) y range(a, b, paso): el final no entra, como en Python.
fn rango_py(mut a: Vec<E>) -> A {
    let mas = |e: &E, k: i64| match e.entero() {
        Some(v) => n(v + k),
        None => E::Add(vec![e.clone(), if k < 0 { f1("neg", vec![n(-k)]) } else { n(k) }]),
    };
    Ok(match a.len() {
        1 => f1("range", vec![n(0), mas(&a[0], -1)]),
        2 => f1("range", vec![a[0].clone(), mas(&a[1], -1)]),
        3 => {
            let p = a.remove(2);
            let baja = matches!(&p, E::Fn(f, _) if f == "neg");
            let fin = mas(&a[1], if baja { 1 } else { -1 });
            E::List(vec![a[0].clone(), f1("range", vec![E::Add(vec![a[0].clone(), p]), fin])])
        }
        _ => return Err("range(inicio, fin, paso)".into()),
    })
}
fn es_si(s: &str) -> bool {
    matches!(s.trim().to_lowercase().trim_end_matches(':'), "si" | "if" | "para" | "cuando" | "for" | "when")
}
fn es_otro(s: &str) -> bool {
    matches!(s.trim().to_lowercase().trim_end_matches(['.', ':']), "en otro caso" | "otro caso" | "si no" | "sino" | "otherwise" | "else" | "en caso contrario" | "resto")
}
fn cierre(c: char) -> char {
    match c {
        '⌊' => '⌋',
        '⌈' => '⌉',
        '⟨' => '⟩',
        c => c,
    }
}
fn junta(a: E, b: E) -> E {
    let mut v = if let E::Mul(v) = a { v } else { vec![a] };
    v.push(b);
    E::Mul(v)
}
pub fn solo_unidades(e: &E) -> bool {
    match e {
        E::Fn(f, a) => match f.as_str() {
            "ud" => true,
            "div" => (solo_unidades(&a[0]) || a[0].es_uno()) && solo_unidades(&a[1]),
            "par" => solo_unidades(&a[0]),
            _ => false,
        },
        E::Mul(v) => v.iter().all(solo_unidades),
        E::Pow(b, _) => solo_unidades(b),
        _ => false,
    }
}
