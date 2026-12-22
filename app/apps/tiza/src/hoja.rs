//! Hoja de cálculo de la pizarra: el libro, su cálculo, la miniatura y la ventana grande.
use crate::modelo::Rgb3;
use crate::mates::l;
use crate::theme::{self, Tokens};
use egui::{Align2, Color32, Event, EventFilter, Id, Key, Painter, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use nucleo::Hoja;
pub(crate) use strix_plot::libro::{COLS, Estilo, FILAS, Libro, columnas, numero, numeros, rango};
use std::collections::BTreeMap;
use strix_calc::grid::{self, CellRef, Cells, col_to_letters};
use strix_calc::{Dim, Quantity, Value, Worksheet};

const ALTO: f32 = 23.0;
const CAB: f32 = 42.0;

/// Calcula el libro con las variables de `h` y le devuelve sus celdas como variables (A1, B2…).
pub(crate) fn calcula(h: &mut Hoja, b: &Libro, _n: usize) -> Cells {
    let mut ws = Worksheet::new(strix_calc::Options { digits: 10, ..Default::default() });
    for n in h.nombres() {
        if CellRef::parse(&n).is_none()
            && let Some((v, d)) = h.si(&n)
        {
            ws.define(&n, Value::Scalar(Quantity::new(v, Dim::new(d))));
        }
    }
    let v = grid::calculate(&mut ws, &b.fuentes());
    for k in h.nombres() {
        if CellRef::parse(&k).is_some_and(|a| a.a1() == k) {
            h.quita(&k);
        }
    }
    for k in v.keys() {
        if let Some(Value::Scalar(q)) = ws.scope().get(k)
            && q.value.is_finite()
        {
            h.pon_si(k, q.value, q.dim.exponents());
        }
    }
    v
}
/// Cambia las referencias A1 de una fórmula. `f(columna, fila, fijas)`; `None` escribe #REF!.
fn referencias(s: &str, f: &dyn Fn(u32, u32, [bool; 2]) -> Option<(u32, u32)>) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut o = String::with_capacity(s.len());
    let (mut i, mut cita) = (0, false);
    while i < c.len() {
        if c[i] == '"' {
            cita = !cita;
        }
        let previo = i.checked_sub(1).and_then(|k| c.get(k)).copied();
        if !cita && !previo.is_some_and(|x| x.is_alphanumeric() || matches!(x, '_' | '.' | '$')) {
            let mut j = i;
            let fc = c.get(j) == Some(&'$');
            j += usize::from(fc);
            let l0 = j;
            while c.get(j).is_some_and(char::is_ascii_alphabetic) && j - l0 < 4 {
                j += 1;
            }
            let letras: String = c[l0..j].iter().collect();
            let ff = c.get(j) == Some(&'$');
            j += usize::from(ff);
            let d0 = j;
            while c.get(j).is_some_and(char::is_ascii_digit) {
                j += 1;
            }
            let cifras: String = c[d0..j].iter().collect();
            let sigue = c.get(j).is_some_and(|x| x.is_alphanumeric() || matches!(x, '_' | '('));
            if !letras.is_empty()
                && !cifras.is_empty()
                && !sigue
                && let Some(a) = CellRef::parse(&format!("{letras}{cifras}").to_uppercase())
            {
                match f(a.col, a.row, [fc, ff]) {
                    Some((x, y)) => {
                        let m = |b: bool| if b { "$" } else { "" };
                        o.push_str(&format!("{}{}{}{}", m(fc), col_to_letters(x), m(ff), y + 1));
                    }
                    None => o.push_str("#REF!"),
                }
                i = j;
                continue;
            }
        }
        o.push(c[i]);
        i += 1;
    }
    o
}
/// La misma fórmula copiada `df` filas y `dc` columnas más allá.
fn copiada(s: &str, df: i64, dc: i64) -> String {
    if !s.starts_with('=') {
        return s.into();
    }
    referencias(s, &|c, r, fijo| {
        let x = if fijo[0] { i64::from(c) } else { i64::from(c) + dc };
        let y = if fijo[1] { i64::from(r) } else { i64::from(r) + df };
        (x >= 0 && y >= 0).then_some((x as u32, y as u32))
    })
}
/// Inserta (`n` = 1) o quita (`n` = −1) una fila o columna en `en`.
fn desplaza(b: &mut Libro, fila: bool, en: u32, n: i64) {
    let nuevo = |c: u32, r: u32| -> Option<(u32, u32)> {
        let v = if fila { r } else { c };
        if n < 0 && v == en {
            return None;
        }
        let v = if v >= en { (i64::from(v) + n).max(0) as u32 } else { v };
        Some(if fila { (c, v) } else { (v, r) })
    };
    fn lleva<T: Clone>(m: &BTreeMap<String, T>, f: &dyn Fn(u32, u32) -> Option<(u32, u32)>) -> BTreeMap<String, T> {
        m.iter().filter_map(|(k, v)| CellRef::parse(k).and_then(|a| f(a.col, a.row)).map(|(c, r)| (CellRef::new(r, c).a1(), v.clone()))).collect()
    }
    b.celdas = lleva(&b.celdas, &nuevo);
    b.estilos = lleva(&b.estilos, &nuevo);
    for s in b.celdas.values_mut().filter(|s| s.starts_with('=')) {
        *s = referencias(s, &|c, r, _| nuevo(c, r));
    }
    if !fila {
        b.anchos = b.anchos.iter().filter_map(|(c, w)| nuevo(*c, 0).map(|x| (x.0, *w))).collect();
    }
}
fn muestra(v: &str, e: Option<&Estilo>, dec: u8) -> String {
    strix_plot::libro::muestra(v, e, dec, l("es", "en") == "es")
}
fn celda(p: &Painter, r: Rect, v: &str, e: Option<&Estilo>, dec: u8, z: f32, t: &Tokens) {
    if v.is_empty() {
        return;
    }
    let s = muestra(v, e, dec);
    let err = v.starts_with('#');
    let num = numero(v.split_whitespace().next().unwrap_or("")).is_some();
    let logico = matches!(v, "TRUE" | "FALSE");
    let s = if logico && l("es", "en") == "es" { if v == "TRUE" { "VERDADERO".into() } else { "FALSO".into() } } else { s };
    let f = if e.is_some_and(|e| e.negrita) { theme::semibold(z) } else { theme::regular(z) };
    let tinta = if err { crate::mates::ERROR } else { e.and_then(|e| e.tinta).map_or(t.text, |c| Color32::from_rgb(c[0], c[1], c[2])) };
    let tinta = if e.is_some_and(|e| e.fondo.is_some() && e.tinta.is_none()) { Color32::from_gray(25) } else { tinta };
    let a = match e.map_or(0, |e| e.alin) {
        1 => Align2::LEFT_CENTER,
        2 => Align2::CENTER_CENTER,
        3 => Align2::RIGHT_CENTER,
        _ if logico => Align2::CENTER_CENTER,
        _ if num => Align2::RIGHT_CENTER,
        _ => Align2::LEFT_CENTER,
    };
    let q = match a {
        Align2::CENTER_CENTER => r.center(),
        Align2::RIGHT_CENTER => r.right_center() - vec2(z * 0.4, 0.0),
        _ => r.left_center() + vec2(z * 0.4, 0.0),
    };
    let mut job = egui::text::LayoutJob::single_section(s, egui::TextFormat { font_id: f, color: tinta, italics: e.is_some_and(|e| e.cursiva), ..Default::default() });
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - z * 0.4);
    let g = p.layout_job(job);
    p.galley(a.anchor_size(q, g.size()).min, g, tinta);
}
fn rgb(c: Rgb3) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
/// Miniatura: tantas filas y columnas como quepan. `z` es la escala del lienzo.
pub(crate) fn miniatura(p: &Painter, r: Rect, b: &Libro, v: &Cells, dec: u8, z: f32, t: &Tokens) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    p.rect_filled(r, 6.0 * z, t.input);
    let cab = Rect::from_min_size(r.min, vec2(r.width(), 22.0 * z));
    p.rect_filled(cab, egui::CornerRadius { nw: (6.0 * z) as u8, ne: (6.0 * z) as u8, sw: 0, se: 0 }, t.panel);
    let tit = if b.titulo.is_empty() { l("Hoja", "Sheet") } else { &b.titulo };
    p.text(cab.left_center() + vec2(8.0 * z, 0.0), Align2::LEFT_CENTER, tit, theme::semibold(12.0 * z), t.text_dim);
    crate::iconos::icono(&p, Rect::from_center_size(cab.right_center() - vec2(13.0 * z, 0.0), vec2(13.0, 13.0) * z), "ampliar", t.text_dim);
    let (h, cw) = (ALTO * z, 30.0 * z);
    let y0 = cab.max.y;
    let linea = Stroke::new(1.0, t.border);
    let fuente = theme::regular(11.5 * z);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x, y0), pos2(r.max.x, y0 + h)), 0.0, t.panel);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x, y0), pos2(r.min.x + cw, r.max.y)), 0.0, t.panel);
    let mut x = r.min.x + cw;
    let mut xs = vec![];
    for c in 0..COLS {
        if x > r.max.x {
            break;
        }
        let w = b.ancho(c) * z;
        xs.push((c, x, w));
        if z > 0.35 {
            p.text(pos2(x + w / 2.0, y0 + h / 2.0), Align2::CENTER_CENTER, col_to_letters(c), fuente.clone(), t.text_dim);
        }
        x += w;
    }
    let mut y = y0 + h;
    for f in 0..FILAS {
        if y > r.max.y {
            break;
        }
        if z > 0.35 {
            p.text(pos2(r.min.x + cw / 2.0, y + h / 2.0), Align2::CENTER_CENTER, f + 1, fuente.clone(), t.text_dim);
        }
        for (c, x, w) in &xs {
            let k = CellRef::new(f, *c).a1();
            let q = Rect::from_min_size(pos2(*x, y), vec2(*w, h));
            let e = b.estilos.get(&k);
            if let Some(c) = e.and_then(|e| e.fondo) {
                p.rect_filled(q, 0.0, rgb(c));
            }
            if let Some(s) = v.get(&k)
                && z > 0.25
            {
                celda(&p, q, s, e, dec, 12.0 * z, t);
            }
        }
        p.line_segment([pos2(r.min.x, y), pos2(r.max.x, y)], linea);
        y += h;
    }
    for (_, x, _) in &xs {
        p.line_segment([pos2(*x, y0), pos2(*x, r.max.y)], linea);
    }
    p.rect_stroke(r, 6.0 * z, Stroke::new(1.0, t.border_strong), StrokeKind::Inside);
}

/// Estado de la ventana grande.
pub(crate) struct Vista {
    cur: (u32, u32),
    ancla: (u32, u32),
    entrada: Option<String>,
    /// La entrada se escribe en la barra de fórmulas y no sobre la celda.
    barra: bool,
    origen: egui::Vec2,
    sigue: bool,
    /// Tab pulsado mientras se escribe en una celda.
    tab: bool,
    /// Columna donde se empezó a escribir con Tab: Intro vuelve a ella.
    vuelta: Option<u32>,
    /// La hoja está en el documento y no en la pizarra.
    arrastra: Option<Arrastre>,
    copiado: Option<((u32, u32), Vec<Vec<String>>, String)>,
    cursor_en: usize,
    ref_desde: Option<(usize, (u32, u32))>,
    atras: Vec<Libro>,
    delante: Vec<Libro>,
}
#[derive(Clone, Copy, PartialEq)]
enum Arrastre {
    Elige,
    Ancho(u32),
    Rellena((u32, u32)),
    Ref,
}
impl Default for Vista {
    fn default() -> Self {
        Vista {
            cur: (0, 0),
            ancla: (0, 0),
            entrada: None,
            barra: false,
            origen: egui::Vec2::ZERO,
            sigue: true,
            tab: false,
            vuelta: None,
            arrastra: None,
            copiado: None,
            cursor_en: 0,
            ref_desde: None,
            atras: vec![],
            delante: vec![],
        }
    }
}
impl Vista {
}
/// Qué pide la ventana a la pizarra.
#[derive(Default)]
pub(crate) struct Pide {
    pub cierra: bool,
    pub cambia: bool,
    /// Rangos de abscisas y ordenadas de un gráfico nuevo.
    pub grafica: Option<(String, String)>,
}
const FUNCIONES: [(&str, &str, &str, &str); 34] = [
    ("SUMA", "SUM", "Suma los números", "Adds numbers"),
    ("PROMEDIO", "AVERAGE", "Media aritmética", "Arithmetic mean"),
    ("SI", "IF", "Un valor si se cumple y otro si no", "One value if true, another if false"),
    ("CONTAR", "COUNT", "Cuenta los números", "Counts numbers"),
    ("CONTARA", "COUNTA", "Cuenta las celdas con algo", "Counts non-empty cells"),
    ("MAX", "MAX", "El mayor", "Largest value"),
    ("MIN", "MIN", "El menor", "Smallest value"),
    ("REDONDEAR", "ROUND", "Redondea a unos decimales", "Rounds to given digits"),
    ("CONTAR.SI", "COUNTIF", "Cuenta las que cumplen", "Counts matching cells"),
    ("SUMAR.SI", "SUMIF", "Suma las que cumplen", "Adds matching cells"),
    ("BUSCARV", "VLOOKUP", "Busca en la primera columna", "Looks up in the first column"),
    ("INDICE", "INDEX", "Celda de un rango por posición", "Cell of a range by position"),
    ("COINCIDIR", "MATCH", "Posición de un valor", "Position of a value"),
    ("Y", "AND", "Verdadero si se cumplen todas", "True if all are true"),
    ("O", "OR", "Verdadero si se cumple alguna", "True if any is true"),
    ("NO", "NOT", "Niega una condición", "Negates a condition"),
    ("SI.ERROR", "IFERROR", "Valor alternativo si hay error", "Fallback when there is an error"),
    ("PRODUCTO", "PRODUCT", "Multiplica los números", "Multiplies numbers"),
    ("SUMAPRODUCTO", "SUMPRODUCT", "Suma de productos", "Sum of products"),
    ("RAIZ", "SQRT", "Raíz cuadrada", "Square root"),
    ("POTENCIA", "POWER", "Eleva a una potencia", "Raises to a power"),
    ("ABS", "ABS", "Valor absoluto", "Absolute value"),
    ("PI", "PI", "El número π", "The number π"),
    ("SENO", "SIN", "Seno, en radianes", "Sine, in radians"),
    ("COS", "COS", "Coseno, en radianes", "Cosine, in radians"),
    ("TAN", "TAN", "Tangente, en radianes", "Tangent, in radians"),
    ("RADIANES", "RADIANS", "De grados a radianes", "Degrees to radians"),
    ("EXP", "EXP", "e elevado a x", "e to the power x"),
    ("LN", "LN", "Logaritmo natural", "Natural logarithm"),
    ("LOG", "LOG", "Logaritmo", "Logarithm"),
    ("MEDIANA", "MEDIAN", "Valor central", "Middle value"),
    ("DESVEST", "STDEV", "Desviación típica", "Standard deviation"),
    ("ENTERO", "INT", "Parte entera", "Integer part"),
    ("RESIDUO", "MOD", "Resto de la división", "Remainder"),
];
/// Lo seleccionado: un gris medio que se ve igual en claro y en oscuro.
const MARCA: Color32 = Color32::from_rgb(143, 142, 136);
const COL_REF: [Color32; 5] =
    [Color32::from_rgb(84, 124, 178), Color32::from_rgb(196, 84, 78), Color32::from_rgb(140, 112, 178), Color32::from_rgb(98, 150, 104), Color32::from_rgb(200, 124, 66)];

impl Vista {
    fn sel(&self) -> ((u32, u32), (u32, u32)) {
        let (a, b) = (self.cur, self.ancla);
        ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
    }
    fn celdas(&self) -> impl Iterator<Item = (u32, u32)> + use<> {
        let (a, b) = self.sel();
        (a.0..=b.0).flat_map(move |r| (a.1..=b.1).map(move |c| (r, c)))
    }
    fn recuerda(&mut self, b: &Libro) {
        self.atras.push(b.clone());
        if self.atras.len() > 100 {
            self.atras.remove(0);
        }
        self.delante.clear();
    }
    fn va(&mut self, r: i64, c: i64, extiende: bool) {
        self.cur = (r.clamp(0, i64::from(FILAS) - 1) as u32, c.clamp(0, i64::from(COLS) - 1) as u32);
        if !extiende {
            self.ancla = self.cur;
        }
        self.sigue = true;
        self.vuelta = None;
    }
    /// Tab: a la celda de al lado, recordando dónde empezó la fila.
    fn tabula(&mut self, atras: bool) {
        let ini = self.vuelta.unwrap_or(self.cur.1);
        self.va(self.cur.0.into(), i64::from(self.cur.1) + if atras { -1 } else { 1 }, false);
        self.vuelta = Some(ini);
    }
    /// Intro: a la fila siguiente, en la columna donde se empezó con Tab.
    fn intro(&mut self, atras: bool) {
        let c = self.vuelta.unwrap_or(self.cur.1);
        self.va(i64::from(self.cur.0) + if atras { -1 } else { 1 }, c.into(), false);
    }
    fn acepta(&mut self, b: &mut Libro) -> bool {
        let Some(s) = self.entrada.take() else { return false };
        self.ref_desde = None;
        self.barra = false;
        let k = a1(self.cur);
        // Excel cierra los paréntesis que faltan al aceptar.
        let mut s = s;
        if s.starts_with('=') {
            let n = s.matches('(').count().saturating_sub(s.matches(')').count());
            s.extend(std::iter::repeat_n(')', n));
        }
        if b.celdas.get(&k).map_or("", String::as_str) == s {
            return false;
        }
        self.recuerda(b);
        if s.trim().is_empty() {
            b.celdas.remove(&k);
        } else {
            b.celdas.insert(k, s);
        }
        true
    }
    fn estilo(&mut self, b: &mut Libro, f: impl Fn(&mut Estilo)) -> bool {
        self.recuerda(b);
        for q in self.celdas() {
            let e = b.estilos.entry(a1(q)).or_default();
            f(e);
        }
        b.estilos.retain(|_, e| *e != Estilo::default());
        true
    }
    fn tsv(&self, v: &Cells, b: &Libro) -> (Vec<Vec<String>>, String) {
        let (a, z) = self.sel();
        let fila = |r: u32, m: &Cells| (a.1..=z.1).map(|c| m.get(&a1((r, c))).cloned().unwrap_or_default()).collect::<Vec<_>>();
        let crudo: Vec<Vec<String>> = (a.0..=z.0).map(|r| fila(r, &b.celdas)).collect();
        let t = (a.0..=z.0).map(|r| fila(r, v).join("\t")).collect::<Vec<_>>().join("\n");
        (crudo, t)
    }
    fn pega(&mut self, b: &mut Libro, t: &str) -> bool {
        let (o, _) = self.sel();
        let limpio = |s: &str| s.replace("\r\n", "\n").trim_end_matches('\n').to_string();
        let (origen, filas) = match &self.copiado {
            Some((q, m, s)) if limpio(s) == limpio(t) => (Some(*q), m.clone()),
            _ => (None, limpio(t).split('\n').map(|f| f.split('\t').map(str::to_string).collect()).collect()),
        };
        self.recuerda(b);
        // Una sola celda copiada llena toda la selección.
        let una = filas.len() == 1 && filas[0].len() == 1;
        let destinos: Vec<((u32, u32), String)> = if una {
            self.celdas().map(|q| (q, filas[0][0].clone())).collect()
        } else {
            filas.iter().enumerate().flat_map(|(i, f)| f.iter().enumerate().map(move |(j, s)| ((o.0 + i as u32, o.1 + j as u32), s.clone()))).collect()
        };
        let mut fin = o;
        for ((r, c), s) in destinos {
            if r >= FILAS || c >= COLS {
                continue;
            }
            fin = (fin.0.max(r), fin.1.max(c));
            let s = match origen {
                Some(q) if una => copiada(&s, i64::from(r) - i64::from(q.0), i64::from(c) - i64::from(q.1)),
                Some(q) => copiada(&s, i64::from(o.0) - i64::from(q.0), i64::from(o.1) - i64::from(q.1)),
                None => s,
            };
            if s.is_empty() {
                b.celdas.remove(&a1((r, c)));
            } else {
                b.celdas.insert(a1((r, c)), s);
            }
        }
        (self.cur, self.ancla) = (o, fin);
        true
    }
    /// Arrastrar la esquina: copia fórmulas, sigue series de números y repite textos.
    fn rellena(&mut self, b: &mut Libro, hasta: (u32, u32)) -> bool {
        let (a, z) = self.sel();
        let abajo = hasta.0 > z.0;
        if !abajo && hasta.1 <= z.1 {
            return false;
        }
        self.recuerda(b);
        let (n, lineas) = if abajo { (z.0 - a.0 + 1, a.1..=z.1) } else { (z.1 - a.1 + 1, a.0..=z.0) };
        for k in lineas {
            let en = |i: u32| if abajo { (a.0 + i, k) } else { (k, a.1 + i) };
            let v: Vec<Option<String>> = (0..n).map(|i| b.celdas.get(&a1(en(i))).cloned()).collect();
            let nums: Option<Vec<f64>> = v.iter().map(|s| s.as_deref().and_then(numero)).collect();
            let total = if abajo { hasta.0 - a.0 } else { hasta.1 - a.1 };
            for i in n..=total {
                let s = match &nums {
                    Some(x) if x.len() > 1 => {
                        let paso = x[x.len() - 1] - x[x.len() - 2];
                        let y = x[x.len() - 1] + paso * f64::from(i - n + 1);
                        Some(((y * 1e10).round() / 1e10).to_string())
                    }
                    _ => v[(i % n) as usize].as_ref().map(|s| {
                        let d = i64::from(i - i % n);
                        copiada(s, if abajo { d } else { 0 }, if abajo { 0 } else { d })
                    }),
                };
                let e = b.estilos.get(&a1(en(i % n))).cloned();
                match s {
                    Some(s) => b.celdas.insert(a1(en(i)), s),
                    None => b.celdas.remove(&a1(en(i))),
                };
                if let Some(e) = e {
                    b.estilos.insert(a1(en(i)), e);
                }
            }
        }
        (self.cur, self.ancla) = (a, if abajo { (hasta.0, z.1) } else { (z.0, hasta.1) });
        true
    }
    fn ordena(&mut self, b: &mut Libro, baja: bool) -> bool {
        let (a, z) = self.sel();
        if a.0 == z.0 {
            return false;
        }
        self.recuerda(b);
        let col = self.cur.1;
        let mut filas: Vec<(u32, Vec<Option<String>>)> = (a.0..=z.0).map(|r| (r, (a.1..=z.1).map(|c| b.celdas.get(&a1((r, c))).cloned()).collect())).collect();
        let k = (col - a.1) as usize;
        filas.sort_by(|x, y| {
            let (p, q) = (x.1[k].as_deref().unwrap_or(""), y.1[k].as_deref().unwrap_or(""));
            // Las vacías van siempre al final.
            let o = match (p.is_empty(), q.is_empty()) {
                (true, true) => return std::cmp::Ordering::Equal,
                (true, false) => return std::cmp::Ordering::Greater,
                (false, true) => return std::cmp::Ordering::Less,
                _ => match (numero(p), numero(q)) {
                    (Some(m), Some(n)) => m.total_cmp(&n),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    _ => p.to_lowercase().cmp(&q.to_lowercase()),
                },
            };
            if baja { o.reverse() } else { o }
        });
        for (i, (de, f)) in filas.into_iter().enumerate() {
            let r = a.0 + i as u32;
            for (j, s) in f.into_iter().enumerate() {
                let k = a1((r, a.1 + j as u32));
                match s {
                    Some(s) => b.celdas.insert(k, copiada(&s, i64::from(r) - i64::from(de), 0)),
                    None => b.celdas.remove(&k),
                };
            }
        }
        true
    }
    /// Se está escribiendo una fórmula en un sitio donde cabe una referencia.
    fn cabe_ref(&self) -> bool {
        self.entrada.as_ref().is_some_and(|s| {
            s.starts_with('=')
                && (self.ref_desde.is_some() || s.chars().take(self.cursor_en).last().is_some_and(|c| matches!(c, '=' | '(' | ';' | ',' | '+' | '-' | '*' | '/' | '^' | '<' | '>' | '&' | ':' | ' ')))
        })
    }
    fn mete_ref(&mut self, a: (u32, u32), z: (u32, u32)) {
        let cur = self.cursor_en;
        let Some(s) = &mut self.entrada else { return };
        let c: Vec<char> = s.chars().collect();
        let ini = self.ref_desde.map_or(cur, |r| r.0).min(c.len());
        let (p, q) = ((a.0.min(z.0), a.1.min(z.1)), (a.0.max(z.0), a.1.max(z.1)));
        let t = if p == q { a1(p) } else { format!("{}:{}", a1(p), a1(q)) };
        let resto: String = c[cur.max(ini).min(c.len())..].iter().collect();
        *s = c[..ini].iter().collect::<String>() + &t + &resto;
        self.ref_desde = Some((ini, a));
        self.cursor_en = ini + t.chars().count();
    }
}
fn a1(q: (u32, u32)) -> String {
    CellRef::new(q.0, q.1).a1()
}
/// Botón cuadrado de la barra de la hoja.
fn tecla(ui: &mut Ui, activo: bool, tip: &str, w: f32, pinta: impl FnOnce(&Painter, Rect, Color32)) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    if activo || resp.hovered() {
        ui.painter().rect_filled(r, 5.0, if activo { t.checked } else { t.hover });
    }
    pinta(ui.painter(), r, t.text);
    let n = tip.to_string();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, activo, &n));
    resp.on_hover_text(tip).clicked()
}
/// Da el foco y lo vuelve a pedir en los dos cuadros siguientes: un Tab recién pulsado puede haberlo
/// mandado ya a otro control.
fn enfoca(ui: &Ui, id: Id) {
    ui.memory_mut(|m| m.request_focus(id));
    ui.data_mut(|d| d.insert_temp(Id::unique("hoja-foco"), (id, 2u8)));
}
fn sostiene_foco(ui: &Ui) {
    let k = Id::unique("hoja-foco");
    if let Some((id, n)) = ui.data(|d| d.get_temp::<(Id, u8)>(k)).filter(|x| x.1 > 0) {
        ui.memory_mut(|m| m.request_focus(id));
        ui.data_mut(|d| d.insert_temp(k, (id, n - 1)));
        ui.ctx().request_repaint();
    }
}
fn letrero(s: &'static str, f: egui::FontId) -> impl FnOnce(&Painter, Rect, Color32) {
    move |p, r, c| {
        p.text(r.center(), Align2::CENTER_CENTER, s, f, c);
    }
}

/// Ventana grande, que ocupa `r`. Cambia `b` directamente y dice qué ha pasado.
pub(crate) fn ventana(ui: &mut Ui, r: Rect, b: &mut Libro, v: &Cells, vista: &mut Vista, dec: u8) -> Pide {
    let t = Tokens::get(ui.ctx());
    let mut pide = Pide::default();
    let id = Id::unique("tablero_hoja");
    ui.painter().rect_filled(r, 0.0, t.input);
    // Fondo que se queda con los clics para que no lleguen al lienzo.
    ui.interact(r, id.with("fondo"), Sense::click_and_drag());
    // Antes que los campos de texto, que con Tab pasarían el foco a otro sitio.
    vista.tab = vista.entrada.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab));
    let rejilla_id = id.with("rejilla");
    let entrada_id = id.with("entrada");

    // ---- barra de botones
    let barra = Rect::from_min_size(r.min, vec2(r.width(), 40.0));
    ui.painter().rect_filled(barra, 0.0, t.ribbon);
    let est = b.estilos.get(&a1(vista.cur)).cloned().unwrap_or_default();
    ui.scope_builder(egui::UiBuilder::new().max_rect(barra.shrink2(vec2(10.0, 6.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let (q, _) = ui.allocate_exact_size(vec2(26.0, 28.0), Sense::hover());
        crate::iconos::icono(ui.painter(), q.shrink(3.0), "hoja", t.text);
        ui.add(egui::TextEdit::singleline(&mut b.titulo).desired_width(110.0).hint_text(l("Hoja", "Sheet")).font(theme::semibold(13.0)));
        ui.separator();
        if tecla(ui, false, l("Deshacer (Ctrl+Z)", "Undo (Ctrl+Z)"), 28.0, |p, r, c| crate::iconos::icono(p, r.shrink(4.0), "deshacer", c)) && deshacer(vista, b, false) {
            pide.cambia = true;
        }
        if tecla(ui, false, l("Rehacer (Ctrl+Y)", "Redo (Ctrl+Y)"), 28.0, |p, r, c| crate::iconos::icono(p, r.shrink(4.0), "rehacer", c)) && deshacer(vista, b, true) {
            pide.cambia = true;
        }
        ui.separator();
        if tecla(ui, est.negrita, l("Negrita (Ctrl+B)", "Bold (Ctrl+B)"), 28.0, letrero("B", theme::semibold(15.0))) {
            pide.cambia |= vista.estilo(b, |e| e.negrita = !est.negrita);
        }
        if tecla(ui, est.cursiva, l("Cursiva (Ctrl+I)", "Italic (Ctrl+I)"), 28.0, |p, r, c| {
            let j = egui::text::LayoutJob::single_section("I".into(), egui::TextFormat { font_id: theme::medium(15.0), color: c, italics: true, ..Default::default() });
            let g = p.layout_job(j);
            p.galley(r.center() - g.size() / 2.0, g, c);
        }) {
            pide.cambia |= vista.estilo(b, |e| e.cursiva = !est.cursiva);
        }
        for fondo in [true, false] {
            let actual = if fondo { est.fondo } else { est.tinta };
            let tip = if fondo { l("Color de la celda", "Fill colour") } else { l("Color del texto", "Text colour") };
            let (q, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(q, 5.0, t.hover);
            }
            let c = actual.map_or(if fondo { Color32::from_rgb(255, 224, 110) } else { Color32::from_rgb(214, 48, 49) }, rgb);
            if fondo {
                ui.painter().rect(Rect::from_center_size(q.center() - vec2(0.0, 3.0), vec2(13.0, 11.0)), 2.0, c, Stroke::new(1.2, t.icon), StrokeKind::Outside);
            } else {
                ui.painter().text(q.center() - vec2(0.0, 3.0), Align2::CENTER_CENTER, "A", theme::semibold(14.0), t.text);
            }
            ui.painter().rect_filled(Rect::from_center_size(q.center() + vec2(0.0, 9.0), vec2(16.0, 3.0)), 1.0, c);
            egui::Popup::menu(&resp).show(|ui| {
                ui.set_width(188.0);
                if let Some(c) = crate::kit::paleta(ui, actual, if fondo { &crate::modelo::NOTAS } else { &crate::modelo::COLORES }) {
                    pide.cambia |= vista.estilo(b, |e| if fondo { e.fondo = c } else { e.tinta = c });
                    ui.close();
                }
            });
            resp.on_hover_text(tip);
        }
        ui.separator();
        for (k, tip) in [(1, l("Alinear a la izquierda", "Align left")), (2, l("Centrar", "Centre")), (3, l("Alinear a la derecha", "Align right"))] {
            if tecla(ui, est.alin == k, tip, 28.0, |p, r, c| {
                for (i, w) in [14.0, 9.0, 14.0, 9.0].iter().enumerate() {
                    let y = r.center().y - 6.0 + i as f32 * 4.0;
                    let x = r.center().x - 7.0 + (14.0 - w) * f32::from(k - 1) / 2.0;
                    p.line_segment([pos2(x, y), pos2(x + w, y)], Stroke::new(1.5, c));
                }
            }) {
                pide.cambia |= vista.estilo(b, |e| e.alin = if est.alin == k { 0 } else { k });
            }
        }
        ui.separator();
        for (k, s, tip) in [(1u8, "1 000", l("Número con miles", "Number with thousands")), (2, "%", l("Porcentaje", "Percent")), (3, "€", l("Euros", "Euros")), (4, "10ⁿ", l("Científico", "Scientific"))] {
            if tecla(ui, est.formato == k, tip, if k == 1 { 42.0 } else { 30.0 }, letrero(s, theme::medium(12.5))) {
                pide.cambia |= vista.estilo(b, |e| e.formato = if est.formato == k { 0 } else { k });
            }
        }
        for (d, s, tip) in [(1i8, ",00→", l("Más decimales", "More decimals")), (-1, "→,0", l("Menos decimales", "Fewer decimals"))] {
            if tecla(ui, false, tip, 36.0, letrero(s, theme::medium(11.5))) {
                pide.cambia |= vista.estilo(b, |e| e.dec = Some(e.dec.unwrap_or(2).saturating_add_signed(d).min(12)));
            }
        }
        ui.separator();
        if tecla(ui, false, l("Autosuma (Alt+=)", "AutoSum (Alt+=)"), 28.0, letrero("Σ", theme::semibold(16.0))) {
            autosuma(vista, b);
            enfoca(ui, entrada_id);
        }
        for (baja, s, tip) in [(false, "A↓Z", l("Ordenar de menor a mayor", "Sort ascending")), (true, "Z↓A", l("Ordenar de mayor a menor", "Sort descending"))] {
            if tecla(ui, false, tip, 36.0, letrero(s, theme::medium(11.5))) {
                pide.cambia |= vista.ordena(b, baja);
            }
        }
        let mas = ui.button(l("Filas y columnas", "Rows & columns"));
        egui::Popup::menu(&mas).show(|ui| {
            for (s, fila, d, n) in [
                (l("Insertar fila encima", "Insert row above"), true, 0, 1i64),
                (l("Insertar fila debajo", "Insert row below"), true, 1, 1),
                (l("Eliminar fila", "Delete row"), true, 0, -1),
                (l("Insertar columna a la izquierda", "Insert column left"), false, 0, 1),
                (l("Insertar columna a la derecha", "Insert column right"), false, 1, 1),
                (l("Eliminar columna", "Delete column"), false, 0, -1),
            ] {
                if ui.button(s).clicked() {
                    vista.recuerda(b);
                    desplaza(b, fila, if fila { vista.cur.0 } else { vista.cur.1 } + d, n);
                    pide.cambia = true;
                }
            }
        });
        if tecla(ui, false, l("Gráfico con lo seleccionado", "Chart from selection"), 32.0, |p, r, c| crate::iconos::icono(p, r.shrink(4.0), "grafica", c)) {
            let (a, z) = vista.sel();
            let rg = |c: u32| format!("{}:{}", a1((a.0, c)), a1((z.0, c)));
            pide.grafica = Some(if z.1 > a.1 { (rg(a.1), rg(z.1)) } else { (String::new(), rg(a.1)) });
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new(egui::RichText::new(l("Volver a la pizarra", "Back to the board")).font(theme::semibold(12.5)).color(t.text)).fill(t.checked)).clicked() {
                pide.cierra = true;
            }
        });
    });

    // ---- barra de fórmulas
    let fx = Rect::from_min_size(barra.left_bottom(), vec2(r.width(), 32.0));
    ui.painter().rect_filled(fx, 0.0, t.panel);
    let caja_n = Rect::from_min_size(fx.min + vec2(8.0, 4.0), vec2(82.0, 24.0));
    ui.painter().rect(caja_n, 4.0, t.input, Stroke::new(1.0, t.input_border), StrokeKind::Inside);
    let (sa, sz) = vista.sel();
    let nombre = if sa == sz { a1(vista.cur) } else { format!("{}:{}", a1(sa), a1(sz)) };
    ui.painter().text(caja_n.center(), Align2::CENTER_CENTER, nombre, theme::medium(12.0), t.text);
    ui.painter().text(pos2(caja_n.max.x + 16.0, fx.center().y), Align2::CENTER_CENTER, "fx", theme::semibold(13.0), MARCA);
    let campo = Rect::from_min_max(pos2(caja_n.max.x + 32.0, fx.min.y + 4.0), fx.max - vec2(8.0, 4.0));
    if vista.barra && vista.entrada.is_some() {
        if escribe(ui, vista, campo, entrada_id, false) {
            pide.cambia |= vista.acepta(b);
            vista.intro(false);
            enfoca(ui, rejilla_id);
        }
    } else {
        ui.painter().rect(campo, 4.0, t.input, Stroke::new(1.0, t.input_border), StrokeKind::Inside);
        let s = vista.entrada.clone().unwrap_or_else(|| b.celdas.get(&a1(vista.cur)).cloned().unwrap_or_default());
        ui.painter().with_clip_rect(campo).text(campo.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, s, theme::regular(13.0), t.text);
        if ui.interact(campo, id.with("fx"), Sense::click()).on_hover_cursor(egui::CursorIcon::Text).clicked() {
            let s = vista.entrada.take().unwrap_or_else(|| b.celdas.get(&a1(vista.cur)).cloned().unwrap_or_default());
            vista.cursor_en = s.chars().count();
            vista.entrada = Some(s);
            vista.barra = true;
            enfoca(ui, entrada_id);
        }
    }

    // ---- rejilla
    let pie = 24.0;
    let g = Rect::from_min_max(fx.left_bottom(), r.max - vec2(0.0, pie));
    let dentro = Rect::from_min_max(g.min + vec2(CAB, ALTO), g.max);
    let resp = ui.interact(g, rejilla_id, Sense::click_and_drag());
    let anchos: Vec<f32> = (0..COLS).map(|c| b.ancho(c)).collect();
    let col_x = |c: u32| anchos.iter().take(c as usize).sum::<f32>();
    let total = vec2(col_x(COLS), FILAS as f32 * ALTO);
    if vista.sigue {
        vista.sigue = false;
        let (x, y) = (col_x(vista.cur.1), vista.cur.0 as f32 * ALTO);
        let (w, h) = (b.ancho(vista.cur.1), ALTO);
        vista.origen.x = vista.origen.x.min(x).max(x + w - dentro.width());
        vista.origen.y = vista.origen.y.min(y).max(y + h - dentro.height());
    }
    if ui.rect_contains_pointer(g) {
        vista.origen -= ui.input(|i| i.smooth_scroll_delta());
    }
    vista.origen = vista.origen.max(egui::Vec2::ZERO).min((total - dentro.size()).max(egui::Vec2::ZERO));
    let mut xs = vec![];
    let mut x = dentro.min.x - vista.origen.x;
    for c in 0..COLS {
        let w = b.ancho(c);
        if x + w > dentro.min.x && x < dentro.max.x {
            xs.push((c, x, w));
        }
        x += w;
    }
    let f0 = (vista.origen.y / ALTO) as u32;
    let ys: Vec<(u32, f32)> = (f0..FILAS).map(|f| (f, dentro.min.y + f as f32 * ALTO - vista.origen.y)).take_while(|(_, y)| *y < dentro.max.y).collect();
    let origen = vista.origen;
    let en = |p: egui::Pos2| -> (u32, u32) {
        let f = ((p.y - dentro.min.y + origen.y) / ALTO).max(0.0) as u32;
        let mut x = dentro.min.x - origen.x;
        let mut c = 0;
        for w in anchos.iter().take(COLS as usize - 1) {
            if x + w > p.x {
                break;
            }
            x += w;
            c += 1;
        }
        (f.min(FILAS - 1), c)
    };
    let rect_de = |a: (u32, u32), z: (u32, u32)| {
        let p = |r: u32, c: u32| dentro.min + vec2(col_x(c), r as f32 * ALTO) - origen;
        Rect::from_min_max(p(a.0, a.1), p(z.0 + 1, z.1 + 1))
    };
    let p = ui.painter().with_clip_rect(g);
    let pd = ui.painter().with_clip_rect(dentro);
    let linea = Stroke::new(1.0, t.border);
    for (f, y) in &ys {
        for (c, x, w) in &xs {
            let k = a1((*f, *c));
            let q = Rect::from_min_size(pos2(*x, *y), vec2(*w, ALTO));
            let e = b.estilos.get(&k);
            if let Some(c) = e.and_then(|e| e.fondo) {
                pd.rect_filled(q, 0.0, rgb(c));
            }
            if let Some(s) = v.get(&k) {
                celda(&pd, q, s, e, dec, 13.0, &t);
            }
        }
        pd.line_segment([pos2(dentro.min.x, y + ALTO), pos2(dentro.max.x, y + ALTO)], linea);
    }
    for (_, x, w) in &xs {
        pd.line_segment([pos2(x + w, dentro.min.y), pos2(x + w, dentro.max.y)], linea);
    }
    // Selección, y las referencias de la fórmula que se escribe, cada una de su color.
    let marco = rect_de(sa, sz);
    if sa != sz {
        pd.rect_filled(marco, 0.0, MARCA.gamma_multiply(0.14));
    }
    pd.rect_stroke(marco, 0.0, Stroke::new(2.0, MARCA), StrokeKind::Middle);
    let asa = Rect::from_center_size(marco.max, vec2(8.0, 8.0));
    pd.rect(asa, 1.0, MARCA, Stroke::new(1.0, t.input), StrokeKind::Outside);
    if let Some(s) = vista.entrada.as_ref().filter(|s| s.starts_with('=')) {
        for (i, w) in s.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, ':' | '$'))).filter_map(rango).enumerate() {
            let q = rect_de((w.0.row, w.0.col), (w.1.row, w.1.col));
            let c = COL_REF[i % COL_REF.len()];
            pd.rect(q, 0.0, c.gamma_multiply(0.1), Stroke::new(1.6, c), StrokeKind::Inside);
        }
    }
    if let Some(Arrastre::Rellena(h)) = vista.arrastra {
        pd.rect_stroke(rect_de(sa, (h.0.max(sz.0), h.1.max(sz.1))), 0.0, Stroke::new(1.0, MARCA), StrokeKind::Middle);
    }
    // Cabeceras.
    p.rect_filled(Rect::from_min_max(g.min, pos2(g.max.x, dentro.min.y)), 0.0, t.panel);
    p.rect_filled(Rect::from_min_max(g.min, pos2(dentro.min.x, g.max.y)), 0.0, t.panel);
    let pc = ui.painter().with_clip_rect(Rect::from_min_max(pos2(dentro.min.x, g.min.y), g.max));
    for (c, x, w) in &xs {
        let q = Rect::from_min_size(pos2(*x, g.min.y), vec2(*w, ALTO));
        let s = (sa.1..=sz.1).contains(c);
        if s {
            pc.rect_filled(q, 0.0, MARCA.gamma_multiply(0.22));
        }
        pc.text(q.center(), Align2::CENTER_CENTER, col_to_letters(*c), if s { theme::semibold(12.0) } else { theme::regular(12.0) }, if s { t.text } else { t.text_dim });
        pc.line_segment([q.right_top(), q.right_bottom()], linea);
    }
    let pf = ui.painter().with_clip_rect(Rect::from_min_max(pos2(g.min.x, dentro.min.y), g.max));
    for (f, y) in &ys {
        let q = Rect::from_min_size(pos2(g.min.x, *y), vec2(CAB, ALTO));
        let s = (sa.0..=sz.0).contains(f);
        if s {
            pf.rect_filled(q, 0.0, MARCA.gamma_multiply(0.22));
        }
        pf.text(q.center(), Align2::CENTER_CENTER, f + 1, if s { theme::semibold(12.0) } else { theme::regular(12.0) }, if s { t.text } else { t.text_dim });
        pf.line_segment([q.left_bottom(), q.right_bottom()], linea);
    }

    // ---- ratón
    let q = resp.interact_pointer_pos().or(ui.input(|i| i.pointer.hover_pos()));
    let borde = q.filter(|q| q.y < dentro.min.y && q.y > g.min.y).and_then(|q| xs.iter().find(|(_, x, w)| (x + w - q.x).abs() < 4.0).map(|x| x.0));
    let sobre_asa = vista.entrada.is_none() && q.is_some_and(|q| asa.expand(3.0).contains(q));
    if ui.rect_contains_pointer(g) {
        if borde.is_some() || matches!(vista.arrastra, Some(Arrastre::Ancho(_))) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
        } else if sobre_asa {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        } else if q.is_some_and(|q| dentro.contains(q)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Cell);
        }
    }
    let pulsa = resp.contains_pointer() && ui.input(|i| i.pointer.primary_pressed());
    let may = ui.input(|i| i.modifiers.shift);
    if pulsa && let Some(q) = q {
        let k = en(q);
        if let Some(c) = borde {
            vista.recuerda(b);
            vista.arrastra = Some(Arrastre::Ancho(c));
        } else if sobre_asa {
            vista.arrastra = Some(Arrastre::Rellena(sz));
        } else if vista.cabe_ref() && dentro.contains(q) {
            vista.ref_desde = None;
            vista.mete_ref(k, k);
            vista.arrastra = Some(Arrastre::Ref);
            enfoca(ui, entrada_id);
        } else {
            pide.cambia |= vista.acepta(b);
            if q.x < dentro.min.x && q.y < dentro.min.y {
                (vista.cur, vista.ancla) = ((0, 0), b.usado());
            } else if q.x < dentro.min.x {
                (vista.cur, vista.ancla) = ((k.0, 0), (k.0, COLS - 1));
            } else if q.y < dentro.min.y {
                (vista.cur, vista.ancla) = ((0, k.1), (FILAS - 1, k.1));
            } else {
                if may {
                    vista.ancla = k;
                } else {
                    (vista.cur, vista.ancla) = (k, k);
                }
                vista.arrastra = Some(Arrastre::Elige);
            }
            enfoca(ui, rejilla_id);
        }
    }
    if ui.input(|i| i.pointer.primary_down())
        && let Some(q) = ui.input(|i| i.pointer.latest_pos())
    {
        match vista.arrastra {
            Some(Arrastre::Elige) => vista.ancla = en(q),
            Some(Arrastre::Ancho(c)) => {
                if let Some(x) = xs.iter().find(|x| x.0 == c) {
                    b.anchos.insert(c, (q.x - x.1).clamp(24.0, 600.0));
                }
            }
            Some(Arrastre::Rellena(_)) => {
                let k = en(q);
                // Sólo en una dirección: la que más se aleja.
                let abajo = k.0.saturating_sub(sz.0) >= k.1.saturating_sub(sz.1);
                vista.arrastra = Some(Arrastre::Rellena(if abajo { (k.0.max(sz.0), sz.1) } else { (sz.0, k.1.max(sz.1)) }));
            }
            Some(Arrastre::Ref) => {
                if let Some((_, a)) = vista.ref_desde {
                    vista.mete_ref(a, en(q));
                }
            }
            None => {}
        }
        // Al llegar al borde, la hoja se desplaza sola.
        if vista.arrastra.is_some_and(|a| !matches!(a, Arrastre::Ancho(_))) && !dentro.contains(q) {
            vista.origen += (q - dentro.clamp(q)) * 0.3;
            ui.ctx().request_repaint();
        }
    } else if let Some(a) = vista.arrastra.take() {
        match a {
            Arrastre::Rellena(h) => pide.cambia |= vista.rellena(b, h),
            Arrastre::Ancho(_) => pide.cambia = true,
            Arrastre::Elige | Arrastre::Ref => {}
        }
    }
    if resp.double_clicked() && vista.entrada.is_none() {
        if let Some(c) = borde {
            // Ajusta la columna a lo que contiene.
            let w = v.iter().filter(|(k, _)| CellRef::parse(k).is_some_and(|a| a.col == c)).map(|(k, s)| muestra(s, b.estilos.get(k), dec).chars().count()).max().unwrap_or(0);
            b.anchos.insert(c, (w as f32 * 7.2 + 16.0).clamp(40.0, 600.0));
            pide.cambia = true;
        } else if q.is_some_and(|q| dentro.contains(q)) {
            abre(vista, b, None);
            enfoca(ui, entrada_id);
        }
    }

    // ---- teclado
    if vista.entrada.is_none() {
        let foco = ui.memory(|m| m.focused());
        if foco.is_none() {
            enfoca(ui, rejilla_id);
        }
        ui.memory_mut(|m| m.set_focus_lock_filter(rejilla_id, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
        if foco == Some(rejilla_id) {
            teclado(ui, b, v, vista, &mut pide, dentro);
            if vista.entrada.is_some() {
                enfoca(ui, entrada_id);
                // Lo tecleado ya está en la celda: que el campo no lo repita.
                ui.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Text(_) | Event::Key { .. })));
            }
        }
    }
    if vista.entrada.is_some() && !vista.barra {
        let q = rect_de(vista.cur, vista.cur);
        let w = vista.entrada.as_ref().map_or(0.0, |s| s.chars().count() as f32 * 7.6 + 24.0).max(q.width()).min(dentro.max.x - q.min.x);
        let campo = Rect::from_min_size(q.min, vec2(w, ALTO));
        if escribe(ui, vista, campo, entrada_id, true) {
            pide.cambia |= vista.acepta(b);
            vista.intro(false);
            enfoca(ui, rejilla_id);
        }
    }
    if vista.entrada.is_some() {
        // Tab acepta y pasa a la derecha; Esc descarta.
        let (tab, esc) = (std::mem::take(&mut vista.tab), ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)));
        if esc {
            vista.entrada = None;
            vista.barra = false;
            vista.ref_desde = None;
        } else if tab {
            pide.cambia |= vista.acepta(b);
            vista.tabula(false);
        }
        if tab || esc {
            enfoca(ui, rejilla_id);
        }
    }

    sostiene_foco(ui);
    // ---- pie con suma, media y recuento
    let pr = Rect::from_min_max(pos2(r.min.x, r.max.y - pie), r.max);
    ui.painter().rect_filled(pr, 0.0, t.panel);
    ui.painter().line_segment([pr.left_top(), pr.right_top()], linea);
    if sa != sz {
        let n: Vec<f64> = numeros(v, &format!("{}:{}", a1(sa), a1(sz))).unwrap_or_default();
        if !n.is_empty() {
            let s: f64 = n.iter().sum();
            let m = |x: f64| muestra(&x.to_string(), None, dec);
            let txt = format!(
                "{}: {}     {}: {}     {}: {}     Mín: {}     Máx: {}",
                l("Media", "Average"),
                m(s / n.len() as f64),
                l("Recuento", "Count"),
                n.len(),
                l("Suma", "Sum"),
                m(s),
                m(n.iter().copied().fold(f64::INFINITY, f64::min)),
                m(n.iter().copied().fold(f64::NEG_INFINITY, f64::max))
            );
            ui.painter().text(pr.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, txt, theme::medium(11.5), t.text);
        }
    }
    ui.painter().text(
        pr.left_center() + vec2(14.0, 0.0),
        Align2::LEFT_CENTER,
        l("Las variables de antes se usan por su nombre, y las celdas valen en las fórmulas de más abajo", "Earlier variables work by name, and cells can be used in formulas further down"),
        theme::regular(11.0),
        t.text_dim,
    );
    pide
}
fn abre(vista: &mut Vista, b: &Libro, con: Option<String>) {
    let s = con.unwrap_or_else(|| b.celdas.get(&a1(vista.cur)).cloned().unwrap_or_default());
    vista.ancla = vista.cur;
    vista.cursor_en = s.chars().count();
    vista.entrada = Some(s);
    vista.barra = false;
    vista.ref_desde = None;
    vista.sigue = true;
}
fn deshacer(vista: &mut Vista, b: &mut Libro, rehace: bool) -> bool {
    let (de, a) = if rehace { (&mut vista.delante, &mut vista.atras) } else { (&mut vista.atras, &mut vista.delante) };
    let Some(x) = de.pop() else { return false };
    a.push(std::mem::replace(b, x));
    true
}
fn autosuma(vista: &mut Vista, b: &Libro) {
    let (r, c) = vista.cur;
    let hay = |r: u32, c: u32| b.celdas.get(&a1((r, c))).is_some_and(|s| s.starts_with('=') || numero(s).is_some());
    let mut i = r;
    while i > 0 && hay(i - 1, c) {
        i -= 1;
    }
    let mut j = c;
    while i == r && j > 0 && hay(r, j - 1) {
        j -= 1;
    }
    let f = l("SUMA", "SUM");
    let s = if i < r {
        format!("={f}({}:{})", a1((i, c)), a1((r - 1, c)))
    } else if j < c {
        format!("={f}({}:{})", a1((r, j)), a1((r, c - 1)))
    } else {
        format!("={f}(")
    };
    abre(vista, b, Some(s));
}
fn teclado(ui: &mut Ui, b: &mut Libro, v: &Cells, vista: &mut Vista, pide: &mut Pide, dentro: Rect) {
    for e in ui.input(|i| i.events.clone()) {
        let (r, c) = (i64::from(vista.cur.0), i64::from(vista.cur.1));
        match e {
            Event::Text(s) if vista.entrada.is_none() => abre(vista, b, Some(s)),
            Event::Text(s) => {
                if let Some(x) = &mut vista.entrada {
                    x.push_str(&s);
                    vista.cursor_en = x.chars().count();
                }
            }
            Event::Copy | Event::Cut => {
                let (m, s) = vista.tsv(v, b);
                ui.ctx().copy_text(s.clone());
                vista.copiado = Some((vista.sel().0, m, s));
                if matches!(e, Event::Cut) {
                    vista.recuerda(b);
                    vista.celdas().for_each(|q| {
                        b.celdas.remove(&a1(q));
                    });
                    pide.cambia = true;
                }
            }
            Event::Paste(s) => pide.cambia |= vista.pega(b, &s),
            Event::Key { key, pressed: true, modifiers: m, .. } => {
                let mv = |vista: &mut Vista, dr: i64, dc: i64| {
                    let (mut r, mut c) = if m.shift { (i64::from(vista.ancla.0), i64::from(vista.ancla.1)) } else { (r, c) };
                    let lleno = |r: i64, c: i64| r >= 0 && c >= 0 && b.celdas.contains_key(&a1((r as u32, c as u32)));
                    r += dr;
                    c += dc;
                    if m.command {
                        // Ctrl+flecha: hasta el final del bloque de datos.
                        let en = lleno(r, c);
                        for _ in 0..FILAS {
                            let (nr, nc) = (r + dr, c + dc);
                            if nr < 0 || nc < 0 || nr >= i64::from(FILAS) || nc >= i64::from(COLS) || (en && !lleno(nr, nc)) || (!en && lleno(r, c)) {
                                break;
                            }
                            (r, c) = (nr, nc);
                        }
                    }
                    if m.shift {
                        vista.ancla = (r.clamp(0, i64::from(FILAS) - 1) as u32, c.clamp(0, i64::from(COLS) - 1) as u32);
                    } else {
                        vista.va(r, c, false);
                    }
                };
                match key {
                    Key::ArrowDown => mv(vista, 1, 0),
                    Key::ArrowUp => mv(vista, -1, 0),
                    Key::ArrowLeft => mv(vista, 0, -1),
                    Key::ArrowRight => mv(vista, 0, 1),
                    Key::Tab => vista.tabula(m.shift),
                    Key::Enter => vista.intro(m.shift),
                    Key::PageDown => vista.va(r + (dentro.height() / ALTO) as i64, c, m.shift),
                    Key::PageUp => vista.va(r - (dentro.height() / ALTO) as i64, c, m.shift),
                    Key::Home => vista.va(if m.command { 0 } else { r }, 0, m.shift),
                    Key::End => {
                        let u = b.usado();
                        vista.va(if m.command { u.0.into() } else { r }, u.1.into(), m.shift);
                    }
                    Key::F2 => abre(vista, b, None),
                    Key::Equals if m.alt => autosuma(vista, b),
                    Key::Delete | Key::Backspace => {
                        vista.recuerda(b);
                        vista.celdas().for_each(|q| {
                            b.celdas.remove(&a1(q));
                        });
                        pide.cambia = true;
                    }
                    Key::Escape => pide.cierra = true,
                    Key::A if m.command => (vista.cur, vista.ancla) = ((0, 0), b.usado()),
                    Key::Z if m.command => pide.cambia |= deshacer(vista, b, m.shift),
                    Key::Y if m.command => pide.cambia |= deshacer(vista, b, true),
                    Key::B if m.command => {
                        let n = b.estilos.get(&a1(vista.cur)).is_some_and(|e| e.negrita);
                        pide.cambia |= vista.estilo(b, |e| e.negrita = !n);
                    }
                    Key::I if m.command => {
                        let n = b.estilos.get(&a1(vista.cur)).is_some_and(|e| e.cursiva);
                        pide.cambia |= vista.estilo(b, |e| e.cursiva = !n);
                    }
                    Key::D | Key::R if m.command => {
                        // Rellenar hacia abajo o a la derecha con la primera fila o columna.
                        let (a, z) = vista.sel();
                        let abajo = key == Key::D;
                        (vista.cur, vista.ancla) = (a, if abajo { (a.0, z.1) } else { (z.0, a.1) });
                        pide.cambia |= vista.rellena(b, z);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
/// Campo de entrada de una celda, con ayuda de funciones. `true` al pulsar Intro.
fn escribe(ui: &mut Ui, vista: &mut Vista, r: Rect, id: Id, sobre: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let Some(mut s) = vista.entrada.take() else { return false };
    let antes = s.clone();
    // El cursor sigue a las referencias que se meten con el ratón.
    if vista.ref_desde.is_some() || !ui.memory(|m| m.has_focus(id)) {
        let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
        let cc = egui::text::CCursor::new(vista.cursor_en);
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(cc)));
        st.store(ui.ctx(), id);
    }
    ui.painter().rect(r.expand(1.0), 2.0, t.input, Stroke::new(2.0, MARCA), StrokeKind::Outside);
    let te = egui::TextEdit::singleline(&mut s).id(id).frame(egui::Frame::NONE).font(theme::regular(13.0)).margin(egui::Margin::symmetric(5, 3)).lock_focus(true).desired_width(r.width());
    let mut hijo = ui.new_child(egui::UiBuilder::new().max_rect(r));
    let out = te.show(&mut hijo);
    if let Some(c) = out.cursor_range {
        vista.cursor_en = c.primary.index.into();
    }
    if s != antes {
        vista.ref_desde = None;
    }
    // Funciones que empiezan por lo que se escribe.
    let pre: String = s.chars().take(vista.cursor_en).collect();
    let pal: String = pre.chars().rev().take_while(|c| c.is_alphabetic() || *c == '.').collect::<Vec<_>>().into_iter().rev().collect();
    let mut acepta = ui.input(|i| i.key_pressed(Key::Enter));
    if s.starts_with('=') && !pal.is_empty() {
        let es = l("es", "en") == "es";
        let c: Vec<_> = FUNCIONES.iter().filter(|f| (if es { f.0 } else { f.1 }).to_lowercase().starts_with(&pal.to_lowercase())).take(7).collect();
        let exacta = c.iter().any(|f| (if es { f.0 } else { f.1 }).eq_ignore_ascii_case(&pal));
        if !c.is_empty() {
            let mut elegida = None;
            egui::Area::new(id.with("ayuda")).order(egui::Order::Foreground).fixed_pos(r.left_bottom() + vec2(0.0, if sobre { 4.0 } else { 6.0 })).show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    for f in &c {
                        let n = if es { f.0 } else { f.1 };
                        let txt = egui::RichText::new(format!("{n}   {}", l(f.2, f.3))).font(theme::regular(12.0));
                        if ui.add(egui::Button::new(txt).frame(false).min_size(vec2(270.0, 22.0))).clicked() {
                            elegida = Some(n);
                        }
                    }
                });
            });
            if elegida.is_none() && !exacta && std::mem::take(&mut vista.tab) {
                elegida = c.first().map(|f| if es { f.0 } else { f.1 });
            }
            if let Some(n) = elegida {
                let ini = vista.cursor_en - pal.chars().count();
                let resto: String = s.chars().skip(vista.cursor_en).collect();
                s = s.chars().take(ini).collect::<String>() + n + "(" + &resto;
                vista.cursor_en = ini + n.chars().count() + 1;
                let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(vista.cursor_en))));
                st.store(ui.ctx(), id);
                enfoca(ui, id);
                acepta = false;
            }
        }
    }
    vista.entrada = Some(s);
    acepta
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn libro(v: &[(&str, &str)]) -> Libro {
        Libro { celdas: v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), ..Libro::default() }
    }
    #[test]
    fn copiar_y_rellenar_mueven_las_referencias() {
        assert_eq!(copiada("=A1+$B$2*SUMA(C$1:C3)&\"A1\"", 2, 1), "=B3+$B$2*SUMA(D$1:D5)&\"A1\"");
        let mut b = libro(&[("A1", "1"), ("A2", "3"), ("B1", "=A1*2")]);
        let mut v = Vista { cur: (0, 0), ancla: (1, 0), ..Vista::default() };
        assert!(v.rellena(&mut b, (4, 0)));
        assert_eq!(b.celdas["A5"], "9");
        (v.cur, v.ancla) = ((0, 1), (0, 1));
        v.rellena(&mut b, (4, 1));
        assert_eq!(b.celdas["B5"], "=A5*2");
        let c = calcula(&mut Hoja::new(), &b, 1);
        assert_eq!(c["B5"], "18");
        assert!(deshacer(&mut v, &mut b, false) && !b.celdas.contains_key("B5"));
    }
    #[test]
    fn insertar_y_quitar_filas() {
        let mut b = libro(&[("A1", "1"), ("A2", "2"), ("A3", "=A1+A2")]);
        desplaza(&mut b, true, 1, 1);
        assert_eq!(b.celdas["A4"], "=A1+A3");
        desplaza(&mut b, true, 0, -1);
        assert_eq!(b.celdas["A3"], "=#REF!+A2");
    }
    #[test]
    fn formatos_y_coma_decimal() {
        let c = calcula(&mut Hoja::new(), &libro(&[("A1", "2,5"), ("A2", "=A1*2"), ("A3", "=PROMEDIO(A1:A2)")]), 1);
        assert_eq!((c["A2"].as_str(), c["A3"].as_str()), ("5", "3.75"));
        assert_eq!(numeros(&c, "a1:A3"), Some(vec![2.5, 5.0, 3.75]));
        let m = |v: &str, f: u8| muestra(v, Some(&Estilo { formato: f, ..Estilo::default() }), 4).replace(',', ".");
        assert_eq!(m("1234567.891", 1), "1\u{202f}234\u{202f}567.89");
        assert_eq!(m("0.256", 2), "25.6 %");
        assert_eq!(m("hola", 1), "hola");
    }
}
