//! Composición: de un árbol a letras y líneas con su sitio.
//!
//! Las proporciones son las habituales al componer matemáticas: el eje de las rayas de fracción a
//! un cuarto de eme, los índices al 70 % y al 50 % del cuerpo, y espacios de 3, 4 y 5
//! dieciochoavos de eme según lo que haya a cada lado. La `y` crece hacia abajo y vale 0 en la
//! línea base.
use super::arbol::{Clase, Fila, Limites, Nodo, Pieza, Quebrado, Tabla, Tachadura, Tapa, Trazado, dibujo};
use super::cursor::Paso;
use super::tex::es_integral;
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tipo {
    Redonda,
    Cursiva,
    Negrita,
    Palo,
    Maquina,
    Mates,
}
pub(crate) type Tinta = [u8; 4];
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Trazo {
    Letras { x: f32, y: f32, texto: String, cuerpo: f32, tipo: Tipo, color: Tinta },
    /// Línea quebrada, o figura rellena si `grosor` es 0.
    Linea { puntos: Vec<[f32; 2]>, grosor: f32, color: Tinta },
    /// Recuadro de puntos donde falta algo por escribir.
    Hueco { x: f32, y: f32, ancho: f32, alto: f32 },
}
/// Una fila ya colocada, para llevar el cursor a ella.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Renglon {
    pub camino: Vec<Paso>,
    /// Dónde cae el cursor delante de cada nodo y al final.
    pub xs: Vec<f32>,
    pub base: f32,
    pub asc: f32,
    pub desc: f32,
}
/// Un trozo de fórmula compuesto: lo que mide y lo que hay que pintar.
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Composicion {
    pub w: f32,
    pub asc: f32,
    pub desc: f32,
    pub trazos: Vec<Trazo>,
    pub renglones: Vec<Renglon>,
}
impl Composicion {
    pub fn mueve(&mut self, dx: f32, dy: f32) {
        for t in &mut self.trazos {
            match t {
                Trazo::Letras { x, y, .. } | Trazo::Hueco { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                Trazo::Linea { puntos, .. } => puntos.iter_mut().for_each(|p| *p = [p[0] + dx, p[1] + dy]),
            }
        }
        for r in &mut self.renglones {
            r.xs.iter_mut().for_each(|x| *x += dx);
            r.base += dy;
        }
    }
    /// Pone `b` con su línea base en `(x, y)` y crece hasta abarcarlo.
    pub fn mete(&mut self, mut b: Composicion, x: f32, y: f32) {
        b.mueve(x, y);
        self.w = self.w.max(x + b.w);
        self.asc = self.asc.max(b.asc - y);
        self.desc = self.desc.max(b.desc + y);
        self.trazos.append(&mut b.trazos);
        self.renglones.append(&mut b.renglones);
    }
}

/// Altura del eje: a media altura del signo menos.
const EJE: f32 = 0.25;
const RAYA: f32 = 0.05;
/// Alto y hondo de un renglón de texto.
const ALTO: f32 = 0.7;
const HONDO: f32 = 0.14;

pub(crate) struct Taller<'a> {
    /// Ancho de un carácter a cuerpo 1.
    pub mide: &'a dyn Fn(char, Tipo) -> f32,
    pub cuerpo: f32,
    pub color: Tinta,
    /// Enseña los huecos vacíos.
    pub editando: bool,
}
/// Cómo se comporta una pieza con sus vecinas.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Trato {
    Inicio,
    Normal,
    Nombre,
    Operacion,
    Relacion,
    Abre,
    Cierra,
    Coma,
    Unidad,
    Cifra,
    /// Espacio puesto a mano, en dieciochoavos.
    Aire(i32),
}
fn trato(n: &Nodo) -> Trato {
    match &n.pieza {
        Pieza::Signo { clase, .. } => match clase {
            Clase::Funcion => Trato::Nombre,
            Clase::Operador => Trato::Operacion,
            Clase::Relacion | Clase::Flecha => Trato::Relacion,
            Clase::Abre => Trato::Abre,
            Clase::Cierra => Trato::Cierra,
            Clase::Puntuacion => Trato::Coma,
            Clase::Unidad => Trato::Unidad,
            Clase::Cifra => Trato::Cifra,
            Clase::Letra | Clase::Texto | Clase::Puntos => Trato::Normal,
        },
        Pieza::Grande(..) => Trato::Nombre,
        Pieza::Flecha(_) => Trato::Relacion,
        Pieza::Cerco(..) => Trato::Abre,
        Pieza::Aire(mu) => Trato::Aire(*mu),
        _ => Trato::Normal,
    }
}
/// Espacio entre dos piezas, en dieciochoavos de eme.
fn aire(a: Trato, b: Trato, en_indice: bool) -> f32 {
    use Trato::*;
    let v = match (a, b) {
        // La unidad se separa siempre lo mismo de su número, haya o no un espacio escrito.
        (Aire(mu), Unidad) => return (4.5 - mu as f32).max(0.0),
        (Cifra, Unidad) => return 4.5,
        (Inicio | Aire(_), _) | (_, Aire(_)) => 0,
        (Relacion, Relacion) => 0,
        (Relacion, _) => if b == Coma || b == Cierra { 0 } else { 5 },
        (Abre, Relacion) => 5,
        (_, Relacion) => 5,
        (Operacion, _) | (_, Operacion) => 4,
        (Coma, _) => 3,
        (Nombre, Abre | Cierra | Coma) => 0,
        (Nombre, _) => 3,
        (Normal | Cifra | Unidad | Cierra, Nombre) => 3,
        _ => 0,
    };
    // En los índices sólo se separan los nombres de función.
    if en_indice && a != Nombre && b != Nombre { 0.0 } else { v as f32 }
}
/// Alto y hondo de la tinta de un carácter, en emes.
fn tinta(c: char) -> (f32, f32) {
    let hondo = if "gjpqyQ,;()[]{}|/βγζημξρφχψϕςϱ".contains(c) { 0.22 } else { 0.0 };
    let bajo = matches!(c, 'a' | 'c' | 'e' | 'g' | 'm'..='s' | 'u'..='z' | 'α' | 'γ' | 'ε' | 'η' | 'ι' | 'κ' | 'μ' | 'ν' | 'π'..='ω');
    (if bajo { 0.46 } else if matches!(c, 'i' | 't') { 0.6 } else { 0.68 }, hondo)
}
/// Alto real de una fila de letras sueltas, para arrimar los acentos.
fn alto_real(f: &Fila) -> Option<f32> {
    f.iter().try_fold(0.0f32, |a, n| Some(n.como_signo()?.0.chars().map(|c| tinta(c).0).fold(a, f32::max))).filter(|a| *a > 0.0)
}

impl Taller<'_> {
    /// Cuerpo de letra de cada nivel de índices.
    fn em(&self, nivel: u8) -> f32 {
        self.cuerpo * [1.0, 0.7, 0.5][usize::from(nivel.min(2))]
    }
    fn linea(&self, b: &mut Composicion, puntos: Vec<[f32; 2]>, grosor: f32) {
        b.trazos.push(Trazo::Linea { puntos, grosor, color: self.color });
    }
    fn letras(&self, texto: String, tipo: Tipo, em: f32) -> Composicion {
        let (mut asc, mut desc) = (0.0f32, 0.0f32);
        let mut w = 0.0;
        for c in texto.chars() {
            let (a, d) = tinta(c);
            (asc, desc) = (asc.max(a), desc.max(d));
            w += (self.mide)(c, tipo);
        }
        Composicion { w: w * em, asc: asc * em, desc: desc * em, trazos: vec![Trazo::Letras { x: 0.0, y: 0.0, texto, cuerpo: em, tipo, color: self.color }], renglones: vec![] }
    }
    pub fn formula(&self, f: &Fila) -> Composicion {
        self.fila(f, &[], 0)
    }
    fn hueco(&self, n: &Nodo, camino: &[Paso], i: usize, h: usize, nivel: u8) -> Composicion {
        let mut c = camino.to_vec();
        c.push((i, h));
        n.huecos.get(h).map_or_else(Composicion::default, |f| self.fila(f, &c, nivel))
    }
    fn fila(&self, f: &Fila, camino: &[Paso], nivel: u8) -> Composicion {
        let em = self.em(nivel);
        let mut o = Composicion { asc: ALTO * em, desc: HONDO * em, ..Default::default() };
        let mut xs = Vec::with_capacity(f.len() + 1);
        if f.is_empty() {
            xs.push(0.1 * em);
            o.w = if self.editando { 0.74 * em } else { 0.45 * em };
            if self.editando {
                o.trazos.push(Trazo::Hueco { x: 0.05 * em, y: -0.68 * em, ancho: 0.64 * em, alto: 0.82 * em });
            }
        }
        let mut x = 0.0;
        let mut antes = Trato::Inicio;
        // Lo que mide aquello a lo que se pondrían unos índices, y si acaba en cursiva.
        let mut base = (0.0, 0.0, false);
        for (i, n) in f.iter().enumerate() {
            let cursiva = n.como_signo().is_some_and(|s| s.2 == Trazado::Cursiva);
            let indices = matches!(n.pieza, Pieza::Indices { delante: false, .. });
            let mut t = if indices { antes } else { trato(n) };
            // Un signo sin nada a la izquierda es el de un número negativo.
            if t == Trato::Operacion && matches!(antes, Trato::Inicio | Trato::Operacion | Trato::Relacion | Trato::Abre | Trato::Coma | Trato::Nombre) {
                t = if antes == Trato::Inicio { Trato::Inicio } else { Trato::Normal };
            }
            let mut g = if indices { 0.0 } else { aire(antes, t, nivel > 0) * em / 18.0 };
            // La última letra cursiva se inclina sobre lo que tiene detrás.
            if base.2 && !cursiva && !indices {
                g += 0.03 * em;
            }
            xs.push(x + g / 2.0);
            x += g;
            let b = if indices { self.indices(n, camino, i, nivel, base) } else { self.nodo(n, camino, i, nivel) };
            if !indices {
                base = (b.asc, b.desc, cursiva);
                antes = if matches!(n.pieza, Pieza::Cerco(..)) { Trato::Cierra } else { t };
            } else {
                base.2 = false;
            }
            let w = b.w;
            o.mete(b, x, 0.0);
            x += w;
            o.w = x;
        }
        if base.2 {
            x += 0.03 * em;
            o.w = x;
        }
        if !f.is_empty() {
            xs.push(x);
        }
        o.renglones.push(Renglon { camino: camino.to_vec(), xs, base: 0.0, asc: o.asc, desc: o.desc });
        o
    }
    /// Índices de lo que hay antes; `base` es su alto, su hondo y si es cursiva.
    fn indices(&self, n: &Nodo, camino: &[Paso], i: usize, nivel: u8, base: (f32, f32, bool)) -> Composicion {
        let em = self.em(nivel);
        let Pieza::Indices { abajo, arriba, .. } = n.pieza else { return Composicion::default() };
        let sup = arriba.then(|| self.hueco(n, camino, i, 0, nivel + 1));
        let sub = abajo.then(|| self.hueco(n, camino, i, usize::from(arriba), nivel + 1));
        let mut sube = (0.455 * em).max(base.0 - 0.245 * em);
        let mut baja = (0.15 * em).max(base.1 - 0.1 * em);
        if let (Some(a), Some(b)) = (&sup, &sub) {
            // Que no se toquen.
            let falta = 0.1 * em - ((sube - a.desc) - (b.asc - baja));
            if falta > 0.0 {
                sube += falta / 2.0;
                baja += falta / 2.0;
            }
        }
        let mut o = Composicion::default();
        if let Some(b) = sub {
            o.mete(b, 0.01 * em, baja);
        }
        if let Some(b) = sup {
            o.mete(b, if base.2 { 0.06 * em } else { 0.02 * em }, -sube);
        }
        o.w += 0.04 * em;
        o
    }
    fn nodo(&self, n: &Nodo, camino: &[Paso], i: usize, nivel: u8) -> Composicion {
        let em = self.em(nivel);
        let eje = EJE * em;
        let raya = RAYA * em;
        let h = |k: usize, nivel: u8| self.hueco(n, camino, i, k, nivel);
        let mut o = Composicion::default();
        match &n.pieza {
            Pieza::Signo { texto, trazado, .. } => {
                let tipo = match trazado {
                    Trazado::Recta => Tipo::Redonda,
                    Trazado::Cursiva => Tipo::Cursiva,
                    Trazado::Negrita => Tipo::Negrita,
                    Trazado::Palo => Tipo::Palo,
                    Trazado::Maquina => Tipo::Maquina,
                    Trazado::Caligrafica | Trazado::Gotica | Trazado::Doble => Tipo::Mates,
                };
                return self.letras(texto.chars().map(|c| dibujo(c, *trazado)).collect(), tipo, em);
            }
            Pieza::Aire(mu) => o.w = (*mu as f32) * em / 18.0,
            Pieza::Indices { .. } => return self.indices(n, camino, i, nivel, (ALTO * em, HONDO * em, false)),
            Pieza::Fraccion(q) => return self.fraccion(*q, h(0, nivel + u8::from(*q == Quebrado::Chico)), h(1, nivel + u8::from(*q == Quebrado::Chico)), em),
            Pieza::Raiz { indice } => {
                let dentro = h(usize::from(*indice), nivel);
                let indice = indice.then(|| h(0, 2));
                let (arriba, abajo) = (dentro.asc + 0.16 * em, dentro.desc);
                // El gancho: una entrada fina, la bajada gruesa y la subida hasta la raya.
                let alto = arriba + abajo;
                let gancho = abajo - (0.55 * alto).min(0.55 * em);
                let mut x0 = 0.0;
                if let Some(b) = indice {
                    x0 = (b.w - 0.27 * em).max(0.0);
                    let y = gancho - b.desc - 0.06 * em;
                    let x = (0.27 * em - b.w).max(0.0);
                    o.mete(b, x, y);
                }
                let p = |x: f32, y: f32| [x0 + x * em, y];
                self.linea(&mut o, vec![p(0.0, gancho + 0.08 * em), p(0.11, gancho)], raya);
                self.linea(&mut o, vec![p(0.11, gancho), p(0.28, abajo)], raya * 1.9);
                let ancho = 0.58 * em + dentro.w + 0.12 * em;
                self.linea(&mut o, vec![p(0.28, abajo), p(0.52, -arriba), [x0 + ancho, -arriba]], raya);
                o.mete(dentro, x0 + 0.62 * em, 0.0);
                o.asc = o.asc.max(arriba + raya);
                o.w = x0 + ancho + 0.04 * em;
            }
            Pieza::Cerco(a, b) => return self.cerca(h(0, nivel), *a, *b, em),
            Pieza::Grande(c, l) => return self.grande(n, camino, i, nivel, *c, *l),
            Pieza::Acento(c) => {
                let b = h(0, nivel);
                let alto = n.huecos.first().and_then(alto_real).map_or(b.asc, |a| a * em);
                let w = b.w;
                let ladea = if n.huecos.first().is_some_and(|f| f.last().is_some_and(|n| n.letra().is_some())) { 0.05 * em } else { 0.0 };
                o.mete(b, 0.0, 0.0);
                let sobra = self.acento(&mut o, *c, w / 2.0 + ladea, w, -(alto + 0.09 * em), em);
                o.asc = o.asc.max(alto + 0.09 * em + sobra);
            }
            Pieza::Tapa(t) => {
                let b = h(0, nivel);
                let (w, asc, desc) = (b.w, b.asc, b.desc);
                o.mete(b, 0.0, 0.0);
                match t {
                    Tapa::RayaArriba => {
                        self.linea(&mut o, vec![[0.0, -asc - 0.1 * em], [w, -asc - 0.1 * em]], raya);
                        o.asc += 0.18 * em;
                    }
                    Tapa::RayaAbajo => {
                        self.linea(&mut o, vec![[0.0, desc + 0.08 * em], [w, desc + 0.08 * em]], raya);
                        o.desc += 0.16 * em;
                    }
                    Tapa::Flecha => {
                        let y = -asc - 0.16 * em;
                        self.linea(&mut o, vec![[0.0, y], [w, y]], raya);
                        self.punta(&mut o, w, y, 1.0, em);
                        o.asc += 0.3 * em;
                    }
                    Tapa::LlaveArriba | Tapa::LlaveAbajo => {
                        let arriba = *t == Tapa::LlaveArriba;
                        let s = if arriba { -1.0 } else { 1.0 };
                        let y = if arriba { asc } else { desc } + 0.08 * em;
                        let puntos = llave(w / 2.0, 0.22 * em).into_iter().map(|[p, q]| [w / 2.0 + q, s * (y + p)]).collect();
                        self.linea(&mut o, puntos, raya);
                        let nota = h(1, nivel + 1);
                        let y = y + 0.32 * em + if arriba { nota.desc } else { nota.asc };
                        let dx = (w - nota.w) / 2.0;
                        if dx < 0.0 {
                            o.mueve(-dx, 0.0);
                            o.w -= dx;
                        }
                        o.mete(nota, dx.max(0.0), s * y);
                    }
                }
            }
            Pieza::Flecha(c) => {
                let (a, b) = (h(0, nivel + 1), h(1, nivel + 1));
                let w = (a.w.max(b.w) + 0.7 * em).max(1.6 * em);
                self.flecha(&mut o, *c, w, -eje, em);
                let (xa, xb) = ((w - a.w) / 2.0, (w - b.w) / 2.0);
                let (ya, yb) = (-eje - 0.2 * em - a.desc, -eje + 0.2 * em + b.asc);
                o.mete(a, xa, ya);
                o.mete(b, xb, yb);
                o.w = w;
            }
            Pieza::Tabla(t) => return self.tabla(n, camino, i, nivel, t),
            Pieza::Recuadro => {
                let b = h(0, nivel);
                let p = 0.16 * em;
                let (w, a, d) = (b.w + 2.0 * p, b.asc + p, b.desc + p);
                o.mete(b, p, 0.0);
                self.linea(&mut o, vec![[0.0, -a], [w, -a], [w, d], [0.0, d], [0.0, -a]], raya);
                (o.w, o.asc, o.desc) = (w, a + 0.04 * em, d + 0.04 * em);
            }
            Pieza::Invisible => {
                o = h(0, nivel);
                if !self.editando {
                    o.trazos.clear();
                }
            }
            Pieza::Tachado(t) => {
                o = h(0, nivel);
                let (w, a, d) = (o.w, o.asc, o.desc);
                let (sube, baja) = (vec![[0.0, d], [w, -a]], vec![[0.0, -a], [w, d]]);
                match t {
                    Tachadura::Sube => self.linea(&mut o, sube, raya),
                    Tachadura::Baja => self.linea(&mut o, baja, raya),
                    Tachadura::Aspa => {
                        self.linea(&mut o, sube, raya);
                        self.linea(&mut o, baja, raya);
                    }
                    Tachadura::Raya => self.linea(&mut o, vec![[0.0, -eje], [w, -eje]], raya),
                }
            }
        }
        o
    }
    fn fraccion(&self, q: Quebrado, a: Composicion, b: Composicion, em: f32) -> Composicion {
        let (eje, raya) = (EJE * em, RAYA * em);
        let mut o = Composicion::default();
        if q == Quebrado::Inclinado {
            let (x, y) = (a.w + 0.08 * em, 0.25 * em);
            let (arriba, abajo) = (a.asc + y, b.desc + y);
            let ancho = 0.32 * em;
            o.mete(a, 0.02 * em, -y);
            self.linea(&mut o, vec![[x, abajo], [x + ancho, -arriba]], raya);
            o.mete(b, x + ancho, y);
            return o;
        }
        let ancho = a.w.max(b.w);
        let hay = if q == Quebrado::Binomio { 0.02 } else { 0.08 } * em;
        let borde = 0.04 * em;
        let (xa, xb) = (borde + hay + (ancho - a.w) / 2.0, borde + hay + (ancho - b.w) / 2.0);
        let (ya, yb) = (-eje - 0.12 * em - a.desc, -eje + 0.15 * em + b.asc);
        o.mete(a, xa, ya);
        o.mete(b, xb, yb);
        o.w = ancho + 2.0 * (borde + hay);
        if q == Quebrado::Binomio {
            return self.cerca(o, Some('('), Some(')'), em);
        }
        let hasta = o.w - borde;
        self.linea(&mut o, vec![[borde, -eje], [hasta, -eje]], raya);
        o
    }
    fn grande(&self, n: &Nodo, camino: &[Paso], i: usize, nivel: u8, c: char, l: Limites) -> Composicion {
        let em = self.em(nivel);
        // Alto y hondo del signo en el tipo matemático, para centrarlo en el eje.
        let (cuerpo, arriba, abajo) = match c {
            _ if es_integral(c) => (1.9 * em, 0.877, 0.206),
            '∑' | '∏' | '∐' => (1.45 * em, 0.699, 0.21),
            _ => (1.45 * em, 0.7, 0.08),
        };
        let mut s = self.letras(c.to_string(), Tipo::Mates, cuerpo);
        let y = -EJE * em + (arriba - abajo) / 2.0 * cuerpo;
        let (sube, baja) = (arriba * cuerpo - y, abajo * cuerpo + y);
        s.mueve(0.0, y);
        (s.asc, s.desc) = (sube, baja);
        let mut o = Composicion::default();
        if l == Limites::Sin {
            o = s;
        } else {
            let (inf, sup) = (self.hueco(n, camino, i, 0, nivel + 1), self.hueco(n, camino, i, 1, nivel + 1));
            if l == Limites::Encima {
                let w = s.w.max(inf.w).max(sup.w);
                let en = |b: &Composicion| (w - b.w) / 2.0;
                let (xs, xi, xp) = (en(&s), en(&inf), en(&sup));
                let (yi, yp) = (baja + 0.12 * em + inf.asc, -(sube + 0.12 * em + sup.desc));
                o.mete(s, xs, 0.0);
                o.mete(inf, xi, yi);
                o.mete(sup, xp, yp);
            } else {
                // El trazo de la integral se inclina: el límite de abajo va más adentro.
                let (w, dentro) = (s.w, if es_integral(c) { 0.24 * em } else { 0.0 });
                let (yi, yp) = (baja - 0.05 * em, -(sube - 0.42 * em));
                o.mete(s, 0.0, 0.0);
                o.mete(inf, w - dentro, yi);
                o.mete(sup, w + 0.03 * em, yp);
            }
        }
        let k = n.pieza.huecos() - 1;
        if self.editando || n.huecos.get(k).is_some_and(|f| !f.is_empty()) {
            let b = self.hueco(n, camino, i, k, nivel);
            let x = o.w + em / 6.0;
            o.mete(b, x, 0.0);
        }
        o
    }
    fn tabla(&self, n: &Nodo, camino: &[Paso], i: usize, nivel: u8, t: &Tabla) -> Composicion {
        let em = self.em(nivel);
        let cols = t.cols.max(1);
        let celdas: Vec<Composicion> = (0..n.huecos.len()).map(|k| self.hueco(n, camino, i, k, nivel)).collect();
        let anchos: Vec<f32> = (0..cols).map(|c| celdas.iter().skip(c).step_by(cols).map(|b| b.w).fold(0.0, f32::max)).collect();
        let altos: Vec<(f32, f32)> = celdas.chunks(cols).map(|f| f.iter().fold((0.0f32, 0.0f32), |a, b| (a.0.max(b.asc), a.1.max(b.desc)))).collect();
        let (entre_cols, entre_filas) = (0.8 * em, 0.3 * em);
        let borde = if t.rejilla { (0.4 * em, 0.15 * em) } else { (0.0, 0.0) };
        let alto = altos.iter().map(|a| a.0 + a.1).sum::<f32>() + entre_filas * altos.len().saturating_sub(1) as f32;
        let ancho = anchos.iter().sum::<f32>() + entre_cols * (cols - 1) as f32;
        let arriba = -EJE * em - alto / 2.0;
        let mut o = Composicion::default();
        let mut y = arriba;
        let mut it = celdas.into_iter();
        for (k, (asc, desc)) in altos.iter().enumerate() {
            if t.rejilla {
                let y = if k == 0 { y - borde.1 } else { y - entre_filas / 2.0 };
                self.linea(&mut o, vec![[0.0, y], [ancho + 2.0 * borde.0, y]], RAYA * em);
            }
            let mut x = borde.0;
            for (w, b) in anchos.iter().zip(it.by_ref()) {
                let dx = if t.izquierda { 0.0 } else { (w - b.w) / 2.0 };
                o.mete(b, x + dx, y + asc);
                x += w + entre_cols;
            }
            y += asc + desc + entre_filas;
        }
        let abajo = y - entre_filas + borde.1;
        o.w = ancho + 2.0 * borde.0;
        (o.asc, o.desc) = (-arriba + borde.1, abajo);
        if t.rejilla {
            self.linea(&mut o, vec![[0.0, abajo], [ancho + 2.0 * borde.0, abajo]], RAYA * em);
            let mut x = 0.0;
            for k in 0..=cols {
                self.linea(&mut o, vec![[x, arriba - borde.1], [x, abajo]], RAYA * em);
                x += anchos.get(k).copied().unwrap_or(0.0) + entre_cols;
            }
        }
        self.cerca(o, t.abre, t.cierra, em)
    }

    // ------------------------------------------------------------ dibujos
    /// Pone delimitadores a los lados, tan altos como haga falta y centrados en el eje.
    fn cerca(&self, b: Composicion, abre: Option<char>, cierra: Option<char>, em: f32) -> Composicion {
        let eje = EJE * em;
        let medio = (b.asc - eje).max(b.desc + eje) + 0.1 * em;
        let mut o = Composicion::default();
        let mut x = 0.0;
        if let Some(c) = abre {
            let d = self.delimitador(c, medio, em, false);
            x = d.w;
            o.mete(d, 0.0, 0.0);
        }
        let w = b.w;
        o.mete(b, x, 0.0);
        if let Some(c) = cierra {
            let d = self.delimitador(c, medio, em, true);
            o.mete(d, x + w, 0.0);
        }
        o
    }
    fn delimitador(&self, c: char, medio: f32, em: f32, derecho: bool) -> Composicion {
        let eje = EJE * em;
        // Junto a un renglón normal basta con la letra.
        if medio <= 0.66 * em && !matches!(c, '⟨' | '⟩' | '‖' | '⟦' | '⟧') {
            let mut b = self.letras(c.to_string(), if "()[]{}|".contains(c) { Tipo::Redonda } else { Tipo::Mates }, em);
            if c == '|' {
                b.mueve(0.04 * em, 0.0);
                b.w += 0.08 * em;
            }
            return b;
        }
        let (a, z) = (-eje - medio, -eje + medio);
        // Se dibuja el izquierdo; el derecho es su reflejo.
        let (izq, fondo) = match c {
            '(' | ')' => ('(', (0.14 * em + 0.045 * medio).min(0.42 * em)),
            '[' | ']' => ('[', 0.16 * em),
            '{' | '}' => ('{', 0.27 * em),
            '⟨' | '⟩' => ('⟨', (0.1 * em + 0.09 * medio).min(0.4 * em)),
            '⌊' | '⌋' => ('⌊', 0.16 * em),
            '⌈' | '⌉' => ('⌈', 0.16 * em),
            '⟦' | '⟧' => ('⟦', 0.2 * em),
            '‖' => ('‖', 0.14 * em),
            _ => ('|', 0.0),
        };
        let refleja = matches!(c, ')' | ']' | '}' | '⟩' | '⌋' | '⌉' | '⟧');
        let (junto, lejos) = (0.09 * em, if izq == '|' { 0.13 } else { 0.1 } * em);
        let w = junto + fondo + lejos;
        let lineas: Vec<Vec<[f32; 2]>> = match izq {
            '(' => vec![(0..=24).map(|k| (k as f32 / 12.0 - 1.0) * FRAC_PI_2).map(|t| [fondo * (1.0 - t.cos()), -eje + medio * t / FRAC_PI_2]).collect()],
            '[' => vec![vec![[fondo, a], [0.0, a], [0.0, z], [fondo, z]]],
            '{' => vec![llave(medio, fondo).into_iter().map(|[p, q]| [fondo - p, -eje + q]).collect()],
            '⟨' => vec![vec![[fondo, a], [0.0, -eje], [fondo, z]]],
            '⌊' => vec![vec![[0.0, a], [0.0, z], [fondo, z]]],
            '⌈' => vec![vec![[fondo, a], [0.0, a], [0.0, z]]],
            '⟦' => vec![vec![[fondo, a], [0.0, a], [0.0, z], [fondo, z]], vec![[fondo * 0.45, a], [fondo * 0.45, z]]],
            '‖' => vec![vec![[0.0, a], [0.0, z]], vec![[fondo, a], [fondo, z]]],
            _ => vec![vec![[0.0, a], [0.0, z]]],
        };
        let mut o = Composicion { w, asc: -a, desc: z, ..Default::default() };
        let antes = if derecho { lejos } else { junto };
        for l in lineas {
            let l = l.into_iter().map(|[x, y]| [antes + if refleja { fondo - x } else { x }, y]).collect();
            self.linea(&mut o, l, 0.055 * em);
        }
        o
    }
    /// Punta de flecha hacia la derecha (`s` = 1) o hacia la izquierda (-1).
    fn punta(&self, o: &mut Composicion, x: f32, y: f32, s: f32, em: f32) {
        self.linea(o, vec![[x - s * 0.18 * em, y - 0.12 * em], [x, y], [x - s * 0.18 * em, y + 0.12 * em]], RAYA * em);
    }
    fn flecha(&self, o: &mut Composicion, c: char, w: f32, y: f32, em: f32) {
        let raya = RAYA * em;
        let (der, izq) = (matches!(c, '→' | '↔' | '⇒' | '⇔' | '↦'), matches!(c, '←' | '↔' | '⇐' | '⇔'));
        let d = 0.055 * em;
        match c {
            '⇒' | '⇐' | '⇔' => {
                // Las dos rayas acaban donde se cruzan con la punta.
                let (a, b) = (if izq { d * 1.6 } else { 0.0 }, if der { w - d * 1.6 } else { w });
                self.linea(o, vec![[a, y - d], [b, y - d]], raya);
                self.linea(o, vec![[a, y + d], [b, y + d]], raya);
            }
            '⇌' => {
                self.linea(o, vec![[0.0, y - d], [w, y - d], [w - 0.18 * em, y - d - 0.12 * em]], raya);
                self.linea(o, vec![[w, y + d], [0.0, y + d], [0.18 * em, y + d + 0.12 * em]], raya);
            }
            _ => self.linea(o, vec![[0.0, y], [w, y]], raya),
        }
        if c == '↦' {
            self.linea(o, vec![[0.0, y - 0.12 * em], [0.0, y + 0.12 * em]], raya);
        }
        if der {
            self.punta(o, w, y, 1.0, em);
        }
        if izq {
            self.punta(o, 0.0, y, -1.0, em);
        }
    }
    /// Dibuja un acento con su borde de abajo en `y`, centrado en `x`. Devuelve lo que sube.
    fn acento(&self, o: &mut Composicion, c: char, x: f32, ancho: f32, y: f32, em: f32) -> f32 {
        let raya = RAYA * em;
        // Los que se estiran llegan hasta los bordes de lo que cubren, con mesura.
        let m = (ancho * 0.4).clamp(0.14 * em, 0.9 * em);
        let alto = 0.12 * em + 0.04 * m;
        let punto = |t: &Taller, o: &mut Composicion, x: f32| {
            let r = 0.05 * em;
            t.linea(o, (0..12).map(|k| k as f32 / 12.0 * TAU).map(|a| [x + r * a.cos(), y - r + r * a.sin()]).collect(), 0.0);
        };
        match c {
            '^' => self.linea(o, vec![[x - m, y], [x, y - alto], [x + m, y]], raya),
            'ˇ' => self.linea(o, vec![[x - m, y - alto], [x, y], [x + m, y - alto]], raya),
            '¯' => {
                self.linea(o, vec![[x - m, y - 0.03 * em], [x + m, y - 0.03 * em]], raya);
                return 0.08 * em;
            }
            '~' => {
                let v = (0..=16).map(|k| k as f32 / 8.0 - 1.0).map(|t| [x + m * t, y - 0.06 * em + 0.045 * em * (t * std::f32::consts::PI).sin()]).collect();
                self.linea(o, v, raya);
            }
            '˙' => punto(self, o, x),
            '¨' => [-0.1, 0.1].into_iter().for_each(|d| punto(self, o, x + d * em)),
            '⃛' => [-0.17, 0.0, 0.17].into_iter().for_each(|d| punto(self, o, x + d * em)),
            '→' => {
                let (m, y) = (m.max(0.2 * em), y - 0.1 * em);
                self.linea(o, vec![[x - m, y], [x + m, y]], raya);
                self.linea(o, vec![[x + m - 0.12 * em, y - 0.08 * em], [x + m, y], [x + m - 0.12 * em, y + 0.08 * em]], raya);
                return 0.24 * em;
            }
            '´' => self.linea(o, vec![[x - 0.05 * em, y], [x + 0.08 * em, y - 0.16 * em]], raya),
            '`' => self.linea(o, vec![[x + 0.05 * em, y], [x - 0.08 * em, y - 0.16 * em]], raya),
            '˘' => {
                let v = (0..=12).map(|k| k as f32 / 6.0 - 1.0).map(|t| [x + m * t, y - alto * t * t]).collect();
                self.linea(o, v, raya);
            }
            _ => {
                let r = 0.08 * em;
                self.linea(o, (0..=16).map(|k| k as f32 / 16.0 * TAU).map(|a| [x + r * a.cos(), y - r + r * a.sin()]).collect(), raya * 0.8);
            }
        }
        alto + 0.06 * em
    }
}
/// Una llave de alto `2·medio`, como pares (saliente, posición): el pico sale `fondo` en el centro
/// y las puntas quedan en 0.
fn llave(medio: f32, fondo: f32) -> Vec<[f32; 2]> {
    let r = (fondo / 2.0).min(medio / 2.0);
    // Cuartos de vuelta de radio `r` a lo largo, y de medio fondo a lo ancho.
    let arco = |de: [f32; 2], a: [f32; 2], sale: bool| {
        (0..=6).map(move |k| k as f32 / 6.0 * FRAC_PI_2).map(move |t| {
            let (u, v) = if sale { (t.sin(), 1.0 - t.cos()) } else { (1.0 - t.cos(), t.sin()) };
            [de[0] + (a[0] - de[0]) * u, de[1] + (a[1] - de[1]) * v]
        })
    };
    let f = fondo / 2.0;
    let mitad: Vec<[f32; 2]> = arco([0.0, -medio], [f, -medio + r], true).chain(arco([f, -r], [fondo, 0.0], false)).collect();
    mitad.iter().copied().chain(mitad.iter().rev().map(|[p, q]| [*p, -q])).collect()
}
