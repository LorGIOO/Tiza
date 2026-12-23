//! Acciones de la app y las teclas que las lanzan, que cada uno puede cambiar.
use crate::kit;
use crate::mates::l;
use crate::modelo::{Cosa, Tinta};
use crate::pizarra::{Modo, Pizarra};
use crate::theme::{self, Tokens};
use egui::{Align2, Key, Modifiers, vec2};

/// Clave, nombre en español y en inglés, y teclas de fábrica.
type Accion = (&'static str, &'static str, &'static str, &'static str);
const GRUPOS: &[(&str, &str, &[Accion])] = &[
    (
        "Herramientas",
        "Tools",
        &[
            ("elige", "Seleccionar y escribir", "Select and type", "Alt+V"),
            ("mano", "Mover la vista", "Pan", "Alt+H"),
            ("lazo", "Seleccionar rodeando", "Lasso select", "Alt+Q"),
            ("marco", "Marco", "Frame", "Alt+M"),
            ("lapiz1", "Lápiz 1", "Pen 1", "Alt+1"),
            ("lapiz2", "Lápiz 2", "Pen 2", "Alt+2"),
            ("lapiz3", "Lápiz 3", "Pen 3", "Alt+3"),
            ("lapiz4", "Lápiz 4", "Pen 4", "Alt+4"),
            ("lapiz5", "Lápiz 5", "Pen 5", "Alt+5"),
            ("subraya", "Marcador", "Marker", "Alt+K"),
            ("goma", "Goma", "Eraser", "Alt+E"),
            ("laser", "Puntero láser", "Laser pointer", "Alt+P"),
            ("regla", "Regla", "Ruler", "Alt+R"),
            ("mate", "Fórmula", "Formula", "Alt+F"),
            ("texto", "Texto", "Text", "Alt+T"),
            ("nota", "Nota", "Sticky note", "Alt+N"),
            ("rectangulo", "Rectángulo", "Rectangle", "Alt+B"),
            ("elipse", "Elipse", "Ellipse", "Alt+O"),
            ("conecta", "Conector", "Connector", "Alt+C"),
            ("hoja", "Hoja de cálculo", "Spreadsheet", "Alt+S"),
            ("grafica", "Gráfico", "Plot", "Alt+G"),
            ("importa", "Importar un archivo", "Import a file", "Alt+I"),
        ],
    ),
    (
        "Archivo",
        "File",
        &[
            ("abre", "Abrir", "Open", "Ctrl+O"),
            ("guarda", "Guardar", "Save", "Ctrl+S"),
            ("guarda_como", "Guardar como", "Save as", "Ctrl+Shift+S"),
            ("capa", "Capa nueva", "New layer", "Ctrl+T"),
            ("capa_ant", "Capa anterior", "Previous layer", "PageUp"),
            ("capa_sig", "Capa siguiente", "Next layer", "PageDown"),
        ],
    ),
    (
        "Editar",
        "Edit",
        &[
            ("deshace", "Deshacer", "Undo", "Ctrl+Z"),
            ("rehace", "Rehacer", "Redo", "Ctrl+Y"),
            ("todo", "Seleccionar todo", "Select all", "Ctrl+A"),
            ("duplica", "Duplicar", "Duplicate", "Ctrl+D"),
            ("enmarca", "Meter en un marco", "Wrap in a frame", "Ctrl+G"),
            ("delante", "Traer al frente", "Bring to front", "Ctrl+Up"),
            ("detras", "Enviar al fondo", "Send to back", "Ctrl+Down"),
            ("fija", "Fijar o soltar", "Lock or unlock", "Ctrl+L"),
        ],
    ),
    (
        "Alinear",
        "Align",
        &[
            ("al_izq", "A la izquierda", "Left", "Alt+Left"),
            ("al_der", "A la derecha", "Right", "Alt+Right"),
            ("al_arriba", "Arriba", "Top", "Alt+Up"),
            ("al_abajo", "Abajo", "Bottom", "Alt+Down"),
            ("al_centro", "Centro horizontal", "Horizontal centre", "Alt+Shift+Left"),
            ("al_medio", "Centro vertical", "Vertical centre", "Alt+Shift+Up"),
            ("reparte_x", "Repartir a lo ancho", "Distribute across", "Alt+Shift+Right"),
            ("reparte_y", "Repartir a lo alto", "Distribute down", "Alt+Shift+Down"),
            ("cuadricula", "Ordenar en cuadrícula", "Tidy up in a grid", "Alt+Shift+G"),
        ],
    ),
    (
        "Vista",
        "View",
        &[
            ("acerca", "Acercar", "Zoom in", "Ctrl+Plus"),
            ("aleja", "Alejar", "Zoom out", "Ctrl+Minus"),
            ("real", "Tamaño real", "Actual size", "Ctrl+0"),
            ("encuadra", "Ver todo", "Fit everything", "Ctrl+1"),
            ("encuadra_sel", "Ver lo elegido", "Fit the selection", "Ctrl+2"),
            ("panel", "Panel de propiedades", "Properties panel", "Ctrl+P"),
            ("unidades", "Unidades", "Units", "Ctrl+U"),
            ("completa", "Pantalla completa", "Full screen", "F11"),
            ("ayuda", "Atajos de teclado", "Keyboard shortcuts", "F1"),
        ],
    ),
];
fn acciones() -> impl Iterator<Item = &'static Accion> {
    GRUPOS.iter().flat_map(|g| g.2)
}
/// Combinación escrita como «Ctrl+Shift+S».
fn escribe(k: Key, m: Modifiers) -> String {
    let mut o = String::new();
    for (si, s) in [(m.command || m.ctrl, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
        if si {
            o += s;
        }
    }
    o + k.name()
}
/// Cómo se le enseña al usuario.
fn bonita(s: &str) -> String {
    let s = s.replace("PageUp", l("Re Pág", "Page Up")).replace("PageDown", l("Av Pág", "Page Down")).replace("Plus", "+").replace("Minus", "−").replace("Equals", "=");
    s.split_inclusive('+').map(|p| if p == "Shift+" { l("Mayús+", "Shift+") } else { p }).collect::<String>().replace("Left", "←").replace("Right", "→").replace("Up", "↑").replace("Down", "↓")
}
impl Pizarra {
    fn teclas(&self, id: &str) -> &str {
        self.ajustes.atajos.get(id).map(String::as_str).or_else(|| acciones().find(|a| a.0 == id).map(|a| a.3)).unwrap_or_default()
    }
    /// Teclas de una acción, para los menús.
    pub fn atajo(&self, id: &str) -> String {
        bonita(self.teclas(id))
    }
    /// Rótulo de ayuda de un botón, con su atajo detrás.
    pub fn con_atajo(&self, s: &str, id: &str) -> String {
        let a = self.atajo(id);
        if a.is_empty() { s.into() } else { format!("{s}  ({a})") }
    }
    fn accion_de(&self, k: Key, m: Modifiers) -> Option<&'static str> {
        // El teclado numérico y las distribuciones sin «+» suelto mandan «=» por «+».
        let s = escribe(if k == Key::Equals && m.command { Key::Plus } else { k }, m);
        acciones().find(|a| self.teclas(a.0) == s).map(|a| a.0)
    }
    /// Lanza lo que toque por las teclas de este fotograma. Escribiendo sólo valen guardar y abrir.
    pub fn atiende_atajos(&mut self, ctx: &egui::Context, escribiendo: bool) {
        if self.atajo_nuevo.is_some() {
            return;
        }
        let v: Vec<(Key, Modifiers)> = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Key { key, pressed: true, modifiers, .. } = e { Some((*key, *modifiers)) } else { None }).collect());
        for (k, m) in v {
            let Some(id) = self.accion_de(k, m) else { continue };
            if escribiendo && !matches!(id, "guarda" | "guarda_como" | "abre") {
                continue;
            }
            // Una tecla suelta es de lo que se escribe si ya se ha elegido dónde.
            let suelta = !m.command && !m.ctrl && !m.alt && k.name().chars().count() == 1;
            if suelta && self.cruz.is_some() {
                continue;
            }
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key, .. } if *key == k) && !(matches!(e, egui::Event::Text(_)) && (suelta || m.alt))));
            self.accion(ctx, id);
        }
    }
    pub fn accion(&mut self, ctx: &egui::Context, id: &str) {
        let centro = self.libre.center();
        let herramienta = |z: &mut Pizarra, m: Modo| {
            if z.modo != m {
                z.elige(m);
            }
        };
        match id {
            "elige" => {
                self.elige(Modo::Elige);
                self.modo = Modo::Elige;
            }
            "mano" => herramienta(self, Modo::Mano),
            "lazo" => herramienta(self, Modo::Lazo),
            "marco" => {
                herramienta(self, Modo::Marco);
                self.pon_panel(true);
            }
            "lapiz1" | "lapiz2" | "lapiz3" | "lapiz4" | "lapiz5" => {
                let k = usize::from(id.as_bytes()[5] - b'1');
                if k < self.ajustes.lapices.len() {
                    herramienta(self, Modo::Lapiz(k));
                }
            }
            "subraya" => {
                if let Some(k) = self.ajustes.lapices.iter().position(|x| x.0 == Tinta::Marcador) {
                    herramienta(self, Modo::Lapiz(k));
                }
            }
            "goma" => herramienta(self, Modo::Goma),
            "laser" => herramienta(self, Modo::Laser),
            "regla" => self.regla = if self.regla.is_some() { None } else { Some(crate::instrumentos::Regla::nueva(0, self.cam().de(centro))) },
            "mate" => herramienta(self, Modo::Mate),
            "texto" => herramienta(self, Modo::Texto),
            "nota" => herramienta(self, Modo::Nota),
            "rectangulo" => herramienta(self, Modo::Forma(0)),
            "elipse" => herramienta(self, Modo::Forma(2)),
            "conecta" => herramienta(self, Modo::Conecta),
            "hoja" => self.nueva_hoja(),
            "grafica" => self.nuevo_grafico(),
            "importa" => self.elige_archivo(ctx),
            "abre" => self.antes_de(ctx, crate::importa::Luego::Abre),
            "guarda" => {
                self.guarda(ctx, false);
            }
            "guarda_como" => {
                self.guarda(ctx, true);
            }
            "capa" => self.nueva_capa(),
            "capa_ant" => self.cambia_capa(self.activa.saturating_sub(1)),
            "capa_sig" => self.cambia_capa((self.activa + 1).min(self.capas.len() - 1)),
            "deshace" => self.deshace(false),
            "rehace" => self.deshace(true),
            "todo" => self.sel = self.items().iter().filter(|i| !i.fijo).map(|i| i.id).collect(),
            "duplica" => {
                self.copia();
                let v = self.copiado.clone();
                self.duplica(v, vec2(24.0, 24.0));
            }
            "enmarca" => self.enmarca(),
            "delante" | "detras" if !self.sel.is_empty() => self.ordena(id == "delante"),
            "fija" if !self.sel.is_empty() => {
                let f = self.sel.iter().any(|i| self.item(*i).is_some_and(|i| !i.fijo));
                self.cambia(|x| x.fijo = f);
            }
            "al_izq" | "al_der" | "al_arriba" | "al_abajo" | "al_centro" | "al_medio" => self.alinea(id),
            "reparte_x" => self.reparte(0, None),
            "reparte_y" => self.reparte(1, None),
            "cuadricula" => self.cuadricula(),
            "acerca" => self.acerca(1.2, centro),
            "aleja" => self.acerca(1.0 / 1.2, centro),
            "real" => self.acerca(1.0 / self.capa().zoom, centro),
            "encuadra" => self.encuadra(),
            "encuadra_sel" => {
                let r = self.caja_sel();
                if r.is_some() {
                    self.encuadra_en(r, 4.0);
                }
            }
            "panel" => self.pon_panel(!self.panel_abierto()),
            "unidades" => self.unidades.abierta = !self.unidades.abierta,
            "completa" => {
                let ya = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!ya));
            }
            "ayuda" => self.ayuda = !self.ayuda,
            _ => {}
        }
    }
    /// Ventana con todos los atajos: un clic en las teclas permite cambiarlas.
    pub fn muestra_ayuda(&mut self, ctx: &egui::Context, t: &Tokens) {
        if !self.ayuda {
            self.atajo_nuevo = None;
            return;
        }
        // La tecla que se acaba de pulsar para la acción elegida.
        if let Some(id) = self.atajo_nuevo {
            let e = ctx.input_mut(|i| {
                let k = i.events.iter().find_map(|e| if let egui::Event::Key { key, pressed: true, modifiers, .. } = e { Some((*key, *modifiers)) } else { None });
                i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)));
                k
            });
            if let Some((k, m)) = e {
                self.atajo_nuevo = None;
                match k {
                    Key::Escape => {}
                    Key::Backspace | Key::Delete => {
                        self.ajustes.atajos.insert(id.into(), String::new());
                    }
                    _ => {
                        let s = escribe(k, m);
                        // Unas mismas teclas no pueden hacer dos cosas: se las queda la última.
                        let otras: Vec<&str> = acciones().map(|a| a.0).filter(|a| *a != id && self.teclas(a) == s).collect();
                        for o in otras {
                            self.ajustes.atajos.insert(o.into(), String::new());
                        }
                        self.ajustes.atajos.insert(id.into(), s);
                    }
                }
            }
        }
        let mut abierta = true;
        let alto = (self.vista.height() - 150.0).clamp(200.0, 620.0);
        egui::Window::new(l("Atajos de teclado", "Keyboard shortcuts")).frame(kit::marco(t).inner_margin(16)).open(&mut abierta).collapsible(false).resizable(false).pivot(Align2::CENTER_CENTER).default_pos(self.libre.center()).show(ctx, |ui| {
            ui.set_width(430.0);
            egui::ScrollArea::vertical().max_height(alto).auto_shrink([false, true]).show(ui, |ui| {
                ui.set_width(414.0);
                ui.label(egui::RichText::new(l("Haz clic en unas teclas para cambiarlas. Con Retroceso se quita el atajo.", "Click any keys to change them. Backspace removes the shortcut.")).font(theme::regular(12.0)).color(t.text_dim));
                for (es, en, v) in GRUPOS {
                    kit::rotulo(ui, l(es, en));
                    for a in *v {
                        kit::fila(ui, l(a.1, a.2), |ui| {
                            let pide = self.atajo_nuevo == Some(a.0);
                            let s = if pide { l("Pulsa las teclas…", "Press the keys…").to_string() } else { self.atajo(a.0) };
                            if kit::tecla(ui, a.0, if s.is_empty() { "—" } else { &s }, pide).clicked() {
                                self.atajo_nuevo = if pide { None } else { Some(a.0) };
                            }
                        });
                    }
                }
                kit::rotulo(ui, l("Siempre", "Always"));
                for (k, s) in [
                    ("\"", l("Texto donde está la cruz", "Text at the cross")),
                    (l("Intro", "Enter"), l("Calcula y sigue debajo", "Calculates and moves below")),
                    (l("Mayús + Intro", "Shift + Enter"), l("Otra línea, para if, for y while", "New line, for if, for and while")),
                    (l("Tabulador", "Tab"), l("Completa la orden o salta al hueco siguiente", "Completes the command or jumps to the next gap")),
                    (l("Rueda", "Wheel"), l("Acerca y aleja", "Zooms")),
                    (l("Espacio y arrastrar", "Space-drag"), l("Mueve la vista", "Pans")),
                    (l("Mayús al dibujar", "Shift while drawing"), l("Línea recta", "Straight line")),
                    (l("Alt y arrastrar", "Alt-drag"), l("Copia el objeto, o gira el gráfico", "Copies the item, or turns the plot")),
                    ("Ctrl + V", l("Pega imágenes, tablas, LaTeX o texto", "Pastes images, tables, LaTeX or text")),
                ] {
                    kit::fila(ui, s, |ui| ui.label(egui::RichText::new(k).font(theme::medium(12.0))));
                }
            });
            ui.add_space(8.0);
            if !self.ajustes.atajos.is_empty() && kit::texto(ui, l("Volver a los de fábrica", "Restore the defaults"), false, ui.available_width()).clicked() {
                self.ajustes.atajos.clear();
                self.atajo_nuevo = None;
            }
        });
        self.ayuda = abierta;
    }
    pub fn nueva_hoja(&mut self) {
        let id = self.nuevo_grande(Cosa::Hoja { libro: Self::libro_vacio() }, vec2(420.0, 240.0));
        self.edita(id);
    }
    pub fn nuevo_grafico(&mut self) {
        self.nuevo_grande(Cosa::Grafica { fig: strix_plot::fig::Fig::de(strix_plot::fig::Tipo::Funcion) }, vec2(460.0, 310.0));
        self.pon_panel(true);
        self.panel.foco = true;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn no_hay_dos_acciones_con_las_mismas_teclas() {
        let mut vistas = std::collections::HashSet::new();
        for a in acciones() {
            assert!(vistas.insert(a.3), "{} {}", a.0, a.3);
            let k = a.3.rsplit('+').next().unwrap();
            assert!(Key::from_name(k).is_some_and(|x| x.name() == k), "{k}");
        }
    }
    #[test]
    fn se_cambian_y_se_quitan() {
        let mut z = Pizarra::default();
        let ctrl = Modifiers { command: true, ctrl: true, ..Default::default() };
        assert_eq!(z.accion_de(Key::S, ctrl), Some("guarda"));
        z.ajustes.atajos.insert("goma".into(), "Ctrl+S".into());
        z.ajustes.atajos.insert("guarda".into(), String::new());
        assert_eq!(z.accion_de(Key::S, ctrl), Some("goma"));
        assert_eq!(z.accion_de(Key::E, Modifiers::ALT), None);
    }
}
