//! Archivos que entran en la pizarra: pizarras guardadas, PDF, imágenes, datos y documentos adjuntos.
use crate::kit;
use crate::mates::l;
use crate::modelo::{Cosa, Item};
use crate::pizarra::Pizarra;
use crate::sistema::{self, Guardado, Llega, Para};
use crate::theme::{self, Tokens};
use egui::{Align2, Id, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// Lo que espera a decidir qué se hace con la pizarra sin guardar.
pub(crate) enum Luego {
    Nueva,
    Abre,
    Ruta(PathBuf),
    Lee(Llega),
}
/// Cómo se reparten las páginas de un PDF.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Reparto {
    /// `n` cuenta filas en vez de columnas.
    pub filas: bool,
    pub n: u16,
    pub hueco: f32,
}
impl Default for Reparto {
    fn default() -> Self {
        Reparto { filas: false, n: 1, hueco: 24.0 }
    }
}
impl Reparto {
    /// Esquina de cada página, con la primera en el origen.
    fn sitios(self, tam: &[Vec2]) -> Vec<Vec2> {
        let n = usize::from(self.n.max(1));
        let en = |k: usize| if self.filas { (k / n, k % n) } else { (k % n, k / n) };
        let (mut anchos, mut altos) = (vec![], vec![]);
        for (k, t) in tam.iter().enumerate() {
            let (c, f) = en(k);
            for (v, i, x) in [(&mut anchos, c, t.x), (&mut altos, f, t.y)] {
                if v.len() <= i {
                    v.resize(i + 1, 0.0f32);
                }
                v[i] = v[i].max(x);
            }
        }
        let suma = |v: &[f32], i: usize| v[..i].iter().map(|x| x + self.hueco).sum::<f32>();
        (0..tam.len()).map(|k| en(k)).map(|(c, f)| vec2(suma(&anchos, c), suma(&altos, f))).collect()
    }
}
/// PDF leído y a la espera de colocarse.
pub(crate) struct PdfNuevo {
    nombre: String,
    bytes: Vec<u8>,
    tam: Vec<Vec2>,
    en: Pos2,
    /// Páginas pedidas: «1-4, 7». Vacío, todas.
    cuales: String,
}
/// Números de página de «1-4, 7, 9-», contados desde cero.
fn paginas(s: &str, total: usize) -> Option<Vec<usize>> {
    if s.trim().is_empty() {
        return Some((0..total).collect());
    }
    let mut o = vec![];
    for t in s.split([',', ';', ' ']).filter(|t| !t.is_empty()) {
        let (a, b) = t.split_once(['-', '–']).unwrap_or((t, t));
        let a = if a.is_empty() { 1 } else { a.parse::<usize>().ok()? };
        let b = if b.is_empty() { total } else { b.parse::<usize>().ok()? };
        if a == 0 || a > b || b > total {
            return None;
        }
        o.extend(a - 1..b);
        if o.len() > 5000 {
            return None;
        }
    }
    (!o.is_empty()).then_some(o)
}
/// Lo que se puede abrir con su programa sin que ejecute nada por sí mismo.
const SEGUROS: [&str; 36] = [
    "pdf", "txt", "csv", "tsv", "md", "log", "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "docx", "xlsx", "pptx", "odt", "ods", "odp", "rtf", "epub", "mp3", "wav", "flac", "ogg", "mp4", "mkv", "mov", "avi", "webm", "dwg", "dxf", "ifc", "rvt", "tex",
];
pub(crate) const IMAGENES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
pub(crate) fn extension(n: &str) -> String {
    n.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default()
}
impl Pizarra {
    /// Hace algo que quita la pizarra actual, preguntando antes si hay algo sin guardar.
    pub fn antes_de(&mut self, ctx: &egui::Context, que: Luego) {
        self.cierra_edicion();
        if self.ajena() {
            self.di(ctx, l("Sal antes de la pizarra compartida", "Leave the shared whiteboard first"));
            return;
        }
        let vacia = self.capas.iter().all(|c| c.items.is_empty());
        if vacia || self.ruta.is_some() && !self.sucio { self.haz(ctx, que) } else { self.pregunta = Some(que) }
    }
    fn haz(&mut self, ctx: &egui::Context, que: Luego) {
        match que {
            Luego::Nueva => self.vacia(),
            Luego::Abre => sistema::pide(ctx, &self.cola, Para::Abrir, &[(l("Pizarra", "Whiteboard"), &["tiza", "encerado", "pizarra"])], false),
            Luego::Ruta(p) => self.abre_ruta(ctx, p),
            Luego::Lee(x) => self.abre_bytes(ctx, &x.bytes, x.ruta, &x.nombre),
        }
    }
    pub fn elige_archivo(&mut self, ctx: &egui::Context) {
        let en = self.sitio_archivo();
        let filtros: sistema::Filtros<'_> = &[
            (l("PDF, imágenes y datos", "PDF, images and data"), &["pdf", "png", "jpg", "jpeg", "webp", "bmp", "gif", "svg", "html", "htm", "csv", "tsv", "txt", "dat", "xlsx", "xlsm", "xls", "ods", "db", "sqlite", "sqlite3"]),
            (l("Todos los archivos", "All files"), &["*"]),
        ];
        sistema::pide(ctx, &self.cola, Para::Importar(en), filtros, true);
    }
    pub fn elige_documento(&mut self, ctx: &egui::Context) {
        let en = self.sitio_archivo();
        sistema::pide(ctx, &self.cola, Para::Tarjeta(en), &[], true);
    }
    pub fn sitio_archivo(&self) -> Pos2 {
        self.cruz.unwrap_or_else(|| self.cam().de(self.libre.left_top() + vec2(60.0, 60.0)))
    }
    /// Trata los archivos que hayan llegado. Se llama en cada fotograma.
    pub fn recibe(&mut self, ctx: &egui::Context) {
        if self.pdf_nuevo.is_some() || self.pregunta.is_some() {
            return;
        }
        let v = self.cola.lock().map(|mut c| std::mem::take(&mut *c)).unwrap_or_default();
        let mut resto = v.into_iter();
        let mut k = 0.0;
        while let Some(x) = resto.next() {
            match x.para {
                Para::Abrir => self.abre_bytes(ctx, &x.bytes, x.ruta, &x.nombre),
                Para::Tarjeta(p) => {
                    self.adjunta(&x.nombre, &x.bytes, p + Vec2::splat(k));
                }
                Para::Importar(p) => self.importa(ctx, x, p + Vec2::splat(k)),
                Para::Datos(id) => self.conecta_datos(ctx, id, &x),
                Para::Foto => self.foto_nueva(ctx, &x.bytes),
            }
            k += 40.0;
            // El siguiente espera a que se conteste a éste.
            if self.pdf_nuevo.is_some() || self.pregunta.is_some() {
                if let Ok(mut c) = self.cola.lock() {
                    c.extend(resto);
                }
                break;
            }
        }
    }
    fn importa(&mut self, ctx: &egui::Context, x: Llega, en: Pos2) {
        let ext = extension(&x.nombre);
        match ext.as_str() {
            "tiza" | "encerado" | "pizarra" => self.antes_de(ctx, Luego::Lee(x)),
            _ if x.bytes.starts_with(b"%PDF") || ext == "pdf" => match crate::pdf::medidas(&x.bytes) {
                Some(t) => {
                    let tam: Vec<Vec2> = t.iter().map(|t| vec2(t[0], t[1])).collect();
                    if tam.len() == 1 {
                        self.pdf(&x.bytes, en, &[0]);
                        self.encuadra_sel();
                    } else {
                        self.pdf_nuevo = Some(PdfNuevo { nombre: x.nombre, bytes: x.bytes, tam, en, cuales: String::new() });
                    }
                }
                None => self.di(ctx, l("No se puede leer el PDF: puede estar protegido o dañado", "Can't read the PDF: it may be protected or damaged")),
            },
            e if IMAGENES.contains(&e) && self.imagen(&x.bytes, en) => {}
            "svg" | "html" | "htm" if x.bytes.len() <= crate::parametrica::LARGO => {
                self.nueva_parametrica(crate::parametrica::Viva::de(&String::from_utf8_lossy(&x.bytes)), Some(en));
                self.encuadra_sel();
            }
            _ if self.datos_nuevos(ctx, &x, en) => {}
            // Lo que no se sabe enseñar se queda como tarjeta.
            _ => {
                self.adjunta(&x.nombre, &x.bytes, en);
            }
        }
    }
    fn encuadra_sel(&mut self) {
        let r = self.caja_sel();
        if r.is_some_and(|r| !self.cam().r(r).intersects(self.libre.shrink(60.0))) || r.is_some_and(|r| self.cam().r(r).height() > self.libre.height() * 1.2) {
            self.encuadra_en(r, 1.2);
        }
    }
    /// Pone páginas de un PDF, repartidas como digan los ajustes, a partir de `en`.
    pub fn pdf(&mut self, b: &[u8], en: Pos2, cuales: &[usize]) -> Option<usize> {
        use base64::Engine as _;
        let tam = crate::pdf::medidas(b)?;
        let v: Vec<(usize, Vec2)> = cuales.iter().filter_map(|k| tam.get(*k).map(|t| (*k, vec2(t[0], t[1])))).collect();
        self.recuerda();
        let doc = format!("d{}", self.nuevo_id());
        self.docs.insert(doc.clone(), base64::engine::general_purpose::STANDARD.encode(b).into());
        let sitios = self.ajustes.reparto.sitios(&v.iter().map(|x| x.1).collect::<Vec<_>>());
        self.sel.clear();
        for ((k, t), d) in v.iter().zip(sitios) {
            let id = self.nuevo_id();
            self.sel.push(id);
            let it = Item { id, pos: crate::modelo::a2(en + d), tam: [t.x, t.y], fijo: false, ficha: None, cosa: Cosa::Pagina { doc: doc.clone(), n: *k as u32, marcas: vec![] } };
            self.capa_mut().items.push(Arc::new(it));
        }
        Some(v.len())
    }
    /// Vuelve a colocar las páginas elegidas desde su esquina.
    pub fn recoloca(&mut self) {
        let mut v: Vec<(u64, u32, Rect)> = self.items().iter().filter(|i| self.sel.contains(&i.id)).filter_map(|i| if let Cosa::Pagina { n, .. } = &i.cosa { Some((i.id, *n, i.rect())) } else { None }).collect();
        v.sort_by_key(|x| x.1);
        let Some(o) = v.iter().map(|x| x.2).reduce(Rect::union).map(|r| r.min) else { return };
        let sitios = self.ajustes.reparto.sitios(&v.iter().map(|x| x.2.size()).collect::<Vec<_>>());
        self.recuerda();
        for ((id, _, r), d) in v.into_iter().zip(sitios) {
            // Lo que se ha escrito encima de la página se va con ella.
            let encima: Vec<u64> = self.items().iter().filter(|i| i.id != id && !matches!(i.cosa, Cosa::Pagina { .. } | Cosa::Marco { .. }) && r.contains(self.marco(i).center())).map(|i| i.id).collect();
            self.movidos.extend(encima.into_iter().chain([id]).map(|i| (i, o + d - r.min)));
        }
        for (id, d) in std::mem::take(&mut self.movidos) {
            self.mueve_ids(&[id], d);
        }
    }

    // ------------------------------------------------------------ documentos adjuntos
    /// Guarda un archivo en la pizarra y pone su tarjeta.
    pub fn adjunta(&mut self, nombre: &str, b: &[u8], en: Pos2) -> u64 {
        use base64::Engine as _;
        self.recuerda();
        let doc = format!("d{}", self.nuevo_id());
        self.docs.insert(doc.clone(), base64::engine::general_purpose::STANDARD.encode(b).into());
        let nombre: String = crate::exporta::limpio(nombre).chars().take(120).collect();
        let id = self.agrega(Rect::from_min_size(en, vec2(250.0, 74.0)), Cosa::Documento { doc, nombre, peso: b.len() as u64 });
        self.sel = vec![id];
        id
    }
    fn documento(&self, id: u64) -> Option<(String, Vec<u8>)> {
        use base64::Engine as _;
        let Cosa::Documento { doc, nombre, .. } = &self.item(id)?.cosa else { return None };
        let b = base64::engine::general_purpose::STANDARD.decode(self.docs.get(doc)?.as_bytes()).ok()?;
        // Una pizarra puede venir de cualquiera: del nombre sólo vale el final y sin signos raros.
        let n: String = crate::exporta::limpio(nombre).trim_matches(['.', ' ']).chars().take(120).collect();
        Some((if n.is_empty() { "documento".into() } else { n }, b))
    }
    pub fn abre_documento(&mut self, id: u64) {
        let ctx = egui::Context::default();
        let Some((n, b)) = self.documento(id) else { return };
        if !SEGUROS.contains(&extension(&n).as_str()) {
            // Un programa o un guion no se lanza desde aquí: se guarda y que decida quien lo abre.
            self.saca_documento(&ctx, id);
        } else if !sistema::abre(&n, &b) {
            self.aviso = Some((l("No se ha podido abrir", "Couldn't open it").into(), f64::MAX));
        }
    }
    pub fn saca_documento(&mut self, ctx: &egui::Context, id: u64) {
        let Some((n, b)) = self.documento(id) else { return };
        match sistema::guarda(&n, "", "", &b) {
            Guardado::Bien(_) => self.di(ctx, l("Guardado", "Saved")),
            Guardado::Mal => self.di(ctx, l("No se ha podido guardar", "Couldn't save")),
            Guardado::Cancelado => {}
        }
    }
    pub fn panel_documento(&mut self, ui: &mut Ui, id: u64, nombre: &str, peso: u64, t: &Tokens) {
        let mut s = nombre.to_string();
        if kit::campo(ui, ("documento", id), &mut s, l("Nombre", "Name"), false, 0.0).changed() {
            self.recuerda();
            if let Some(Cosa::Documento { nombre, .. }) = self.muta(id).map(|i| &mut i.cosa) {
                *nombre = s.chars().take(120).collect();
            }
        }
        ui.label(egui::RichText::new(format!("{}. {}", crate::marcos::bytes(peso), l("El archivo va dentro de la pizarra.", "The file travels inside the whiteboard."))).font(theme::regular(11.5)).color(t.text_dim));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (ui.available_width() - 4.0) / 2.0;
            if kit::texto(ui, l("Abrir", "Open"), true, w).clicked() {
                self.abre_documento(id);
            }
            if kit::texto(ui, l("Guardar copia…", "Save a copy…"), true, w).clicked() {
                let ctx = ui.ctx().clone();
                self.saca_documento(&ctx, id);
            }
        });
    }

    // ------------------------------------------------------------ preguntas
    /// Reparto de páginas: filas o columnas, cuántas y separación. `true` si cambia.
    pub fn elige_reparto(&mut self, ui: &mut Ui, total: usize) -> bool {
        let antes = self.ajustes.reparto;
        let r = &mut self.ajustes.reparto;
        let lado = (total as f32).sqrt().ceil() as u16;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (ui.available_width() - 12.0) / 4.0;
            for (s, f, n) in [(l("1 columna", "1 column"), false, 1), (l("2 columnas", "2 columns"), false, 2), (l("1 fila", "1 row"), true, 1), (l("Cuadrícula", "Grid"), false, lado.max(1))] {
                if kit::texto(ui, s, r.filas == f && r.n == n, w).clicked() {
                    (r.filas, r.n) = (f, n);
                }
            }
        });
        kit::opciones(ui, &mut r.filas, &[(false, l("Columnas", "Columns")), (true, l("Filas", "Rows"))]);
        kit::fila(ui, if r.filas { l("Cuántas filas", "How many rows") } else { l("Cuántas columnas", "How many columns") }, |ui| ui.add_sized(vec2(64.0, 26.0), egui::DragValue::new(&mut r.n).range(1..=total.max(1) as u16).speed(0.05)));
        kit::fila(ui, l("Separación", "Gap"), |ui| ui.add_sized(vec2(64.0, 26.0), egui::DragValue::new(&mut r.hueco).range(0.0..=2000.0).max_decimals(0)));
        self.ajustes.reparto != antes
    }
    /// Ventanas que esperan una respuesta.
    pub fn preguntas(&mut self, ctx: &egui::Context, t: &Tokens) {
        self.avisos_sesion(ctx, t);
        if self.pregunta.is_some() {
            let mut r = None;
            let m = egui::Modal::new(Id::unique("sin guardar")).frame(kit::marco(t).inner_margin(18)).show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(egui::RichText::new(format!("{} «{}»?", l("¿Guardar los cambios de", "Save the changes to"), self.nombre)).font(theme::semibold(15.0)).color(t.text));
                ui.label(egui::RichText::new(l("Si no la guardas, la pizarra que tienes delante se perderá.", "Otherwise, the whiteboard in front of you will be lost.")).font(theme::regular(12.5)).color(t.text_dim));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (k, s) in [(0, l("Guardar", "Save")), (1, l("No guardar", "Don't save")), (2, l("Cancelar", "Cancel"))] {
                        if kit::texto(ui, s, k == 0, 109.0).clicked() {
                            r = Some(k);
                        }
                    }
                });
            });
            if m.should_close() {
                r = Some(2);
            }
            if let Some(k) = r
                && let Some(q) = self.pregunta.take()
                && (k == 1 || k == 0 && self.guarda(ctx, false))
            {
                self.haz(ctx, q);
            }
        }
        let Some(mut n) = self.pdf_nuevo.take() else { return };
        let mut fin = None;
        let m = egui::Modal::new(Id::unique("pdf nuevo")).frame(kit::marco(t).inner_margin(18)).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.spacing_mut().item_spacing.y = 7.0;
            ui.add(egui::Label::new(egui::RichText::new(&n.nombre).font(theme::semibold(15.0)).color(t.text)).truncate());
            let v = paginas(&n.cuales, n.tam.len());
            kit::fila(ui, &format!("{} {} {}", l("Páginas, de", "Pages, of"), n.tam.len(), ""), |ui| kit::campo(ui, "paginas", &mut n.cuales, l("Todas, o 1-4, 7", "All, or 1-4, 7"), false, 170.0));
            let cuantas = v.as_ref().map_or(0, Vec::len);
            self.elige_reparto(ui, cuantas);
            // Cómo quedará.
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), egui::Sense::hover());
            ui.painter().rect(r, 8.0, t.input, Stroke::new(1.0, t.border), StrokeKind::Inside);
            if let Some(v) = &v {
                let tam: Vec<Vec2> = v.iter().map(|k| n.tam[*k]).collect();
                let sitios = self.ajustes.reparto.sitios(&tam);
                let todo = sitios.iter().zip(&tam).map(|(p, t)| Rect::from_min_size(p.to_pos2(), *t)).reduce(Rect::union).unwrap_or(Rect::ZERO);
                let q = r.shrink(12.0);
                let z = (q.width() / todo.width().max(1.0)).min(q.height() / todo.height().max(1.0)).min(0.14);
                let o = q.center() - todo.size() * z / 2.0;
                for ((k, p), t2) in v.iter().zip(&sitios).zip(&tam) {
                    let c = Rect::from_min_size(o + *p * z, *t2 * z);
                    ui.painter().rect(c, 1.0, t.text.gamma_multiply(0.85), Stroke::new(1.0, t.border_strong), StrokeKind::Inside);
                    if c.width() > 13.0 {
                        ui.painter().text(c.center(), Align2::CENTER_CENTER, k + 1, theme::medium((c.width() * 0.42).clamp(8.0, 15.0)), t.menu);
                    }
                }
            } else {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, l("Esas páginas no existen", "Those pages don't exist"), theme::regular(12.5), t.text_dim);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let w = (ui.available_width() - 12.0) / 3.0;
                if ui.add_enabled_ui(v.is_some(), |ui| kit::texto(ui, l("Colocar", "Place"), true, w)).inner.clicked() {
                    fin = v.clone().map(Some);
                }
                if kit::texto(ui, l("Sólo la tarjeta", "Card only"), false, w).on_hover_text(l("Se adjunta sin enseñar sus páginas", "Attached without showing its pages")).clicked() {
                    fin = Some(None);
                }
                if kit::texto(ui, l("Cancelar", "Cancel"), false, w).clicked() {
                    fin = Some(Some(vec![]));
                }
            });
        });
        match fin {
            Some(Some(v)) if !v.is_empty() => {
                self.pdf(&n.bytes, n.en, &v);
                self.encuadra_sel();
            }
            Some(None) => {
                self.adjunta(&n.nombre, &n.bytes, n.en);
            }
            Some(_) => {}
            None if m.should_close() => {}
            None => self.pdf_nuevo = Some(n),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn se_eligen_las_paginas() {
        assert_eq!(paginas("", 3), Some(vec![0, 1, 2]));
        assert_eq!(paginas("1-2, 5", 6), Some(vec![0, 1, 4]));
        assert_eq!(paginas("4-", 5), Some(vec![3, 4]));
        assert!(["0", "3-2", "9", "x"].iter().all(|s| paginas(s, 5).is_none()));
    }
    #[test]
    fn se_reparten_en_filas_o_en_columnas() {
        let t = vec![vec2(10.0, 20.0); 5];
        let s = |filas, n| Reparto { filas, n, hueco: 1.0 }.sitios(&t);
        assert_eq!(s(false, 1)[4], vec2(0.0, 84.0));
        assert_eq!(s(false, 2)[3], vec2(11.0, 21.0));
        assert_eq!(s(true, 1)[4], vec2(44.0, 0.0));
        assert_eq!(s(true, 2)[3], vec2(11.0, 21.0));
        assert_eq!(s(true, 2)[4], vec2(22.0, 0.0));
    }
    #[test]
    fn un_adjunto_se_guarda_con_un_nombre_inocente() {
        let mut z = Pizarra::default();
        let id = z.adjunta("..\\..\\mal/ido:x.pdf", b"hola", Pos2::ZERO);
        let (n, b) = z.documento(id).unwrap();
        assert!(!n.contains(['\\', '/', ':']) && n.ends_with(".pdf") && b == b"hola", "{n}");
        let a = crate::modelo::lee(&z.serializa().unwrap()).unwrap();
        assert_eq!(a.docs.len(), 1);
    }
}
