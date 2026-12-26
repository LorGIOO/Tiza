//! Estado de la pizarra: capas, deshacer, cálculo y órdenes.
use crate::formula::{self, Escribe};
use crate::hoja::{self, Libro};
use crate::instrumentos::{Compas, Regla};
use crate::lienzo::{Cam, Gesto, lados};
use crate::mates::l;
use crate::mates::compone::Composicion;
use crate::modelo::{AUTO, CUERPO, Capa, Cosa, Extremo, Forma, Formula, Item, Letra, NOTAS, Rgb3, Rico, Tinta, a2, v};
use crate::nodos::{self, Nodo};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use nucleo::{Hoja, Pide, Salida};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use strix_plot::{PlotRendered, fig::Fig};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Modo {
    #[default]
    Elige,
    Mano,
    Lapiz(usize),
    Laser,
    Goma,
    Lazo,
    Nota,
    Texto,
    Mate,
    Forma(u8),
    Conecta,
    Nodo(nodos::Clase),
    Marco,
}
/// Qué se está escribiendo.
pub(crate) enum Edicion {
    /// Una fórmula suelta o la de una caja de cálculo.
    Mate { id: u64, ed: Escribe },
    Texto {
        id: u64,
        foco: bool,
        /// Letras seleccionadas.
        rango: (usize, usize),
        /// Formato elegido para lo próximo que se escriba.
        proxima: Option<Letra>,
    },
}
/// Fórmula ya compuesta, lista para pintar.
pub(crate) struct Calculada {
    pub clave: String,
    pub b: Composicion,
    pub error: Option<String>,
}
/// Ajustes que la app recuerda.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Ajustes {
    pub oscuro: bool,
    pub ingles: bool,
    pub forma: Forma,
    pub panel: bool,
    /// Escribir las fórmulas ya montadas en vez de en LaTeX.
    pub visual: bool,
    pub previa: bool,
    pub encaja: bool,
    pub goma_entera: bool,
    pub goma: f32,
    pub lapices: Vec<(Tinta, Rgb3, f32)>,
    pub letra: Letra,
    pub recientes: Vec<PathBuf>,
    /// Decimales: 0 como el idioma, 1 con coma, 2 con punto.
    pub coma: u8,
    /// El marcador: 0 sigue el texto, 1 en línea recta, 2 a mano alzada.
    pub subraya: u8,
    /// Miles: 0 seguidos, 1 con espacio, 2 con punto, 3 con coma.
    pub miles: u8,
    /// Teclas cambiadas por el usuario, por acción.
    pub atajos: BTreeMap<String, String>,
    pub tumbado: bool,
    pub reparto: crate::importa::Reparto,
    /// Cómo le ven los demás en una pizarra compartida.
    pub persona: String,
    /// Quien tenga el enlace entra sin preguntar.
    pub sin_llamar: bool,
    /// Se ha usado un lápiz de pantalla: desde entonces el dedo sólo mueve la vista, salvo que se pida.
    pub con_lapiz: bool,
    pub dedo: bool,
}
impl Ajustes {
    /// Aplica el idioma y los separadores a toda la app.
    pub fn idioma(&self) {
        crate::i18n::pon(self.ingles, self.coma, self.miles);
    }
}
impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            oscuro: true,
            ingles: false,
            forma: Forma::default(),
            panel: true,
            visual: false,
            previa: true,
            encaja: true,
            goma_entera: false,
            goma: 12.0,
            lapices: vec![(Tinta::Pluma, AUTO, 2.4), (Tinta::Pluma, [201, 74, 61], 2.4), (Tinta::Tiza, [242, 236, 220], 9.0), (Tinta::Marcador, [255, 212, 72], 16.0), (Tinta::Flecha, AUTO, 2.4)],
            letra: Letra::default(),
            recientes: vec![],
            coma: 0,
            miles: 0,
            subraya: 0,
            atajos: BTreeMap::new(),
            tumbado: false,
            reparto: Default::default(),
            persona: String::new(),
            sin_llamar: false,
            con_lapiz: false,
            dedo: false,
        }
    }
}
#[derive(Clone)]
struct Estado {
    capas: Vec<Capa>,
    activa: usize,
}
impl Estado {
    /// Mismo contenido; dónde se mira no cuenta.
    fn igual(&self, capas: &[Capa]) -> bool {
        self.capas.len() == capas.len()
            && self.capas.iter().zip(capas).all(|(a, b)| {
                a.id == b.id && a.nombre == b.nombre && a.fondo == b.fondo && a.items.len() == b.items.len() && a.items.iter().zip(&b.items).all(|(x, y)| Arc::ptr_eq(x, y) || x == y)
            })
    }
}
#[derive(Default)]
pub(crate) struct Calculo {
    clave: String,
    pub ambito: Hoja,
    pub salidas: HashMap<u64, Salida>,
    pub nodos: HashMap<u64, nodos::Res>,
    pub celdas: HashMap<u64, BTreeMap<String, String>>,
    pub version: u64,
}
pub(crate) struct Pizarra {
    pub capas: Vec<Capa>,
    pub activa: usize,
    pub docs: BTreeMap<String, Arc<str>>,
    pub paginas: crate::pdf::Paginas,
    pub sig: u64,
    pub sesion: Option<crate::compartida::Compartida>,
    pub panel_estrecho: bool,
    /// Alto de la pizarra en el fotograma anterior: mengua al salir el teclado del móvil.
    pub alto_antes: f32,
    pub ventana_sesion: crate::compartida::Ventana,
    /// Lo que ocupa en pantalla el campo de fórmula o de texto abierto.
    pub campo: Option<egui::Rect>,
    /// Dónde se ha pulsado para entrar a escribir, en pantalla: ahí va el cursor.
    pub apunta: Option<Pos2>,
    /// Lo pulsado ya era lo único elegido.
    pub repetido: bool,
    /// Trazos terminados que los demás aún no han visto enteros, y el objeto en que han quedado.
    pub acabados: Vec<(Vec<Pos2>, Option<u64>)>,
    pub nombre: String,
    pub ruta: Option<PathBuf>,
    pub sucio: bool,
    atras: Vec<Estado>,
    delante: Vec<Estado>,
    pub modo: Modo,
    pub vista: Rect,
    /// Parte de la pizarra que no tapa ninguna barra.
    pub libre: Rect,
    pub sel: Vec<u64>,
    pub gesto: Gesto,
    pub inicio: Pos2,
    pub ultimo: Pos2,
    pub movido: bool,
    pub base: Vec<Item>,
    pub guias: Vec<[Pos2; 2]>,
    pub edicion: Option<Edicion>,
    /// Fórmula que se ha terminado o desplegado: si crece, aparta lo que tenga debajo.
    pub empuja: Option<u64>,
    /// Punto donde se empezará a escribir.
    pub cruz: Option<Pos2>,
    /// Fórmula recién terminada: la escritura sigue debajo de ella.
    pub baja_cruz: Option<u64>,
    pub regla: Option<Regla>,
    pub compas: Option<Compas>,
    pub laser: Vec<(Pos2, f64)>,
    pub tipo_conector: u8,
    pub color_nota: Rgb3,
    pub grupo: usize,
    pub calc: Calculo,
    pub grabados: HashMap<u64, (String, Arc<PlotRendered>)>,
    pub dibujos: HashMap<u64, Calculada>,
    pub cajas: HashMap<u64, nodos::Dibujo>,
    pub citas: crate::fichas::Citas,
    pub texturas: HashMap<u64, egui::TextureHandle>,
    /// Imágenes paramétricas compuestas, y las muestras de su menú.
    pub cuadros: HashMap<u64, crate::taller::Visto>,
    pub muestras: HashMap<(usize, bool), (f32, egui::TextureHandle)>,
    pub taller: Option<crate::taller::Taller>,
    /// Ventana para sacar el código de una imagen, y quien lo lee.
    pub foto: Option<crate::foto::Foto>,
    pub lector: crate::foto::Servicio,
    pub encargos: u64,
    /// Casilla que ya ha dejado su paso atrás.
    pub tocado: Option<egui::Id>,
    pub ajustes: Ajustes,
    pub carpeta: Option<PathBuf>,
    pub hoja: Option<(u64, hoja::Vista)>,
    pub panel: crate::grafica::Panel,
    /// Gráfico abierto en grande.
    pub estudio: Option<crate::estudio::Estudio>,
    /// Archivos de datos conectados: nombre con el que se citan y archivo guardado en `docs`.
    pub fuentes: BTreeMap<String, String>,
    pub tablas: crate::fuentes::Tablas,
    pub unidades: crate::unidades::Ventana,
    pub ayuda: bool,
    pub renombra: Option<(usize, String, bool)>,
    pub aviso: Option<(String, f64)>,
    guardado_en: f64,
    pub copiado: Vec<Item>,
    /// Acción a la que se le están cambiando las teclas.
    pub atajo_nuevo: Option<&'static str>,
    pub foco_nombre: bool,
    pub movidos: Vec<(u64, Vec2)>,
    /// Archivos elegidos que aún no se han tratado.
    pub cola: crate::sistema::Cola,
    /// PDF a la espera de que se diga cómo colocarlo.
    pub pdf_nuevo: Option<crate::importa::PdfNuevo>,
    /// Lo que se hará en cuanto se decida qué pasa con la pizarra sin guardar.
    pub pregunta: Option<crate::importa::Luego>,
}
impl Default for Pizarra {
    fn default() -> Self {
        let hueco = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
        Pizarra {
            capas: vec![Capa::nueva(1, l("Capa 1", "Layer 1").into())],
            activa: 0,
            docs: BTreeMap::new(),
            paginas: crate::pdf::Paginas::default(),
            sig: 1,
            nombre: l("Pizarra", "Whiteboard").into(),
            ruta: None,
            sucio: false,
            atras: vec![],
            delante: vec![],
            modo: Modo::Elige,
            vista: hueco,
            libre: hueco,
            sel: vec![],
            gesto: Gesto::Nada,
            inicio: Pos2::ZERO,
            ultimo: Pos2::ZERO,
            movido: false,
            base: vec![],
            guias: vec![],
            edicion: None,
            empuja: None,
            cruz: None,
            baja_cruz: None,
            regla: None,
            compas: None,
            laser: vec![],
            tipo_conector: 1,
            color_nota: NOTAS[0],
            grupo: usize::MAX,
            calc: Calculo::default(),
            grabados: HashMap::new(),
            dibujos: HashMap::new(),
            cajas: HashMap::new(),
            citas: crate::fichas::Citas::default(),
            texturas: HashMap::new(),
            cuadros: HashMap::new(),
            muestras: HashMap::new(),
            taller: None,
            foto: None,
            lector: Default::default(),
            encargos: 0,
            tocado: None,
            ajustes: Ajustes::default(),
            carpeta: None,
            hoja: None,
            panel: crate::grafica::Panel::default(),
            estudio: None,
            sesion: None,
            ventana_sesion: Default::default(),
            campo: None,
            apunta: None,
            repetido: false,
            acabados: vec![],
            panel_estrecho: false,
            alto_antes: 0.0,
            fuentes: BTreeMap::new(),
            tablas: Default::default(),
            unidades: crate::unidades::Ventana::default(),
            ayuda: false,
            renombra: None,
            aviso: None,
            guardado_en: 0.0,
            copiado: vec![],
            atajo_nuevo: None,
            foco_nombre: false,
            movidos: vec![],
            cola: Default::default(),
            pdf_nuevo: None,
            pregunta: None,
        }
    }
}

impl Pizarra {
    /// Pizarra que recuerda sus ajustes y el trabajo sin guardar en `carpeta`.
    pub fn nueva(carpeta: Option<PathBuf>) -> Pizarra {
        let mut z = Pizarra::default();
        if let Some(c) = &carpeta {
            if let Some(a) = crate::sistema::recordado(Some(c), "config.json").and_then(|b| serde_json::from_slice::<Ajustes>(&b).ok()) {
                z.ajustes = a;
                if z.ajustes.lapices.is_empty() {
                    z.ajustes.lapices = Ajustes::default().lapices;
                }
            }
            z.ajustes.idioma();
            z.capas = vec![Capa::nueva(1, l("Capa 1", "Layer 1").into())];
            z.nombre = l("Pizarra", "Whiteboard").into();
            if let Some(a) = crate::sistema::recordado(Some(c), "pizarra.tiza").and_then(|b| crate::modelo::lee(&b)) {
                z.pon_archivo(a);
            }
        }
        z.carpeta = carpeta;
        z
    }
    pub fn capa(&self) -> &Capa {
        &self.capas[self.activa]
    }
    pub fn capa_mut(&mut self) -> &mut Capa {
        &mut self.capas[self.activa]
    }
    pub fn items(&self) -> &[Arc<Item>] {
        &self.capa().items
    }
    pub fn cam(&self) -> Cam {
        let c = self.capa();
        Cam { zoom: c.zoom, origen: c.origen, vista: self.vista }
    }
    pub fn fondo(&self, tema: egui::Color32) -> egui::Color32 {
        self.capa().fondo.base(tema)
    }
    pub fn acerca(&mut self, f: f32, centro: Pos2) {
        let m = self.cam().de(centro);
        let min = self.vista.min;
        let c = self.capa_mut();
        c.zoom = (c.zoom * f).clamp(0.04, 16.0);
        c.origen = m.to_vec2() - (centro - min) / c.zoom;
    }
    pub fn encuadra(&mut self) {
        let r = self.items().iter().map(|i| self.marco(i)).reduce(Rect::union);
        self.encuadra_en(r, 1.6);
    }
    pub fn encuadra_en(&mut self, r: Option<Rect>, tope: f32) {
        let (vista, libre) = (self.vista, self.libre.shrink(24.0));
        let c = self.capa_mut();
        let Some(r) = r else {
            c.zoom = 1.0;
            c.origen = vec2(-80.0, -80.0);
            return;
        };
        c.zoom = (libre.width().max(80.0) / r.width().max(1.0)).min(libre.height().max(80.0) / r.height().max(1.0)).clamp(0.04, tope);
        c.origen = r.center().to_vec2() - (libre.center() - vista.min) / c.zoom;
    }
    pub fn item(&self, id: u64) -> Option<&Item> {
        self.items().iter().find(|i| i.id == id).map(Arc::as_ref)
    }
    /// Acceso para modificar. Quien llama ya ha guardado el estado para deshacer.
    pub fn muta(&mut self, id: u64) -> Option<&mut Item> {
        self.sucio = true;
        self.capa_mut().items.iter_mut().find(|i| i.id == id).map(Arc::make_mut)
    }
    pub fn recuerda(&mut self) {
        if self.atras.last().is_some_and(|u| u.igual(&self.capas)) {
            return;
        }
        self.atras.push(Estado { capas: self.capas.clone(), activa: self.activa });
        if self.atras.len() > 200 {
            self.atras.remove(0);
        }
        self.delante.clear();
        self.sucio = true;
    }
    /// Los pasos guardados, para meter en ellos lo que hacen los demás.
    pub fn pasos(&mut self) -> impl Iterator<Item = &mut Vec<Capa>> {
        self.atras.iter_mut().chain(&mut self.delante).map(|e| &mut e.capas)
    }
    /// Objeto que se está escribiendo.
    pub fn edita_a(&self) -> Option<u64> {
        match &self.edicion {
            Some(Edicion::Mate { id, .. } | Edicion::Texto { id, .. }) => Some(*id),
            None => None,
        }
    }
    /// Número de una capa nueva. En compañía, uno que no pueda coger otro a la vez.
    fn id_capa(&mut self) -> u64 {
        if self.sesion.is_some() { self.nuevo_id() } else { self.capas.iter().map(|c| c.id).max().unwrap_or(0) + 1 }
    }
    pub fn puede(&self, rehace: bool) -> bool {
        if rehace { !self.delante.is_empty() } else { !self.atras.is_empty() }
    }
    pub fn deshace(&mut self, rehace: bool) {
        self.cierra_edicion();
        let (de, a) = if rehace { (&mut self.delante, &mut self.atras) } else { (&mut self.atras, &mut self.delante) };
        // Un estado guardado antes de un gesto que al final no cambió nada no cuenta.
        while let Some(mut x) = de.pop() {
            if x.igual(&self.capas) {
                continue;
            }
            // Se conserva desde dónde se está mirando cada capa.
            for c in &mut x.capas {
                if let Some(m) = self.capas.iter().find(|m| m.id == c.id) {
                    (c.zoom, c.origen) = (m.zoom, m.origen);
                }
            }
            let mia = self.capas.get(self.activa).map(|c| c.id);
            let antes = std::mem::replace(&mut self.capas, x.capas);
            a.push(Estado { capas: antes, activa: self.activa });
            self.activa = self.capas.iter().position(|c| Some(c.id) == mia).unwrap_or(x.activa).min(self.capas.len().saturating_sub(1));
            self.sucio = true;
            break;
        }
        let ids: HashSet<u64> = self.items().iter().map(|i| i.id).collect();
        self.sel.retain(|s| ids.contains(s));
        self.texturas.retain(|k, _| ids.contains(k));
        self.cuadros.retain(|k, _| ids.contains(k));
        self.dibujos.clear();
        self.empuja = None;
    }
    pub fn nuevo_id(&mut self) -> u64 {
        self.sig += 1;
        self.sig
    }
    pub fn agrega(&mut self, r: Rect, cosa: Cosa) -> u64 {
        self.recuerda();
        let id = self.nuevo_id();
        self.capa_mut().items.push(Arc::new(Item { id, pos: a2(r.min), tam: [r.width(), r.height()], fijo: false, ficha: None, cosa }));
        id
    }
    pub fn borra(&mut self, ids: &[u64]) {
        let ids: Vec<u64> = ids.iter().copied().filter(|i| self.item(*i).is_some_and(|x| !x.fijo)).collect();
        if ids.is_empty() {
            return;
        }
        self.recuerda();
        // Un conector que pierde su objeto se queda donde estaba; un cable, desaparece.
        let mut sueltos = vec![];
        let mut cables = vec![];
        for i in self.items() {
            match &i.cosa {
                Cosa::Conector { a, b, .. } => {
                    let s = |e: &Extremo| if e.id.is_some_and(|x| ids.contains(&x)) { Extremo { id: None, lado: e.lado, p: a2(self.punto(e)) } } else { e.clone() };
                    let (x, y) = (s(a), s(b));
                    if x != *a || y != *b {
                        sueltos.push((i.id, x, y));
                    }
                }
                Cosa::Nodo(n) if n.entradas.iter().any(|c| ids.contains(&c.de)) => cables.push(i.id),
                _ => {}
            }
        }
        for (id, x, y) in sueltos {
            if let Some(Cosa::Conector { a, b, .. }) = self.muta(id).map(|i| &mut i.cosa) {
                (*a, *b) = (x, y);
            }
        }
        for id in cables {
            if let Some(Cosa::Nodo(n)) = self.muta(id).map(|i| &mut i.cosa) {
                n.entradas.retain(|c| !ids.contains(&c.de));
            }
        }
        self.capa_mut().items.retain(|i| !ids.contains(&i.id));
        self.sel.retain(|s| !ids.contains(s));
    }
    /// Punto del mundo de un extremo de conector.
    pub fn punto(&self, e: &Extremo) -> Pos2 {
        match e.id.and_then(|i| self.item(i)) {
            Some(i) => lados(self.marco(i))[usize::from(e.lado) % 4],
            None => v(e.p).to_pos2(),
        }
    }
    /// Rectángulo que ocupa un objeto.
    pub fn marco(&self, i: &Item) -> Rect {
        match &i.cosa {
            Cosa::Conector { a, b, tipo, pasos, .. } => self.trazado(a, b, *tipo, pasos).into_iter().fold(egui::Rect::NOTHING, |r, q| r.union(Rect::from_min_max(q, q))),
            _ => i.rect(),
        }
    }

    // ------------------------------------------------------------ capas
    pub fn cambia_capa(&mut self, k: usize) {
        if k == self.activa || k >= self.capas.len() {
            return;
        }
        self.cierra_edicion();
        self.activa = k;
        self.sel.clear();
        self.cruz = None;
        self.gesto = Gesto::Nada;
        self.hoja = None;
        self.empuja = None;
        self.dibujos.clear();
        self.cajas.clear();
        self.grabados.clear();
    }
    pub fn nueva_capa(&mut self) {
        self.cierra_edicion();
        self.recuerda();
        let id = self.id_capa();
        let n = (1..).map(|k| format!("{} {k}", l("Capa", "Layer"))).find(|n| self.capas.iter().all(|c| c.nombre != *n)).unwrap_or_default();
        let mut c = Capa::nueva(id, n);
        c.fondo = self.capa().fondo.clone();
        let k = self.activa + 1;
        self.capas.insert(k, c);
        self.cambia_capa(k);
    }
    pub fn duplica_capa(&mut self, k: usize) {
        self.cierra_edicion();
        let Some(mut c) = self.capas.get(k).cloned() else { return };
        self.recuerda();
        c.id = self.id_capa();
        c.nombre += l(" (copia)", " (copy)");
        let v: Vec<Item> = c.items.iter().map(|i| (**i).clone()).collect();
        c.items = self.renumera(v, Vec2::ZERO).into_iter().map(Arc::new).collect();
        self.capas.insert(k + 1, c);
        self.cambia_capa(k + 1);
    }
    pub fn borra_capa(&mut self, k: usize) {
        if self.capas.len() < 2 || k >= self.capas.len() {
            return;
        }
        self.cierra_edicion();
        self.recuerda();
        let queda = if k < self.activa || self.activa + 1 == self.capas.len() { self.activa.saturating_sub(1) } else { self.activa };
        if k == self.activa {
            self.cambia_capa(if k + 1 < self.capas.len() { k + 1 } else { k - 1 });
        }
        self.capas.remove(k);
        self.activa = queda.min(self.capas.len() - 1);
    }
    pub fn mueve_capa(&mut self, k: usize, d: isize) {
        let Some(j) = k.checked_add_signed(d).filter(|j| *j < self.capas.len()) else { return };
        self.recuerda();
        self.capas.swap(k, j);
        self.activa = if self.activa == k { j } else if self.activa == j { k } else { self.activa };
    }

    // ------------------------------------------------------------ cálculo
    /// Orden de lectura: por renglones y de izquierda a derecha.
    pub fn lectura(&self, i: &Item) -> (f32, f32) {
        let base = match &i.cosa {
            Cosa::Mate(f) => self.dibujos.get(&i.id).map_or(f.cuerpo * 0.8, |d| d.b.asc.min(i.tam[1])),
            _ => 0.0,
        };
        (((i.pos[1] + base) / 12.0).round(), i.pos[0])
    }
    /// Vuelve a calcular si ha cambiado algo que influya: fórmulas, celdas, cajas o su orden.
    pub fn calcula(&mut self) {
        self.numera();
        let mut orden: Vec<Arc<Item>> = self.items().iter().filter(|i| matches!(i.cosa, Cosa::Mate(_) | Cosa::Hoja { .. } | Cosa::Nodo(_))).cloned().collect();
        orden.sort_by(|a, b| self.lectura(a).partial_cmp(&self.lectura(b)).unwrap_or(std::cmp::Ordering::Equal));
        let mut clave = format!("{}|{:?}|{}|", self.capa().id, self.ajustes.forma.nucleo(), self.ajustes.ingles);
        for i in &orden {
            use std::fmt::Write as _;
            let _ = match &i.cosa {
                Cosa::Mate(f) => writeln!(clave, "{}:{}|{}|{:?}", i.id, self.citas_puestas(&f.tex, 0), f.unidad, f.forma),
                Cosa::Hoja { libro } => writeln!(clave, "{}:{:?}", i.id, libro.celdas),
                Cosa::Nodo(n) => writeln!(clave, "{}:{n:?}", i.id),
                _ => Ok(()),
            };
        }
        if clave == self.calc.clave {
            return;
        }
        self.calc.clave = clave;
        self.calc.version += 1;
        self.pasada(&orden);
        // Quien use un nombre que se define más abajo se calcula después de su definición; lo
        // demás se queda en su orden de lectura.
        let n = orden.len();
        let mut define: HashMap<String, Vec<usize>> = HashMap::new();
        let vacia = Hoja::new();
        for (k, i) in orden.iter().enumerate() {
            let nombre = match &i.cosa {
                Cosa::Nodo(n) => vacia.nombre(&n.nombre),
                _ => self.calc.salidas.get(&i.id).and_then(|s| s.nombre.clone()),
            };
            for x in nombre.into_iter().chain(self.calc.celdas.get(&i.id).into_iter().flat_map(|c| c.keys().cloned())) {
                define.entry(x).or_default().push(k);
            }
        }
        let sitio: HashMap<u64, usize> = orden.iter().enumerate().map(|(k, i)| (i.id, k)).collect();
        let dep: Vec<Vec<usize>> = orden
            .iter()
            .enumerate()
            .map(|(k, i)| {
                let (nombres, cables) = match &i.cosa {
                    Cosa::Mate(f) => (vacia.libres(&self.citas_puestas(&f.tex, 0)), vec![]),
                    Cosa::Hoja { libro } => (libro.nombres(), vec![]),
                    Cosa::Nodo(n) => {
                        let suelto = n.puertos().into_iter().filter(|p| n.entradas.iter().all(|c| c.puerto != *p)).collect();
                        (suelto, n.entradas.iter().filter_map(|c| sitio.get(&c.de).copied()).collect())
                    }
                    _ => (vec![], vec![]),
                };
                let deben = nombres.iter().filter_map(|x| define.get(x)).filter_map(|d| d.iter().rev().find(|j| **j < k).or_else(|| d.iter().find(|j| **j > k)).copied());
                cables.into_iter().chain(deben).filter(|j| *j != k).collect()
            })
            .collect();
        let mut nuevo: Vec<usize> = Vec::with_capacity(n);
        let mut estado = vec![0u8; n];
        for k in 0..n {
            let mut pila = vec![(k, 0)];
            while let Some((i, j)) = pila.pop() {
                if j == 0 {
                    if estado[i] != 0 {
                        continue;
                    }
                    estado[i] = 1;
                }
                if let Some(d) = dep[i].get(j) {
                    pila.push((i, j + 1));
                    if estado[*d] == 0 {
                        pila.push((*d, 0));
                    }
                } else {
                    nuevo.push(i);
                }
            }
        }
        if nuevo.iter().enumerate().any(|(a, b)| a != *b) {
            let orden: Vec<Arc<Item>> = nuevo.iter().filter_map(|k| orden.get(*k)).cloned().collect();
            self.pasada(&orden);
        }
    }
    fn pasada(&mut self, orden: &[Arc<Item>]) {
        let mut h = Hoja::new();
        h.formato = self.ajustes.forma.nucleo();
        self.calc.salidas.clear();
        self.calc.celdas.clear();
        self.calc.nodos.clear();
        // Las fórmulas seguidas se calculan juntas: comparten una sola pila.
        let mut lote: Vec<(u64, Pide)> = vec![];
        let mut n = 0;
        for i in orden {
            match &i.cosa {
                Cosa::Mate(f) => lote.push((i.id, Pide { tex: formula::pregunta(&self.citas_puestas(&f.tex, 0)).to_string(), unidad: f.unidad.clone(), formato: f.forma.map(Forma::nucleo) })),
                Cosa::Hoja { libro } => {
                    self.lote(&mut h, &mut lote);
                    n += 1;
                    let c = hoja::calcula(&mut h, libro, n);
                    self.calc.celdas.insert(i.id, c);
                }
                Cosa::Nodo(n) => {
                    self.lote(&mut h, &mut lote);
                    let r = nodos::calcula(&mut h, i.id, n);
                    self.calc.nodos.insert(i.id, r);
                }
                _ => {}
            }
        }
        self.lote(&mut h, &mut lote);
        self.calc.ambito = h;
    }
    fn lote(&mut self, h: &mut Hoja, lote: &mut Vec<(u64, Pide)>) {
        let (ids, t): (Vec<u64>, Vec<Pide>) = std::mem::take(lote).into_iter().unzip();
        if !ids.is_empty() {
            self.calc.salidas.extend(ids.into_iter().zip(h.calcula_con(&t)));
        }
    }
    /// Hojas de la capa en orden de lectura, con el nombre que se usa en las referencias.
    pub fn hojas(&self) -> Vec<(String, u64)> {
        let mut v: Vec<&Arc<Item>> = self.items().iter().filter(|i| matches!(i.cosa, Cosa::Hoja { .. })).collect();
        v.sort_by(|a, b| self.lectura(a).partial_cmp(&self.lectura(b)).unwrap_or(std::cmp::Ordering::Equal));
        v.iter().enumerate().map(|(i, x)| (format!("{}{}", l("Hoja", "Sheet"), i + 1), x.id)).collect()
    }
    /// Columna de números de una referencia: «A1:A9» o «Hoja2!B1:B9».
    fn rango(&self, s: &str) -> Option<strix_plot::fig::Serie> {
        if let Some(c) = self.columna_de(s) {
            return Some(c);
        }
        let hs = self.hojas();
        let (id, r) = match s.split_once('!') {
            Some((n, r)) => (hs.iter().find(|h| h.0.eq_ignore_ascii_case(n.trim()))?.1, r),
            None => (hs.last()?.1, s),
        };
        hoja::numeros(self.calc.celdas.get(&id)?, r).map(Into::into)
    }
    /// Dibuja un gráfico para ponerlo sobre un color.
    pub fn dibuja_fig(&mut self, id: u64, fig: &Fig, tam: Vec2, detras: egui::Color32) -> Arc<PlotRendered> {
        let mut f = con_latex(fig);
        f.detras = Some(crate::modelo::de32(detras));
        let mm = 0.264_583_33;
        let clave = format!("{}|{}|{tam:?}|{f:?}", self.calc.version, self.tablas.version);
        if let Some((k, r)) = self.grabados.get(&id)
            && *k == clave
        {
            return r.clone();
        }
        let amb = self.calc.nodos.get(&id).and_then(|r| r.ambito.as_ref()).unwrap_or(&self.calc.ambito);
        let r = Arc::new(f.pinta(f64::from(tam.x) * mm, f64::from(tam.y) * mm, amb, &|s| self.rango(s)));
        self.grabados.insert(id, (clave, r.clone()));
        r
    }

    // ------------------------------------------------------------ edición
    pub fn cierra_edicion(&mut self) {
        self.campo = None;
        self.apunta = None;
        // Lo que queda vacío se queda en su sitio: quitarlo es cosa de quien lo puso.
        if let Some(Edicion::Mate { id, mut ed }) = self.edicion.take() {
            let t = ed.termina();
            self.pon_tex(id, t);
            self.empuja = Some(id);
        }
    }
    pub fn pon_tex(&mut self, id: u64, t: String) {
        let nombre = self.item(id).and_then(|i| if let Cosa::Nodo(_) = &i.cosa { nodos::separa(&t) } else { None });
        let nombre = nombre.map(|(n, r)| (self.nombre_libre(&n, id), r));
        if let Some(i) = self.muta(id) {
            match &mut i.cosa {
                Cosa::Mate(f) => f.tex = t,
                Cosa::Nodo(n) => {
                    if let Some((a, r)) = nombre {
                        n.nombre = a;
                        n.tex = r;
                    } else {
                        n.tex = t;
                    }
                    let p = n.puertos();
                    n.entradas.retain(|c| p.contains(&c.puerto));
                }
                _ => {}
            }
        }
    }
    /// `s` si no lo usa otra caja; si no, el siguiente nombre que quede libre.
    pub fn nombre_libre(&self, s: &str, id: u64) -> String {
        let usado = |n: &str| self.items().iter().any(|i| i.id != id && matches!(&i.cosa, Cosa::Nodo(x) if x.nombre == n)) || self.calc.salidas.values().any(|x| x.nombre.as_deref() == Some(n));
        if !s.is_empty() && !usado(s) {
            return s.into();
        }
        if !s.is_empty() {
            let base = s.split_once("_{").map_or(s, |x| x.0);
            return (2..).map(|k| format!("{base}_{{{k}}}")).find(|n| !usado(n)).unwrap_or_default();
        }
        // Letras sueltas; se saltan las que suelen ser constantes o unidades.
        ('a'..='z').filter(|c| !"eigx".contains(*c)).map(String::from).chain((1..).map(|k| format!("v_{{{k}}}"))).find(|n| !usado(n)).unwrap_or_default()
    }
    /// Empieza a escribir una fórmula en `p` (línea base a la izquierda).
    pub fn nueva_mate(&mut self, p: Pos2, tex: &str) -> u64 {
        self.cierra_edicion();
        let id = self.agrega(Rect::from_min_size(p - vec2(0.0, CUERPO * 0.8), vec2(20.0, CUERPO * 1.3)), Cosa::Mate(Formula { tex: tex.into(), ..Formula::default() }));
        self.edicion = Some(Edicion::Mate { id, ed: Escribe::de(tex, self.ajustes.visual && !crate::sistema::tactil()) });
        self.sel.clear();
        self.cruz = None;
        id
    }
    pub fn nuevo_texto(&mut self, p: Pos2) -> u64 {
        self.cierra_edicion();
        let letra = self.ajustes.letra.clone();
        let id = self.agrega(Rect::from_min_size(p - vec2(2.0, letra.cuerpo * 0.7), vec2(20.0, letra.cuerpo * 1.4)), Cosa::Texto { texto: Rico::de("", letra), ancho: None });
        self.cruz = None;
        self.edita(id);
        id
    }
    pub fn nuevo_nodo(&mut self, p: Pos2, clase: nodos::Clase) -> u64 {
        self.cierra_edicion();
        let nombre = if clase.da() { self.nombre_libre("", 0) } else { String::new() };
        let id = self.agrega(Rect::from_min_size(p, vec2(150.0, 70.0)), Cosa::Nodo(Nodo::nuevo(clase, nombre)));
        self.sel = vec![id];
        self.cruz = None;
        id
    }
    pub fn edita(&mut self, id: u64) {
        self.cierra_edicion();
        let Some(i) = self.item(id) else { return };
        match &i.cosa {
            Cosa::Mate(Formula { tex, .. }) => {
                let ed = Escribe::de(tex, self.ajustes.visual && !crate::sistema::tactil());
                self.recuerda();
                self.sel.clear();
                self.edicion = Some(Edicion::Mate { id, ed });
            }
            Cosa::Nodo(n) if n.clase.escribe() => {
                let ed = Escribe::de(&n.tex, self.ajustes.visual && !crate::sistema::tactil());
                self.recuerda();
                self.sel = vec![id];
                self.edicion = Some(Edicion::Mate { id, ed });
            }
            Cosa::Nota { .. } | Cosa::Texto { .. } | Cosa::Forma { .. } => {
                self.recuerda();
                self.sel = vec![id];
                self.edicion = Some(Edicion::Texto { id, foco: true, rango: (0, 0), proxima: None });
            }
            Cosa::Hoja { .. } => {
                self.sel = vec![id];
                self.hoja = Some((id, hoja::Vista::default()));
            }
            Cosa::Marco { .. } => {
                self.sel = vec![id];
                self.pon_panel(true);
                self.foco_nombre = true;
            }
            Cosa::Documento { .. } => {
                self.sel = vec![id];
                self.abre_documento(id);
            }
            Cosa::Grafica { .. } => self.abre_estudio(id),
            Cosa::Nodo(n) if n.viva.is_some() => self.abre_taller(id),
            Cosa::Nodo(_) => {
                self.sel = vec![id];
                self.pon_panel(true);
            }
            _ => {}
        }
    }
    /// Texto con formato de un objeto, si lo tiene.
    pub fn rico(&self, id: u64) -> Option<&Rico> {
        match &self.item(id)?.cosa {
            Cosa::Nota { texto, .. } | Cosa::Texto { texto, .. } | Cosa::Forma { texto, .. } => Some(texto),
            _ => None,
        }
    }
    pub fn rico_mut(&mut self, id: u64) -> Option<&mut Rico> {
        match &mut self.muta(id)?.cosa {
            Cosa::Nota { texto, .. } | Cosa::Texto { texto, .. } | Cosa::Forma { texto, .. } => Some(texto),
            _ => None,
        }
    }
    pub fn copia(&mut self) {
        let v = self.con_contenido(&self.sel);
        self.copiado = self.items().iter().filter(|i| v.contains(&i.id)).map(|i| (**i).clone()).collect();
    }
    /// Copias con identificadores nuevos, enlazadas entre sí como los originales.
    fn renumera(&mut self, v: Vec<Item>, d: Vec2) -> Vec<Item> {
        let m: HashMap<u64, u64> = v.iter().map(|i| (i.id, self.nuevo_id())).collect();
        v.into_iter()
            .map(|mut i| {
                i.id = m.get(&i.id).copied().unwrap_or(i.id);
                i.pos = [i.pos[0] + d.x, i.pos[1] + d.y];
                match &mut i.cosa {
                    Cosa::Conector { a, b, .. } => {
                        for e in [a, b] {
                            if let Some(n) = e.id.and_then(|x| m.get(&x)) {
                                e.id = Some(*n);
                            }
                            e.p = [e.p[0] + d.x, e.p[1] + d.y];
                        }
                    }
                    Cosa::Nodo(n) => n.entradas.iter_mut().for_each(|c| c.de = m.get(&c.de).copied().unwrap_or(c.de)),
                    _ => {}
                }
                i
            })
            .collect()
    }
    pub fn duplica(&mut self, v: Vec<Item>, d: Vec2) {
        if v.is_empty() {
            return;
        }
        self.recuerda();
        self.sel.clear();
        for mut i in self.renumera(v, d) {
            i.fijo = false;
            // Dos cajas con el mismo nombre se pisarían el resultado.
            if let Cosa::Nodo(n) = &mut i.cosa
                && !n.nombre.is_empty()
            {
                n.nombre = self.nombre_libre(&n.nombre, i.id);
            }
            self.sel.push(i.id);
            self.capa_mut().items.push(Arc::new(i));
        }
    }
    pub fn di(&mut self, ctx: &egui::Context, s: impl Into<String>) {
        self.aviso = Some((s.into(), ctx.input(|i| i.time) + 4.0));
        ctx.request_repaint_after(std::time::Duration::from_secs(4));
    }
    /// Conecta la salida de una caja con la entrada `puerto` de otra.
    pub fn cablea(&mut self, de: u64, a: u64, puerto: &str) -> bool {
        // Un ciclo no tiene por dónde empezar a calcularse.
        let mut pila = vec![de];
        let mut visto = HashSet::new();
        while let Some(i) = pila.pop() {
            if i == a {
                return false;
            }
            if visto.insert(i)
                && let Some(Cosa::Nodo(n)) = self.item(i).map(|i| &i.cosa)
            {
                pila.extend(n.entradas.iter().map(|c| c.de));
            }
        }
        self.recuerda();
        if let Some(Cosa::Nodo(n)) = self.muta(a).map(|i| &mut i.cosa) {
            n.entradas.retain(|c| c.puerto != puerto);
            n.entradas.push(nodos::Cable { puerto: puerto.into(), de });
            return true;
        }
        false
    }

    // ------------------------------------------------------------ archivos
    pub fn serializa(&self) -> Option<Vec<u8>> {
        crate::modelo::escribe(&self.nombre, self.activa, &self.capas, &self.docs, &self.fuentes)
    }
    pub fn pon_archivo(&mut self, a: crate::modelo::Leido) {
        self.edicion = None;
        self.capas = a.capas;
        self.activa = a.activa;
        self.docs = a.docs;
        self.fuentes = a.fuentes;
        self.tablas = Default::default();
        self.estudio = None;
        self.taller = None;
        self.nombre = a.nombre;
        // Cada objeto tiene un número único en todo el documento.
        self.sig = self.capas.iter().flat_map(|c| &c.items).map(|i| i.id).max().unwrap_or(0).min(1 << 60);
        let mut vistos = HashSet::new();
        for k in 0..self.capas.len() {
            if self.capas[k].items.iter().any(|i| !vistos.insert(i.id) || i.id > self.sig) {
                let v = self.capas[k].items.iter().map(|i| (**i).clone()).collect();
                self.capas[k].items = self.renumera(v, Vec2::ZERO).into_iter().map(Arc::new).collect();
                vistos.extend(self.capas[k].items.iter().map(|i| i.id));
            }
        }
        self.atras.clear();
        self.delante.clear();
        self.sel.clear();
        self.texturas.clear();
        self.cuadros.clear();
        self.dibujos.clear();
        self.cajas.clear();
        self.grabados.clear();
        self.paginas = crate::pdf::Paginas::default();
        self.calc = Calculo::default();
        self.hoja = None;
        self.cruz = None;
        self.sucio = false;
    }
    pub fn vacia(&mut self) {
        self.pon_archivo(crate::modelo::Leido { nombre: l("Pizarra", "Whiteboard").into(), activa: 0, capas: vec![Capa::nueva(1, l("Capa 1", "Layer 1").into())], docs: BTreeMap::new(), fuentes: BTreeMap::new() });
        self.ruta = None;
        self.sucio = true;
    }
    pub fn abre_ruta(&mut self, ctx: &egui::Context, p: PathBuf) {
        let b = std::fs::metadata(&p).ok().filter(|m| m.len() <= 1 << 30).and_then(|_| std::fs::read(&p).ok()).unwrap_or_default();
        self.abre_bytes(ctx, &b, Some(p), "");
    }
    /// Abre una pizarra ya leída. `nombre` es el del archivo, si no se sabe su ruta.
    pub fn abre_bytes(&mut self, ctx: &egui::Context, b: &[u8], ruta: Option<PathBuf>, nombre: &str) {
        let Some(a) = crate::modelo::lee(b) else {
            self.di(ctx, l("No se puede abrir: no es una pizarra válida", "Can't open: not a valid whiteboard"));
            return;
        };
        self.pon_archivo(a);
        self.ruta = None;
        match ruta {
            Some(p) => self.pon_ruta(p),
            None => {
                if let Some((n, _)) = nombre.rsplit_once('.').filter(|n| !n.0.is_empty()) {
                    self.nombre = n.into();
                }
            }
        }
    }
    fn pon_ruta(&mut self, p: PathBuf) {
        if let Some(n) = p.file_stem() {
            self.nombre = n.to_string_lossy().into_owned();
        }
        self.ajustes.recientes.retain(|r| *r != p);
        self.ajustes.recientes.insert(0, p.clone());
        self.ajustes.recientes.truncate(8);
        self.ruta = Some(p).filter(|p| p.extension().is_some_and(|e| e == "tiza" || e == "encerado"));
    }
    pub fn guarda(&mut self, ctx: &egui::Context, como: bool) -> bool {
        use crate::sistema::Guardado as G;
        self.cierra_edicion();
        let hecho = match (self.ruta.clone().filter(|_| !como), self.serializa()) {
            (_, None) => G::Mal,
            (Some(p), Some(b)) => if escribe_seguro(&p, &b) { G::Bien(Some(p)) } else { G::Mal },
            (None, Some(b)) => crate::sistema::guarda(&format!("{}.tiza", crate::exporta::limpio(&self.nombre)), l("Pizarra", "Whiteboard"), "tiza", &b),
        };
        match hecho {
            G::Cancelado => return false,
            G::Mal => {
                self.di(ctx, l("No se ha podido guardar", "Couldn't save"));
                return false;
            }
            G::Bien(p) => {
                self.di(ctx, l("Guardada", "Saved"));
                if let Some(p) = p {
                    self.pon_ruta(p);
                }
                self.sucio = false;
            }
        }
        true
    }
    /// Copia de seguridad del trabajo en curso.
    pub fn autoguarda(&mut self, t: f64, ya: bool) {
        if self.ajena() || !self.sucio || !ya && t - self.guardado_en < 3.0 {
            return;
        }
        self.guardado_en = t;
        if self.carpeta.is_some()
            && let Some(b) = self.serializa()
            && crate::sistema::recuerda(self.carpeta.as_deref(), "pizarra.tiza", &b)
        {
            self.sucio = self.ruta.is_some();
        }
    }
    pub fn guarda_ajustes(&self) {
        if self.carpeta.is_some()
            && let Ok(b) = serde_json::to_vec_pretty(&self.ajustes)
        {
            crate::sistema::recuerda(self.carpeta.as_deref(), "config.json", &b);
        }
    }
    /// Añade una imagen (PNG, JPEG…) centrada en `c`.
    pub fn imagen(&mut self, b: &[u8], c: Pos2) -> bool {
        use base64::Engine as _;
        if b.len() > 64 << 20 {
            return false;
        }
        let Ok(r) = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format() else { return false };
        let Ok((w, h)) = r.into_dimensions() else { return false };
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 120_000_000 {
            return false;
        }
        let k = (480.0 / w.max(h) as f32).min(1.0);
        let d: Arc<str> = base64::engine::general_purpose::STANDARD.encode(b).into();
        let id = self.agrega(Rect::from_center_size(c, vec2(w as f32, h as f32) * k), Cosa::Imagen { datos: d });
        self.sel = vec![id];
        true
    }
    /// Órdenes para las pruebas: `{"do": "...", …}`.
    pub fn orden(&mut self, p: &serde_json::Value) -> Result<serde_json::Value, String> {
        let n = |k: &str, d: f64| p.get(k).and_then(serde_json::Value::as_f64).filter(|x| x.is_finite()).unwrap_or(d).clamp(-1e6, 1e6) as f32;
        let s = |k: &str| p.get(k).and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
        let en = pos2(n("x", 0.0), n("y", 0.0));
        let id = n("id", 0.0) as u64;
        match s("do").as_str() {
            "item" => {
                let c: Cosa = serde_json::from_value(p.get("cosa").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
                let id = self.agrega(Rect::from_min_size(en, vec2(n("w", 100.0), n("h", 60.0))), c);
                return Ok(serde_json::json!({ "id": id }));
            }
            "mate" => {
                let id = self.nueva_mate(en, &s("tex"));
                self.cierra_edicion();
                if let Some(Cosa::Mate(f)) = self.muta(id).map(|i| &mut i.cosa) {
                    f.pasos = p.get("pasos").is_some();
                    f.unidad = s("unidad");
                }
                self.empuja = Some(id);
                return Ok(serde_json::json!({ "id": id }));
            }
            "archivo" => {
                let b = std::fs::read(s("ruta")).map_err(|e| e.to_string())?;
                let ok = if b.starts_with(b"%PDF") { self.pdf(&b, en, &(0..500).collect::<Vec<_>>()).is_some() } else { self.imagen(&b, en) };
                return if ok { Ok(serde_json::json!({ "id": self.sig })) } else { Err("archivo".into()) };
            }
            "cable" => return if self.cablea(n("de", 0.0) as u64, id, &s("puerto")) { Ok(serde_json::Value::Null) } else { Err("cable".into()) },
            "nodo" => {
                let c: nodos::Clase = serde_json::from_value(p.get("clase").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
                let id = self.nuevo_nodo(en, c);
                if p.get("tex").is_some() {
                    self.pon_tex(id, s("tex"));
                }
                return Ok(serde_json::json!({ "id": id }));
            }
            "foto" => {
                let ctx = egui::Context::default();
                if p.get("en_la_pizarra").is_some() {
                    return Ok(serde_json::json!({ "bien": self.imagen(&std::fs::read(s("ruta")).map_err(|e| e.to_string())?, en) }));
                }
                match std::fs::read(s("ruta")) {
                    Ok(bytes) => self.cola.lock().map_err(|e| e.to_string())?.push(crate::sistema::Llega { para: crate::sistema::Para::Foto, nombre: String::new(), ruta: None, bytes }),
                    Err(_) => self.abre_foto(&ctx, None, None),
                }
            }
            "parametrica" => {
                let i = n("n", 0.0) as usize;
                let id = self.nueva_parametrica(crate::parametrica::Viva::de(crate::parametrica::PLANTILLAS[i % 6].2), Some(en));
                if p.get("cajas").is_some() {
                    self.calcula();
                    let v: Vec<String> = self.calc.nodos.get(&id).map(|r| r.puertos.iter().map(|p| p.0.clone()).collect()).unwrap_or_default();
                    self.cajas_de(id, &v, nodos::Clase::Deslizador);
                }
                return Ok(serde_json::json!({ "id": id }));
            }
            "comparte" => {
                let ctx = egui::Context::default();
                self.comparte(&ctx);
            }
            "entra" => self.entra(&egui::Context::default(), &s("enlace")),
            "sal" => self.sal(sesion::Motivo::Cerrada),
            "enlaces" => return self.enlaces().ok_or("aún no".into()),
            "ajustes" => {
                let mut a = serde_json::to_value(&self.ajustes).map_err(|e| e.to_string())?;
                if let (Some(a), Some(b)) = (a.as_object_mut(), p.get("con").and_then(serde_json::Value::as_object)) {
                    a.extend(b.clone());
                }
                self.ajustes = serde_json::from_value(a).map_err(|e| e.to_string())?;
                self.ajustes.idioma();
            }
            "ficha" => {
                let f = serde_json::from_value(p.get("ficha").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
                self.muta(id).ok_or("id")?.ficha = Some(Box::new(f));
            }
            "sel" => self.sel = p.get("ids").and_then(serde_json::Value::as_array).map(|v| v.iter().filter_map(serde_json::Value::as_u64).collect()).unwrap_or_default(),
            "accion" => {
                let ctx = egui::Context::default();
                self.accion(&ctx, &s("id"));
            }
            "llega" => {
                let b = std::fs::read(s("ruta")).map_err(|e| e.to_string())?;
                let nombre = std::path::Path::new(&s("ruta")).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let para = if p.get("tarjeta").is_some() { crate::sistema::Para::Tarjeta(en) } else { crate::sistema::Para::Importar(en) };
                self.cola.lock().map_err(|e| e.to_string())?.push(crate::sistema::Llega { para, nombre, ruta: None, bytes: b });
            }
            "capa" => self.nueva_capa(),
            "ir" => self.cambia_capa(n("n", 0.0) as usize),
            "fondo" => self.capa_mut().fondo = serde_json::from_value(p.get("fondo").cloned().unwrap_or_default()).map_err(|e| e.to_string())?,
            "vacia" => self.vacia(),
            "edita" => self.edita(id),
            "elige" => self.sel = if id == 0 { vec![] } else { vec![id] },
            "encuadra" => self.encuadra(),
            "panel" => self.pon_panel(n("n", 1.0) > 0.0),
            "oscuro" => self.ajustes.oscuro = n("n", 1.0) > 0.0,
            "unidades" => self.unidades.abierta = true,
            "regla" => self.regla = Some(Regla::nueva(n("n", 0.0) as u8, en)),
            "compas" => self.compas = Some(Compas::nuevo(en)),
            "lee" => {
                self.calcula();
                let v: Vec<_> = self.items().iter().filter_map(|i| self.calc.salidas.get(&i.id).map(|s| serde_json::json!({"id": i.id, "tex": s.tex, "error": s.error}))).collect();
                return Ok(serde_json::json!(v));
            }
            x => return Err(format!("{x}?")),
        }
        Ok(serde_json::Value::Null)
    }
    /// Pega texto: tablas como hoja, fórmulas como fórmulas y lo demás como texto.
    pub fn pega(&mut self, s: &str) {
        if !self.copiado.is_empty() && s.replace("\r\n", "\n") == self.texto_copiado() {
            let v = self.copiado.clone();
            let d = match (self.cruz, v.iter().map(Item::rect).reduce(Rect::union)) {
                (Some(c), Some(r)) => c - r.min,
                _ => vec2(24.0, 24.0),
            };
            self.duplica(v, d);
            return;
        }
        let s = s.trim_end().replace("\r\n", "\n");
        if s.trim().is_empty() {
            return;
        }
        // El enlace de una pizarra compartida es para entrar en ella.
        if s.starts_with(crate::compartida::WEB) && sesion::es_enlace(&s) && self.sesion.is_none() {
            self.ventana_sesion.invita(s);
            return;
        }
        // El código de un dibujo se pega como dibujo.
        if crate::parametrica::es_codigo(&s) {
            self.nueva_parametrica(crate::parametrica::Viva::de(&s), None);
            return;
        }
        let p = self.cruz.unwrap_or_else(|| self.cam().de(self.libre.center()));
        let mate = |t: String| Cosa::Mate(Formula { tex: t, ..Formula::default() });
        self.sel = if s.contains('\t') {
            let mut b = Libro::default();
            for (r, f) in s.split('\n').take(hoja::FILAS as usize).enumerate() {
                for (c, x) in f.split('\t').take(hoja::COLS as usize).enumerate().filter(|x| !x.1.is_empty()) {
                    b.celdas.insert(strix_calc::grid::CellRef::new(r as u32, c as u32).a1(), x.into());
                }
            }
            vec![self.agrega(Rect::from_min_size(p, vec2(420.0, 240.0)), Cosa::Hoja { libro: b })]
        } else if nucleo::es_bloque(&s) {
            vec![self.agrega(Rect::from_min_size(p, vec2(40.0, 26.0)), mate(s))]
        } else if s.contains('\\') || (s.contains('=') && s.len() < 200 && !s.contains('\n')) {
            // LaTeX o una igualdad: fórmulas que se calculan, una por línea.
            let limpia = |x: &str| x.trim().trim_matches('$').trim_start_matches("\\[").trim_end_matches("\\]").trim_start_matches("\\(").trim_end_matches("\\)").trim().to_string();
            let lineas: Vec<String> = if s.contains("\\begin") { vec![limpia(&s.replace('\n', " "))] } else { s.lines().map(limpia).filter(|x| !x.is_empty()).collect() };
            lineas.into_iter().take(500).enumerate().map(|(k, x)| self.agrega(Rect::from_min_size(p + vec2(0.0, k as f32 * 44.0), vec2(40.0, 26.0)), mate(x))).collect()
        } else {
            let letra = self.ajustes.letra.clone();
            let ancho = (s.lines().any(|l| l.chars().count() > 90)).then_some(560.0);
            vec![self.agrega(Rect::from_min_size(p, vec2(60.0, 26.0)), Cosa::Texto { texto: Rico::de(&s, letra), ancho })]
        };
        self.cruz = None;
    }
    pub fn texto_copiado(&self) -> String {
        let v: Vec<String> = self
            .copiado
            .iter()
            .filter_map(|i| match &i.cosa {
                Cosa::Mate(f) => Some(f.tex.clone()),
                Cosa::Texto { texto, .. } | Cosa::Nota { texto, .. } | Cosa::Forma { texto, .. } if !texto.texto.is_empty() => Some(texto.texto.clone()),
                _ => None,
            })
            .collect();
        // Siempre algo, para reconocer al pegar que lo copiado es de la pizarra.
        if v.is_empty() { "[tiza]".into() } else { v.join("\n") }
    }
    /// Unidad de salida de la fórmula o caja elegida.
    pub fn pon_unidad(&mut self, u: &str) {
        let ids = match &self.edicion {
            Some(Edicion::Mate { id, .. }) => vec![*id],
            _ => self.sel.clone(),
        };
        self.recuerda();
        for id in ids {
            match self.muta(id).map(|i| &mut i.cosa) {
                Some(Cosa::Mate(f)) => f.unidad = u.into(),
                Some(Cosa::Nodo(n)) => n.unidad = u.into(),
                _ => {}
            }
        }
    }
    /// Compone las fórmulas, los textos y las cajas, y ajusta el tamaño de lo que se mide solo.
    pub fn mide(&mut self, ctx: &egui::Context, oscuro: bool) {
        let t = if oscuro { crate::theme::OSCURO } else { crate::theme::CLARO };
        let fondo = self.fondo(t.lienzo);
        if crate::mates::visor::variables(self.calc.ambito.nombres().into_iter().collect()) {
            self.dibujos.values_mut().for_each(|d| d.clave.clear());
        }
        let mut nuevos: Vec<(u64, Vec2, f32)> = vec![];
        let con_relleno = self.items().iter().any(|i| matches!(i.cosa, Cosa::Marco { fondo: Some(_), .. }));
        for k in 0..self.items().len() {
            let i = self.items()[k].clone();
            let editando = matches!(&self.edicion, Some(Edicion::Mate { id, .. }) if *id == i.id);
            let fondo = if con_relleno { self.fondo_en(&i, fondo) } else { fondo };
            match &i.cosa {
                Cosa::Mate(f) => {
                    if editando {
                        continue;
                    }
                    let s = self.calc.salidas.get(&i.id).filter(|_| f.resuelve());
                    let tex = self.citas_vistas(&f.tex);
                    let numero = self.citas.numeros.get(&i.id);
                    let nota = i.ficha.as_ref().filter(|x| x.ver && !x.nota.trim().is_empty()).map(|x| x.nota.as_str());
                    let clave = format!("{f:?}{tex}{numero:?}{nota:?}{fondo:?}{:?}", s.map(|s| (&s.tex, &s.error, &s.pasos)));
                    let antes = self.dibujos.get(&i.id);
                    if antes.is_some_and(|d| d.clave == clave) {
                        continue;
                    }
                    let c = crate::modelo::sobre(f.color, fondo);
                    let res = f.color_res.map_or(c, |k| crate::modelo::sobre(k, fondo));
                    let suave = c.gamma_multiply(0.65);
                    let mut b = if f.vacia() { formula::linea(ctx, &format!("\\text{{{}}}", formula::pista()), f.cuerpo * 0.85, suave) } else { formula::completa(ctx, if s.is_some() { formula::pregunta(&tex) } else { &tex }, s, f.pasos, f.cuerpo, c, res) };
                    let llano = |s: &str| format!("\\text{{{}}}", s.replace(['{', '}', '\\', '$'], ""));
                    if let Some(n) = numero {
                        let x = b.w + f.cuerpo * 1.8;
                        b.mete(formula::linea(ctx, &llano(n), f.cuerpo * 0.9, suave), x, 0.0);
                    }
                    if let Some(n) = nota {
                        let d = formula::linea(ctx, &llano(n), f.cuerpo * 0.72, suave);
                        let y = b.desc + d.asc + f.cuerpo * 0.3;
                        b.mete(d, 0.0, y);
                    }
                    // El renglón no se mueve aunque la fórmula crezca hacia arriba.
                    let dy = antes.map_or(0.0, |d| d.b.asc - b.asc);
                    nuevos.push((i.id, vec2(b.w.max(12.0), b.asc + b.desc), dy));
                    let error = s.and_then(|s| s.error.clone());
                    self.dibujos.insert(i.id, Calculada { clave, b, error });
                }
                Cosa::Texto { texto, ancho } => {
                    let cita = if matches!(&self.edicion, Some(Edicion::Texto { id, .. }) if *id == i.id) { None } else { self.citas_texto(texto) };
                    let texto = cita.as_ref().unwrap_or(texto);
                    let j = crate::texto::compone(ctx, texto, if texto.texto.is_empty() { l("Escribe aquí", "Type here") } else { &texto.texto }, 1.0, ancho.unwrap_or(f32::INFINITY), fondo);
                    let g = ctx.fonts_mut(|f| f.layout_job(j));
                    let q = vec2(ancho.unwrap_or(g.size().x).max(g.size().x) + 6.0, g.size().y + 4.0);
                    nuevos.push((i.id, q, 0.0));
                }
                Cosa::Nodo(n) => {
                    let r = self.calc.nodos.get(&i.id);
                    let d = nodos::compone(ctx, n, r, &t, v(i.tam) / n.escala).aumentada(n.escala);
                    nuevos.push((i.id, d.tam, 0.0));
                    self.cajas.insert(i.id, d);
                }
                _ => {}
            }
        }
        let empuja = self.empuja.take_if(|e| nuevos.iter().any(|n| n.0 == *e));
        for (id, tam, dy) in nuevos {
            let Some(k) = self.items().iter().position(|i| i.id == id) else { continue };
            let i = &self.items()[k];
            if (v(i.tam) - tam).length() > 0.6 || dy.abs() > 0.05 {
                let i = Arc::make_mut(&mut self.capa_mut().items[k]);
                i.tam = [tam.x, tam.y];
                i.pos[1] += dy;
            }
            if empuja == Some(id) {
                self.aparta(id);
            }
        }
    }
    /// Baja las fórmulas y textos que hayan quedado debajo de `id`.
    fn aparta(&mut self, id: u64) {
        let Some(r) = self.item(id).map(Item::rect) else { return };
        let debajo: Vec<u64> = self
            .items()
            .iter()
            .filter(|i| i.id != id && !i.fijo && matches!(i.cosa, Cosa::Mate(_) | Cosa::Texto { .. }))
            .filter(|i| i.rect().min.y > r.min.y + 8.0 && i.rect().max.x > r.min.x && i.rect().min.x < r.max.x)
            .map(|i| i.id)
            .collect();
        let techo = debajo.iter().filter_map(|i| self.item(*i)).map(|i| i.pos[1]).fold(f32::INFINITY, f32::min);
        let falta = r.max.y + 8.0 - techo;
        if falta > 0.0 && falta.is_finite() {
            for i in debajo {
                if let Some(i) = self.muta(i) {
                    i.pos[1] += falta;
                }
            }
        }
    }
}
/// El mismo gráfico con sus expresiones pasadas a LaTeX completo.
pub(crate) fn con_latex(f: &Fig) -> Fig {
    let mut f = f.clone();
    for c in f.capas.iter_mut().filter(|c| !c.tipo.datos()) {
        for s in [&mut c.a, &mut c.b, &mut c.c] {
            *s = formula::arregla(s);
        }
    }
    f
}
/// Primero a un temporal: un corte a media escritura no estropea lo que ya había.
pub(crate) fn escribe_seguro(p: &std::path::Path, b: &[u8]) -> bool {
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, b).is_ok() && (std::fs::rename(&tmp, p).is_ok() || std::fs::write(p, b).is_ok())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;
    fn mate(t: &mut Pizarra, y: f64, s: &str) -> u64 {
        t.orden(&json!({"do": "mate", "tex": s, "x": 0, "y": y})).unwrap()["id"].as_u64().unwrap()
    }
    fn res(t: &Pizarra, i: u64) -> String {
        t.calc.salidas[&i].tex.clone()
    }
    #[test]
    fn calcula_en_orden_de_lectura_y_deshace() {
        let mut t = Pizarra::default();
        let a = mate(&mut t, 200.0, "a*2=");
        let b = mate(&mut t, 100.0, "a=4 m");
        t.calcula();
        assert_eq!(res(&t, a), "=8\\,\\mathrm{m}");
        // Aunque el uso quede por encima de la definición, se calcula igual.
        t.recuerda();
        t.muta(a).unwrap().pos[1] = 0.0;
        t.muta(b).unwrap().cosa = Cosa::Mate(Formula { tex: "a=5".into(), ..Formula::default() });
        t.calcula();
        assert_eq!(res(&t, a), "=10");
        // Con dos definiciones manda la última que haya por encima.
        mate(&mut t, -50.0, "a=7");
        t.calcula();
        assert_eq!(res(&t, a), "=14");
        t.deshace(false);
        t.deshace(false);
        t.calcula();
        assert_eq!(res(&t, a), "=8\\,\\mathrm{m}");
        // Dos que se necesitan entre sí no cuelgan la pizarra.
        mate(&mut t, 300.0, "u=w+1");
        mate(&mut t, 340.0, "w=u+1");
        t.calcula();
        let z = Pizarra::default();
        assert!(z.serializa().is_some());
    }
    #[test]
    fn cada_capa_tiene_sus_variables() {
        let mut t = Pizarra::default();
        mate(&mut t, 0.0, "a=4");
        t.nueva_capa();
        let b = mate(&mut t, 0.0, "a+1=");
        t.calcula();
        assert_ne!(res(&t, b), "=5");
        t.duplica_capa(0);
        assert_eq!((t.capas.len(), t.activa), (3, 1));
        let c = mate(&mut t, 50.0, "a+1=");
        t.calcula();
        assert_eq!(res(&t, c), "=5");
        t.borra_capa(1);
        assert_eq!(t.capas.len(), 2);
        t.deshace(false);
        assert_eq!(t.capas.len(), 3);
        t.borra_capa(0);
        t.borra_capa(0);
        t.borra_capa(0);
        assert_eq!(t.capas.len(), 1);
    }
    #[test]
    fn cajas_conectadas() {
        use nodos::Clase;
        let mut t = Pizarra::default();
        let f = t.nuevo_nodo(pos2(300.0, 0.0), Clase::Formula);
        t.pon_tex(f, "\\sigma=N/A".into());
        let n = t.nuevo_nodo(pos2(0.0, 0.0), Clase::Dato);
        t.pon_tex(n, "120 kN".into());
        let a = t.nuevo_nodo(pos2(0.0, 90.0), Clase::Dato);
        t.pon_tex(a, "400 mm^2".into());
        assert!(t.cablea(n, f, "N") && t.cablea(a, f, "A"));
        assert!(!t.cablea(f, n, "x"), "un ciclo");
        t.calcula();
        assert!(t.calc.nodos[&f].valor.contains("300"), "{:?}", t.calc.nodos[&f].valor);
        let c = t.nuevo_nodo(pos2(600.0, 0.0), Clase::Comprueba);
        t.pon_tex(c, "s <= 250 MPa".into());
        assert!(t.cablea(f, c, "s"));
        t.calcula();
        assert_eq!(t.calc.nodos[&c].cumple, Some(false));
        let k = t.nuevo_nodo(pos2(600.0, 200.0), Clase::Condicion);
        t.pon_tex(k, "if s > 250 MPa:\n    2\nelse:\n    1".into());
        assert!(t.cablea(f, k, "s"));
        t.calcula();
        assert_eq!(t.calc.nodos[&k].valor, "2", "{:?}", t.calc.nodos[&k].error);
        t.borra(&[f]);
        assert!(matches!(&t.item(c).unwrap().cosa, Cosa::Nodo(n) if n.entradas.is_empty()));
    }
}
