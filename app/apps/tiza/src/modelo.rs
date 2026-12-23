//! Lo que hay en una pizarra: capas, objetos, textos con formato y el archivo donde se guardan.
use crate::fondo::Fondo;
use crate::hoja::Libro;
use crate::mates::l;
use crate::nodos::Nodo;
use egui::{Color32, Pos2, Rect, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use strix_plot::fig::Fig;

pub(crate) type Rgb3 = [u8; 3];
pub(crate) type P2 = [f32; 2];
/// Color automático: el que contrasta con el fondo de la pizarra.
pub(crate) const AUTO: Rgb3 = [1, 2, 3];
/// Puntos de paso que caben en un conector.
pub(crate) const PASOS: usize = 200;
/// Tamaño de letra de una fórmula nueva.
pub(crate) const CUERPO: f32 = 20.0;
/// Puntos de la pizarra por centímetro (96 por pulgada).
pub(crate) const CM: f32 = 96.0 / 2.54;
pub(crate) const COLORES: [Rgb3; 14] = [
    AUTO, [140, 138, 133], [201, 74, 61], [214, 122, 58], [216, 170, 66], [96, 148, 92], [70, 140, 140], [84, 118, 168], [128, 102, 168], [180, 92, 128], [146, 110, 80], [255, 255, 255], [40, 40, 39], [242, 236, 220],
];
pub(crate) const NOTAS: [Rgb3; 8] = [[242, 226, 160], [240, 205, 170], [236, 196, 200], [214, 204, 232], [198, 216, 232], [196, 226, 214], [214, 228, 184], [230, 229, 225]];

pub(crate) fn rgb(c: Rgb3) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}
pub(crate) fn de32(c: Color32) -> Rgb3 {
    [c.r(), c.g(), c.b()]
}
pub(crate) fn clara(c: Color32) -> bool {
    0.3 * f32::from(c.r()) + 0.59 * f32::from(c.g()) + 0.11 * f32::from(c.b()) > 140.0
}
/// Color con el que se pinta `c` sobre un fondo.
pub(crate) fn sobre(c: Rgb3, fondo: Color32) -> Color32 {
    if c == AUTO {
        if clara(fondo) { Color32::from_rgb(31, 30, 29) } else { Color32::from_rgb(237, 237, 236) }
    } else {
        rgb(c)
    }
}
pub(crate) fn v(p: P2) -> Vec2 {
    vec2(p[0], p[1])
}
pub(crate) fn a2(p: Pos2) -> P2 {
    [p.x, p.y]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Tinta {
    #[default]
    Pluma,
    Marcador,
    /// Tiza con grano. Las pizarras antiguas guardaban aquí el bolígrafo de colores.
    #[serde(alias = "Galaxia")]
    Tiza,
    /// Trazo acabado en punta de flecha.
    Flecha,
}
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Extremo {
    pub id: Option<u64>,
    /// 0 arriba, 1 derecha, 2 abajo, 3 izquierda.
    pub lado: u8,
    pub p: P2,
}

/// Formato de un trozo de texto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Letra {
    pub tipo: String,
    pub cuerpo: f32,
    pub negrita: bool,
    pub cursiva: bool,
    pub subrayado: bool,
    pub tachado: bool,
    pub color: Rgb3,
    pub resalte: Option<Rgb3>,
    /// 1 superíndice, −1 subíndice.
    pub sube: i8,
}
impl Default for Letra {
    fn default() -> Self {
        Letra { tipo: "Source Sans 3".into(), cuerpo: 20.0, negrita: false, cursiva: false, subrayado: false, tachado: false, color: AUTO, resalte: None, sube: 0 }
    }
}
/// Texto con formato: tramos de letras seguidas con el mismo aspecto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "RicoLeido")]
pub(crate) struct Rico {
    pub texto: String,
    /// (número de letras, formato). Lo que falte por cubrir lleva el último formato.
    pub tramos: Vec<(usize, Letra)>,
    /// 0 izquierda, 1 centro, 2 derecha, 3 justificado.
    pub alinea: u8,
    pub interlinea: f32,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum RicoLeido {
    Simple(String),
    Todo {
        texto: String,
        tramos: Vec<(usize, Letra)>,
        #[serde(default)]
        alinea: u8,
        #[serde(default)]
        interlinea: f32,
    },
}
impl From<RicoLeido> for Rico {
    fn from(r: RicoLeido) -> Rico {
        match r {
            RicoLeido::Simple(t) => Rico::de(&t, Letra::default()),
            RicoLeido::Todo { texto, mut tramos, alinea, interlinea } => {
                for t in &mut tramos {
                    t.1.cuerpo = if t.1.cuerpo.is_finite() { t.1.cuerpo.clamp(2.0, 800.0) } else { 20.0 };
                }
                Rico { texto, tramos, alinea: alinea.min(3), interlinea: if interlinea.is_finite() && interlinea >= 0.5 { interlinea.min(5.0) } else { 1.2 } }
            }
        }
    }
}
impl Rico {
    pub fn de(t: &str, l: Letra) -> Rico {
        Rico { texto: t.into(), tramos: vec![(t.chars().count(), l)], alinea: 0, interlinea: 1.2 }
    }
    /// Lado por el que se coloca el texto en su hueco: 0 izquierda, 0,5 centro, 1 derecha.
    pub fn lado(&self) -> f32 {
        [0.0, 0.5, 1.0, 0.0][usize::from(self.alinea.min(3))]
    }
    pub fn halign(&self) -> egui::Align {
        [egui::Align::LEFT, egui::Align::Center, egui::Align::RIGHT, egui::Align::LEFT][usize::from(self.alinea.min(3))]
    }
    /// Formato de la letra `i`.
    pub fn letra(&self, i: usize) -> Letra {
        let mut n = 0;
        for (k, l) in &self.tramos {
            n += k;
            if i < n {
                return l.clone();
            }
        }
        self.tramos.last().map(|t| t.1.clone()).unwrap_or_default()
    }
    /// Cambia el formato de las letras de `a` a `b`.
    pub fn aplica(&mut self, a: usize, b: usize, f: &dyn Fn(&mut Letra)) {
        self.cubre();
        let mut o: Vec<(usize, Letra)> = vec![];
        let mut n = 0;
        for (k, l) in std::mem::take(&mut self.tramos) {
            let (i, j) = (n, n + k);
            n = j;
            for (x, y, toca) in [(i, a.clamp(i, j), false), (a.clamp(i, j), b.clamp(i, j), true), (b.clamp(i, j).max(a.clamp(i, j)), j, false)] {
                if y > x {
                    let mut l = l.clone();
                    if toca {
                        f(&mut l);
                    }
                    o.push((y - x, l));
                }
            }
        }
        if o.is_empty() {
            let mut l = self.letra(0);
            f(&mut l);
            o.push((0, l));
        }
        self.tramos = o;
        self.junta();
    }
    /// El texto ha cambiado de `antes` a `self.texto`: mueve los tramos con lo escrito. Lo nuevo
    /// toma `con` o el formato de la letra anterior.
    pub fn sigue(&mut self, antes: &str, con: Option<Letra>) {
        let (x, y): (Vec<char>, Vec<char>) = (antes.chars().collect(), self.texto.chars().collect());
        let ini = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
        let fin = x[ini..].iter().rev().zip(y[ini..].iter().rev()).take_while(|(a, b)| a == b).count();
        let (quita, pone) = (x.len() - ini - fin, y.len() - ini - fin);
        let nueva = con.unwrap_or_else(|| self.letra(ini.saturating_sub(1)));
        let mut o: Vec<(usize, Letra)> = vec![];
        let mut n = 0;
        let mut puesto = false;
        let ultimo = self.tramos.last().map(|t| t.1.clone()).unwrap_or_default();
        let total: usize = self.tramos.iter().map(|t| t.0).sum();
        if total < x.len() {
            self.tramos.push((x.len() - total, ultimo));
        }
        for (k, l) in std::mem::take(&mut self.tramos) {
            let (i, j) = (n, n + k);
            n = j;
            let a = ini.clamp(i, j) - i;
            let b = j - (ini + quita).clamp(i, j);
            if a > 0 {
                o.push((a, l.clone()));
            }
            if !puesto && ini <= j {
                o.push((pone, nueva.clone()));
                puesto = true;
            }
            if b > 0 && a + b <= k {
                o.push((b, l));
            }
        }
        if !puesto {
            o.push((pone, nueva.clone()));
        }
        if o.iter().all(|t| t.0 == 0) {
            o = vec![(0, nueva)];
        }
        self.tramos = o;
        self.junta();
        self.cubre();
    }
    fn cubre(&mut self) {
        let n = self.texto.chars().count();
        let mut k = 0;
        for t in &mut self.tramos {
            t.0 = t.0.min(n - k);
            k += t.0;
        }
        if k < n {
            match self.tramos.last_mut() {
                Some(t) => t.0 += n - k,
                None => self.tramos.push((n, Letra::default())),
            }
        }
    }
    fn junta(&mut self) {
        let mut o: Vec<(usize, Letra)> = vec![];
        for (k, l) in std::mem::take(&mut self.tramos) {
            if k == 0 && !o.is_empty() {
                continue;
            }
            match o.last_mut() {
                Some(u) if u.1 == l => u.0 += k,
                Some(u) if u.0 == 0 => *u = (k, l),
                _ => o.push((k, l)),
            }
        }
        self.tramos = o;
    }
}

/// Decimales y forma de escribir los números de una fórmula.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Forma {
    pub dec: u8,
    pub modo: u8,
    /// Mantiene los ceros del final: 2,50.
    pub fijos: bool,
}
impl Default for Forma {
    fn default() -> Self {
        Forma { dec: 3, modo: 0, fijos: false }
    }
}
pub(crate) const MODOS: [(nucleo::Modo, &str, &str, &str); 10] = [
    (nucleo::Modo::Normal, "Decimal", "Decimal", "1234,57"),
    (nucleo::Modo::Cientifico, "Científico", "Scientific", "1,235·10³"),
    (nucleo::Modo::Ingenieria, "Ingeniería", "Engineering", "12,35·10³"),
    (nucleo::Modo::Porcentaje, "Porcentaje", "Percent", "12,5 %"),
    (nucleo::Modo::Fraccion, "Fracción", "Fraction", "7/3"),
    (nucleo::Modo::Mixta, "Fracción mixta", "Mixed fraction", "2 1/3"),
    (nucleo::Modo::Exacto, "Exacto", "Exact", "√2 · π"),
    (nucleo::Modo::Gms, "Grados, min y s", "Deg, min, sec", "30° 15′ 0″"),
    (nucleo::Modo::Hex, "Hexadecimal", "Hexadecimal", "0x1F"),
    (nucleo::Modo::Binario, "Binario", "Binary", "0b1011"),
];
impl Forma {
    pub fn nucleo(self) -> nucleo::Formato {
        nucleo::Formato {
            dec: usize::from(self.dec.min(15)),
            modo: MODOS.get(usize::from(self.modo)).map_or(nucleo::Modo::Normal, |m| m.0),
            fijos: self.fijos,
            coma: crate::i18n::coma(),
            miles: [nucleo::Miles::Nada, nucleo::Miles::Espacio, nucleo::Miles::Punto, nucleo::Miles::Coma][usize::from(crate::i18n::miles().min(3))],
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Formula {
    pub tex: String,
    pub cuerpo: f32,
    pub color: Rgb3,
    /// Color del resultado, si es distinto.
    pub color_res: Option<Rgb3>,
    pub pasos: bool,
    pub unidad: String,
    pub forma: Option<Forma>,
    /// Cuándo se enseña el resultado: siempre, nunca o, sin decir nada, si acaba en «=».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resultado: Option<bool>,
}
impl Formula {
    pub fn vacia(&self) -> bool {
        self.tex.trim().is_empty()
    }
    /// Una fórmula sin «=» al final sólo se escribe; con él, se calcula.
    pub fn resuelve(&self) -> bool {
        let t = self.tex.trim_end();
        self.resultado.unwrap_or_else(|| self.pasos || nucleo::es_bloque(t) || ['=', '≈', '→', '⇒'].iter().any(|c| t.ends_with(*c)) || ["\\to", "\\approx", "\\Rightarrow", "\\rightarrow"].iter().any(|c| t.ends_with(c)))
    }
}
impl Default for Formula {
    fn default() -> Self {
        Formula { tex: String::new(), cuerpo: CUERPO, color: AUTO, color_res: None, pasos: false, unidad: String::new(), forma: None, resultado: None }
    }
}
/// Lo que se apunta de un objeto para hablar de él: qué es, su número y un nombre con el que citarlo.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Ficha {
    pub nota: String,
    /// La descripción se lee en la pizarra, y no sólo en el panel.
    pub ver: bool,
    /// Lleva número: el que le toca o el escrito a mano.
    pub numera: bool,
    pub numero: String,
    /// Se cita con «@nombre» en textos y fórmulas.
    pub tag: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Cosa {
    Trazo { pts: Vec<P2>, tinta: Tinta, color: Rgb3, grosor: f32 },
    Nota { texto: Rico, color: Rgb3 },
    Texto {
        texto: Rico,
        /// Ancho al que se parten las líneas; sin él, el del texto.
        #[serde(default)]
        ancho: Option<f32>,
    },
    Forma { forma: u8, texto: Rico, relleno: Option<Rgb3>, borde: Rgb3, grosor: f32 },
    Conector { a: Extremo, b: Extremo, tipo: u8, puntas: [bool; 2], color: Rgb3, grosor: f32, #[serde(default, skip_serializing_if = "Vec::is_empty")] pasos: Vec<[f32; 2]> },
    Mate(Formula),
    Imagen { datos: Arc<str> },
    /// Página `n` de un PDF guardado en el documento.
    Pagina {
        doc: String,
        n: u32,
        /// Texto subrayado: rectángulos en fracciones de la página, con su color.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marcas: Vec<([f32; 4], Rgb3)>,
    },
    Hoja { libro: Libro },
    Grafica { fig: Fig },
    Nodo(Nodo),
    /// Zona con nombre que lleva consigo lo que tiene dentro.
    Marco { nombre: String, #[serde(default)] fondo: Option<Rgb3> },
    /// Archivo guardado en el documento del que sólo se ve su tarjeta.
    Documento { doc: String, nombre: String, #[serde(default)] peso: u64 },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Item {
    pub id: u64,
    pub pos: P2,
    pub tam: P2,
    #[serde(default)]
    pub fijo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ficha: Option<Box<Ficha>>,
    pub cosa: Cosa,
}
impl Item {
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(v(self.pos).to_pos2(), v(self.tam))
    }
}
/// Una capa es una pizarra completa, con su fondo, su vista y sus variables.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Capa {
    pub id: u64,
    pub nombre: String,
    pub fondo: Fondo,
    pub items: Vec<Arc<Item>>,
    pub zoom: f32,
    pub origen: Vec2,
}
impl Capa {
    pub fn nueva(id: u64, nombre: String) -> Capa {
        Capa { id, nombre, fondo: Fondo::default(), items: vec![], zoom: 1.0, origen: vec2(-80.0, -80.0) }
    }
}

#[derive(Serialize, Deserialize)]
struct ArchivoCapa {
    nombre: String,
    #[serde(default)]
    fondo: Fondo,
    #[serde(default)]
    vista: [f32; 3],
    items: Vec<serde_json::Value>,
}
#[derive(Serialize, Deserialize)]
struct Archivo {
    formato: String,
    #[serde(default)]
    nombre: String,
    #[serde(default)]
    activa: usize,
    #[serde(default)]
    capas: Vec<ArchivoCapa>,
    /// Archivos de una sola pizarra, de versiones anteriores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    items: Vec<serde_json::Value>,
    /// PDF incrustados, en base 64.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    docs: BTreeMap<String, Arc<str>>,
    /// Archivos de datos: nombre con el que se citan y su sitio en `docs`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fuentes: BTreeMap<String, String>,
}
const FORMATO: &str = "tiza/2";
/// Aquí las fórmulas enseñaban siempre su resultado.
const PRIMERO: &str = "tiza/1";
/// El mismo formato, con el nombre anterior de la app.
const ENCERADO: &str = "encerado/1";
const ANTIGUO: &str = "formula-pizarra/1";

pub(crate) struct Leido {
    pub nombre: String,
    pub activa: usize,
    pub capas: Vec<Capa>,
    pub docs: BTreeMap<String, Arc<str>>,
    pub fuentes: BTreeMap<String, String>,
}
pub(crate) fn escribe(nombre: &str, activa: usize, capas: &[Capa], docs: &BTreeMap<String, Arc<str>>, fuentes: &BTreeMap<String, String>) -> Option<Vec<u8>> {
    let usados: std::collections::HashSet<&str> = capas.iter().flat_map(|c| &c.items).filter_map(|i| if let Cosa::Pagina { doc, .. } | Cosa::Documento { doc, .. } = &i.cosa { Some(doc.as_str()) } else { None }).chain(fuentes.values().map(String::as_str)).collect();
    let a = Archivo {
        formato: FORMATO.into(),
        nombre: nombre.into(),
        activa,
        capas: capas
            .iter()
            .map(|c| {
                Some(ArchivoCapa {
                    nombre: c.nombre.clone(),
                    fondo: c.fondo.clone(),
                    vista: [c.origen.x, c.origen.y, c.zoom],
                    items: c.items.iter().map(|i| serde_json::to_value(&**i).ok()).collect::<Option<_>>()?,
                })
            })
            .collect::<Option<_>>()?,
        items: vec![],
        docs: docs.iter().filter(|d| usados.contains(d.0.as_str())).map(|(k, d)| (k.clone(), d.clone())).collect(),
        fuentes: fuentes.clone(),
    };
    serde_json::to_vec(&a).ok()
}
/// Los archivos vienen de cualquier parte: lo que no se entienda se deja fuera sin fallar.
pub(crate) fn lee(b: &[u8]) -> Option<Leido> {
    let a: Archivo = serde_json::from_slice(b).ok()?;
    let mut capas = vec![];
    let antes = a.formato == ANTIGUO;
    let lista = match a.formato.as_str() {
        FORMATO | PRIMERO | ENCERADO => a.capas,
        ANTIGUO => vec![ArchivoCapa { nombre: l("Capa 1", "Layer 1").into(), fondo: Fondo::default(), vista: [-80.0, -80.0, 1.0], items: a.items }],
        _ => return None,
    };
    let mut total = 0;
    for (k, c) in lista.into_iter().take(500).enumerate() {
        let mut n = Capa::nueva(k as u64 + 1, c.nombre);
        n.fondo = c.fondo.sana();
        if c.vista.iter().all(|x| x.is_finite() && x.abs() < 1e7) && c.vista[2] > 0.0 {
            n.origen = vec2(c.vista[0], c.vista[1]);
            n.zoom = c.vista[2].clamp(0.05, 12.0);
        }
        let mut vistos = std::collections::HashSet::new();
        for i in c.items {
            total += 1;
            if total > 100_000 {
                return None;
            }
            if let Some(mut i) = item(i, antes).filter(|i| vistos.insert(i.id)) {
                if let Cosa::Mate(f) = &mut i.cosa
                    && a.formato != FORMATO
                    && !f.resuelve()
                {
                    f.resultado = Some(true);
                }
                n.items.push(Arc::new(i));
            }
        }
        capas.push(n);
    }
    if capas.is_empty() {
        capas.push(Capa::nueva(1, l("Capa 1", "Layer 1").into()));
    }
    Some(Leido { nombre: a.nombre, activa: a.activa.min(capas.len() - 1), capas, docs: a.docs, fuentes: a.fuentes })
}
/// Un objeto que llega de otra persona, con las mismas comprobaciones que los de un archivo.
pub(crate) fn item_de(j: serde_json::Value) -> Option<Item> {
    item(j, false)
}
fn item(mut j: serde_json::Value, antes: bool) -> Option<Item> {
    if antes {
        let c = j.get_mut("cosa")?.as_object_mut()?;
        // El texto antiguo llevaba el color y el cuerpo aparte, y las definiciones con «:=».
        if let Some(t) = c.get_mut("Texto") {
            let (s, k, z) = (t.get("texto")?.as_str()?.to_string(), t.get("color").cloned()?, t.get("cuerpo")?.as_f64()?);
            let l = Letra { color: serde_json::from_value(k).ok()?, cuerpo: z as f32, ..Letra::default() };
            *t = serde_json::json!({ "texto": serde_json::to_value(Rico::de(&s, l)).ok()? });
        }
        if let Some(t) = c.get_mut("Mate").and_then(|m| m.get_mut("tex")) {
            *t = t.as_str()?.replace(":=", "=").into();
        }
    }
    let mut i: Item = serde_json::from_value(j).ok()?;
    let bien = |p: &P2| p.iter().all(|x| x.is_finite() && x.abs() < 1e7);
    if !bien(&i.pos) || !bien(&i.tam) || i.tam.iter().any(|x| *x < 0.0) {
        return None;
    }
    let negro = |c: &mut Rgb3| {
        if antes && *c == [26, 26, 26] {
            *c = AUTO;
        }
    };
    let grosor = |g: &mut f32| *g = if g.is_finite() { g.clamp(0.0, 200.0) } else { 2.0 };
    match &mut i.cosa {
        Cosa::Trazo { pts, color, grosor: g, .. } => {
            grosor(g);
            negro(color);
            if pts.is_empty() || !pts.iter().all(bien) {
                return None;
            }
        }
        Cosa::Pagina { marcas, .. } => marcas.retain(|m| m.0.iter().all(|x| x.is_finite()) && m.0[0] < m.0[2] && m.0[1] < m.0[3]),
        Cosa::Conector { a, b, color, grosor: g, pasos, .. } => {
            grosor(g);
            negro(color);
            pasos.truncate(PASOS);
            if !pasos.iter().all(bien) || !bien(&a.p) || !bien(&b.p) {
                return None;
            }
        }
        Cosa::Forma { borde, grosor: g, .. } => {
            grosor(g);
            negro(borde);
        }
        Cosa::Mate(f) => {
            negro(&mut f.color);
            f.tex.truncate(f.tex.char_indices().nth(20_000).map_or(f.tex.len(), |x| x.0));
            f.cuerpo = if f.cuerpo.is_finite() { f.cuerpo.clamp(3.0, 600.0) } else { CUERPO };
        }
        Cosa::Texto { texto, .. } => texto.tramos.iter_mut().for_each(|t| negro(&mut t.1.color)),
        Cosa::Nodo(n) => n.sana(),
        Cosa::Marco { nombre, .. } | Cosa::Documento { nombre, .. } => *nombre = nombre.chars().filter(|c| !c.is_control()).take(200).collect(),
        _ => {}
    }
    Some(i)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn los_formatos_siguen_al_texto() {
        let mut r = Rico::de("hola mundo", Letra::default());
        r.aplica(5, 10, &|l| l.negrita = true);
        assert_eq!(r.tramos.iter().map(|t| (t.0, t.1.negrita)).collect::<Vec<_>>(), [(5, false), (5, true)]);
        let antes = std::mem::replace(&mut r.texto, "hola gran mundo".into());
        r.sigue(&antes, None);
        assert_eq!(r.tramos.iter().map(|t| (t.0, t.1.negrita)).collect::<Vec<_>>(), [(10, false), (5, true)]);
        let antes = std::mem::replace(&mut r.texto, "hola gran mundo!".into());
        r.sigue(&antes, None);
        assert_eq!(r.tramos.last().map(|t| (t.0, t.1.negrita)), Some((6, true)));
        let antes = std::mem::take(&mut r.texto);
        r.sigue(&antes, None);
        assert_eq!(r.tramos.len(), 1);
        r.aplica(0, 0, &|l| l.cuerpo = 40.0);
        let antes = std::mem::replace(&mut r.texto, "ñ".into());
        r.sigue(&antes, None);
        assert_eq!((r.tramos[0].0, r.tramos[0].1.cuerpo), (1, 40.0));
    }
    #[test]
    fn abre_las_pizarras_de_encerado() {
        let b = escribe("p", 0, &[Capa::nueva(1, "Capa 1".into())], &BTreeMap::new(), &BTreeMap::new()).unwrap();
        let t = String::from_utf8(b).unwrap();
        assert!(lee(t.as_bytes()).is_some());
        let viejo = t.replace(FORMATO, ENCERADO);
        assert!(viejo.contains("encerado/1") && lee(viejo.as_bytes()).is_some());
    }
    #[test]
    fn abre_las_pizarras_antiguas() {
        let j = r#"{"formato":"formula-pizarra/1","nombre":"p","items":[
            {"id":1,"pos":[0,0],"tam":[10,10],"cosa":{"Mate":{"tex":"a:=3","cuerpo":19,"color":[26,26,26],"pasos":false}}},
            {"id":2,"pos":[0,0],"tam":[10,10],"cosa":{"Texto":{"texto":"hola","cuerpo":20,"color":[26,26,26]}}},
            {"id":3,"pos":[0,0],"tam":[10,10],"cosa":{"Trazo":{"pts":[[0,0],[1,1]],"tinta":"Galaxia","color":[9,9,9],"grosor":2}}},
            {"id":4,"pos":[0,0],"tam":[10,10],"cosa":{"Reaccion":{"cual":1}}}]}"#;
        let a = lee(j.as_bytes()).unwrap();
        assert_eq!(a.capas[0].items.len(), 3);
        assert!(matches!(&a.capas[0].items[0].cosa, Cosa::Mate(f) if f.tex == "a=3" && f.color == AUTO));
        assert!(matches!(&a.capas[0].items[2].cosa, Cosa::Trazo { tinta: Tinta::Tiza, .. }));
        let b = escribe(&a.nombre, 0, &a.capas, &a.docs, &a.fuentes).unwrap();
        assert_eq!(lee(&b).unwrap().capas, a.capas);
        assert!(lee(b"{}").is_none());
    }
}
