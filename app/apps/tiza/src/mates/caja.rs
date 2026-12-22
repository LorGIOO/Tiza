//! Editor de una fórmula: teclado, plantillas, deshacer y cursor.
use super::arbol::{Clase, Fila, Limites, Nodo, Pieza, Quebrado, Trazado};
use super::compone::{Composicion, Renglon};
use super::cursor::{self, Celdas, Cursor, Paso, Toma};
use super::tex::{completa, es_funcion, escribe};
use super::visor;
use egui::{Color32, Event, Key, Pos2, Rect, Stroke, pos2, vec2};

pub(crate) use super::tex::lee;

/// Qué ha pasado con una tecla.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Acc {
    Nada,
    Mueve,
    Cambia,
    /// Fórmula terminada: calcular y pasar a la siguiente línea.
    Acepta,
    /// Terminada sin pasar de línea.
    Sale,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Editor {
    pub raiz: Fila,
    pub cur: Cursor,
    texto: bool,
    atras: Vec<(Fila, Cursor)>,
    delante: Vec<(Fila, Cursor)>,
}
pub(crate) const GRIEGAS: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu", "nu", "xi", "pi", "rho", "sigma", "tau", "upsilon", "phi", "varphi", "chi", "omega", "Gamma", "Delta",
    "Theta", "Lambda", "Sigma", "Phi", "Psi", "Omega",
];
// Plantillas del teclado. Los huecos vacíos se van rellenando con el tabulador.
const CASOS: &str = "\\begin{cases}&\\text{if }\\\\&\\text{else}\\end{cases}";
const PROGRAMA: &str = "\\left|\\begin{matrix}\\\\\\\\\\end{matrix}\\right.";
const BLOQUE: &str = ":\\left|\\begin{matrix}\\end{matrix}\\right.";
const PARA: &str = "\\text{for }i\\in 1..n";
const MIENTRAS: &str = "\\text{while }\\left(\\right)";
const SI: &str = "\\text{if }\\left(\\right)";
const SI_NO: &str = "\\text{else}";
const SUMA: &str = "\\sum_{i=1}^{n}";
const LIMITE: &str = "\\lim_{x\\to 0}\\left(\\right)";

fn textual(s: &str) -> Fila {
    s.chars().map(|c| Nodo::signo(c, Clase::Texto, Trazado::Recta)).collect()
}
fn primer_hueco(f: &Fila, camino: &mut Vec<Paso>) -> bool {
    for (i, n) in f.iter().enumerate() {
        for (h, d) in n.huecos.iter().enumerate() {
            camino.push((i, h));
            if d.is_empty() || primer_hueco(d, camino) {
                return true;
            }
            camino.pop();
        }
    }
    false
}

impl Editor {
    pub fn de(t: &str) -> Editor {
        let raiz = lee(t);
        let cur = Cursor::al_final(&raiz);
        Editor { raiz, cur, ..Default::default() }
    }
    pub fn tex(&self) -> String {
        escribe(&self.raiz)
    }
    pub fn vacio(&self) -> bool {
        self.raiz.is_empty()
    }
    fn guarda(&mut self) {
        self.atras.push((self.raiz.clone(), self.cur.clone()));
        if self.atras.len() > 200 {
            self.atras.remove(0);
        }
        self.delante.clear();
    }
    pub fn deshace(&mut self) -> bool {
        let Some((r, c)) = self.atras.pop() else { return false };
        self.delante.push((std::mem::replace(&mut self.raiz, r), std::mem::replace(&mut self.cur, c)));
        true
    }
    pub fn rehace(&mut self) -> bool {
        let Some((r, c)) = self.delante.pop() else { return false };
        self.atras.push((std::mem::replace(&mut self.raiz, r), std::mem::replace(&mut self.cur, c)));
        true
    }
    fn fila(&self) -> &[Nodo] {
        cursor::fila(&self.raiz, &self.cur.camino).map_or(&[], Vec::as_slice)
    }
    fn previo(&self) -> Option<&Nodo> {
        self.cur.pos.checked_sub(1).and_then(|i| self.fila().get(i))
    }
    fn quita_antes(&mut self, n: usize) {
        self.cur.ancla = Some(self.cur.pos.saturating_sub(n));
        self.cur.borra_seleccion(&mut self.raiz);
    }
    fn pon(&mut self, v: Fila) {
        self.cur.pon(&mut self.raiz, v);
    }
    fn pon_signo(&mut self, c: char) {
        self.pon(vec![Nodo::de(c)]);
    }
    fn envuelve(&mut self, n: Nodo, toma: Toma) {
        self.cur.envuelve(&mut self.raiz, n, toma);
    }
    /// Inserta nodos y deja el cursor en el primer hueco que traigan.
    fn pon_con_huecos(&mut self, v: Fila) {
        let mut c = vec![];
        let hay = primer_hueco(&v, &mut c);
        let n = v.len();
        self.pon(v);
        if hay && let Some(a) = c.first_mut() {
            a.0 += self.cur.pos - n;
            self.cur.camino.extend(c);
            self.cur.pos = 0;
        }
    }
    /// Pone un signo, o una pieza alrededor de lo seleccionado.
    pub fn inserta(&mut self, t: &str) {
        self.guarda();
        let mut v = lee(t);
        match v.first().map(|n| &n.pieza) {
            Some(Pieza::Signo { .. } | Pieza::Aire(_)) | None => self.pon(v),
            Some(p) => {
                let toma = if matches!(p, Pieza::Acento(_) | Pieza::Tapa(_)) {
                    Toma::Operando
                } else if p.cuerpo().is_some() {
                    Toma::Seleccion
                } else {
                    Toma::Nada
                };
                self.envuelve(v.remove(0), toma);
            }
        }
    }
    pub fn pega(&mut self, t: &str) {
        self.guarda();
        self.pon(lee(t));
    }
    pub fn celdas(&mut self, que: Celdas) -> bool {
        self.guarda();
        self.cur.celdas(&mut self.raiz, que)
    }
    pub fn en_matriz(&self) -> bool {
        self.cur.tabla(&self.raiz).is_some()
    }
    /// Delimitador izquierdo de la tabla donde está el cursor: «{» en casos, «|» en programas.
    fn tabla(&self) -> Option<char> {
        self.cur.tabla(&self.raiz).filter(|t| t.1.cierra.is_none()).and_then(|t| t.1.abre)
    }
    /// Letras seguidas justo antes del cursor.
    fn palabra(&self) -> String {
        let f = self.fila();
        let v: Vec<char> = f[..self.cur.pos.min(f.len())].iter().rev().map_while(Nodo::letra).collect();
        v.into_iter().rev().collect()
    }
    /// «A/2=» pide el valor de toda la expresión: el signo sale de la fracción, la raíz o el
    /// exponente si se escribe a su final.
    fn sube(&mut self) {
        while let Some(((i, h), antes)) = self.cur.camino.split_last() {
            let sale = cursor::fila(&self.raiz, antes).and_then(|f| f.get(*i)).is_some_and(|n| match n.pieza {
                Pieza::Fraccion(_) | Pieza::Raiz { .. } | Pieza::Indices { .. } => true,
                Pieza::Grande(..) => n.pieza.cuerpo() == Some(*h),
                _ => false,
            });
            if !sale || self.fila().is_empty() || self.cur.pos < self.fila().len() {
                break;
            }
            self.cur = Cursor { camino: antes.to_vec(), pos: i + 1, ancla: None };
        }
    }
    /// Convierte la palabra recién escrita (función, letra griega, orden de LaTeX, «if»…).
    /// Devuelve si la tecla que la cierra ya está gastada.
    fn cierra(&mut self, tecla: char) -> bool {
        let w = self.palabra();
        if w.is_empty() || self.texto || self.cur.seleccion().is_some() {
            return false;
        }
        let n = w.len();
        let barra = self.cur.pos > n && self.fila().get(self.cur.pos - n - 1).is_some_and(|x| x.es("\\"));
        if barra {
            self.quita_antes(n + 1);
            let mut v = match w.as_str() {
                "cases" => lee(CASOS),
                "sum" => lee(SUMA),
                "lim" => lee(LIMITE),
                _ => lee(&format!("\\{w}")),
            };
            // Una integral recién puesta pide sus límites.
            if let [Nodo { pieza: Pieza::Grande(_, Limites::Sin), .. }] = v.as_slice() {
                v = lee(&format!("\\{w}_{{}}^{{}}"));
            }
            self.pon_con_huecos(v);
            return tecla == ' ' || tecla == '{';
        }
        if GRIEGAS.contains(&w.as_str()) {
            self.quita_antes(n);
            self.pon(lee(&format!("\\{w}")));
            return tecla == ' ';
        }
        if w == "sqrt" && matches!(tecla, ' ' | '(') {
            self.quita_antes(n);
            self.pon_con_huecos(lee("\\sqrt{}"));
            return true;
        }
        if es_funcion(&w) {
            self.quita_antes(n);
            self.pon(vec![Nodo::signo(w, Clase::Funcion, Trazado::Recta)]);
            return tecla == ' ';
        }
        if tecla != ' ' {
            return false;
        }
        let prog = self.tabla() == Some('|');
        let v = match w.as_str() {
            "and" => lee("\\land"),
            "or" => lee("\\lor"),
            "not" => lee("\\neg"),
            "inf" => lee("\\infty"),
            "if" if prog => lee(&format!("{SI}{BLOQUE}")),
            "else" if prog => lee(&format!("{SI_NO}{BLOQUE}")),
            "for" if prog => lee(&format!("{PARA}{BLOQUE}")),
            "while" if prog => lee(&format!("{MIENTRAS}{BLOQUE}")),
            "return" | "break" | "continue" if prog => textual(&format!("{w} ")),
            "if" if self.tabla() != Some('{') => lee(CASOS),
            // El «if» ya está puesto en la celda de la condición.
            "if" if self.cur.pos > n => vec![],
            "if" => textual("if "),
            "prog" => lee(PROGRAMA),
            _ => return false,
        };
        self.quita_antes(n);
        self.pon_con_huecos(v);
        true
    }
    /// Sale del delimitador que cierra `c`, esté el cursor donde esté dentro de él.
    fn sale_de(&mut self, c: char) -> bool {
        let Some((camino, i)) = self.cur.dentro_de(&self.raiz, |n| matches!(n.pieza, Pieza::Cerco(_, Some(x)) if x == c)) else { return false };
        self.cur = Cursor { camino, pos: i + 1, ancla: None };
        true
    }
    pub fn teclea(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        self.guarda();
        if self.texto {
            if c == '"' { self.texto = false } else { self.pon(textual(&c.to_string())) }
            return;
        }
        if !c.is_ascii_alphabetic() && self.cierra(c) {
            return;
        }
        let quita = self.cur.seleccion().is_some();
        if c == '=' && !quita && !self.previo().is_some_and(|n| ["<", ">", "!", "="].iter().any(|t| n.es(t))) {
            self.sube();
        }
        let previo = if quita { None } else { self.previo() };
        // Signos que se escriben con dos teclas.
        let doble = match c {
            '=' => [("<", '≤'), (">", '≥'), ("!", '≠'), ("=", '≡')].into_iter().find(|j| previo.is_some_and(|n| n.es(j.0))).map(|j| j.1),
            '>' if previo.is_some_and(|n| n.es("−")) => Some('→'),
            '-' if previo.is_some_and(|n| n.es("<")) => Some('←'),
            _ => None,
        };
        if let Some(d) = doble {
            self.quita_antes(1);
            return self.pon_signo(d);
        }
        match c {
            ' ' => {
                if self.cur.camino.is_empty() || self.tabla().is_some() && self.cur.camino.len() == 1 {
                    if !self.fila().is_empty() {
                        self.pon(vec![Nodo::new(Pieza::Aire(4))]);
                    }
                } else if let Some((i, _)) = self.cur.camino.pop() {
                    self.cur.ancla = None;
                    self.cur.pos = i + 1;
                }
            }
            '"' => {
                self.cur.borra_seleccion(&mut self.raiz);
                self.texto = true;
            }
            '^' | '_' => {
                let sube = c == '^';
                let (hay, p) = (previo.is_some(), self.cur.pos.saturating_sub(1));
                // Sobre un índice que ya existe se añade el otro.
                if hay && cursor::fila_mut(&mut self.raiz, &self.cur.camino).and_then(|f| f.get_mut(p)).is_some_and(|n| completa(n, sube)) {
                    self.cur.camino.push((p, usize::from(!sube)));
                    self.cur.pos = 0;
                } else {
                    self.envuelve(Nodo::new(Pieza::Indices { abajo: !sube, arriba: sube, delante: false }), Toma::Nada);
                }
            }
            '/' => self.envuelve(Nodo::new(Pieza::Fraccion(Quebrado::Normal)), Toma::Operando),
            '(' => self.envuelve(Nodo::cerco('(', ')'), Toma::Seleccion),
            '[' => self.envuelve(Nodo::cerco('[', ']'), Toma::Seleccion),
            '{' => self.envuelve(Nodo::cerco('{', '}'), Toma::Seleccion),
            ')' | ']' | '}' => {
                if !self.sale_de(c) {
                    self.pon_signo(c);
                }
            }
            '|' => {
                if self.fila().is_empty() || !self.sale_de('|') {
                    self.envuelve(Nodo::cerco('|', '|'), Toma::Seleccion);
                }
            }
            '\'' => self.pon_signo('′'),
            '*' => self.pon_signo('·'),
            '-' => self.pon_signo('−'),
            // La coma entre cifras forma parte del número.
            ',' if previo.is_some_and(|n| n.clase() == Some(Clase::Cifra)) => self.pon(vec![Nodo::signo(',', Clase::Cifra, Trazado::Recta)]),
            _ => self.pon_signo(c),
        }
    }
    /// Termina la escritura: cierra la palabra pendiente y quita espacios sobrantes.
    pub fn termina(&mut self) {
        self.cierra('\n');
        self.texto = false;
        self.cur.ancla = None;
        while self.raiz.last().is_some_and(|n| matches!(n.pieza, Pieza::Aire(_))) {
            self.raiz.pop();
        }
        self.cur.ajusta(&self.raiz);
    }
    pub fn evento(&mut self, ev: &Event) -> Acc {
        self.cur.ajusta(&self.raiz);
        match ev {
            Event::Text(t) => {
                t.chars().for_each(|c| self.teclea(c));
                Acc::Cambia
            }
            Event::Paste(t) => {
                self.pega(t.lines().next().unwrap_or_default());
                Acc::Cambia
            }
            Event::Key { key, pressed: true, modifiers: m, .. } => self.tecla(*key, *m),
            _ => Acc::Nada,
        }
    }
    fn tecla(&mut self, key: Key, m: egui::Modifiers) -> Acc {
        let len = self.fila().len();
        let ctrl = m.command || m.ctrl;
        let ancla = self.cur.ancla.unwrap_or(self.cur.pos);
        match key {
            Key::Z if ctrl && m.shift => return if self.rehace() { Acc::Cambia } else { Acc::Nada },
            Key::Z if ctrl => return if self.deshace() { Acc::Cambia } else { Acc::Nada },
            Key::Y if ctrl => return if self.rehace() { Acc::Cambia } else { Acc::Nada },
            Key::A if ctrl => {
                self.cur = Cursor { ancla: Some(0), ..Cursor::al_final(&self.raiz) };
            }
            Key::G if ctrl => {
                // a, Ctrl+G → α.
                const L: &str = "abgdezhqiklmnxprstufcyw";
                const G: &str = "αβγδεζηθικλμνξπρστυφχψω";
                let Some(c) = self.previo().and_then(Nodo::como_signo).and_then(|s| s.0.chars().next()) else { return Acc::Nada };
                let Some(g) = L.chars().position(|x| x == c.to_ascii_lowercase()).and_then(|i| G.chars().nth(i)) else { return Acc::Nada };
                self.guarda();
                self.quita_antes(1);
                let g = if c.is_uppercase() { g.to_uppercase().next().unwrap_or(g) } else { g };
                self.pon_signo(g);
                return Acc::Cambia;
            }
            Key::ArrowRight if m.shift => {
                self.cur.pos = (self.cur.pos + 1).min(len);
                self.cur.ancla = Some(ancla);
            }
            Key::ArrowLeft if m.shift => {
                self.cur.pos = self.cur.pos.saturating_sub(1);
                self.cur.ancla = Some(ancla);
            }
            Key::ArrowRight | Key::ArrowLeft => {
                let der = key == Key::ArrowRight;
                if let Some((a, b)) = self.cur.seleccion() {
                    self.cur.pos = if der { b } else { a };
                } else if der {
                    self.cierra('\n');
                    self.cur.derecha(&self.raiz);
                } else {
                    self.cur.izquierda(&self.raiz);
                }
                self.cur.ancla = None;
            }
            Key::ArrowUp | Key::ArrowDown => {
                self.cur.ancla = None;
                self.cur.vertical(&self.raiz, key == Key::ArrowUp);
            }
            Key::Home => {
                self.cur.pos = 0;
                self.cur.ancla = m.shift.then_some(ancla);
            }
            Key::End => {
                self.cur.fin(&self.raiz);
                self.cur.ancla = m.shift.then_some(ancla);
            }
            Key::Tab => {
                self.cierra('\n');
                self.cur.ancla = None;
                self.cur.tabula(&self.raiz, !m.shift);
                // En la condición de un caso el cursor va detrás del «si».
                if self.tabla() == Some('{') {
                    self.cur.fin(&self.raiz);
                }
            }
            Key::Backspace | Key::Delete => {
                self.guarda();
                if key == Key::Backspace { self.cur.borra_atras(&mut self.raiz) } else { self.cur.borra_delante(&mut self.raiz) }
                return Acc::Cambia;
            }
            Key::Enter if !ctrl && self.tabla().is_some() => {
                // En casos y programas, Intro añade una línea. En una línea vacía, termina.
                self.cierra('\n');
                let Some((camino, t, (i, celda))) = self.cur.tabla(&self.raiz) else { return Acc::Nada };
                let (casos, cols) = (t.abre == Some('{'), t.cols.max(1));
                let linea = celda / cols;
                let vacia = self.cur.camino.len() == camino.len() + 1
                    && cursor::fila(&self.raiz, &camino).and_then(|f| f.get(i)).is_some_and(|n| n.huecos.iter().skip(linea * cols).take(cols).all(Vec::is_empty));
                // La última línea de unos casos («en otro caso») los termina.
                if casos && linea + 1 >= t.filas || vacia && self.celdas(Celdas::MenosFila) {
                    self.termina();
                    return Acc::Acepta;
                }
                self.celdas(Celdas::MasFila);
                if casos && celda % cols == 1 {
                    self.pon(textual("if "));
                    if let Some(c) = self.cur.camino.last_mut() {
                        c.1 -= 1;
                    }
                    self.cur.pos = 0;
                }
                return Acc::Cambia;
            }
            Key::Enter => {
                self.termina();
                return Acc::Acepta;
            }
            Key::Escape => {
                self.termina();
                return Acc::Sale;
            }
            _ => return Acc::Nada,
        }
        Acc::Mueve
    }
    /// Selección y cursor sobre la fórmula compuesta.
    pub fn pinta_cursor(&self, p: &egui::Painter, b: &Composicion, o: Pos2, s: f32, c: Color32) {
        let Some(r) = b.renglones.iter().find(|r| r.camino == self.cur.camino) else { return };
        let y = |v: f32| o.y + v * s;
        let x = |i: usize| o.x + r.xs.get(i).or(r.xs.last()).copied().unwrap_or(0.0) * s;
        let (y0, y1) = (y(r.base - r.asc) - 1.0, y(r.base + r.desc) + 1.0);
        if let Some((a, z)) = self.cur.seleccion() {
            p.rect_filled(Rect::from_min_max(pos2(x(a), y0), pos2(x(z), y1)), 2.0, Color32::from_rgba_unmultiplied(128, 128, 124, 80));
        }
        let xx = x(self.cur.pos);
        p.line_segment([pos2(xx, y0), pos2(xx, y1)], Stroke::new(1.6, c));
        // Subrayado de la fila activa, para saber dónde se está escribiendo.
        if !self.cur.camino.is_empty() && r.xs.len() > 1 {
            p.line_segment([pos2(x(0), y1 + 0.5), pos2(x(r.xs.len() - 1), y1 + 0.5)], Stroke::new(1.0, c.gamma_multiply(0.55)));
        }
    }
    /// Lleva el cursor al punto `q` (en unidades de la fórmula). `extiende` conserva el ancla.
    pub fn apunta(&mut self, b: &Composicion, q: egui::Vec2, extiende: bool) {
        let mut mejor: Option<(f32, &Renglon, usize)> = None;
        for r in &b.renglones {
            let (Some(x0), Some(x1)) = (r.xs.first(), r.xs.last()) else { continue };
            let caja = Rect::from_min_max(pos2(*x0, r.base - r.asc), pos2(*x1, r.base + r.desc)).expand2(vec2(2.0, 1.0));
            let d = caja.distance_to_pos(q.to_pos2()) * 1000.0 + caja.height();
            let i = (0..r.xs.len()).min_by(|a, b| (r.xs[*a] - q.x).abs().total_cmp(&(r.xs[*b] - q.x).abs())).unwrap_or(0);
            if mejor.as_ref().is_none_or(|m| d < m.0) {
                mejor = Some((d, r, i));
            }
        }
        if let Some((_, r, i)) = mejor {
            if extiende && r.camino == self.cur.camino {
                self.cur.ancla.get_or_insert(self.cur.pos);
                self.cur.pos = i;
            } else if !extiende {
                self.cur = Cursor { camino: r.camino.clone(), pos: i, ancla: None };
            }
        }
    }
    pub fn compone(&self, ctx: &egui::Context, size: f32, c: Color32) -> Composicion {
        visor::compone(ctx, &self.raiz, size, c, true)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::mates::grupos::GRUPOS;
    fn escribe(s: &str) -> Editor {
        let mut e = Editor::default();
        for c in s.chars() {
            match c {
                '⏎' => {
                    e.tecla(Key::Enter, egui::Modifiers::NONE);
                }
                '⇥' => {
                    e.tecla(Key::Tab, egui::Modifiers::NONE);
                }
                c => e.teclea(c),
            }
        }
        e.termina();
        e
    }
    fn calcula(v: &[&str]) -> String {
        let mut h = nucleo::Hoja::new();
        let t: Vec<String> = v.iter().map(|s| escribe(s).tex()).collect();
        let r = h.calcula_todo(&t).pop().unwrap();
        r.error.map_or(r.tex, |e| format!("ERROR {e} en {t:?}")).replace([' '], "")
    }
    #[test]
    fn teclado() {
        assert_eq!(calcula(&["1/2 +3="]), "=3{,}5");
        assert_eq!(calcula(&["x=3", "x^2 +1="]), "=10");
        assert_eq!(calcula(&["sqrt(16 +2="]), "=6");
        assert_eq!(calcula(&["sin(pi)="]), "=0");
        assert_eq!(calcula(&["F=10 kN", "A=2 m^2", "F/A ="]), "=5\\,\\mathrm{kPa}".replace(' ', ""));
    }
    #[test]
    fn ida_y_vuelta() {
        for t in ["\\frac{a}{b}", "f(x)=\\begin{cases}1&\\text{if }x<0\\\\2&\\text{else}\\end{cases}", "\\left|\\begin{matrix}s←0\\\\s\\end{matrix}\\right.", "\\int_{0}^{1} x^{2}dx="] {
            let a = lee(t);
            assert_eq!(lee(&crate::mates::tex::escribe(&a)), a, "{t} -> {}", crate::mates::tex::escribe(&a));
        }
    }
    /// Todo lo que ofrece el asistente se guarda y se vuelve a leer igual.
    #[test]
    fn el_asistente_se_guarda() {
        for t in GRUPOS.iter().flat_map(|g| g.piezas.iter().map(|p| p.0).chain(g.signos.split_whitespace())) {
            let a = lee(t);
            let e = crate::mates::tex::escribe(&a);
            assert_eq!(a.len(), 1, "{t}");
            assert_eq!(lee(&e), a, "{t} -> {e}");
        }
    }
    #[test]
    fn plantillas_y_operandos() {
        for (teclas, tex) in [
            ("a+b/c", "a+\\frac{b}{c}"),
            ("sin(x)/2", "\\frac{\\sin \\left(x\\right)}{2}"),
            ("f'(x)/2", "\\frac{f\\prime \\left(x\\right)}{2}"),
            ("2x/3", "\\frac{2x}{3}"),
            ("a<=b", "a\\le b"),
            ("alpha+1", "\\alpha +1"),
            ("|x|+1", "\\left|x\\right|+1"),
            ("if x<0⇥2⇥", "\\begin{cases}x<0 & \\text{if }2 \\\\  & \\text{else}\\end{cases}"),
            ("prog a=1⏎b=2⏎⏎", "\\left|\\begin{matrix}a=1 \\\\ b=2 \\\\  \\\\ \\end{matrix}\\right."),
        ] {
            assert_eq!(escribe(teclas).tex(), tex, "{teclas}");
        }
    }
    #[test]
    fn teclas_al_azar_no_fallan() {
        let teclas = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown, Key::Backspace, Key::Delete, Key::Tab, Key::Enter, Key::Home, Key::End, Key::Z, Key::G];
        let letras: Vec<char> = "ab1^_/()[]{}|=:<> \"'\\si".chars().collect();
        let mut r = 12345u64;
        let mut e = Editor::default();
        for _ in 0..20000 {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let k = (r >> 33) as usize;
            if k % 3 == 0 {
                let m = egui::Modifiers { shift: k % 5 == 0, ctrl: k % 7 == 0, ..Default::default() };
                e.tecla(teclas[(k / 105) % teclas.len()], m);
            } else {
                e.teclea(letras[(k / 3) % letras.len()]);
            }
            e.cur.ajusta(&e.raiz);
            if e.tex().len() > 400 {
                e = Editor::default();
            }
        }
    }
}
