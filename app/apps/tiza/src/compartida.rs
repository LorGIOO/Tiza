//! Pizarra compartida: quién está, qué puede hacer cada uno, dónde tiene el puntero y qué va cambiando.
//!
//! Manda la pizarra de quien comparte. Los demás le envían lo que cambian, él lo acepta o no según el
//! permiso de cada uno, y lo reparte. Cada cambio es un objeto entero: si dos tocan el mismo a la vez
//! se queda el último que llega a quien comparte, y todos acaban viendo lo mismo.
use crate::fondo::Fondo;
use crate::kit;
use crate::lienzo::Gesto;
use crate::mates::l;
use crate::modelo::{self, Capa, Cosa, Item, Rgb3, Tinta};
use crate::pizarra::Pizarra;
use crate::theme::{self, Tokens};
use egui::{Align2, Color32, Id, Order, Pos2, Rect, Stroke, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use sesion::{A, Motivo, Sesion, Suceso};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Dirección de la pizarra en la web: el enlace la abre allí, y en la app instalada se pega.
pub(crate) const WEB: &str = "https://lorgioo.github.io/Tiza/";
/// Entre un envío y el siguiente.
const PASO: f64 = 1.0 / 30.0;
/// Lo que tarda en apagarse el rastro del láser.
const RASTRO: f64 = 1.1;
const MAX_ITEMS: usize = 100_000;
const MAX_DOCS: usize = 400 << 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Persona {
    pub id: u32,
    pub nombre: String,
    pub edita: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Cabeza {
    id: u64,
    nombre: String,
    fondo: Fondo,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Op {
    Nombre(String),
    /// Las capas que hay y en qué orden.
    Capas(Vec<Cabeza>),
    Pon { capa: u64, items: Vec<serde_json::Value> },
    Quita { capa: u64, ids: Vec<u64> },
    /// Sólo quedan éstos: para quien se ha quedado con algo que no llegó a aceptarse.
    Solo { capa: u64, ids: Vec<u64> },
    Orden { capa: u64, ids: Vec<u64> },
    Fuentes(BTreeMap<String, String>),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Puntero {
    quien: u32,
    capa: u64,
    p: [f32; 2],
    /// Lo que se ve en su pantalla.
    vista: [f32; 4],
    /// Con el láser en la mano.
    #[serde(default)]
    laser: bool,
}
/// Lo que alguien tiene entre manos y aún no es un cambio de la pizarra.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Que {
    #[default]
    Nada,
    /// Un recuadro que se está abriendo: para elegir, o una forma nueva.
    Area { r: [f32; 4], forma: Option<u8> },
    /// Un lazo, un conector o un arco.
    Linea(Vec<[f32; 2]>),
    /// Renglones que se están subrayando.
    Franjas(Vec<[f32; 4]>),
    /// Una fórmula a medio escribir.
    Escribe { id: u64, tex: String },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Hace {
    quien: u32,
    capa: u64,
    /// Los objetos que tiene elegidos.
    sel: Vec<u64>,
    que: Que,
}
impl Hace {
    fn sano(&self) -> bool {
        let bien = |v: &[f32]| v.iter().all(|x| x.is_finite() && x.abs() < 1e8);
        self.sel.len() <= 1000
            && match &self.que {
                Que::Nada => true,
                Que::Area { r, forma } => bien(r) && forma.is_none_or(|f| usize::from(f) < crate::iconos::FORMAS.len()),
                Que::Linea(v) => v.len() <= 5000 && v.iter().all(|p| bien(p)),
                Que::Franjas(v) => v.len() <= 2000 && v.iter().all(|p| bien(p)),
                Que::Escribe { tex, .. } => tex.len() < 20_000,
            }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Msg {
    Estado { nombre: String, capas: Vec<Cabeza>, activa: u64, fuentes: BTreeMap<String, String> },
    /// `n` numera lo que manda cada uno, para saber qué ha visto ya quien comparte.
    Cambios { n: u64, v: Vec<Op> },
    Visto(u64),
    Doc { clave: String, datos: Arc<str> },
    Gente(Vec<Persona>),
    Punteros(Vec<Puntero>),
    /// Trazo a medio hacer: los puntos nuevos a partir de `desde`.
    Trazo { quien: u32, capa: u64, tinta: Tinta, color: Rgb3, grosor: f32, desde: usize, pts: Vec<[f32; 2]>, fin: bool, #[serde(default)] item: Option<u64> },
    Hace(Hace),
}
/// Los objetos con cambios propios que quien comparte aún no ha visto.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Toca {
    Nombre,
    Capas,
    Fuentes,
    Orden(u64),
    Item(u64),
}
struct Trazo {
    capa: u64,
    tinta: Tinta,
    color: Rgb3,
    grosor: f32,
    pts: Vec<Pos2>,
    /// Los puntos que ya se han enseñado: llegan a tandas y se ven avanzar seguidos.
    visto: f32,
    /// Cuándo se acabó, y el objeto que lo sustituye.
    fin: Option<(f64, Option<u64>)>,
}
#[derive(Clone, Default)]
struct Sombra {
    nombre: String,
    capas: Vec<Capa>,
    fuentes: BTreeMap<String, String>,
}
/// La pizarra propia, guardada mientras se está en la de otro.
struct Previa {
    bytes: Vec<u8>,
    ruta: Option<std::path::PathBuf>,
    sucio: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fase {
    Conecta,
    /// A la espera de que quien comparte abra.
    Llama,
    Dentro,
}
pub(crate) struct Compartida {
    s: Sesion,
    pub fase: Fase,
    /// Quien comparte es el 0.
    pub yo: u32,
    pub gente: Vec<Persona>,
    pub llaman: Vec<Persona>,
    ver: String,
    editar: String,
    sombra: Sombra,
    docs: HashMap<String, Arc<str>>,
    /// De quién ha llegado cada archivo, para no devolvérselo.
    docs_de: HashMap<String, u32>,
    n: u64,
    visto: HashMap<u32, u64>,
    pendientes: HashMap<Toca, u64>,
    punteros: HashMap<u32, (Puntero, Pos2, f64)>,
    trazos: HashMap<u32, Vec<Trazo>>,
    hacen: HashMap<u32, Hace>,
    /// Por dónde ha pasado el láser de cada uno.
    rastros: HashMap<u32, Vec<(Pos2, f64)>>,
    hago: Option<Hace>,
    mio: Option<Puntero>,
    /// Puntos ya mandados del trazo en marcha, y el último.
    trazado: (usize, Pos2),
    /// Hasta cuándo esperan los cambios: los grandes, más espaciados.
    espera: f64,
    ultimo: f64,
    /// Cuándo se contó por última vez dónde está el puntero.
    dicho: f64,
    primera: bool,
    pub sigue: Option<u32>,
    previa: Option<Previa>,
}
/// Lo que se está rellenando en el panel.
#[derive(Default)]
pub(crate) struct Ventana {
    pub abierta: bool,
    enlace: String,
    fin: Option<Motivo>,
    previa: Option<Previa>,
    copiado: f64,
    /// Se ha llegado con un enlace: sólo falta decir quién eres.
    invitado: bool,
}
impl Ventana {
    pub fn invita(&mut self, enlace: String) {
        (self.enlace, self.abierta, self.invitado, self.fin) = (enlace, true, true, None);
    }
}
fn cabezas(v: &[Capa]) -> Vec<Cabeza> {
    v.iter().map(|c| Cabeza { id: c.id, nombre: c.nombre.clone(), fondo: c.fondo.clone() }).collect()
}
fn valor(i: &Item) -> Option<serde_json::Value> {
    serde_json::to_value(i).ok()
}
/// El mismo objeto. Lo que se mide solo no ocupa igual en todas partes, porque depende de las letras de cada equipo.
fn mismo(a: &Item, b: &Item) -> bool {
    let sola = match (&a.cosa, &b.cosa) {
        (Cosa::Mate(_), Cosa::Mate(_)) | (Cosa::Texto { .. }, Cosa::Texto { .. }) => true,
        (Cosa::Nodo(n), Cosa::Nodo(_)) => !n.clase.libre(),
        _ => false,
    };
    a == b || sola && a.tam != b.tam && *a == Item { tam: a.tam, ..b.clone() }
}
/// Lo que hay que contar para pasar de una pizarra a otra.
fn cambios(a: &Sombra, nombre: &str, capas: &[Capa], fuentes: &BTreeMap<String, String>) -> Vec<Op> {
    let mut o = vec![];
    if a.nombre != nombre {
        o.push(Op::Nombre(nombre.into()));
    }
    let (x, y) = (cabezas(&a.capas), cabezas(capas));
    if x != y {
        o.push(Op::Capas(y));
    }
    for c in capas {
        let vacia = vec![];
        let antes = a.capas.iter().find(|x| x.id == c.id).map_or(&vacia, |x| &x.items);
        if antes.len() == c.items.len() && antes.iter().zip(&c.items).all(|(x, y)| Arc::ptr_eq(x, y)) {
            continue;
        }
        let m: HashMap<u64, &Arc<Item>> = antes.iter().map(|i| (i.id, i)).collect();
        let hay: std::collections::HashSet<u64> = c.items.iter().map(|i| i.id).collect();
        let quita: Vec<u64> = antes.iter().map(|i| i.id).filter(|i| !hay.contains(i)).collect();
        // Así quedaría el orden sin decir nada más: los de antes en su sitio y los nuevos al final.
        let orden: Vec<u64> = antes.iter().map(|i| i.id).filter(|i| hay.contains(i)).chain(c.items.iter().map(|i| i.id).filter(|i| !m.contains_key(i))).collect();
        if !quita.is_empty() {
            o.push(Op::Quita { capa: c.id, ids: quita });
        }
        let pon: Vec<_> = c.items.iter().filter(|i| m.get(&i.id).is_none_or(|x| !Arc::ptr_eq(x, i) && !mismo(x, i))).filter_map(|i| valor(i)).collect();
        if !pon.is_empty() {
            o.push(Op::Pon { capa: c.id, items: pon });
        }
        if orden.iter().zip(&c.items).any(|(a, b)| *a != b.id) {
            o.push(Op::Orden { capa: c.id, ids: c.items.iter().map(|i| i.id).collect() });
        }
    }
    if a.fuentes != *fuentes {
        o.push(Op::Fuentes(fuentes.clone()));
    }
    o
}
/// Un cambio ya leído y comprobado.
enum Hecho {
    Capas(Vec<Cabeza>),
    Pon(u64, Vec<Arc<Item>>),
    Quita(u64, Vec<u64>),
    Solo(u64, Vec<u64>),
    Orden(u64, Vec<u64>),
}
impl Hecho {
    /// `nuevos` son los objetos que se añaden si no estaban.
    fn aplica(&self, capas: &mut Vec<Capa>, nuevos: impl Fn(u64) -> bool) {
        match self {
            Hecho::Capas(v) => {
                let mut antes: HashMap<u64, Capa> = std::mem::take(capas).into_iter().map(|c| (c.id, c)).collect();
                *capas = v
                    .iter()
                    .map(|h| {
                        let mut c = antes.remove(&h.id).unwrap_or_else(|| Capa::nueva(h.id, String::new()));
                        (c.nombre, c.fondo) = (h.nombre.clone(), h.fondo.clone());
                        c
                    })
                    .collect();
            }
            Hecho::Pon(k, v) => {
                let Some(c) = capas.iter_mut().find(|c| c.id == *k) else { return };
                let mut sitio: HashMap<u64, usize> = c.items.iter().enumerate().map(|(k, i)| (i.id, k)).collect();
                for i in v {
                    match sitio.get(&i.id) {
                        Some(k) => c.items[*k] = i.clone(),
                        None if nuevos(i.id) && c.items.len() < MAX_ITEMS => {
                            sitio.insert(i.id, c.items.len());
                            c.items.push(i.clone());
                        }
                        None => {}
                    }
                }
            }
            Hecho::Quita(k, ids) => {
                if let Some(c) = capas.iter_mut().find(|c| c.id == *k) {
                    let q: std::collections::HashSet<_> = ids.iter().collect();
                    c.items.retain(|i| !q.contains(&i.id));
                }
            }
            Hecho::Solo(k, ids) => {
                if let Some(c) = capas.iter_mut().find(|c| c.id == *k) {
                    let q: std::collections::HashSet<_> = ids.iter().collect();
                    c.items.retain(|i| q.contains(&i.id));
                }
            }
            Hecho::Orden(k, ids) => {
                if let Some(c) = capas.iter_mut().find(|c| c.id == *k) {
                    let m: HashMap<u64, usize> = ids.iter().enumerate().map(|(k, i)| (*i, k)).collect();
                    c.items.sort_by_key(|i| m.get(&i.id).copied().unwrap_or(usize::MAX));
                }
            }
        }
    }
}
/// Color de cada persona: tonos apagados que se distinguen sobre claro y sobre oscuro.
fn tono(k: u32) -> Color32 {
    const T: [[u8; 3]; 8] = [[196, 98, 70], [122, 142, 82], [184, 142, 62], [160, 92, 122], [86, 142, 124], [150, 112, 82], [132, 112, 160], [110, 116, 118]];
    let c = T[k as usize % T.len()];
    Color32::from_rgb(c[0], c[1], c[2])
}
fn avisa(ctx: &egui::Context) -> impl Fn() + Send + Sync + 'static {
    let c = ctx.clone();
    move || c.request_repaint()
}

impl Pizarra {
    /// Se está en la pizarra de otro sin permiso para cambiarla.
    pub fn solo_mira(&self) -> bool {
        self.sesion.as_ref().is_some_and(|s| s.yo != 0 && s.fase == Fase::Dentro && !s.gente.iter().any(|p| p.id == s.yo && p.edita))
    }
    /// Se está en la pizarra de otro.
    pub fn invitado(&self) -> bool {
        self.sesion.as_ref().is_some_and(|s| s.yo != 0 && s.fase == Fase::Dentro)
    }
    fn quien_soy(&self) -> String {
        let n = self.ajustes.persona.trim();
        if n.is_empty() { l("Sin nombre", "Unnamed").into() } else { n.into() }
    }
    pub fn comparte(&mut self, ctx: &egui::Context) {
        self.sesion = Some(self.compartida(Sesion::abre(avisa(ctx))));
        self.sig = self.sig.max(nuevo_origen());
    }
    pub fn entra(&mut self, ctx: &egui::Context, enlace: &str) {
        self.cierra_edicion();
        self.sesion = Some(Compartida { yo: u32::MAX, ..self.compartida(Sesion::entra(enlace, &self.quien_soy(), avisa(ctx))) });
    }
    fn compartida(&self, s: Sesion) -> Compartida {
        Compartida {
            s,
            fase: Fase::Conecta,
            yo: 0,
            gente: vec![Persona { id: 0, nombre: self.quien_soy(), edita: true }],
            llaman: vec![],
            ver: String::new(),
            editar: String::new(),
            sombra: Sombra::default(),
            docs: HashMap::new(),
            docs_de: HashMap::new(),
            n: 0,
            visto: HashMap::new(),
            pendientes: HashMap::new(),
            punteros: HashMap::new(),
            trazos: HashMap::new(),
            hacen: HashMap::new(),
            rastros: HashMap::new(),
            hago: None,
            mio: None,
            trazado: (0, Pos2::ZERO),
            espera: 0.0,
            ultimo: 0.0,
            dicho: 0.0,
            primera: false,
            sigue: None,
            previa: None,
        }
    }
    /// Deja la sesión. Si era de otro, queda a la vista hasta que se decida si se guarda una copia.
    pub fn sal(&mut self, m: Motivo) {
        self.cierra_edicion();
        let Some(s) = self.sesion.take() else { return };
        let v = &mut self.ventana_sesion;
        if s.previa.is_some() {
            (v.previa, v.fin, v.abierta) = (s.previa, Some(m), false);
            self.modo = crate::pizarra::Modo::Mano;
        } else if m != Motivo::Cerrada {
            (v.fin, v.abierta) = (Some(m), true);
        }
    }
    /// Recibe lo que haya llegado y manda lo que haya cambiado. Se llama en cada fotograma.
    pub fn atiende_sesion(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.sesion.take() else { return };
        let ahora = ctx.input(|i| i.time);
        let mut fin = None;
        let v = s.s.sucesos();
        let muchos = v.len() >= 400;
        for x in v {
            match x {
                Suceso::Lista { ver, editar } => {
                    (s.ver, s.editar, s.fase) = (format!("{WEB}#{ver}"), format!("{WEB}#{editar}"), Fase::Dentro);
                    s.sombra = self.sombra();
                    s.docs = self.docs.clone().into_iter().collect();
                }
                Suceso::Llama { quien, nombre, edita } => {
                    let nombre = if nombre.is_empty() { l("Sin nombre", "Unnamed").into() } else { nombre };
                    let p = Persona { id: quien, nombre, edita };
                    if self.ajustes.sin_llamar { self.abre_a(&mut s, p) } else { s.llaman.push(p) }
                }
                Suceso::Sale { quien } => {
                    s.llaman.retain(|p| p.id != quien);
                    s.punteros.remove(&quien);
                    // Lo que dejó a medio escribir no se pierde.
                    if let Some(Hace { que: Que::Escribe { id, tex }, .. }) = s.hacen.get(&quien)
                        && !tex.trim().is_empty()
                        && self.edita_a() != Some(*id)
                    {
                        self.pon_tex(*id, tex.clone());
                    }
                    s.olvida(quien);
                    s.visto.remove(&quien);
                    if s.gente.iter().any(|p| p.id == quien) {
                        s.gente.retain(|p| p.id != quien);
                        s.di_gente();
                    }
                }
                Suceso::Espera => s.fase = Fase::Llama,
                Suceso::Dentro { yo } => s.yo = yo,
                Suceso::Fin(m) => fin = Some(m),
                Suceso::Dice { quien, bytes } => {
                    if let Ok(m) = serde_json::from_slice::<Msg>(&bytes) {
                        self.escucha(ctx, &mut s, quien, m, ahora);
                    }
                }
            }
        }
        if muchos {
            ctx.request_repaint();
        }
        if s.fase == Fase::Dentro && fin.is_none() {
            let falta = PASO - (ahora - s.ultimo);
            if falta <= 0.0 {
                s.ultimo = ahora;
                self.cuenta(ctx, &mut s);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(falta));
            }
        }
        // Los demás se ven moverse con suavidad aunque sólo llegue una posición de cada pocas.
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let k = 1.0 - (-dt / 0.035).exp();
        for (id, (p, q, _)) in &mut s.punteros {
            let m = pos2(p.p[0], p.p[1]);
            if q.distance(m) > 0.3 {
                *q += (m - *q) * k;
                ctx.request_repaint();
            }
            let v = s.rastros.entry(*id).or_default();
            v.retain(|x| ahora - x.1 < RASTRO);
            if p.laser {
                v.push((*q, ahora));
            }
            if !v.is_empty() {
                ctx.request_repaint();
            }
        }
        let hay = |id: u64| self.items().iter().any(|i| i.id == id);
        for v in s.trazos.values_mut() {
            for t in v.iter_mut() {
                let n = t.pts.len() as f32;
                if t.visto < n {
                    t.visto = (t.visto + ((n - t.visto) * k).max(90.0 * dt)).min(n);
                    ctx.request_repaint();
                }
            }
            // El trazo deja paso al objeto cuando se ha visto entero y el objeto ya está.
            v.retain(|t| t.visto < t.pts.len() as f32 || t.fin.is_none_or(|(c, i)| i.is_some_and(|i| !hay(i)) && ahora - c < 2.0));
            if v.iter().any(|t| t.fin.is_some()) {
                ctx.request_repaint();
            }
        }
        self.sigue_a(&mut s);
        self.sesion = Some(s);
        if let Some(m) = fin {
            self.sal(m);
        }
    }
    fn sombra(&self) -> Sombra {
        Sombra { nombre: self.nombre.clone(), capas: self.capas.clone(), fuentes: self.fuentes.clone() }
    }
    /// Deja entrar a alguien y le cuenta la pizarra entera.
    fn abre_a(&self, s: &mut Compartida, p: Persona) {
        let q = p.id;
        s.s.admite(q, true);
        s.s.edita(q, p.edita);
        s.gente.push(p);
        let x = &s.sombra;
        s.manda(A::Uno(q), &Msg::Estado { nombre: x.nombre.clone(), capas: cabezas(&x.capas), activa: self.capa().id, fuentes: x.fuentes.clone() });
        for c in &x.capas {
            // En tandas, para que la pizarra vaya apareciendo.
            for v in c.items.chunks(500) {
                let items = v.iter().filter_map(|i| valor(i)).collect();
                s.manda(A::Uno(q), &Msg::Cambios { n: 0, v: vec![Op::Pon { capa: c.id, items }] });
            }
        }
        for (clave, datos) in &s.docs {
            s.pesa(A::Uno(q), &Msg::Doc { clave: clave.clone(), datos: datos.clone() });
        }
        s.di_gente();
        for h in s.hacen.values().chain(&s.hago) {
            s.manda(A::Uno(q), &Msg::Hace(h.clone()));
        }
        s.dicho = 0.0;
    }
    /// Vuelve a contarle a alguien la pizarra tal y como es.
    fn repite(&self, s: &Compartida, q: u32) {
        let x = &s.sombra;
        s.manda(A::Uno(q), &Msg::Cambios { n: 0, v: vec![Op::Nombre(x.nombre.clone()), Op::Capas(cabezas(&x.capas)), Op::Fuentes(x.fuentes.clone())] });
        for c in &x.capas {
            let ids: Vec<u64> = c.items.iter().map(|i| i.id).collect();
            let mut v = vec![Op::Solo { capa: c.id, ids: ids.clone() }];
            v.extend(c.items.chunks(500).map(|v| Op::Pon { capa: c.id, items: v.iter().filter_map(|i| valor(i)).collect() }));
            v.push(Op::Orden { capa: c.id, ids });
            for o in v {
                s.manda(A::Uno(q), &Msg::Cambios { n: 0, v: vec![o] });
            }
        }
    }
    /// Enlaces para ver y para editar.
    pub fn enlaces(&self) -> Option<serde_json::Value> {
        let s = self.sesion.as_ref().filter(|s| !s.ver.is_empty())?;
        Some(serde_json::json!({ "ver": s.ver, "editar": s.editar }))
    }
    fn escucha(&mut self, ctx: &egui::Context, s: &mut Compartida, quien: u32, m: Msg, ahora: f64) {
        let anfitrion = s.yo == 0;
        // Quien comparte sólo hace caso de los cambios de quien puede hacerlos.
        let puede = !anfitrion || s.gente.iter().any(|p| p.id == quien && p.edita);
        match m {
            Msg::Estado { nombre, capas, activa, fuentes } if !anfitrion => {
                self.cierra_edicion();
                self.autoguarda(0.0, true);
                let Some(bytes) = self.serializa() else { return };
                s.previa = Some(Previa { bytes, ruta: self.ruta.take(), sucio: self.sucio });
                let capas: Vec<Capa> = capas.into_iter().take(500).map(|c| Capa { fondo: c.fondo.sana(), ..Capa::nueva(c.id, recorta(&c.nombre)) }).collect();
                let k = capas.iter().position(|c| c.id == activa).unwrap_or(0);
                if capas.is_empty() {
                    return;
                }
                self.pon_archivo(modelo::Leido { nombre: recorta(&nombre), activa: k, capas: capas.clone(), docs: BTreeMap::new(), fuentes });
                // `pon_archivo` numera las capas a su manera.
                for (c, d) in self.capas.iter_mut().zip(&capas) {
                    c.id = d.id;
                }
                self.sig = nuevo_origen();
                s.sombra = self.sombra();
                s.fase = Fase::Dentro;
                // Se empieza mirando lo que se le enseña.
                (s.sigue, s.primera) = (Some(0), true);
                self.ventana_sesion.abierta = false;
            }
            Msg::Cambios { n, v } if puede => {
                if anfitrion {
                    s.visto.insert(quien, n);
                }
                for op in v {
                    self.cambia_op(s, op);
                }
                if anfitrion {
                    s.manda(A::Uno(quien), &Msg::Visto(n));
                }
                let ids: std::collections::HashSet<u64> = self.items().iter().map(|i| i.id).collect();
                self.sel.retain(|i| ids.contains(i));
            }
            Msg::Visto(n) if !anfitrion => s.pendientes.retain(|_, k| *k > n),
            Msg::Doc { clave, datos } if puede => {
                let cabe = clave.len() < 64 && self.docs.values().map(|d| d.len()).sum::<usize>() + datos.len() < MAX_DOCS;
                // Un invitado añade archivos, pero no cambia los que ya hay.
                if cabe && (!anfitrion || !self.docs.contains_key(&clave)) {
                    if self.docs.insert(clave.clone(), datos.clone()).is_some() {
                        self.paginas = Default::default();
                    }
                    self.texturas.clear();
                    s.docs.insert(clave.clone(), datos.clone());
                    if anfitrion {
                        s.docs_de.insert(clave.clone(), quien);
                        s.pesa(A::Menos(quien), &Msg::Doc { clave, datos });
                    }
                }
            }
            Msg::Gente(v) if !anfitrion => {
                let podia = self.solo_mira_en(s);
                s.gente = v.into_iter().take(200).map(|p| Persona { nombre: recorta(&p.nombre), ..p }).collect();
                s.punteros.retain(|k, _| s.gente.iter().any(|p| p.id == *k));
                s.hacen.retain(|k, _| s.gente.iter().any(|p| p.id == *k && p.edita));
                s.trazos.retain(|k, _| s.gente.iter().any(|p| p.id == *k && p.edita));
                if podia != self.solo_mira_en(s) {
                    if !podia {
                        s.pendientes.clear();
                    }
                    self.cierra_edicion();
                    (self.hoja, self.estudio, self.taller) = (None, None, None);
                    self.modo = crate::pizarra::Modo::Elige;
                    self.di(ctx, if podia { l("Ya puedes editar", "You can edit now") } else { l("Ahora sólo puedes ver", "You can only view now") });
                }
            }
            Msg::Punteros(v) => {
                for mut p in v.into_iter().take(200) {
                    if anfitrion {
                        p.quien = quien;
                    }
                    if p.quien == s.yo || !p.p.iter().chain(&p.vista).all(|x| x.is_finite() && x.abs() < 1e8) {
                        continue;
                    }
                    let q = pos2(p.p[0], p.p[1]);
                    let e = s.punteros.entry(p.quien).or_insert_with(|| (p.clone(), q, ahora));
                    if e.0.capa != p.capa {
                        e.1 = q;
                    }
                    (e.0, e.2) = (p, ahora);
                }
            }
            Msg::Hace(mut h) if puede && h.sano() => {
                if anfitrion {
                    h.quien = quien;
                    s.manda(A::Menos(quien), &Msg::Hace(h.clone()));
                }
                if h.quien != s.yo {
                    s.hacen.insert(h.quien, h);
                }
            }
            Msg::Trazo { quien: q, capa, tinta, color, grosor, desde, pts, fin, item } if puede => {
                let q = if anfitrion { quien } else { q };
                if q == s.yo {
                    return;
                }
                let v = s.trazos.entry(q).or_default();
                if desde == 0 && !pts.is_empty() {
                    // El mismo trazo desde el principio o, si el último ya se acabó, otro.
                    let visto = v.pop_if(|t| t.fin.is_none()).map_or(0.0, |t| t.visto).min(pts.len() as f32);
                    if v.len() < 200 {
                        v.push(Trazo { capa, tinta, color, grosor: grosor.clamp(0.1, 200.0), pts: vec![], visto, fin: None });
                    }
                }
                if let Some(t) = v.last_mut().filter(|t| t.fin.is_none()) {
                    if desde == t.pts.len() && t.pts.len() + pts.len() < 50_000 {
                        t.pts.extend(pts.iter().filter(|p| p.iter().all(|x| x.is_finite() && x.abs() < 1e7)).map(|p| pos2(p[0], p[1])));
                    }
                    if fin {
                        t.fin = Some((ahora, item));
                    }
                }
                if anfitrion {
                    s.manda(A::Menos(q), &Msg::Trazo { quien: q, capa, tinta, color, grosor, desde, pts, fin, item });
                }
            }
            _ => {}
        }
    }
    fn solo_mira_en(&self, s: &Compartida) -> bool {
        !s.gente.iter().any(|p| p.id == s.yo && p.edita)
    }
    /// Aplica un cambio de otro, también a los pasos de deshacer: así deshacer sólo quita lo propio.
    fn cambia_op(&mut self, s: &mut Compartida, op: Op) {
        // Lo que se ha tocado aquí después manda: quien comparte lo verá luego y lo repartirá.
        let mio = |t: Toca| s.pendientes.contains_key(&t);
        let h = match op {
            Op::Nombre(n) => {
                if !mio(Toca::Nombre) {
                    self.nombre = recorta(&n);
                    if s.yo != 0 {
                        s.sombra.nombre.clone_from(&self.nombre);
                    }
                }
                return;
            }
            Op::Fuentes(f) => {
                if !mio(Toca::Fuentes) && f.len() <= 500 {
                    self.fuentes = f;
                    self.tablas.version += 1;
                    if s.yo != 0 {
                        s.sombra.fuentes.clone_from(&self.fuentes);
                    }
                }
                return;
            }
            Op::Capas(v) => {
                let mut ids = std::collections::HashSet::new();
                if mio(Toca::Capas) || v.is_empty() || v.len() > 500 || !v.iter().all(|c| ids.insert(c.id)) {
                    return;
                }
                Hecho::Capas(v.into_iter().map(|c| Cabeza { nombre: recorta(&c.nombre), fondo: c.fondo.sana(), ..c }).collect())
            }
            Op::Pon { capa, items } => Hecho::Pon(capa, items.into_iter().filter_map(modelo::item_de).filter(|i| !mio(Toca::Item(i.id))).map(Arc::new).collect()),
            Op::Quita { capa, ids } => Hecho::Quita(capa, ids.into_iter().filter(|i| !mio(Toca::Item(*i))).collect()),
            // Quien comparte manda: a él nadie le dice con qué se queda.
            Op::Solo { .. } if s.yo == 0 => return,
            Op::Solo { capa, ids } => Hecho::Solo(capa, ids),
            Op::Orden { capa, ids } => {
                if mio(Toca::Orden(capa)) {
                    return;
                }
                Hecho::Orden(capa, ids)
            }
        };
        let hay: std::collections::HashSet<u64> = if matches!(h, Hecho::Pon(..)) { self.capas.iter().flat_map(|c| &c.items).map(|i| i.id).collect() } else { Default::default() };
        let mia = self.capa().id;
        for e in self.pasos() {
            h.aplica(e, |i| !hay.contains(&i));
        }
        h.aplica(&mut self.capas, |_| true);
        if s.yo != 0 {
            h.aplica(&mut s.sombra.capas, |_| true);
        }
        // Lo que llega ya trae su sitio: aquí sólo se vuelve a componer.
        if let Hecho::Pon(_, v) = &h {
            v.iter().for_each(|i| {
                self.dibujos.remove(&i.id);
                self.texturas.remove(&i.id);
            });
        }
        if let Hecho::Quita(_, ids) = &h
            && self.edita_a().is_some_and(|i| ids.contains(&i))
        {
            self.edicion = None;
        }
        if matches!(h, Hecho::Capas(_)) {
            let k = self.capas.iter().position(|c| c.id == mia);
            if k.is_none() {
                self.edicion = None;
                self.sel.clear();
            }
            self.activa = k.unwrap_or(0);
        }
        self.sucio = true;
    }
    /// Manda a los demás lo que ha cambiado desde la última vez.
    fn cuenta(&mut self, ctx: &egui::Context, s: &mut Compartida) {
        let solo = s.yo != 0 && self.solo_mira_en(s);
        if solo {
            return self.cuenta_puntero(ctx, s);
        }
        self.cuenta_trazo(s);
        self.cuenta_hago(ctx, s);
        self.cuenta_puntero(ctx, s);
        if ctx.input(|i| i.time) < s.espera {
            return;
        }
        let v = cambios(&s.sombra, &self.nombre, &self.capas, &self.fuentes);
        if !v.is_empty() {
            s.n += 1;
            if s.yo != 0 {
                for op in &v {
                    let mut toca = |t| {
                        s.pendientes.insert(t, s.n);
                    };
                    match op {
                        Op::Nombre(_) => toca(Toca::Nombre),
                        Op::Capas(_) => toca(Toca::Capas),
                        Op::Fuentes(_) => toca(Toca::Fuentes),
                        Op::Orden { capa, .. } => toca(Toca::Orden(*capa)),
                        Op::Solo { .. } => {}
                        Op::Quita { ids, .. } => ids.iter().for_each(|i| toca(Toca::Item(*i))),
                        Op::Pon { items, .. } => items.iter().filter_map(|i| i.get("id")?.as_u64()).for_each(|i| toca(Toca::Item(i))),
                    }
                }
            }
            s.sombra = self.sombra();
            let largo = s.manda(A::Todos, &Msg::Cambios { n: s.n, v });
            s.espera = ctx.input(|i| i.time) + (largo as f64 / 200_000.0).min(0.4);
        }
        let nuevos: Vec<_> = self.docs.iter().filter(|(k, d)| s.docs.get(*k).is_none_or(|x| !Arc::ptr_eq(x, d) && x != *d)).map(|(k, d)| (k.clone(), d.clone())).collect();
        for (clave, datos) in nuevos {
            s.docs.insert(clave.clone(), datos.clone());
            s.pesa(A::Todos, &Msg::Doc { clave, datos });
        }
    }
    fn cuenta_trazo(&mut self, s: &mut Compartida) {
        let (tinta, color, grosor) = self.tinta_actual();
        let (quien, capa) = (s.yo, self.capa().id);
        let manda = |s: &Compartida, v: &[Pos2], desde: usize, fin: bool, item: Option<u64>| {
            let pts = v[desde..].iter().map(|p| [(p.x * 100.0).round() / 100.0, (p.y * 100.0).round() / 100.0]).collect();
            s.manda(A::Todos, &Msg::Trazo { quien, capa, tinta, color, grosor, desde, pts, fin, item });
        };
        let desde = |s: &Compartida, v: &[Pos2]| {
            let (n, q) = s.trazado;
            // Una recta cambia de final sin crecer, y entonces se manda otra vez.
            if n < 3 || v.get(n - 1) != Some(&q) { 0 } else { n }
        };
        // Los que se han acabado desde la última vez, aunque fueran más rápidos que un envío.
        for (v, item) in std::mem::take(&mut self.acabados) {
            manda(s, &v, desde(s, &v), true, item);
            s.trazado = (0, Pos2::ZERO);
        }
        let v = match &self.gesto {
            Gesto::Traza(v) if matches!(self.modo, crate::pizarra::Modo::Lapiz(_)) => Some(v),
            Gesto::TrazaRecta { pts, .. } => Some(pts),
            _ => None,
        };
        match v.and_then(|v| Some((v, *v.last()?))) {
            Some((v, q)) if (v.len(), q) != s.trazado => {
                manda(s, v, desde(s, v), false, None);
                s.trazado = (v.len(), q);
            }
            None if s.trazado.0 > 0 => {
                // Abandonado: no queda nada de él.
                manda(s, &[], 0, true, None);
                s.trazado = (0, Pos2::ZERO);
            }
            _ => {}
        }
    }
    /// Lo que se está eligiendo, abriendo o escribiendo.
    fn cuenta_hago(&mut self, ctx: &egui::Context, s: &mut Compartida) {
        use crate::pizarra::{Edicion, Modo};
        let red = |x: f32| (x * 10.0).round() / 10.0;
        let area = |a: Pos2, b: Pos2| {
            let r = Rect::from_two_pos(a, b);
            [r.min.x, r.min.y, r.width(), r.height()].map(red)
        };
        let linea = |v: &[Pos2]| Que::Linea(v.iter().take(5000).map(|q| [red(q.x), red(q.y)]).collect());
        let subraya = if let Gesto::Subraya { id, de, a } = &self.gesto { Some((*id, *de, *a)) } else { None };
        let franjas = subraya.filter(|_| self.movido).map(|(id, de, a)| self.renglones_de(ctx, id, de, a));
        let que = match &self.gesto {
            Gesto::Marco(a) => Que::Area { r: area(*a, self.ultimo), forma: None },
            Gesto::Crea(a) => Que::Area { r: area(*a, self.ultimo), forma: if let Modo::Forma(f) = self.modo { Some(f) } else { None } },
            Gesto::Lazo(v) => linea(v),
            Gesto::Une(a) => linea(&self.trazado(a, &modelo::Extremo { id: None, lado: 0, p: [self.ultimo.x, self.ultimo.y] }, self.tipo_conector, &[])),
            Gesto::Cable { de } => self.item(*de).map_or(Que::Nada, |i| linea(&[i.rect().right_center(), self.ultimo])),
            Gesto::Subraya { .. } => Que::Franjas(franjas.iter().flatten().take(2000).map(|r| area(r.min, r.max)).collect()),
            Gesto::Compas(_) => self.compas.as_ref().and_then(|c| c.arco.map(|(d, g)| linea(&c.puntos(d, g, self.capa().zoom)))).unwrap_or_default(),
            _ => match &self.edicion {
                Some(Edicion::Mate { id, ed, .. }) => Que::Escribe { id: *id, tex: ed.va() },
                _ => Que::Nada,
            },
        };
        let h = Hace { quien: s.yo, capa: self.capa().id, sel: self.sel.iter().take(1000).copied().collect(), que };
        if s.hago.as_ref() != Some(&h) {
            s.manda(A::Todos, &Msg::Hace(h.clone()));
            s.hago = Some(h);
        }
    }
    /// Objetos que otro está terminando de dibujar o de escribir: se ve lo que hace él y no el objeto.
    pub fn tapados(&self) -> std::collections::HashSet<u64> {
        let Some(s) = &self.sesion else { return Default::default() };
        let mio = self.edita_a();
        let trazos = s.trazos.values().flatten().filter_map(|t| t.fin?.1);
        let escritos = s.hacen.values().filter_map(|h| if let Que::Escribe { id, .. } = &h.que { Some(*id) } else { None });
        trazos.chain(escritos.filter(|i| self.item(*i).is_some_and(|i| matches!(i.cosa, Cosa::Mate(_))))).filter(|i| Some(*i) != mio).collect()
    }
    fn cuenta_puntero(&mut self, ctx: &egui::Context, s: &mut Compartida) {
        let cam = self.cam();
        let r = Rect::from_min_max(cam.de(self.libre.min), cam.de(self.libre.max));
        let antes = s.mio.as_ref().map(|p| p.p).unwrap_or_default();
        let p = ctx.input(|i| i.pointer.latest_pos()).filter(|q| self.vista.contains(*q)).map_or(antes, |q| {
            let m = cam.de(q);
            [m.x, m.y]
        });
        let red = |x: f32| (x * 10.0).round() / 10.0;
        let laser = self.modo == crate::pizarra::Modo::Laser && ctx.input(|i| i.pointer.primary_down());
        let yo = Puntero { quien: s.yo, capa: self.capa().id, p: p.map(red), vista: [r.min.x, r.min.y, r.width(), r.height()].map(red), laser };
        let ahora = ctx.input(|i| i.time);
        // De vez en cuando se repite: estos mensajes pueden perderse.
        let movido = s.mio.as_ref() != Some(&yo) || ahora - s.dicho > 1.5;
        if movido {
            s.dicho = ahora;
        }
        s.mio = Some(yo.clone());
        if s.yo != 0 {
            if movido {
                s.ligero(&Msg::Punteros(vec![yo]));
            }
            return;
        }
        // Quien comparte junta los de todos: así cada uno recibe un mensaje y no uno por persona.
        let mut v: Vec<Puntero> = s.punteros.values().filter(|p| p.2 > s.ultimo - 0.12).map(|p| p.0.clone()).collect();
        if movido {
            v.push(yo);
        }
        for v in v.chunks(6) {
            s.ligero(&Msg::Punteros(v.to_vec()));
        }
    }
    /// Lleva la vista a donde mira la persona a la que se sigue.
    fn sigue_a(&mut self, s: &mut Compartida) {
        if !s.gente.iter().any(|p| p.id == s.yo) {
            return;
        }
        let Some(p) = s.sigue.and_then(|q| s.punteros.get(&q)).map(|p| p.0.clone()) else { return };
        if self.capa().id != p.capa
            && let Some(k) = self.capas.iter().position(|c| c.id == p.capa)
        {
            self.cambia_capa(k);
        }
        let v = Rect::from_min_size(pos2(p.vista[0], p.vista[1]), vec2(p.vista[2], p.vista[3]));
        if v.width() < 1.0 || v.height() < 1.0 {
            return;
        }
        let (libre, min) = (self.libre, self.vista.min);
        let c = self.capa_mut();
        c.zoom = (libre.width() / v.width()).min(libre.height() / v.height()).clamp(0.04, 16.0);
        c.origen = v.center().to_vec2() - (libre.center() - min) / c.zoom;
        if std::mem::take(&mut s.primera) && !self.solo_mira_en(s) {
            s.sigue = None;
        }
    }
    /// Devuelve la pizarra a como la ha dejado quien comparte. Nadie que sólo mire puede cambiarla.
    pub fn sin_cambios(&mut self) {
        let Some(s) = &self.sesion else { return };
        if cambios(&s.sombra, &self.nombre, &self.capas, &self.fuentes).is_empty() {
            return;
        }
        let vistas: HashMap<u64, (f32, Vec2)> = self.capas.iter().map(|c| (c.id, (c.zoom, c.origen))).collect();
        let mia = self.capa().id;
        (self.nombre, self.capas, self.fuentes) = (s.sombra.nombre.clone(), s.sombra.capas.clone(), s.sombra.fuentes.clone());
        for c in &mut self.capas {
            if let Some(v) = vistas.get(&c.id) {
                (c.zoom, c.origen) = *v;
            }
        }
        self.activa = self.capas.iter().position(|c| c.id == mia).unwrap_or(0);
        self.edicion = None;
        self.dibujos.clear();
    }
    // ------------------------------------------------------------ lo que se ve
    /// Punteros y trazos de los demás, encima de la pizarra.
    pub fn pinta_gente(&self, p: &egui::Painter, t: &Tokens) {
        let Some(s) = &self.sesion else { return };
        let (cam, capa) = (self.cam(), self.capa().id);
        let base = self.fondo(t.lienzo);
        for x in s.trazos.values().flatten().filter(|x| x.capa == capa) {
            let n = (x.visto as usize).min(x.pts.len());
            let mut v = x.pts[..n].to_vec();
            // La punta avanza también entre un punto y el siguiente.
            if let (Some(a), Some(b)) = (v.last().copied(), x.pts.get(n)) {
                v.push(a + (*b - a) * x.visto.fract());
            }
            Self::pinta_trazo(p, &cam, &v, (x.tinta, x.color, x.grosor), base);
        }
        for h in s.hacen.values().filter(|h| h.capa == capa) {
            if let Some(quien) = s.gente.iter().find(|g| g.id == h.quien) {
                self.pinta_hace(p, &cam, h, &quien.nombre, base, t);
            }
        }
        for (k, v) in &s.rastros {
            if s.punteros.get(k).is_none_or(|x| x.0.capa != capa) {
                continue;
            }
            for w in v.windows(2).filter(|w| w[1].1 - w[0].1 < 0.2) {
                let f = (1.0 - (p.ctx().input(|i| i.time) - w[1].1) as f32 / RASTRO as f32).clamp(0.0, 1.0);
                p.line_segment([cam.a(w[0].0), cam.a(w[1].0)], Stroke::new(5.0 * f, tono(*k).gamma_multiply(f)));
            }
        }
        for (k, (x, q, _)) in &s.punteros {
            let Some(quien) = s.gente.iter().find(|g| g.id == *k) else { continue };
            if x.capa != capa {
                continue;
            }
            let (c, o) = (tono(*k), cam.a(*q));
            if !self.vista.contains(o) {
                continue;
            }
            if x.laser {
                p.circle_filled(o, 11.0, c.gamma_multiply(0.25));
                p.circle_filled(o, 5.0, c);
            } else {
                let f = [vec2(0.0, 0.0), vec2(0.0, 17.0), vec2(4.6, 12.8), vec2(12.0, 12.0)].map(|d| o + d);
                p.add(egui::Shape::convex_polygon(vec![f[0], f[1], f[2]], c, Stroke::NONE));
                p.add(egui::Shape::convex_polygon(vec![f[0], f[2], f[3]], c, Stroke::NONE));
                p.add(egui::Shape::closed_line(f.to_vec(), Stroke::new(1.2, t.menu)));
            }
            let g = p.layout_no_wrap(quien.nombre.chars().take(24).collect(), theme::medium(11.5), Color32::WHITE);
            let r = Rect::from_min_size(o + vec2(11.0, 15.0), g.size() + vec2(12.0, 5.0));
            p.rect_filled(r, 5.0, c);
            p.galley(r.min + vec2(6.0, 2.5), g, Color32::WHITE);
        }
    }
    fn pinta_hace(&self, p: &egui::Painter, cam: &crate::lienzo::Cam, h: &Hace, nombre: &str, fondo: Color32, t: &Tokens) {
        let c = tono(h.quien);
        let raya = Stroke::new(1.6, c);
        let de = |r: &[f32; 4]| cam.r(Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3])));
        let rotulo = |r: Rect| {
            let g = p.layout_no_wrap(nombre.chars().take(24).collect(), theme::medium(10.5), Color32::WHITE);
            let q = Rect::from_min_size(r.left_top() - vec2(0.8, g.size().y + 5.0), g.size() + vec2(10.0, 4.0));
            p.rect_filled(q, 3.0, c);
            p.galley(q.min + vec2(5.0, 2.0), g, Color32::WHITE);
        };
        let suyos: Vec<Rect> = self.items().iter().filter(|i| h.sel.contains(&i.id)).map(|i| cam.r(self.marco(i)).expand(4.0)).collect();
        for r in &suyos {
            p.rect_stroke(*r, 3.0, raya, egui::StrokeKind::Middle);
        }
        if let Some(r) = suyos.iter().copied().reduce(Rect::union) {
            if suyos.len() > 1 {
                p.rect_stroke(r.expand(4.0), 3.0, Stroke::new(1.0, c.gamma_multiply(0.7)), egui::StrokeKind::Middle);
            }
            rotulo(if suyos.len() > 1 { r.expand(4.0) } else { r });
        }
        match &h.que {
            Que::Nada => {}
            Que::Area { r, forma: Some(f) } => crate::iconos::forma(p, *f, de(r), None, raya),
            Que::Area { r, forma: None } => {
                p.rect(de(r), 2.0, c.gamma_multiply(0.1), raya, egui::StrokeKind::Middle);
            }
            Que::Linea(v) => {
                p.add(egui::Shape::line(v.iter().map(|q| cam.a(pos2(q[0], q[1]))).collect(), raya));
            }
            Que::Franjas(v) => v.iter().for_each(|r| {
                p.rect_filled(de(r), 2.5 * cam.zoom, c.gamma_multiply(0.35));
            }),
            Que::Escribe { id, tex } => {
                let Some(i) = self.item(*id) else { return };
                let Cosa::Mate(f) = &i.cosa else { return };
                let z = f.cuerpo * cam.zoom;
                let vacia = tex.trim().is_empty();
                let texto = modelo::sobre(f.color, fondo);
                let b = if vacia { crate::formula::linea(p.ctx(), &format!("\\text{{{}}}", crate::formula::pista()), z * 0.85, texto.gamma_multiply(0.6)) } else { crate::formula::a_medias(p.ctx(), tex, z, texto) };
                let o = cam.a(i.rect().min);
                let r = Rect::from_min_size(o, vec2(b.w.max(z), b.asc + b.desc)).expand(6.0);
                p.rect(r, 3.0, t.menu.gamma_multiply(0.6), raya, egui::StrokeKind::Middle);
                crate::mates::visor::pinta(p, &b, o + vec2(0.0, b.asc), 1.0);
                rotulo(r);
            }
        }
    }
    /// Botón de la barra y su panel.
    pub fn boton_sesion(&mut self, ui: &mut Ui, t: &Tokens) {
        let n = self.sesion.as_ref().filter(|s| s.fase == Fase::Dentro).map(|s| s.gente.len());
        let b = kit::boton(ui, "gente", l("Compartir en vivo", "Share live"), n.is_some(), 28.0);
        if let Some(n) = n.filter(|n| *n > 1) {
            let c = b.rect.right_top() + vec2(-5.0, 7.0);
            ui.painter().circle_filled(c, 7.0, t.text);
            ui.painter().text(c, Align2::CENTER_CENTER, n, theme::semibold(9.5), t.menu);
        }
        if b.clicked() {
            self.ventana_sesion.abierta = !self.ventana_sesion.abierta;
        }
        if self.ventana_sesion.abierta {
            let r = b.rect;
            let area = egui::Area::new(Id::unique("panel sesion")).order(Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(pos2(r.max.x.max(self.vista.min.x + 330.0), r.max.y + 6.0)).constrain_to(self.vista).show(ui.ctx(), |ui| {
                kit::marco(t).inner_margin(14).show(ui, |ui| {
                    ui.set_width(300.0);
                    ui.spacing_mut().item_spacing.y = 7.0;
                    self.panel_sesion(ui, t);
                });
            });
            let fuera = ui.input(|i| i.pointer.primary_pressed().then(|| i.pointer.interact_pos()).flatten()).is_some_and(|q| !area.response.rect.contains(q) && !r.contains(q));
            if (fuera && !egui::Popup::is_any_open(ui.ctx())) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                (self.ventana_sesion.abierta, self.ventana_sesion.invitado) = (false, false);
            }
        }
    }
    fn panel_sesion(&mut self, ui: &mut Ui, t: &Tokens) {
        let ctx = ui.ctx().clone();
        let dim = |ui: &mut Ui, s: &str| {
            ui.label(egui::RichText::new(s).font(theme::regular(12.0)).color(t.text_dim));
        };
        let titulo = |ui: &mut Ui, s: &str| {
            ui.label(egui::RichText::new(s).font(theme::semibold(14.5)).color(t.text));
        };
        let ancho = ui.available_width();
        let Some(mut s) = self.sesion.take() else {
            if self.ventana_sesion.invitado && sesion::es_enlace(&self.ventana_sesion.enlace) {
                titulo(ui, l("Te han invitado a una pizarra", "You're invited to a whiteboard"));
                dim(ui, l("¿Cómo te llamas? Quien la comparte lo verá antes de dejarte entrar.", "What's your name? The host will see it before letting you in."));
                let c = kit::campo(ui, "persona", &mut self.ajustes.persona, l("Tu nombre", "Your name"), false, 0.0);
                let intro = c.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let hay = !self.ajustes.persona.trim().is_empty();
                if (ui.add_enabled_ui(hay, |ui| kit::texto(ui, l("Entrar en la pizarra", "Join the whiteboard"), true, ancho)).inner.clicked() || intro) && hay {
                    self.ventana_sesion.invitado = false;
                    let e = std::mem::take(&mut self.ventana_sesion.enlace);
                    self.entra(&ctx, &e);
                }
                return;
            }
            titulo(ui, l("Compartir en vivo", "Share live"));
            if let Some(m) = self.ventana_sesion.fin {
                ui.label(egui::RichText::new(porque(m)).font(theme::medium(12.5)).color(t.text));
            }
            dim(ui, l("Tu nombre", "Your name"));
            kit::campo(ui, "persona", &mut self.ajustes.persona, l("Cómo te verán los demás", "How others will see you"), false, 0.0);
            let pega = &mut self.ventana_sesion.enlace;
            ui.add_space(2.0);
            if kit::texto(ui, l("Compartir esta pizarra", "Share this whiteboard"), true, ancho).clicked() {
                self.ventana_sesion.fin = None;
                self.comparte(&ctx);
                return;
            }
            dim(ui, l("O entra en la de otra persona con su enlace", "Or join someone else's with their link"));
            kit::campo(ui, "enlace", pega, l("Pega aquí el enlace", "Paste the link here"), false, 0.0);
            let bueno = sesion::es_enlace(pega);
            if ui.add_enabled_ui(bueno, |ui| kit::texto(ui, l("Entrar", "Join"), false, ancho)).inner.clicked() {
                let e = std::mem::take(pega);
                self.ventana_sesion.fin = None;
                self.entra(&ctx, &e);
                return;
            }
            dim(ui, l("Va cifrado de extremo a extremo y no abre ningún puerto en tu equipo. Sólo entra quien tenga el enlace y tú aceptes.", "It is end-to-end encrypted and opens no port on your computer. Only people with the link whom you accept get in."));
            return;
        };
        let sale;
        match s.fase {
            Fase::Conecta | Fase::Llama => {
                titulo(ui, if s.fase == Fase::Llama { l("Esperando a que te abran…", "Waiting to be let in…") } else { l("Conectando…", "Connecting…") });
                sale = kit::texto(ui, l("Cancelar", "Cancel"), false, ancho).clicked();
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
            Fase::Dentro => {
                let anfitrion = s.yo == 0;
                titulo(ui, if anfitrion { l("Estás compartiendo", "You are sharing") } else { l("Pizarra compartida", "Shared whiteboard") });
                if anfitrion {
                    for (s2, tip, e) in [(l("Copiar enlace para editar", "Copy link to edit"), l("Quien entre podrá cambiar la pizarra", "People who join can change the whiteboard"), &s.editar), (l("Copiar enlace para ver", "Copy link to view"), l("Quien entre sólo podrá mirar", "People who join can only look"), &s.ver)] {
                        if kit::texto(ui, s2, true, ancho).on_hover_text(tip).clicked() {
                            ctx.copy_text(e.clone());
                            self.ventana_sesion.copiado = ctx.input(|i| i.time);
                        }
                    }
                    let c = ctx.input(|i| i.time) - self.ventana_sesion.copiado;
                    dim(ui, if c < 3.0 && self.ventana_sesion.copiado > 0.0 { l("Copiado. Pásalo sólo a quien quieras que entre.", "Copied. Send it only to the people you want in.") } else { l("Dejan de valer en cuanto termines.", "They stop working as soon as you finish.") });
                    let mut llama = !self.ajustes.sin_llamar;
                    kit::fila(ui, l("Preguntarme antes de dejar entrar", "Ask me before letting people in"), |ui| kit::interruptor(ui, &mut llama, "llama"));
                    self.ajustes.sin_llamar = !llama;
                } else if self.solo_mira_en(&s) {
                    dim(ui, l("Sólo puedes ver", "You can only view"));
                }
                kit::rotulo(ui, l("Quién está", "Who is here"));
                let mut cambia = None;
                egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                    for p in &s.gente {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 26.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 5.0, tono(p.id));
                            let yo = p.id == s.yo;
                            let nombre = if yo { format!("{} ({})", p.nombre, l("tú", "you")) } else if p.id == 0 { format!("{} · {}", p.nombre, l("comparte", "host")) } else { p.nombre.clone() };
                            let libre = ui.available_width() - if anfitrion && !yo { 146.0 } else if yo { 0.0 } else { 66.0 };
                            ui.allocate_ui_with_layout(vec2(libre, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(libre);
                                ui.add(egui::Label::new(egui::RichText::new(nombre).font(theme::regular(12.5)).color(t.text)).truncate());
                            });
                            if yo {
                                return;
                            }
                            if kit::boton(ui, "ojo", l("Ver lo mismo que esta persona", "Look at what this person sees"), s.sigue == Some(p.id), 26.0).clicked() {
                                cambia = Some((p.id, 0));
                            }
                            if anfitrion {
                                if let Some(k) = kit::lista(ui, if p.edita { l("Edita", "Edits") } else { l("Mira", "Views") }, 78.0, &[l("Edita", "Edits"), l("Mira", "Views")]) {
                                    cambia = Some((p.id, 1 + k as u8));
                                }
                                if kit::boton(ui, "cerrar", l("Echar", "Remove"), false, 26.0).clicked() {
                                    cambia = Some((p.id, 3));
                                }
                            }
                        });
                    }
                });
                match cambia {
                    Some((q, 0)) => s.sigue = if s.sigue == Some(q) { None } else { Some(q) },
                    Some((q, 3)) => s.s.admite(q, false),
                    Some((q, k)) => {
                        s.s.edita(q, k == 1);
                        s.gente.iter_mut().filter(|p| p.id == q).for_each(|p| p.edita = k == 1);
                        s.olvida(q);
                        s.di_gente();
                        if k != 1 {
                            self.repite(&s, q);
                        }
                    }
                    None => {}
                }
                sale = kit::texto(ui, if anfitrion { l("Dejar de compartir", "Stop sharing") } else { l("Salir", "Leave") }, false, ancho).clicked();
            }
        }
        self.sesion = Some(s);
        if sale {
            self.sal(Motivo::Cerrada);
        }
    }
    /// Quien llama a la puerta, y lo que se pregunta al acabar. Se ve estés donde estés.
    pub fn avisos_sesion(&mut self, ctx: &egui::Context, t: &Tokens) {
        #[cfg(target_arch = "wasm32")]
        if let Some(e) = crate::sistema::enlace() {
            if self.sesion.is_none() && sesion::es_enlace(&e) && !self.ajustes.persona.trim().is_empty() {
                // Ya se sabe quién es: directo a la pizarra.
                self.ventana_sesion.abierta = true;
                self.entra(ctx, &e);
            } else {
                self.ventana_sesion.invita(e);
            }
        }
        if let Some(mut s) = self.sesion.take() {
            let mut r = None;
            if let Some(p) = s.llaman.first() {
                egui::Area::new(Id::unique("llaman")).order(Order::Foreground).pivot(Align2::CENTER_TOP).fixed_pos(self.vista.center_top() + vec2(0.0, 12.0)).show(ctx, |ui| {
                    kit::marco(t).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let q = if p.edita { l("quiere entrar para editar", "wants to join and edit") } else { l("quiere entrar a mirar", "wants to join and watch") };
                            ui.label(egui::RichText::new(format!("{} {q}", p.nombre)).font(theme::medium(13.0)).color(t.text));
                            ui.add_space(8.0);
                            if kit::texto(ui, l("Dejar entrar", "Let in"), true, 0.0).clicked() {
                                r = Some(true);
                            }
                            if kit::texto(ui, l("No", "No"), false, 0.0).clicked() {
                                r = Some(false);
                            }
                        });
                    });
                });
            }
            if let Some(si) = r {
                let p = s.llaman.remove(0);
                if si { self.abre_a(&mut s, p) } else { s.s.admite(p.id, false) }
            }
            self.sesion = Some(s);
        }
        if self.ventana_sesion.previa.is_none() {
            return;
        }
        let m = self.ventana_sesion.fin.unwrap_or(Motivo::Cerrada);
        let mut r = None;
        egui::Modal::new(Id::unique("fin de sesion")).frame(kit::marco(t).inner_margin(18)).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(egui::RichText::new(porque(m)).font(theme::semibold(15.0)).color(t.text));
            ui.label(egui::RichText::new(l("Puedes guardar una copia de la pizarra compartida antes de volver a la tuya, que está como la dejaste.", "You can save a copy of the shared whiteboard before going back to yours, which is just as you left it.")).font(theme::regular(12.5)).color(t.text_dim));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (k, s) in [(false, l("Guardar una copia…", "Save a copy…")), (true, l("Volver a mi pizarra", "Back to my whiteboard"))] {
                    if kit::texto(ui, s, k, 177.0).clicked() {
                        r = Some(k);
                    }
                }
            });
        });
        match r {
            Some(false) => {
                self.guarda(ctx, true);
            }
            Some(true) => {
                if let Some(p) = self.ventana_sesion.previa.take()
                    && let Some(a) = modelo::lee(&p.bytes)
                {
                    self.pon_archivo(a);
                    (self.ruta, self.sucio) = (p.ruta, p.sucio);
                }
                self.ventana_sesion.fin = None;
                self.modo = crate::pizarra::Modo::Elige;
            }
            None => {}
        }
    }
    /// La pizarra a la vista es de otro: no se guarda encima de la propia.
    pub fn ajena(&self) -> bool {
        self.ventana_sesion.previa.is_some() || self.sesion.as_ref().is_some_and(|s| s.previa.is_some())
    }
    /// Con la vista en la mano se deja de seguir a nadie.
    pub fn suelta_vista(&mut self) {
        if let Some(s) = &mut self.sesion {
            s.sigue = None;
        }
    }
    /// Menú de quien sólo mira.
    pub fn menu_mira(&mut self, ui: &mut Ui) {
        if kit::texto(ui, l("Ver todo", "Fit everything"), false, 180.0).clicked() {
            self.suelta_vista();
            self.encuadra();
        }
    }
}
fn recorta(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(80).collect()
}
/// Desde dónde se numeran los objetos nuevos: cada participante en una zona distinta.
fn nuevo_origen() -> u64 {
    (sesion::azar() >> 6 | 1 << 45) & ((1 << 58) - 1)
}
fn porque(m: Motivo) -> &'static str {
    match m {
        Motivo::Enlace => l("El enlace no vale o ya no hay nadie compartiendo.", "The link isn't valid or nobody is sharing any more."),
        Motivo::Red => l("No hay conexión, o la red no deja pasar la sesión.", "There's no connection, or the network blocks the session."),
        Motivo::Echado => l("No te han dejado entrar o te han sacado de la sesión.", "You weren't let in or you were removed from the session."),
        Motivo::Cerrada => l("La sesión ha terminado.", "The session has ended."),
        Motivo::Corte => l("Se ha cortado la conexión. Puedes volver a entrar con el mismo enlace.", "The connection was lost. You can join again with the same link."),
        Motivo::Llena => l("Ya no cabe nadie más en la sesión.", "The session is full."),
    }
}
impl Compartida {
    /// Deja de enseñar lo que alguien tenía entre manos.
    fn olvida(&mut self, q: u32) {
        self.trazos.remove(&q);
        self.hacen.remove(&q);
        self.rastros.remove(&q);
    }
    /// Devuelve lo que ocupa.
    fn manda(&self, a: A, m: &Msg) -> usize {
        serde_json::to_vec(m).map_or(0, |b| {
            self.s.manda(a, &b);
            b.len()
        })
    }
    fn pesa(&self, a: A, m: &Msg) {
        if let Ok(b) = serde_json::to_vec(m) {
            self.s.pesado(a, &b);
        }
    }
    fn ligero(&self, m: &Msg) {
        if let Ok(b) = serde_json::to_vec(m) {
            self.s.ligero(A::Todos, &b);
        }
    }
    fn di_gente(&self) {
        self.manda(A::Todos, &Msg::Gente(self.gente.clone()));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::{Cosa, Formula};
    fn pon(z: &mut Pizarra, s: &str, y: f32) -> u64 {
        z.agrega(Rect::from_min_size(pos2(0.0, y), vec2(10.0, 10.0)), Cosa::Mate(Formula { tex: s.into(), ..Formula::default() }))
    }
    fn igual(a: &Pizarra, b: &Pizarra) -> bool {
        a.nombre == b.nombre && a.capas.len() == b.capas.len() && a.capas.iter().zip(&b.capas).all(|(x, y)| x.id == y.id && x.nombre == y.nombre && x.items == y.items)
    }
    /// Pasa lo que ha cambiado en `a` a `b`, como si viajara.
    fn pasa(a: &Pizarra, sombra: &mut Sombra, b: &mut Pizarra, s: &mut Compartida) {
        let v = cambios(sombra, &a.nombre, &a.capas, &a.fuentes);
        *sombra = a.sombra();
        let v: Vec<Op> = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        v.into_iter().for_each(|o| b.cambia_op(s, o));
    }
    fn suelta(z: &Pizarra, yo: u32) -> Compartida {
        Compartida { yo, sombra: z.sombra(), ..z.compartida(Sesion::entra("no vale", "", || {})) }
    }
    #[test]
    fn los_cambios_llegan_enteros() {
        let (mut a, mut b) = (Pizarra::default(), Pizarra::default());
        let mut s = suelta(&b, 1);
        let mut som = a.sombra();
        let ids: Vec<u64> = (0..4).map(|k| pon(&mut a, &format!("a_{k}=1"), k as f32 * 20.0)).collect();
        pasa(&a, &mut som, &mut b, &mut s);
        assert!(igual(&a, &b));
        a.muta(ids[1]).unwrap().pos = [50.0, 60.0];
        a.borra(&[ids[0]]);
        a.sel = vec![ids[3]];
        a.ordena(false);
        a.nueva_capa();
        pon(&mut a, "z=2", 5.0);
        a.nombre = "Clase".into();
        pasa(&a, &mut som, &mut b, &mut s);
        assert!(igual(&a, &b));
        assert_eq!(b.capas[0].items[0].id, ids[3]);
        assert!(cambios(&s.sombra, &b.nombre, &b.capas, &b.fuentes).is_empty());
        a.borra_capa(0);
        pasa(&a, &mut som, &mut b, &mut s);
        assert!(igual(&a, &b));
    }
    #[test]
    fn el_tamano_de_un_dibujo_viaja() {
        let mut z = Pizarra::default();
        let id = z.nueva_parametrica(crate::parametrica::Viva::de(crate::parametrica::VACIA), None);
        let a = z.item(id).unwrap().clone();
        let mut b = a.clone();
        b.tam[0] += 40.0;
        assert!(!mismo(&a, &b));
        // Y el objeto entero vuelve igual después de pasar por la red.
        assert!(mismo(&a, &crate::modelo::item_de(valor(&a).unwrap()).unwrap()));
        let c = Item { cosa: Cosa::Nodo(crate::nodos::Nodo::default()), ..a };
        assert!(mismo(&c, &Item { tam: [1.0, 1.0], ..c.clone() }));
    }
    #[test]
    fn deshacer_solo_quita_lo_propio() {
        let (mut a, mut b) = (Pizarra::default(), Pizarra::default());
        b.sig = 1 << 50;
        let mut s = suelta(&b, 1);
        let mut som = a.sombra();
        let mio = pon(&mut b, "b=1", 0.0);
        let suyo = pon(&mut a, "a=1", 40.0);
        pasa(&a, &mut som, &mut b, &mut s);
        b.recuerda();
        b.muta(mio).unwrap().pos = [9.0, 9.0];
        a.muta(suyo).unwrap().pos = [70.0, 70.0];
        pasa(&a, &mut som, &mut b, &mut s);
        b.deshace(false);
        assert_eq!((b.item(mio).unwrap().pos, b.item(suyo).unwrap().pos), ([0.0, 0.0], [70.0, 70.0]));
        b.deshace(false);
        assert!(b.item(mio).is_none() && b.item(suyo).is_some());
    }
    #[test]
    fn lo_propio_sin_confirmar_no_se_pisa() {
        let mut b = Pizarra::default();
        let k = pon(&mut b, "x=1", 0.0);
        let mut s = suelta(&b, 1);
        s.pendientes.insert(Toca::Item(k), 3);
        let otro = Item { pos: [5.0, 5.0], ..b.item(k).unwrap().clone() };
        let op = Op::Pon { capa: 1, items: vec![valor(&otro).unwrap()] };
        b.cambia_op(&mut s, op.clone());
        assert_eq!(b.item(k).unwrap().pos, [0.0, 0.0]);
        s.pendientes.clear();
        b.cambia_op(&mut s, op);
        assert_eq!(b.item(k).unwrap().pos, [5.0, 5.0]);
    }
    #[test]
    fn quien_solo_mira_no_cambia_nada() {
        let ctx = egui::Context::default();
        let mut a = Pizarra::default();
        pon(&mut a, "x=1", 0.0);
        let mut s = suelta(&a, 0);
        s.gente.push(Persona { id: 5, nombre: "Ana".into(), edita: false });
        let m = || Msg::Cambios { n: 1, v: vec![Op::Nombre("Otra".into()), Op::Capas(vec![])] };
        a.escucha(&ctx, &mut s, 5, m(), 0.0);
        assert_ne!(a.nombre, "Otra");
        a.escucha(&ctx, &mut s, 9, m(), 0.0);
        assert_ne!(a.nombre, "Otra");
        s.gente[1].edita = true;
        a.escucha(&ctx, &mut s, 5, m(), 0.0);
        assert_eq!((a.nombre.as_str(), a.capas.len()), ("Otra", 1));
        // Un objeto imposible se deja fuera.
        let malo = serde_json::json!({"id": 7, "pos": [1e30, 0], "tam": [1, 1], "cosa": {"Mate": {"tex": "x"}}});
        a.escucha(&ctx, &mut s, 5, Msg::Cambios { n: 2, v: vec![Op::Pon { capa: 1, items: vec![malo] }] }, 0.0);
        assert_eq!(a.items().len(), 1);
        // Y lo que él haga en su copia se deshace.
        let mut b = Pizarra::default();
        b.sesion = Some(suelta(&b, 3));
        pon(&mut b, "y=1", 0.0);
        b.sin_cambios();
        assert!(b.items().is_empty());
    }
}
