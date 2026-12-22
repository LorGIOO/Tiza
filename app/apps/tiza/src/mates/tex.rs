//! Las fórmulas se guardan en LaTeX: aquí se leen y se escriben.
use super::arbol::{Clase, Fila, Limites, Nodo, Pieza, Quebrado, Tabla, Tachadura, Tapa, Trazado, clase_de, traza};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Nombre y signo, alternados. Si un signo tiene varios nombres, se escribe el primero.
const SIGNOS: &str = "
alpha α beta β gamma γ delta δ epsilon ϵ varepsilon ε zeta ζ eta η theta θ vartheta ϑ iota ι kappa κ lambda λ mu μ nu ν xi ξ
pi π varpi ϖ rho ρ varrho ϱ sigma σ varsigma ς tau τ upsilon υ phi ϕ varphi φ chi χ psi ψ omega ω
Gamma Γ Delta Δ Theta Θ Lambda Λ Xi Ξ Pi Π Sigma Σ Upsilon Υ Phi Φ Psi Ψ Omega Ω
infty ∞ partial ∂ nabla ∇ hbar ℏ ell ℓ Re ℜ Im ℑ wp ℘ aleph ℵ emptyset ∅ varnothing ∅ degree ° prime ′ square □ triangle △ angle ∠
forall ∀ exists ∃ nexists ∄ neg ¬ lnot ¬ top ⊤ perp ⊥ bot ⊥ therefore ∴ because ∵
times × cdot · div ÷ pm ± mp ∓ ast ∗ star ⋆ circ ∘ bullet ∙ oplus ⊕ ominus ⊖ otimes ⊗ oslash ⊘ odot ⊙
wedge ∧ land ∧ vee ∨ lor ∨ cap ∩ cup ∪ setminus ∖
le ≤ leq ≤ ge ≥ geq ≥ neq ≠ ne ≠ ll ≪ gg ≫ approx ≈ equiv ≡ sim ∼ simeq ≃ cong ≅ propto ∝ doteq ≐
prec ≺ succ ≻ preceq ⪯ succeq ⪰ vdash ⊢ dashv ⊣ models ⊨ parallel ∥
in ∈ notin ∉ ni ∋ subset ⊂ supset ⊃ subseteq ⊆ supseteq ⊇ subsetneq ⊊ supsetneq ⊋
to → rightarrow → leftarrow ← gets ← leftrightarrow ↔ Rightarrow ⇒ Leftarrow ⇐ Leftrightarrow ⇔ uparrow ↑ downarrow ↓
implies ⟹ iff ⟺ mapsto ↦ longrightarrow ⟶ longleftarrow ⟵ rightleftharpoons ⇌ rightleftarrows ⇄
ldots … dots … cdots ⋯ vdots ⋮ ddots ⋱ mid | vert | Vert ‖ colon :
langle ⟨ rangle ⟩ lfloor ⌊ rfloor ⌋ lceil ⌈ rceil ⌉ lbrace { rbrace }
";
const GRANDES: &str = "sum ∑ prod ∏ coprod ∐ bigcup ⋃ bigcap ⋂ bigwedge ⋀ bigvee ⋁ bigoplus ⨁ bigotimes ⨂ bigodot ⨀ biguplus ⨄ bigsqcup ⨆ \
int ∫ iint ∬ iiint ∭ oint ∮ oiint ∯ oiiint ∰";
const ACENTOS: &str = "hat ^ widehat ^ check ˇ widecheck ˇ bar ¯ tilde ~ widetilde ~ dot ˙ ddot ¨ dddot ⃛ vec → acute ´ grave ` breve ˘ widebreve ˘ mathring ˚";
const FLECHAS: &str = "xrightarrow → xleftarrow ← xleftrightarrow ↔ xRightarrow ⇒ xLeftarrow ⇐ xLeftrightarrow ⇔ xrightleftharpoons ⇌ xmapsto ↦";
/// Funciones que tienen su orden en LaTeX.
const FUNCIONES: &str = "sin cos tan cot sec csc arcsin arccos arctan sinh cosh tanh coth sech csch exp ln log lg erf \
max min lim limsup liminf mod gcd lcm det sgn deg dim arg inf sup ker hom tr Pr";
/// No se reconocen al teclearlas: casi siempre son otra cosa.
const DUDOSAS: &str = "deg dim arg inf sup ker hom tr Pr";
/// Nombres españoles que sí se reconocen.
const ESPANOLAS: &str = "sen tg arcsen arctg";

struct Nombres {
    signo: HashMap<&'static str, char>,
    nombre: HashMap<char, &'static str>,
}
impl Nombres {
    fn de(s: &'static str) -> Nombres {
        let mut n = Nombres { signo: HashMap::new(), nombre: HashMap::new() };
        let mut p = s.split_whitespace();
        while let (Some(k), Some(v)) = (p.next(), p.next().and_then(|v| v.chars().next())) {
            n.signo.insert(k, v);
            n.nombre.entry(v).or_insert(k);
        }
        n
    }
}
struct Tablas {
    signos: Nombres,
    grandes: Nombres,
    acentos: Nombres,
    flechas: Nombres,
    funciones: HashSet<&'static str>,
    tecleadas: HashSet<&'static str>,
}
fn tablas() -> &'static Tablas {
    static T: OnceLock<Tablas> = OnceLock::new();
    T.get_or_init(|| {
        let dudosas: HashSet<&str> = DUDOSAS.split_whitespace().collect();
        Tablas {
            signos: Nombres::de(SIGNOS),
            grandes: Nombres::de(GRANDES),
            acentos: Nombres::de(ACENTOS),
            flechas: Nombres::de(FLECHAS),
            funciones: FUNCIONES.split_whitespace().collect(),
            tecleadas: FUNCIONES.split_whitespace().filter(|f| !dudosas.contains(f)).chain(ESPANOLAS.split_whitespace()).collect(),
        }
    })
}
/// Cómo se llama un signo en LaTeX, o el propio signo si no tiene nombre.
pub(crate) fn nombre(s: &str) -> String {
    s.chars().last().and_then(|c| tablas().signos.nombre.get(&c)).map_or_else(|| s.to_string(), |n| format!("\\{n}"))
}
/// ¿Es el nombre de una función que se reconoce al escribirla?
pub(crate) fn es_funcion(s: &str) -> bool {
    tablas().tecleadas.contains(s)
}
pub(crate) fn es_integral(c: char) -> bool {
    ('∫'..='∳').contains(&c)
}

// ---------------------------------------------------------------- lectura
/// Lee una fórmula. Nunca falla: lo que no entiende lo deja como está o lo pasa por alto.
pub(crate) fn lee(s: &str) -> Fila {
    let mut s = s.trim();
    for (a, b) in [("$$", "$$"), ("$", "$"), ("\\[", "\\]")] {
        s = s.strip_prefix(a).unwrap_or(s);
        s = s.strip_suffix(b).filter(|x| !x.ends_with('\\')).unwrap_or(s).trim();
    }
    let mut l = Lector { c: s.chars().collect(), i: 0, texto: false };
    let mut f = l.fila();
    // Una llave o un «&» sueltos no cortan la fórmula.
    while l.i < l.c.len() {
        l.salta_tope();
        f.extend(l.fila());
    }
    repasa(&mut f);
    f
}
struct Lector {
    c: Vec<char>,
    i: usize,
    /// Dentro de `\text`: los espacios cuentan.
    texto: bool,
}
impl Lector {
    fn mira(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn blancos(&mut self) {
        while self.mira().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }
    fn come(&mut self, c: char) -> bool {
        self.blancos();
        let si = self.mira() == Some(c);
        self.i += usize::from(si);
        si
    }
    /// Orden que empieza en el cursor, sin gastarla: `\frac` → `frac`, `\\` → `\`.
    fn orden(&self) -> Option<String> {
        if self.mira() != Some('\\') {
            return None;
        }
        let r = &self.c[self.i + 1..];
        let n = r.iter().take_while(|c| c.is_ascii_alphabetic()).count().max(1).min(r.len());
        Some(r[..n].iter().collect())
    }
    /// Fin de la fila: cierre de grupo, celda, renglón, `\right` o `\end`.
    fn tope(&self) -> bool {
        match self.mira() {
            None | Some('}' | '&') => true,
            Some('\\') => matches!(self.orden().as_deref(), None | Some("" | "\\" | "right" | "end")),
            _ => false,
        }
    }
    fn salta_tope(&mut self) {
        match self.orden().as_deref() {
            Some("end") => {
                self.i += 4;
                self.crudo();
            }
            Some("right") => {
                self.i += 6;
            }
            o => self.i += 1 + o.map_or(0, str::len),
        }
    }
    fn fila(&mut self) -> Fila {
        let mut f = vec![];
        while !self.tope() {
            self.elemento(&mut f);
        }
        f
    }
    /// Argumento de una orden: un grupo entre llaves o lo primero que venga.
    fn arg(&mut self) -> Fila {
        if self.come('{') {
            let f = self.fila();
            self.come('}');
            return f;
        }
        let mut f = vec![];
        if !self.tope() {
            self.elemento(&mut f);
        }
        f
    }
    fn arg_opcional(&mut self) -> Option<Fila> {
        if !self.come('[') {
            return None;
        }
        let mut f = vec![];
        while !self.tope() && !self.come(']') {
            self.elemento(&mut f);
        }
        Some(f)
    }
    /// Grupo tal como está escrito, sin interpretar.
    fn crudo(&mut self) -> String {
        let mut s = String::new();
        if !self.come('{') {
            return s;
        }
        let mut dentro = 0;
        while let Some(c) = self.mira() {
            self.i += 1;
            match c {
                '}' if dentro == 0 => break,
                '}' => dentro -= 1,
                '{' => dentro += 1,
                _ => {}
            }
            s.push(c);
        }
        s
    }
    fn delimitador(&mut self) -> Option<char> {
        self.blancos();
        if let Some(o) = self.orden() {
            self.i += 1 + o.len();
            return tablas().signos.signo.get(o.as_str()).copied().or_else(|| o.chars().next().filter(|c| "{}|".contains(*c))).map(|c| if o == "|" { '‖' } else { c });
        }
        let c = self.mira()?;
        self.i += 1;
        (c != '.').then_some(c)
    }
    fn elemento(&mut self, f: &mut Fila) {
        if let Some(o) = self.orden() {
            self.i += 1 + o.len();
            return self.manda(&o, f);
        }
        let Some(c) = self.mira() else { return };
        self.i += 1;
        match c {
            '{' => {
                let mut g = self.fila();
                self.come('}');
                match self.mira() {
                    // `{}_{a}^{b}C`: índices delante.
                    Some('_' | '^') if g.is_empty() => {
                        let mut v = [None, None];
                        while let Some(k) = ['^', '_'].iter().position(|c| self.mira() == Some(*c)).filter(|k| v[*k].is_none()) {
                            self.i += 1;
                            v[k] = Some(self.arg());
                        }
                        let p = Pieza::Indices { arriba: v[0].is_some(), abajo: v[1].is_some(), delante: true };
                        f.push(Nodo::con(p, v.into_iter().flatten().collect()));
                        return;
                    }
                    // `{a}/{b}`: fracción inclinada.
                    Some('/') if self.c.get(self.i + 1) == Some(&'{') => {
                        self.i += 1;
                        let v = vec![g, self.arg()];
                        f.push(Nodo::con(Pieza::Fraccion(Quebrado::Inclinado), v));
                        return;
                    }
                    _ => {}
                }
                // Coma decimal entre llaves, `3{,}5`.
                if let [Nodo { pieza: Pieza::Signo { texto, clase, .. }, .. }] = g.as_mut_slice()
                    && texto == ","
                {
                    *clase = Clase::Cifra;
                }
                f.append(&mut g);
            }
            '^' | '_' => {
                let a = self.arg();
                indice(f, c == '^', a);
            }
            _ if self.texto => f.push(Nodo::signo(c, Clase::Texto, Trazado::Recta)),
            c if c.is_whitespace() => {}
            '\'' => f.push(Nodo::de('′')),
            '-' => f.push(Nodo::de('−')),
            c => f.push(Nodo::de(c)),
        }
    }
    fn envuelve(&mut self, p: Pieza, f: &mut Fila) {
        let a = self.arg();
        f.push(Nodo::con(p, vec![a]));
    }
    fn manda(&mut self, o: &str, f: &mut Fila) {
        let t = tablas();
        if let Some(c) = t.signos.signo.get(o) {
            return f.push(Nodo::de(*c));
        }
        if let Some(c) = t.grandes.signo.get(o) {
            let n = self.grande(*c);
            return f.push(n);
        }
        if let Some(c) = t.acentos.signo.get(o) {
            return self.envuelve(Pieza::Acento(*c), f);
        }
        if let Some(c) = t.flechas.signo.get(o) {
            let abajo = self.arg_opcional().unwrap_or_default();
            let arriba = self.arg();
            return f.push(Nodo::con(Pieza::Flecha(*c), vec![arriba, abajo]));
        }
        if let Some(d) = letra_de(o) {
            let antes = std::mem::replace(&mut self.texto, o.starts_with("text") || o == "mbox");
            let mut a = self.arg();
            self.texto = antes;
            traza(&mut a, d);
            return f.append(&mut a);
        }
        match o {
            "{" | "}" | "%" | "$" | "&" | "#" | "_" => f.extend(o.chars().map(|c| Nodo::signo(c, clase_de(c), Trazado::Recta))),
            "|" => f.push(Nodo::de('‖')),
            "frac" | "dfrac" | "cfrac" | "tfrac" | "binom" | "dbinom" | "tbinom" => {
                let q = match o {
                    "tfrac" => Quebrado::Chico,
                    "frac" | "dfrac" | "cfrac" => Quebrado::Normal,
                    _ => Quebrado::Binomio,
                };
                let v = vec![self.arg(), self.arg()];
                f.push(Nodo::con(Pieza::Fraccion(q), v));
            }
            "sqrt" => {
                let i = self.arg_opcional();
                let indice = i.is_some();
                let v = i.into_iter().chain([self.arg()]).collect();
                f.push(Nodo::con(Pieza::Raiz { indice }, v));
            }
            "left" => {
                let abre = self.delimitador();
                let dentro = self.fila();
                let mut cierra = None;
                if self.orden().as_deref() == Some("right") {
                    self.i += 6;
                    cierra = self.delimitador();
                }
                f.push(Nodo::con(Pieza::Cerco(abre, cierra), vec![dentro]));
            }
            "overbrace" | "underbrace" => {
                let arriba = o == "overbrace";
                let cuerpo = self.arg();
                let nota = if self.come(if arriba { '^' } else { '_' }) { self.arg() } else { vec![] };
                f.push(Nodo::con(Pieza::Tapa(if arriba { Tapa::LlaveArriba } else { Tapa::LlaveAbajo }), vec![cuerpo, nota]));
            }
            "overline" => self.envuelve(Pieza::Tapa(Tapa::RayaArriba), f),
            "underline" => self.envuelve(Pieza::Tapa(Tapa::RayaAbajo), f),
            "overrightarrow" => self.envuelve(Pieza::Tapa(Tapa::Flecha), f),
            "boxed" | "fbox" => self.envuelve(Pieza::Recuadro, f),
            "phantom" | "hphantom" | "vphantom" => self.envuelve(Pieza::Invisible, f),
            "cancel" => self.envuelve(Pieza::Tachado(Tachadura::Sube), f),
            "bcancel" => self.envuelve(Pieza::Tachado(Tachadura::Baja), f),
            "xcancel" => self.envuelve(Pieza::Tachado(Tachadura::Aspa), f),
            "sout" => self.envuelve(Pieza::Tachado(Tachadura::Raya), f),
            "operatorname" => {
                let n = self.crudo();
                f.push(Nodo::signo(n, Clase::Funcion, Trazado::Recta));
            }
            "begin" => {
                let n = self.tabla();
                f.push(n);
            }
            "," | "thinspace" => f.push(Nodo::new(Pieza::Aire(3))),
            ":" | ">" | " " | "medspace" => f.push(Nodo::new(Pieza::Aire(4))),
            ";" | "thickspace" => f.push(Nodo::new(Pieza::Aire(5))),
            "!" => f.push(Nodo::new(Pieza::Aire(-3))),
            "quad" => f.push(Nodo::new(Pieza::Aire(18))),
            "qquad" => f.push(Nodo::new(Pieza::Aire(36))),
            // Sólo cambian el tamaño, que aquí sale solo.
            "displaystyle" | "textstyle" | "limits" | "nolimits" | "middle" | "big" | "Big" | "bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" => {}
            // Cualquier otra orden se toma por el nombre de una función.
            _ => f.push(Nodo::signo(o, Clase::Funcion, Trazado::Recta)),
        }
    }
    /// Sumatorios e integrales: los límites y todo lo que abarcan.
    fn grande(&mut self, c: char) -> Nodo {
        let mut lim = if es_integral(c) { Limites::Lado } else { Limites::Encima };
        let (mut abajo, mut arriba) = (vec![], vec![]);
        let mut hay = false;
        loop {
            if self.come('_') {
                abajo = self.arg();
                hay = true;
            } else if self.come('^') {
                arriba = self.arg();
                hay = true;
            } else {
                match self.orden().as_deref() {
                    Some("limits") => lim = Limites::Encima,
                    Some("nolimits") => lim = Limites::Lado,
                    _ => break,
                }
                self.i += self.orden().map_or(0, |o| o.len() + 1);
            }
        }
        let mut cuerpo = vec![];
        loop {
            self.blancos();
            if self.tope() || self.acaba(cuerpo.is_empty()) {
                break;
            }
            self.elemento(&mut cuerpo);
        }
        if hay { Nodo::con(Pieza::Grande(c, lim), vec![abajo, arriba, cuerpo]) } else { Nodo::con(Pieza::Grande(c, Limites::Sin), vec![cuerpo]) }
    }
    /// ¿Lo que viene ya queda fuera de un sumatorio o una integral?
    fn acaba(&self, vacio: bool) -> bool {
        let t = tablas();
        let (c, suelto) = match self.orden() {
            Some(o) if t.grandes.signo.contains_key(o.as_str()) => return !vacio,
            Some(o) => (t.signos.signo.get(o.as_str()).copied(), false),
            None => (self.mira(), true),
        };
        c.is_some_and(|c| match clase_de(c) {
            Clase::Relacion | Clase::Flecha => true,
            Clase::Puntuacion => suelto,
            _ => matches!(c, '+' | '-') && !vacio,
        })
    }
    fn tabla(&mut self) -> Nodo {
        let env = self.crudo();
        let env = env.trim_end_matches('*');
        if env == "array" {
            self.crudo();
        }
        let (abre, cierra) = match env {
            "pmatrix" => (Some('('), Some(')')),
            "bmatrix" => (Some('['), Some(']')),
            "Bmatrix" => (Some('{'), Some('}')),
            "vmatrix" => (Some('|'), Some('|')),
            "Vmatrix" => (Some('‖'), Some('‖')),
            "cases" => (Some('{'), None),
            _ => (None, None),
        };
        let mut v: Vec<Vec<Fila>> = vec![vec![]];
        let mut rejilla = false;
        loop {
            self.blancos();
            while self.orden().as_deref() == Some("hline") {
                self.i += 6;
                self.blancos();
                rejilla = true;
            }
            let celda = self.fila();
            if let Some(f) = v.last_mut() {
                f.push(celda);
            }
            match self.orden().as_deref() {
                Some("\\") => {
                    self.i += 2;
                    v.push(vec![]);
                }
                Some("end") => {
                    self.salta_tope();
                    break;
                }
                None if self.mira().is_none() => break,
                _ => self.salta_tope(),
            }
        }
        // El renglón vacío que deja un «\\» final no cuenta.
        let algo = rejilla || v.iter().flatten().any(|c| !c.is_empty());
        if algo && v.len() > 1 && v.last().is_some_and(|f| matches!(f.as_slice(), [c] if c.is_empty())) {
            v.pop();
        }
        let cols = v.iter().map(Vec::len).max().unwrap_or(1);
        let filas = v.len().max(1);
        let celdas = v
            .into_iter()
            .flat_map(|mut f| {
                f.resize(cols, vec![]);
                f
            })
            .collect();
        let izquierda = matches!(env, "cases" | "aligned" | "align" | "split");
        Nodo::con(Pieza::Tabla(Tabla { filas, cols, abre, cierra, rejilla, izquierda }), celdas)
    }
}
fn letra_de(o: &str) -> Option<Trazado> {
    Some(match o {
        "text" | "textrm" | "mbox" | "mathrm" => Trazado::Recta,
        "textit" | "mathit" => Trazado::Cursiva,
        "textbf" | "mathbf" | "boldsymbol" => Trazado::Negrita,
        "mathcal" | "mathscr" => Trazado::Caligrafica,
        "mathfrak" => Trazado::Gotica,
        "mathbb" => Trazado::Doble,
        "mathsf" | "textsf" => Trazado::Palo,
        "mathtt" | "texttt" => Trazado::Maquina,
        _ => return None,
    })
}
/// Pone un índice a lo último de la fila; si ya tiene el otro, van los dos juntos.
pub(crate) fn indice(f: &mut Fila, sube: bool, a: Fila) {
    if let Some(n) = f.last_mut()
        && completa(n, sube)
    {
        n.huecos[usize::from(!sube)] = a;
        return;
    }
    f.push(Nodo::con(Pieza::Indices { abajo: !sube, arriba: sube, delante: false }, vec![a]));
}
/// Añade a unos índices el que les falta, vacío. `false` si no son índices o ya lo tienen.
pub(crate) fn completa(n: &mut Nodo, sube: bool) -> bool {
    let Pieza::Indices { abajo, arriba, .. } = &mut n.pieza else { return false };
    if if sube { *arriba } else { *abajo } {
        return false;
    }
    (*abajo, *arriba) = (true, true);
    n.huecos.insert(usize::from(!sube), vec![]);
    true
}
/// Deja el árbol como lo escribiría el editor: nombres de función enteros, «:=» en una pieza y
/// las tablas dentro de un delimitador, como tablas con ese delimitador.
fn repasa(f: &mut Fila) {
    let mut v: Fila = Vec::with_capacity(f.len());
    let mut it = std::mem::take(f).into_iter().peekable();
    while let Some(mut n) = it.next() {
        if n.letra().is_some() {
            let desde = v.len();
            let mut w = String::new();
            w.extend(n.letra());
            v.push(n);
            while let Some(m) = it.next_if(|m| m.letra().is_some()) {
                w.extend(m.letra());
                v.push(m);
            }
            if es_funcion(&w) {
                v.truncate(desde);
                v.push(Nodo::signo(w, Clase::Funcion, Trazado::Recta));
            }
            continue;
        }
        n.huecos.iter_mut().for_each(repasa);
        if n.es("=") && v.last().is_some_and(|a| a.es(":")) {
            v.pop();
            n = Nodo::signo(":=", Clase::Relacion, Trazado::Recta);
        }
        if let Pieza::Cerco(Some(c), None) = n.pieza
            && let Some([Nodo { pieza: Pieza::Tabla(Tabla { abre: None, cierra: None, .. }), .. }]) = n.huecos.first().map(Vec::as_slice)
            && let Some(mut m) = n.huecos.remove(0).pop()
        {
            if let Pieza::Tabla(t) = &mut m.pieza {
                (t.abre, t.izquierda) = (Some(c), true);
            }
            n = m;
        }
        v.push(n);
    }
    *f = v;
}

// ---------------------------------------------------------------- escritura
pub(crate) fn escribe(f: &[Nodo]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while let Some(n) = f.get(i) {
        i += 1;
        let Some(o) = envoltura(n) else {
            s.push_str(&nodo(n));
            continue;
        };
        // Lo que va seguido con la misma letra se escribe en una sola orden.
        s.push_str(&format!("\\{o}{{"));
        s.push_str(&suelto(n));
        while let Some(m) = f.get(i).filter(|m| envoltura(m) == Some(o)) {
            s.push_str(&suelto(m));
            i += 1;
        }
        s.push('}');
    }
    s.trim().to_string()
}
/// Orden que da a un signo su letra, si no es la de siempre.
fn envoltura(n: &Nodo) -> Option<&'static str> {
    let (t, clase, d) = n.como_signo()?;
    if clase == Clase::Texto && d == Trazado::Recta {
        return Some("text");
    }
    match d {
        Trazado::Negrita => Some(if clase == Clase::Texto { "textbf" } else { "mathbf" }),
        Trazado::Caligrafica => Some("mathcal"),
        Trazado::Gotica => Some("mathfrak"),
        Trazado::Doble => Some("mathbb"),
        Trazado::Palo => Some("mathsf"),
        Trazado::Maquina => Some("mathtt"),
        Trazado::Recta if clase == Clase::Letra && t.chars().all(|c| c.is_ascii_alphabetic()) => Some("mathrm"),
        _ => None,
    }
}
fn suelto(n: &Nodo) -> String {
    let Some((t, clase, _)) = n.como_signo() else { return String::new() };
    match clase {
        Clase::Funcion if tablas().funciones.contains(t) => format!("\\{t} "),
        Clase::Funcion => format!("\\operatorname{{{t}}}"),
        Clase::Texto => t.to_string(),
        _ => {
            let mut c = t.chars();
            match (c.next(), c.next()) {
                (Some('−'), None) => "-".into(),
                (Some(x), None) if "{}%$&#_".contains(x) => format!("\\{x}"),
                (Some(x), None) => tablas().signos.nombre.get(&x).map_or_else(|| t.to_string(), |n| format!("\\{n} ")),
                _ => t.to_string(),
            }
        }
    }
}
fn grupo(f: &[Nodo]) -> String {
    format!("{{{}}}", escribe(f))
}
fn borde(orden: &str, c: Option<char>) -> String {
    match c {
        None => format!("{orden}."),
        Some(c @ ('{' | '}')) => format!("{orden}\\{c}"),
        Some('|') => format!("{orden}|"),
        Some(c) => tablas().signos.nombre.get(&c).map_or_else(|| format!("{orden}{c}"), |n| format!("{orden}\\{n} ")),
    }
}
fn nodo(n: &Nodo) -> String {
    let h = |i: usize| grupo(n.huecos.get(i).map_or(&[], Vec::as_slice));
    let fila = |i: usize| escribe(n.huecos.get(i).map_or(&[], Vec::as_slice));
    match &n.pieza {
        Pieza::Signo { .. } => suelto(n),
        Pieza::Fraccion(q) => match q {
            Quebrado::Normal => format!("\\frac{}{}", h(0), h(1)),
            Quebrado::Chico => format!("\\tfrac{}{}", h(0), h(1)),
            Quebrado::Binomio => format!("\\binom{}{}", h(0), h(1)),
            Quebrado::Inclinado => format!("{}/{}", h(0), h(1)),
        },
        Pieza::Raiz { indice: false } => format!("\\sqrt{}", h(0)),
        Pieza::Raiz { indice: true } => format!("\\sqrt[{}]{}", fila(0), h(1)),
        Pieza::Indices { abajo, arriba, delante } => {
            let mut s = String::from(if *delante { "{}" } else { "" });
            if *abajo {
                s += &format!("_{}", h(usize::from(*arriba)));
            }
            if *arriba {
                s += &format!("^{}", h(0));
            }
            s
        }
        Pieza::Cerco(a, b) => format!("{}{}{}", borde("\\left", *a), fila(0), borde("\\right", *b)),
        Pieza::Grande(c, l) => {
            let o = tablas().grandes.nombre.get(c).copied().unwrap_or("sum");
            match l {
                Limites::Sin => format!("\\{o} {}", fila(0)),
                _ => {
                    let l = match (l, es_integral(*c)) {
                        (Limites::Encima, true) => "\\limits",
                        (Limites::Lado, false) => "\\nolimits",
                        _ => "",
                    };
                    format!("\\{o}{l}_{}^{} {}", h(0), h(1), fila(2))
                }
            }
        }
        Pieza::Acento(c) => format!("\\{}{}", tablas().acentos.nombre.get(c).copied().unwrap_or("hat"), h(0)),
        Pieza::Tapa(t) => match t {
            Tapa::LlaveArriba => format!("\\overbrace{}^{}", h(0), h(1)),
            Tapa::LlaveAbajo => format!("\\underbrace{}_{}", h(0), h(1)),
            Tapa::RayaArriba => format!("\\overline{}", h(0)),
            Tapa::RayaAbajo => format!("\\underline{}", h(0)),
            Tapa::Flecha => format!("\\overrightarrow{}", h(0)),
        },
        Pieza::Flecha(c) => format!("\\{}[{}]{}", tablas().flechas.nombre.get(c).copied().unwrap_or("xrightarrow"), fila(1), h(0)),
        Pieza::Tabla(t) => tabla(n, t),
        Pieza::Aire(mu) => match mu {
            ..=-1 => "\\!".into(),
            0..=3 => "\\,".into(),
            4 => "\\:".into(),
            5..=11 => "\\;".into(),
            12..=26 => "\\quad ".into(),
            _ => "\\qquad ".into(),
        },
        Pieza::Recuadro => format!("\\boxed{}", h(0)),
        Pieza::Invisible => format!("\\phantom{}", h(0)),
        Pieza::Tachado(t) => {
            let o = match t {
                Tachadura::Sube => "cancel",
                Tachadura::Baja => "bcancel",
                Tachadura::Aspa => "xcancel",
                Tachadura::Raya => "sout",
            };
            format!("\\{o}{}", h(0))
        }
    }
}
fn tabla(n: &Nodo, t: &Tabla) -> String {
    let env = match (t.abre, t.cierra) {
        _ if t.rejilla => "array",
        (Some('('), Some(')')) => "pmatrix",
        (Some('['), Some(']')) => "bmatrix",
        (Some('{'), Some('}')) => "Bmatrix",
        (Some('|'), Some('|')) => "vmatrix",
        (Some('‖'), Some('‖')) => "Vmatrix",
        (Some('{'), None) => "cases",
        _ => "matrix",
    };
    let raya = if t.rejilla { "\\hline " } else { "" };
    let filas: Vec<String> = n.huecos.chunks(t.cols.max(1)).map(|f| f.iter().map(|c| escribe(c)).collect::<Vec<_>>().join(" & ")).collect();
    let mut s = format!("\\begin{{{env}}}");
    if t.rejilla {
        s += &format!("{{|{}}}{raya}", "c|".repeat(t.cols));
    }
    s += &filas.join(&format!(" \\\\ {raya}"));
    if t.rejilla {
        s += " \\\\ \\hline";
    }
    s += &format!("\\end{{{env}}}");
    // Delimitadores para los que LaTeX no tiene un entorno propio.
    if env == "matrix" && (t.abre.is_some() || t.cierra.is_some()) {
        s = format!("{}{s}{}", borde("\\left", t.abre), borde("\\right", t.cierra));
    }
    s
}
