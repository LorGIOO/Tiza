//! Composición de fórmulas y bloques con su resultado, y el campo donde se escriben en LaTeX.
use crate::kit;
use crate::mates::asistente::Orden;
use crate::mates::caja::{self, Acc, Editor};
use crate::mates::compone::{Composicion, Tipo, Trazo};
use crate::mates::{l, visor};
use crate::theme::{self, Tokens};
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Color32, EventFilter, Id, Key, Modifiers, Pos2, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, pos2, vec2};
use nucleo::{Salida, es_bloque};

// ---------------------------------------------------------------- composición
/// Escribe como LaTeX lo que se ha tecleado sin él: `<=`, `*`, `and`, `sqrt(…)`, `x_12`.
pub(crate) fn arregla(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut o = String::with_capacity(s.len() + 16);
    let mut i = 0;
    let en = |i: usize| c.get(i).copied().unwrap_or('\0');
    let cierre = |mut j: usize, a: char, b: char| {
        let mut n = 0;
        while j < c.len() {
            if c[j] == a {
                n += 1;
            } else if c[j] == b {
                n -= 1;
                if n == 0 {
                    return Some(j);
                }
            }
            j += 1;
        }
        None
    };
    while i < c.len() {
        let x = c[i];
        match x {
            '\\' => {
                let mut j = i + 1;
                while en(j).is_ascii_alphabetic() {
                    j += 1;
                }
                j = j.max(i + 2).min(c.len());
                let w: String = c[i + 1..j].iter().collect();
                // El texto entre llaves se queda como está.
                if (matches!(w.as_str(), "text" | "mathrm" | "mathbf" | "operatorname" | "textbf" | "begin" | "end" | "mathit" | "textit") || w == "mathbb")
                    && en(j) == '{'
                    && let Some(k) = cierre(j, '{', '}')
                {
                    j = k + 1;
                }
                o.extend(&c[i..j]);
                i = j;
            }
            '"' => {
                let k = (i + 1..c.len()).find(|k| c[*k] == '"').unwrap_or(c.len());
                o.push_str("\\text{");
                o.extend(&c[i + 1..k]);
                o.push('}');
                i = k + 1;
            }
            '<' if en(i + 1) == '=' => (o, i) = (o + "\\le ", i + 2),
            '>' if en(i + 1) == '=' => (o, i) = (o + "\\ge ", i + 2),
            '!' if en(i + 1) == '=' => (o, i) = (o + "\\ne ", i + 2),
            '=' if en(i + 1) == '=' => (o, i) = (o + "=", i + 2),
            '-' if en(i + 1) == '>' => (o, i) = (o + "\\to ", i + 2),
            // [1, 2; 3, 4] es una matriz por filas.
            '[' if cierre(i, '[', ']').is_some_and(|j| c[i..j].contains(&';')) && !o.ends_with("sqrt") && !o.ends_with("left") => {
                let j = cierre(i, '[', ']').unwrap_or(i);
                let dentro: String = c[i + 1..j].iter().collect();
                let filas: Vec<String> = dentro.split(';').map(|f| if f.contains(',') { f.split(',').map(|x| arregla(x.trim())).collect::<Vec<_>>().join(" & ") } else { f.split_whitespace().map(arregla).collect::<Vec<_>>().join(" & ") }).collect();
                o = o + "\\begin{bmatrix}" + &filas.join(" \\\\ ") + "\\end{bmatrix}";
                i = j + 1;
            }
            '*' if en(i + 1) == '*' => (o, i) = (o + "^", i + 2),
            '*' => (o, i) = (o + "\\cdot ", i + 1),
            '%' if o.ends_with('\\') => (o, i) = (o + "%", i + 1),
            '%' => (o, i) = (o + "\\%", i + 1),
            '^' | '_' if en(i + 1).is_ascii_digit() || x == '_' && en(i + 1).is_alphabetic() => {
                let num = en(i + 1).is_ascii_digit();
                let mut j = i + 1;
                while en(j).is_ascii_digit() || !num && en(j).is_alphanumeric() {
                    j += 1;
                }
                o.push(x);
                o.push('{');
                o.extend(&c[i + 1..j]);
                o.push('}');
                i = j;
            }
            x if x.is_alphabetic() => {
                let mut j = i;
                while en(j).is_alphabetic() {
                    j += 1;
                }
                let w: String = c[i..j].iter().collect();
                match w.as_str() {
                    "and" | "or" | "not" | "in" | "if" | "else" | "for" | "while" | "elif" | "return" | "break" | "continue" | "def" | "True" | "False" if w != "in" || o.ends_with(' ') && en(j) == ' ' => {
                        let espacio = o.ends_with(' ') || o.is_empty();
                        o.push_str(if o.trim().is_empty() || !espacio { "" } else { "\\;" });
                        o.push_str(&format!("\\mathbf{{{w}}}"));
                        o.push_str(if en(j) == ' ' { "\\;" } else { "" });
                    }
                    "sqrt" if en(j) == '(' && cierre(j, '(', ')').is_some() => {
                        let k = cierre(j, '(', ')').unwrap_or(j);
                        o.push_str("\\sqrt{");
                        o.push_str(&arregla(&c[j + 1..k].iter().collect::<String>()));
                        o.push('}');
                        j = k + 1;
                    }
                    "inf" => o.push_str("\\infty "),
                    w if caja::GRIEGAS.contains(&w) => {
                        o.push('\\');
                        o.push_str(w);
                        o.push(' ');
                    }
                    w => o.push_str(w),
                }
                i = j;
            }
            _ => {
                o.push(x);
                i += 1;
            }
        }
    }
    o
}
fn tinta(c: Color32) -> [u8; 4] {
    c.to_array()
}
/// Una fórmula en una línea.
pub(crate) fn linea(ctx: &egui::Context, s: &str, z: f32, c: Color32) -> Composicion {
    visor::compone(ctx, &caja::lee(&arregla(s)), z, c, false)
}
/// Bloque de Python: palabras clave en negrita y una barra por cada nivel de sangría.
pub(crate) fn bloque(ctx: &egui::Context, s: &str, z: f32, c: Color32) -> Composicion {
    let mut o = Composicion::default();
    let mut y = 0.0;
    let mut antes = 0.0;
    let mut niveles: Vec<(usize, f32, f32)> = vec![];
    let paso = z * 1.35;
    let mut barras: Vec<(f32, f32, f32)> = vec![];
    for li in s.lines() {
        let hueco = li.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>();
        let t = li.trim();
        if t.is_empty() {
            continue;
        }
        let (codigo, nota) = t.split_once('#').map_or((t, None), |(a, b)| (a.trim_end(), Some(b)));
        let abre = codigo.ends_with(':');
        let mut b = visor::compone(ctx, &caja::lee(&arregla(codigo.trim_end_matches(':'))), z, c, false);
        b.asc = b.asc.max(z * 0.72);
        b.desc = b.desc.max(z * 0.24);
        if abre {
            let d = visor::compone(ctx, &caja::lee("\\mathbf{:}"), z, c, false);
            let w = b.w;
            b.mete(d, w + z * 0.06, 0.0);
        }
        if let Some(n) = nota {
            let d = visor::compone(ctx, &caja::lee(&format!("\\text{{{}}}", n.trim().replace(['{', '}', '\\'], ""))), z * 0.8, c.gamma_multiply(0.55), false);
            let w = b.w;
            b.mete(d, if w > 0.0 { w + z } else { 0.0 }, 0.0);
        }
        // Cierra los niveles de los que se ha salido.
        while niveles.last().is_some_and(|n| n.0 >= hueco) {
            if let Some((_, x, y0)) = niveles.pop() {
                barras.push((x, y0, y + antes));
            }
        }
        let x = niveles.len() as f32 * paso;
        if y != 0.0 || !o.trazos.is_empty() {
            y += antes + b.asc + z * 0.3;
        }
        antes = b.desc;
        if abre {
            niveles.push((hueco, x + z * 0.18, y + b.desc + z * 0.22));
        }
        o.mete(b, x, y);
    }
    for (_, x, y0) in niveles {
        barras.push((x, y0, y + antes));
    }
    for (x, a, b) in barras.into_iter().filter(|b| b.2 > b.1) {
        o.trazos.push(Trazo::Linea { puntos: vec![[x, a], [x, b]], grosor: z * 0.045, color: tinta(c.gamma_multiply(0.45)) });
    }
    o
}
pub(crate) fn compone(ctx: &egui::Context, s: &str, z: f32, c: Color32) -> Composicion {
    if es_bloque(s) { bloque(ctx, s, z, c) } else { linea(ctx, s, z, c) }
}
/// Posición del último «=» que no está dentro de nada.
pub(crate) fn igual(t: &str, ultimo: bool) -> Option<usize> {
    let mut n = 0i32;
    let mut r = None;
    let c: Vec<(usize, char)> = t.char_indices().collect();
    for (k, (i, x)) in c.iter().enumerate() {
        match x {
            '{' | '(' | '[' => n += 1,
            '}' | ')' | ']' => n -= 1,
            '=' if n == 0 && !(k > 0 && matches!(c[k - 1].1, '<' | '>' | '!' | '=')) && c.get(k + 1).is_none_or(|x| x.1 != '=') => {
                if !ultimo {
                    return Some(*i);
                }
                r = Some(*i);
            }
            _ => {}
        }
    }
    r
}
/// Lo escrito sin el «=» con el que se pide el resultado cuando ya hay otro: «x² = 4 =» → «x² = 4».
pub(crate) fn pregunta(t: &str) -> &str {
    let s = t.trim_end();
    let q = s.strip_suffix('=').map_or(s, str::trim_end);
    if !es_bloque(t) && igual(q, true).is_some() { q } else { t }
}
/// Lo que se enseña de una fórmula junto a su resultado: «A = cm²» → «A», «a+b =» → «a+b».
pub(crate) fn sin_igual(tex: &str, s: &Salida) -> String {
    let t = tex.trim_end();
    if !s.tex.starts_with('=') || s.nombre.is_some() && !t.ends_with('=') {
        return t.into();
    }
    igual(t, true).map_or_else(|| t.to_string(), |i| t[..i].trim_end().to_string())
}
/// Fórmula, resultado y, si se pide, su desarrollo línea a línea.
pub(crate) fn completa(ctx: &egui::Context, tex: &str, s: Option<&Salida>, pasos: bool, z: f32, c: Color32, res: Color32) -> Composicion {
    let Some(s) = s else { return con_alto(compone(ctx, tex, z, c), z) };
    let hueco = z * 0.28;
    if es_bloque(tex) {
        let mut b = bloque(ctx, tex, z, c);
        let lineas = s.pasos.iter().filter(|_| pasos).map(|p| (p.as_str(), c)).chain((!s.tex.is_empty()).then_some((s.tex.as_str(), res)));
        for (k, (p, c)) in lineas.enumerate() {
            let d = linea(ctx, p, z, c);
            let y = b.desc + d.asc + if k == 0 { z * 0.5 } else { z * 0.35 };
            b.mete(d, 0.0, y);
        }
        return con_alto(b, z);
    }
    if s.error.is_some() && tex.replace(' ', "").contains("{}") {
        // Quedan huecos por rellenar: se siguen viendo.
        return con_alto(visor::compone(ctx, &caja::lee(&arregla(tex)), z, c, true), z);
    }
    let escrita = sin_igual(tex, s);
    // Una expresión que se queda como estaba no se escribe dos veces.
    let limpia = |s: &str| ["\\,", "\\;", "\\cdot", "\\left", "\\right", "*", "=", " ", "{", "}"].iter().fold(s.to_string(), |s, q| s.replace(q, ""));
    if s.nombre.is_none() && !tex.trim_end().ends_with('=') && limpia(tex) == limpia(&s.tex) {
        return con_alto(linea(ctx, &escrita, z, c), z);
    }
    if !pasos || s.pasos.is_empty() {
        let mut b = linea(ctx, &escrita, z, c);
        if !s.tex.is_empty() {
            let x = b.w + hueco;
            b.mete(visor::compone(ctx, &caja::lee(&s.tex), z, res, false), x, 0.0);
        }
        return con_alto(b, z);
    }
    // El desarrollo se alinea por el signo igual.
    let (a, d) = match igual(&escrita, false).filter(|_| s.nombre.is_some()) {
        Some(i) => (escrita[..i].trim_end().to_string(), Some(escrita[i + 1..].trim().to_string())),
        None => (escrita, None),
    };
    let mut b = linea(ctx, &a, z, c);
    let (x, solo) = (b.w + hueco, d.is_none());
    if let Some(d) = d {
        b.mete(linea(ctx, &format!("={d}"), z, c), x, 0.0);
    }
    let n = s.pasos.len();
    for (k, p) in s.pasos.iter().enumerate() {
        let signo = if p.starts_with(['=', '≈', '⇒', '→']) || p.starts_with("\\to") || p.starts_with("\\approx") || p.starts_with("\\Rightarrow") || p.contains("\\begin") { "" } else { "=" };
        let d = visor::compone(ctx, &caja::lee(&format!("{signo}{p}")), z, if k + 1 == n { res } else { c }, false);
        let y = if k == 0 && solo { 0.0 } else { b.desc + d.asc + z * 0.32 };
        b.mete(d, x, y);
    }
    con_alto(b, z)
}
fn con_alto(mut b: Composicion, z: f32) -> Composicion {
    b.asc = b.asc.max(z * 0.75);
    b.desc = b.desc.max(z * 0.25);
    b
}

// ---------------------------------------------------------------- escritura
/// Órdenes de LaTeX que se completan al escribir: nombre, lo que se inserta y para qué sirve.
const ORDENES: &[(&str, &str, &str, &str)] = &[
    ("frac", "\\frac{}{}", "fracción", "fraction"),
    ("sqrt", "\\sqrt{}", "raíz cuadrada", "square root"),
    ("sqrt[n]", "\\sqrt[]{}", "raíz enésima", "nth root"),
    ("cdot", "\\cdot ", "por", "times"),
    ("times", "\\times ", "producto", "product"),
    ("div", "\\div ", "entre", "divided by"),
    ("sum", "\\sum_{i=1}^{n} ", "sumatorio", "sum"),
    ("prod", "\\prod_{i=1}^{n} ", "productorio", "product"),
    ("int", "\\int_{}^{} \\, dx", "integral", "integral"),
    ("lim", "\\lim_{x \\to } ", "límite", "limit"),
    ("frac{d}{dx}", "\\frac{d}{dx}()", "derivada", "derivative"),
    ("partial", "\\partial ", "derivada parcial", "partial"),
    ("left(", "\\left(  \\right)", "paréntesis que crecen", "growing brackets"),
    ("begin{pmatrix}", "\\begin{pmatrix}  &  \\\\  &  \\end{pmatrix}", "matriz", "matrix"),
    ("begin{cases}", "\\begin{cases}  &  \\\\  &  \\end{cases}", "casos o sistema", "cases or system"),
    ("text", "\\text{}", "texto", "text"),
    ("mathrm", "\\mathrm{}", "redonda", "upright"),
    ("mathbf", "\\mathbf{}", "negrita", "bold"),
    ("vec", "\\vec{}", "vector", "vector"),
    ("bar", "\\bar{}", "raya encima", "bar"),
    ("hat", "\\hat{}", "circunflejo", "hat"),
    ("dot", "\\dot{}", "derivada en el tiempo", "time derivative"),
    ("overline", "\\overline{}", "línea encima", "overline"),
    ("sin", "\\sin ", "seno", "sine"),
    ("cos", "\\cos ", "coseno", "cosine"),
    ("tan", "\\tan ", "tangente", "tangent"),
    ("arcsin", "\\arcsin ", "arcoseno", "arcsine"),
    ("arccos", "\\arccos ", "arcocoseno", "arccosine"),
    ("arctan", "\\arctan ", "arcotangente", "arctangent"),
    ("ln", "\\ln ", "logaritmo neperiano", "natural log"),
    ("log", "\\log ", "logaritmo decimal", "decimal log"),
    ("exp", "\\exp ", "exponencial", "exponential"),
    ("infty", "\\infty ", "infinito", "infinity"),
    ("le", "\\le ", "menor o igual", "at most"),
    ("ge", "\\ge ", "mayor o igual", "at least"),
    ("ne", "\\ne ", "distinto", "not equal"),
    ("approx", "\\approx ", "aproximado", "approximately"),
    ("pm", "\\pm ", "más menos", "plus minus"),
    ("land", "\\land ", "y", "and"),
    ("lor", "\\lor ", "o", "or"),
    ("neg", "\\neg ", "no", "not"),
    ("in", "\\in ", "pertenece", "in"),
    ("to", "\\to ", "cálculo simbólico", "symbolic result"),
    ("circ", "^{\\circ}", "grados", "degrees"),
    ("quad", "\\quad ", "espacio", "space"),
];

/// Una fórmula que se está escribiendo.
pub(crate) struct Escribe {
    pub tex: String,
    /// Editor que enseña la fórmula montada mientras se escribe; sin él se escribe en LaTeX.
    pub visual: Option<Editor>,
    foco: bool,
    /// Posición del cursor pedida para el siguiente cuadro.
    cursor: Option<usize>,
    elegida: usize,
    cierra_lista: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fin {
    Sigue,
    /// Terminada con Intro: se calcula y se pasa a la línea siguiente.
    Acepta,
    Sale,
}
/// Cómo ha quedado el campo y el botón de su menú.
pub(crate) struct Hecho {
    pub fin: Fin,
    pub menu: Option<egui::Response>,
    /// Lo que se ha arrastrado el asa, en puntos de pantalla.
    pub mueve: Vec2,
    /// Lo que ocupa el campo entero, con el asa y el menú.
    pub marco: Rect,
}
/// El asa para mover un campo, pegada por fuera a su esquina. Devuelve lo arrastrado y lo que ocupa.
pub(crate) fn asa(ui: &Ui, esquina: Pos2, k: f32, id: Id, t: &Tokens) -> (Vec2, Rect) {
    let r = Rect::from_min_size(esquina - vec2(11.0, 0.0) * k, vec2(12.0, 18.0) * k);
    let zona = r.expand2(vec2(3.0, 2.0));
    let toma = ui.interact(zona, id.with("asa"), Sense::click_and_drag()).on_hover_and_drag_cursor(egui::CursorIcon::Grab);
    ui.painter().rect(r, 0.0, if toma.hovered() || toma.dragged() { t.checked } else { t.panel }, Stroke::new(1.0, t.text_disabled), StrokeKind::Inside);
    for n in 0..6 {
        let q = r.center() + vec2(if n % 2 == 0 { -1.7 } else { 1.7 }, (n / 2) as f32 * 4.0 - 4.0) * k;
        ui.painter().circle_filled(q, 0.95 * k, t.text_dim);
    }
    (toma.drag_delta(), zona)
}
/// Una fórmula a medio escribir, sin calcularla.
pub(crate) fn a_medias(ctx: &egui::Context, tex: &str, z: f32, c: Color32) -> Composicion {
    if es_bloque(tex) { bloque(ctx, tex, z, c) } else { visor::compone(ctx, &caja::lee(&arregla(tex)), z, c, true) }
}
/// Lo que se lee en una fórmula sin escribir.
pub(crate) fn pista() -> &'static str {
    l("Escribe aquí la ecuación.", "Type equation here.")
}
impl Escribe {
    /// Lo escrito hasta ahora.
    pub fn va(&self) -> String {
        self.visual.as_ref().map_or_else(|| self.tex.clone(), Editor::tex)
    }
    /// Vuelve a pedir el teclado.
    pub fn enfoca(&mut self) {
        self.foco = true;
    }
    pub fn de(tex: &str, visual: bool) -> Escribe {
        let mut e = Escribe { tex: tex.into(), visual: None, foco: true, cursor: Some(tex.chars().count()), elegida: 0, cierra_lista: false };
        if visual {
            e.cambia_modo();
        }
        e
    }
    /// Pasa de LaTeX a la fórmula montada y al revés. Los bloques sólo se escriben como texto.
    pub fn cambia_modo(&mut self) {
        match self.visual.take() {
            Some(mut e) => {
                e.termina();
                self.tex = e.tex();
                self.cursor = Some(self.tex.chars().count());
            }
            None if !es_bloque(&self.tex) => self.visual = Some(Editor::de(&arregla(&self.tex))),
            None => {}
        }
        self.foco = true;
    }
    pub fn termina(&mut self) -> String {
        if let Some(e) = &mut self.visual {
            e.termina();
            self.tex = e.tex();
        }
        self.tex.trim_end().trim_matches('\n').to_string()
    }
    /// Pone un trozo de LaTeX en el cursor y deja este en el primer hueco.
    pub fn mete(&mut self, ctx: &egui::Context, id: Id, t: &str) {
        if t.contains('\n') && self.visual.is_some() {
            self.cambia_modo();
        }
        if let Some(e) = &mut self.visual {
            e.pega(t);
            self.foco = true;
            return;
        }
        let r = TextEdit::load_state(ctx, id).and_then(|s| s.cursor.char_range()).map(|r| r.as_sorted_char_range());
        let n = self.tex.chars().count();
        let (a, b) = r.map_or((n, n), |r| (r.start.0.min(n), r.end.0.min(n)));
        self.cambia(a, b, t);
    }
    fn cambia(&mut self, a: usize, b: usize, t: &str) {
        let c: Vec<char> = self.tex.chars().collect();
        self.tex = c[..a.min(c.len())].iter().chain(&t.chars().collect::<Vec<_>>()).chain(&c[b.min(c.len())..]).collect();
        let hueco = ["{}", "(  ", "()", "[]", "}  &"].iter().filter_map(|h| t.find(h).map(|i| t[..i].chars().count() + if *h == "(  " { 2 } else { 1 })).min();
        self.cursor = Some(a + hueco.unwrap_or_else(|| t.chars().count()));
        self.foco = true;
    }
    pub fn orden(&mut self, ctx: &egui::Context, id: Id, o: &Orden) {
        if let (Some(e), false) = (&mut self.visual, matches!(o, Orden::Texto(t) if t.contains('\n'))) {
            o.aplica(e);
            self.foco = true;
        } else {
            let t = o.tex();
            self.mete(ctx, id, &t);
        }
    }
    /// Orden a medio escribir justo antes del cursor: dónde empieza y sus letras.
    fn a_medias(&self, cursor: usize) -> Option<(usize, String)> {
        let c: Vec<char> = self.tex.chars().take(cursor).collect();
        let i = c.iter().rposition(|x| !x.is_ascii_alphabetic())?;
        (c[i] == '\\' && !(i > 0 && c[i - 1] == '\\')).then(|| (i, c[i + 1..].iter().collect()))
    }
    /// El campo. `en` es la esquina de arriba a la izquierda, en pantalla, y `k` su aumento. Con `apunta`, el cursor va ahí.
    pub fn muestra(&mut self, ui: &mut Ui, id: Id, en: Pos2, k: f32, previa: bool, apunta: Option<Pos2>) -> Hecho {
        let t = Tokens::get(ui.ctx());
        let ctx = ui.ctx().clone();
        let mut fin = Fin::Sigue;
        let z = 14.5 * k;
        let marco = ui.painter().add(egui::Shape::Noop);
        let o = en + vec2(22.0, 9.0) * k;
        // Campo vacío: el aviso va sombreado, como un control de contenido.
        let vacio = self.visual.as_ref().map_or_else(|| self.tex.is_empty(), Editor::vacio);
        let hint = ui.painter().layout_no_wrap(pista().into(), egui::FontId::new(17.0 * k, visor::familia(Tipo::Mates)), t.text_dim);
        let pista = |ui: &Ui, o: Pos2, g: &std::sync::Arc<egui::Galley>| {
            let q = Rect::from_min_size(o, g.size());
            ui.painter().rect_filled(q.expand2(vec2(1.0, 1.0)), 0.0, t.checked);
            ui.painter().galley(q.min, g.clone(), t.text_dim);
        };
        let mut zona;
        if let Some(ed) = &mut self.visual {
            let mut b = ed.compone(&ctx, 21.0 * k, t.text);
            if vacio {
                b.trazos.clear();
            }
            let r = Rect::from_min_size(o, vec2(b.w.max(if vacio { hint.size().x } else { 20.0 * k }), b.asc + b.desc));
            zona = r;
            if vacio {
                pista(ui, r.min, &hint);
            }
            let resp = ui.interact(r.expand(6.0), id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Text);
            if self.foco || resp.clicked() {
                // Hasta que lo tiene de verdad: un campo recién creado puede perderlo.
                self.foco = !resp.has_focus();
                resp.request_focus();
            }
            ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
            let base = r.min + vec2(0.0, b.asc);
            if let Some(q) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
                ed.apunta(&b, q - base, resp.dragged() && !resp.drag_started());
            } else if let Some(q) = apunta {
                ed.apunta(&b, q - base, false);
            }
            if resp.has_focus() {
                for e in ui.input(|i| i.events.clone()) {
                    match ed.evento(&e) {
                        Acc::Acepta => fin = Fin::Acepta,
                        Acc::Sale => fin = Fin::Sale,
                        _ => {}
                    }
                }
            }
            visor::pinta(ui.painter(), &b, base, 1.0);
            ed.pinta_cursor(ui.painter(), &b, base, 1.0, t.text);
        } else {
            let foco = ui.memory(|m| m.has_focus(id));
            let estado = TextEdit::load_state(&ctx, id);
            let rango = estado.as_ref().and_then(|s| s.cursor.char_range()).map(|r| r.as_sorted_char_range());
            let cur = rango.as_ref().map(|r| r.end.0);
            let sugiere: Vec<_> = match cur.filter(|_| foco && !self.cierra_lista).and_then(|c| self.a_medias(c)) {
                Some((i, w)) if !w.is_empty() => ORDENES
                    .iter()
                    .filter(|x| x.0.starts_with(&w) && x.0 != w)
                    .chain(ORDENES.iter().filter(|x| x.0 == w && x.1.contains('{')))
                    .take(7)
                    .map(|x| (i, x.0.to_string(), x.1.to_string(), l(x.2, x.3)))
                    .collect(),
                _ => vec![],
            };
            self.elegida = self.elegida.min(sugiere.len().saturating_sub(1));
            let mut acepta_sugerida = false;
            if foco {
                let pulsa = |k: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
                if !sugiere.is_empty() {
                    if pulsa(Key::ArrowDown) {
                        self.elegida = (self.elegida + 1) % sugiere.len();
                    }
                    if pulsa(Key::ArrowUp) {
                        self.elegida = (self.elegida + sugiere.len() - 1) % sugiere.len();
                    }
                    if pulsa(Key::Escape) {
                        self.cierra_lista = true;
                    }
                    acepta_sugerida = pulsa(Key::Tab);
                } else if pulsa(Key::Tab)
                    && let Some(c) = cur
                {
                    self.tabula(c);
                }
                if pulsa(Key::Escape) {
                    fin = Fin::Sale;
                }
                if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) {
                    fin = Fin::Acepta;
                } else if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Enter)) {
                    if let Some(r) = &rango {
                        self.cambia(r.start.0, r.end.0, "\n");
                    }
                } else if pulsa(Key::Enter) {
                    match rango.as_ref().and_then(|r| self.sigue_bloque(r.start.0, r.end.0)) {
                        Some((a, b, s)) => self.cambia(a, b, &s),
                        None => fin = Fin::Acepta,
                    }
                }
            }
            if acepta_sugerida && let Some((i, _, pone, _)) = sugiere.get(self.elegida) {
                let (i, pone) = (*i, pone.clone());
                self.cambia(i, cur.unwrap_or(i), &pone);
            }
            // El cursor pedido se fija antes de pintar, para que no parpadee en otro sitio.
            if let Some(c) = self.cursor.take() {
                let mut s = TextEdit::load_state(&ctx, id).unwrap_or_default();
                s.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(c))));
                TextEdit::store_state(&ctx, id, s);
                self.foco = true;
            }
            if self.foco {
                // Hasta que lo tiene de verdad: un campo recién creado puede perderlo.
                self.foco = !foco;
                ui.memory_mut(|m| m.request_focus(id));
            }
            let mut pinta = |ui: &Ui, b: &dyn egui::TextBuffer, _w: f32| ui.fonts_mut(|f| f.layout_job(resalta(b.as_str(), z, &t)));
            let ancho = ui.fonts_mut(|f| f.layout_job(resalta(&self.tex, z, &t))).size().x;
            let antes = self.tex.clone();
            if vacio {
                pista(ui, o, &hint);
            }
            let mut hijo = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(o, vec2(ancho + 24.0 * k, 20.0 * k).max(vec2(230.0, 20.0) * k))).id_salt(id));
            let out = TextEdit::multiline(&mut self.tex).id(id).frame(egui::Frame::NONE).margin(0.0).desired_rows(1).desired_width((ancho + 24.0 * k).max(230.0 * k)).lock_focus(true).layouter(&mut pinta).show(&mut hijo);
            zona = Rect::from_min_size(o, out.galley.size().max(if vacio { hint.size() } else { vec2(20.0, 18.0) * k }));
            if self.tex != antes {
                self.cierra_lista = false;
                self.elegida = 0;
                self.cierra_llaves(&antes, out.cursor_range.map(|r| r.as_sorted_char_range().end.0));
            }
            if !sugiere.is_empty() && !acepta_sugerida {
                let c = out.cursor_range.map_or(o, |r| out.galley_pos + out.galley.pos_from_cursor(r.primary).left_bottom().to_vec2());
                if let Some(k) = self.lista(ui, id, c, &sugiere, &t)
                    && let Some((i, _, pone, _)) = sugiere.get(k)
                {
                    let (i, pone) = (*i, pone.clone());
                    self.cambia(i, cur.unwrap_or(i), &pone);
                }
            }
            // Vista previa, discreta, mientras se escribe.
            if previa && !self.tex.trim().is_empty() {
                let b = a_medias(&ctx, &self.tex, 17.0 * k, t.text_dim);
                let y = zona.max.y + 13.0 * k;
                ui.painter().line_segment([pos2(zona.min.x - 6.0 * k, y - 6.0 * k), pos2(zona.min.x + b.w.max(zona.width()) + 6.0 * k, y - 6.0 * k)], Stroke::new(1.0, t.border));
                visor::pinta(ui.painter(), &b, pos2(zona.min.x, y + b.asc), 1.0);
                zona.max = pos2(zona.max.x.max(zona.min.x + b.w), y + b.asc + b.desc);
            }
        }
        // Marco como el de los controles de contenido: el asa fuera, a la izquierda, y el menú en una tira a la derecha.
        let r = Rect::from_min_max(en + vec2(17.0, 4.0) * k, zona.max + vec2(20.0, 5.0) * k);
        let linea = Stroke::new(1.0, t.text_disabled);
        ui.painter().set(marco, egui::epaint::RectShape::new(r, 0.0, t.menu, linea, StrokeKind::Inside));
        let (toma, asa) = asa(ui, r.left_top(), k, id, &t);
        let q = Rect::from_min_max(pos2(r.max.x - 14.0 * k, r.min.y), r.max);
        let menu = ui.interact(q, id.with("menu"), Sense::click());
        ui.painter().rect(q, 0.0, if menu.hovered() { t.checked } else { t.panel }, linea, StrokeKind::Inside);
        let c = pos2(q.center().x, q.max.y - 7.0 * k);
        ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, -2.0) * k, c + vec2(3.5, -2.0) * k, c + vec2(0.0, 2.0) * k], t.text_dim, Stroke::NONE));
        Hecho { fin, mueve: toma, marco: r.union(asa), menu: Some(menu.on_hover_text(l("Formato, unidades y pasos", "Format, units and steps"))) }
    }
    fn lista(&self, ui: &Ui, id: Id, c: Pos2, v: &[(usize, String, String, &'static str)], t: &Tokens) -> Option<usize> {
        let mut o = None;
        egui::Area::new(id.with("lista")).order(egui::Order::Foreground).fixed_pos(c + vec2(-8.0, 6.0)).show(ui.ctx(), |ui| {
            kit::marco(t).inner_margin(4).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, (_, n, _, ayuda)) in v.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(250.0, 24.0), Sense::click());
                    if k == self.elegida || resp.hovered() {
                        ui.painter().rect_filled(r, 5.0, if k == self.elegida { t.checked } else { t.hover });
                    }
                    ui.painter().text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, format!("\\{n}"), theme::mono(12.5), t.text);
                    ui.painter().text(r.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, ayuda, theme::regular(11.5), t.text_dim);
                    if resp.clicked() {
                        o = Some(k);
                    }
                }
                ui.add_space(2.0);
                ui.label(egui::RichText::new(l("  Tab para completar", "  Tab to complete")).font(theme::regular(10.5)).color(t.text_disabled));
            });
        });
        o
    }
    /// Tab: al hueco siguiente entre llaves, o una sangría en un bloque.
    fn tabula(&mut self, c: usize) {
        let v: Vec<char> = self.tex.chars().collect();
        if es_bloque(&self.tex) && v[..c.min(v.len())].iter().rev().take_while(|x| **x != '\n').all(|x| x.is_whitespace()) {
            self.cambia(c, c, "    ");
            return;
        }
        let abre = |i: usize| matches!(v[i], '{' | '(' | '[') && v.get(i + 1).is_some_and(|x| matches!(x, '}' | ')' | ']'));
        self.cursor = (c..v.len()).find(|i| abre(*i)).map(|i| i + 1).or_else(|| (c..v.len()).find(|i| matches!(v[*i], '}' | ')' | ']' | '&')).map(|i| i + 1)).or(Some(v.len()));
    }
    /// Al escribir una llave se pone también la que la cierra, y al cerrarla se salta la que ya hay.
    fn cierra_llaves(&mut self, antes: &str, cur: Option<usize>) {
        let (Some(c), v) = (cur, self.tex.chars().collect::<Vec<_>>()) else { return };
        if v.len() != antes.chars().count() + 1 || c == 0 || c > v.len() {
            return;
        }
        let sigue = v.get(c).copied();
        match v[c - 1] {
            '{' if sigue.is_none_or(|x| !x.is_alphanumeric()) && !(c > 1 && v[c - 2] == '\\') => {
                self.cambia(c, c, "}");
                self.cursor = Some(c);
            }
            '}' if sigue == Some('}') && v.iter().filter(|x| **x == '}').count() > v.iter().filter(|x| **x == '{').count() => {
                self.cambia(c, c + 1, "");
                self.cursor = Some(c);
            }
            // `else:` y `elif …:` vuelven solos a la altura de su `if`.
            ':' if sigue.is_none_or(|x| x == '\n') => {
                let ini = v[..c].iter().rposition(|x| *x == '\n').map_or(0, |i| i + 1);
                let li: String = v[ini..c].iter().collect();
                let sangria = |s: &str| s.chars().take_while(|c| *c == ' ').count();
                let n = sangria(&li);
                let otra = li.trim() == "else:" || li.trim_start().starts_with("elif ");
                let previas: String = v[..ini].iter().collect();
                // El `if` más cercano que quede por encima, a la izquierda de lo que se escribe.
                let si = previas.lines().rev().map(|l| (sangria(l), l.trim_start())).find(|(k, l)| *k <= n && (l.starts_with("if ") || l.starts_with("elif ") || l.starts_with("for ") || l.starts_with("while ")));
                if otra && let Some((k, _)) = si.filter(|x| x.0 < n) {
                    self.cambia(ini, ini + n - k, "");
                    self.cursor = Some(c - (n - k));
                }
            }
            _ => {}
        }
    }
    /// Intro dentro de un bloque: sigue en otra línea con su sangría. En una línea vacía, termina.
    fn sigue_bloque(&self, a: usize, b: usize) -> Option<(usize, usize, String)> {
        let v: Vec<char> = self.tex.chars().collect();
        let ini = v[..a.min(v.len())].iter().rposition(|x| *x == '\n').map_or(0, |i| i + 1);
        let li: String = v[ini..a.min(v.len())].iter().collect();
        let t = li.split('#').next().unwrap_or("").trim_end();
        let abre = t.ends_with(':');
        if !abre && !es_bloque(&self.tex) {
            return None;
        }
        let hueco: String = li.chars().take_while(|c| c.is_whitespace()).collect();
        if t.trim().is_empty() {
            // Línea vacía: baja un nivel de sangría o, si ya no hay, termina.
            return (!hueco.is_empty()).then(|| (ini, a, hueco.chars().take(hueco.len().saturating_sub(4)).collect()));
        }
        // Sin sangría y al final del todo, la última línea es el resultado: se termina.
        if hueco.is_empty() && !abre && v[b.min(v.len())..].iter().all(|c| c.is_whitespace()) && self.tex.lines().any(|l| l.trim_end().ends_with(':')) {
            return None;
        }
        Some((a, b, format!("\n{hueco}{}", if abre { "    " } else { "" })))
    }
}
/// Colores del código: órdenes y palabras clave más vivas; llaves más tenues.
fn resalta(s: &str, z: f32, t: &Tokens) -> LayoutJob {
    let mut j = LayoutJob { wrap: egui::text::TextWrapping::no_max_width(), ..Default::default() };
    let f = |c: Color32| TextFormat { font_id: theme::mono(z), color: c, line_height: Some(z * 1.45), ..Default::default() };
    let orden = if t.dark { Color32::from_rgb(214, 184, 142) } else { Color32::from_rgb(130, 84, 30) };
    let clave = if t.dark { Color32::from_rgb(196, 168, 208) } else { Color32::from_rgb(110, 66, 130) };
    let c: Vec<(usize, char)> = s.char_indices().collect();
    let fin = |k: usize| c.get(k).map_or(s.len(), |x| x.0);
    let mut i = 0;
    while i < c.len() {
        let mut k = i + 1;
        let col = match c[i].1 {
            '\\' => {
                while c.get(k).is_some_and(|x| x.1.is_ascii_alphabetic()) {
                    k += 1;
                }
                if k == i + 1 {
                    k = (k + 1).min(c.len());
                }
                orden
            }
            '#' => {
                while c.get(k).is_some_and(|x| x.1 != '\n') {
                    k += 1;
                }
                t.text_dim
            }
            '{' | '}' | '^' | '_' | '&' => t.text_dim,
            x if x.is_alphabetic() => {
                while c.get(k).is_some_and(|x| x.1.is_alphanumeric()) {
                    k += 1;
                }
                let w = s.get(c[i].0..fin(k)).unwrap_or("");
                if matches!(w, "if" | "elif" | "else" | "for" | "while" | "in" | "and" | "or" | "not" | "def" | "return" | "break" | "continue" | "range" | "True" | "False") { clave } else { t.text }
            }
            _ => t.text,
        };
        j.append(s.get(c[i].0..fin(k)).unwrap_or(""), 0.0, f(col));
        i = k;
    }
    if s.is_empty() {
        j.append("", 0.0, f(t.text));
    }
    j
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_arregla_lo_que_no_es_latex() {
        for (a, b) in [
            ("a <= b", "a \\le  b"),
            ("2*x**2", "2\\cdot x^2"),
            ("x_12+y_{3}", "x_{12}+y_{3}"),
            ("sqrt(a*b)", "\\sqrt{a\\cdot b}"),
            ("\\text{a and b}", "\\text{a and b}"),
            ("alpha+1", "\\alpha +1"),
            ("[1,2;x**2,4]", "\\begin{bmatrix}1 & 2 \\\\ x^2 & 4\\end{bmatrix}"),
            ("\\alpha", "\\alpha"),
            ("sin(x)", "sin(x)"),
        ] {
            assert_eq!(arregla(a), b);
        }
        assert_eq!(arregla("a and b"), "a \\;\\mathbf{and}\\; b");
        // Nada de lo que se escriba a medias puede fallar.
        for s in ["\\", "sqrt(", "\"abc", "x_", "^", "\\text{", "a**", "%", "\\%"] {
            arregla(s);
        }
    }
    #[test]
    fn intro_en_un_bloque() {
        let e = |s: &str| Escribe::de(s, false);
        let n = |s: &str| s.chars().count();
        let s = "if x > 2:";
        assert_eq!(e(s).sigue_bloque(n(s), n(s)), Some((9, 9, "\n    ".into())));
        let s = "if x > 2:\n    y = 1";
        assert_eq!(e(s).sigue_bloque(n(s), n(s)), Some((n(s), n(s), "\n    ".into())));
        let s = "if x > 2:\n    y = 1\n    ";
        assert_eq!(e(s).sigue_bloque(n(s), n(s)), Some((20, 24, String::new())));
        let s = "if x > 2:\n    y = 1\n";
        assert_eq!(e(s).sigue_bloque(n(s), n(s)), None);
        assert_eq!(e("a = 3").sigue_bloque(5, 5), None);
    }
    #[test]
    fn resultado_sin_repetir_el_igual() {
        let mut h = nucleo::Hoja::new();
        for (t, r) in [("b=3 m", "b=3 m"), ("b=", "b"), ("b=cm", "b"), ("c=2b=", "c=2b"), ("\\sum_{i=1}^{3}i=", "\\sum_{i=1}^{3}i")] {
            let s = h.calcula(t);
            assert_eq!(sin_igual(t, &s), r);
        }
    }
}
