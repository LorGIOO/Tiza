//! Descripción, número y etiqueta de los objetos, y las citas «@etiqueta» que los nombran.
use crate::formula::igual;
use crate::kit;
use crate::mates::l;
use crate::modelo::{Cosa, Ficha, Item, Rico};
use crate::pizarra::{Edicion, Pizarra};
use crate::theme::{self, Tokens};
use egui::Ui;
use std::collections::HashMap;

/// Números y etiquetas de una capa.
#[derive(Default)]
pub(crate) struct Citas {
    /// Cómo se nombra cada objeto numerado: «(3)», «Figura 2».
    pub numeros: HashMap<u64, String>,
    tags: HashMap<String, (u64, String)>,
}
fn letra(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | ':')
}
/// Deja una etiqueta en letras, cifras, «_» y «:».
pub(crate) fn limpia(s: &str) -> String {
    s.trim().trim_start_matches('@').chars().map(|c| if letra(c) { c } else { '_' }).take(40).collect::<String>().trim_matches('_').to_string()
}
/// Objetos que pueden llevar ficha.
pub(crate) fn vale(c: &Cosa) -> bool {
    !matches!(c, Cosa::Trazo { .. } | Cosa::Conector { .. } | Cosa::Pagina { .. } | Cosa::Texto { .. })
}
fn cambia(s: &str, f: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let mut o = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(i) = resto.find('@') {
        o.push_str(&resto[..i]);
        let cola = &resto[i + 1..];
        let n = cola.find(|c| !letra(c)).unwrap_or(cola.len());
        // El signo final suele ser de la frase y no de la etiqueta: «véase @fuerza:».
        let tag = cola[..n].trim_end_matches(':');
        match f(tag).filter(|_| !tag.is_empty()) {
            Some(x) => o.push_str(&x),
            None => o.push_str(&resto[i..=i + tag.len()]),
        }
        resto = &cola[tag.len()..];
    }
    o + resto
}
impl Pizarra {
    /// Reparte los números en orden de lectura; cada clase de objeto lleva su cuenta.
    pub fn numera(&mut self) {
        let mut v: Vec<&std::sync::Arc<Item>> = self.items().iter().filter(|i| i.ficha.is_some()).collect();
        let mut o = Citas::default();
        if !v.is_empty() {
            v.sort_by(|a, b| self.lectura(a).partial_cmp(&self.lectura(b)).unwrap_or(std::cmp::Ordering::Equal));
            let mut cuenta = [0usize; 4];
            for i in v {
                let Some(f) = &i.ficha else { continue };
                let (k, nombre) = match &i.cosa {
                    Cosa::Mate(_) | Cosa::Nodo(_) => (0, ""),
                    Cosa::Grafica { .. } | Cosa::Imagen { .. } => (1, l("Figura", "Figure")),
                    Cosa::Hoja { .. } => (2, l("Tabla", "Table")),
                    _ => (3, l("N.º", "No.")),
                };
                let numero = if !f.numera {
                    None
                } else if !f.numero.trim().is_empty() {
                    Some(f.numero.trim().to_string())
                } else {
                    cuenta[k] += 1;
                    Some(cuenta[k].to_string())
                };
                let visible = numero.map(|n| if k == 0 { format!("({n})") } else { format!("{nombre} {n}") });
                if let Some(n) = &visible {
                    o.numeros.insert(i.id, n.clone());
                }
                if !f.tag.is_empty() {
                    let s = visible.unwrap_or_else(|| if f.nota.is_empty() { f.tag.clone() } else { f.nota.clone() });
                    o.tags.entry(f.tag.clone()).or_insert((i.id, s));
                }
            }
        }
        self.citas = o;
    }
    /// Fórmula tal como se lee: cada cita, con el número de lo citado.
    pub fn citas_vistas(&self, tex: &str) -> String {
        if !tex.contains('@') || self.citas.tags.is_empty() {
            return tex.into();
        }
        cambia(tex, &mut |t| self.citas.tags.get(t).map(|x| format!("\\text{{{}}}", x.1.replace(['{', '}', '\\', '$'], ""))))
    }
    /// Fórmula lista para calcular: cada cita, con lo que vale lo citado.
    pub fn citas_puestas(&self, tex: &str, prof: u8) -> String {
        if !tex.contains('@') || self.citas.tags.is_empty() || prof > 8 {
            return tex.into();
        }
        cambia(tex, &mut |t| {
            let i = self.item(self.citas.tags.get(t)?.0)?;
            match &i.cosa {
                Cosa::Nodo(n) => (!n.nombre.is_empty()).then(|| n.nombre.clone()),
                Cosa::Mate(f) => {
                    let t = f.tex.trim().trim_end_matches('=').trim();
                    // De una definición, su nombre; de lo demás, la expresión entera.
                    Some(match igual(t, false) {
                        Some(k) => t[..k].trim().to_string(),
                        None => format!("\\left({}\\right)", self.citas_puestas(t, prof + 1)),
                    })
                }
                _ => None,
            }
        })
    }
    pub fn citas_texto(&self, r: &Rico) -> Option<Rico> {
        if !r.texto.contains('@') || self.citas.tags.is_empty() {
            return None;
        }
        let mut o = r.clone();
        // De una en una, para que cada cita conserve el formato de su sitio.
        for t in self.citas.tags.keys() {
            loop {
                let mut hecho = false;
                let s = cambia(&o.texto, &mut |x| {
                    if x == t && !hecho {
                        hecho = true;
                        return self.citas.tags.get(x).map(|x| x.1.replace('@', ""));
                    }
                    None
                });
                if !hecho {
                    break;
                }
                let antes = std::mem::replace(&mut o.texto, s);
                o.sigue(&antes, None);
            }
        }
        (o != *r).then_some(o)
    }
    /// Etiquetas que se pueden citar, con lo que se lee de cada una.
    pub fn etiquetas(&self) -> Vec<(String, String)> {
        let mut v: Vec<_> = self.citas.tags.iter().map(|(k, x)| (k.clone(), x.1.clone())).collect();
        v.sort();
        v
    }
    /// Lista para citar algo desde lo que se está escribiendo.
    pub fn panel_citar(&mut self, ui: &mut Ui) {
        let v = self.etiquetas();
        if v.is_empty() || self.edicion.is_none() {
            return;
        }
        let n: Vec<String> = v.iter().map(|(a, b)| if a == b { format!("@{a}") } else { format!("@{a}   {b}") }).collect();
        let n: Vec<&str> = n.iter().map(String::as_str).collect();
        if let Some(k) = kit::lista(ui, l("Citar…", "Refer to…"), ui.available_width(), &n) {
            let s = format!("@{}", v[k].0);
            let ctx = ui.ctx().clone();
            match &mut self.edicion {
                Some(Edicion::Mate { id, ed, .. }) => ed.mete(&ctx, Self::id_formula(*id), &s),
                Some(Edicion::Texto { id, rango, foco, .. }) => {
                    *foco = true;
                    let (id, (a, b)) = (*id, *rango);
                    if let Some(r) = self.rico_mut(id) {
                        let t: String = r.texto.chars().take(a).chain(s.chars()).chain(r.texto.chars().skip(b)).collect();
                        let antes = std::mem::replace(&mut r.texto, t);
                        r.sigue(&antes, None);
                    }
                }
                None => {}
            }
        }
    }
    /// Descripción, número y etiqueta del objeto elegido.
    pub fn panel_ficha(&mut self, ui: &mut Ui, i: &Item, t: &Tokens) {
        if !vale(&i.cosa) {
            return;
        }
        let mut f = i.ficha.as_deref().cloned().unwrap_or_default();
        let antes = f.clone();
        kit::rotulo(ui, l("Descripción", "Description"));
        kit::campo(ui, ("nota", i.id), &mut f.nota, l("Qué es o de dónde sale", "What it is or where it comes from"), false, 0.0);
        if !f.nota.is_empty() {
            kit::fila(ui, l("Verla en la pizarra", "Show it on the board"), |ui| kit::interruptor(ui, &mut f.ver, "ver"));
        }
        kit::fila(ui, l("Numerar", "Number it"), |ui| {
            kit::interruptor(ui, &mut f.numera, "numerar");
            if f.numera {
                ui.add_space(4.0);
                let auto = self.citas.numeros.get(&i.id).map(|s| s.trim_matches(['(', ')']).rsplit(' ').next().unwrap_or_default().to_string()).unwrap_or_default();
                kit::campo(ui, ("numero", i.id), &mut f.numero, &auto, false, 70.0);
            }
        });
        kit::fila(ui, l("Etiqueta", "Tag"), |ui| {
            let k = ui.scope_id().with(("tag", i.id));
            let mut s = ui.data(|d| d.get_temp::<String>(k)).unwrap_or_else(|| f.tag.clone());
            let e = kit::campo(ui, ("etiqueta", i.id), &mut s, l("momento", "moment"), true, 126.0);
            if e.has_focus() {
                ui.data_mut(|d| d.insert_temp(k, s));
            } else if e.lost_focus() {
                ui.data_mut(|d| d.remove::<String>(k));
                f.tag = limpia(&s);
            }
        });
        if !f.tag.is_empty() {
            let s = format!("@{}", f.tag);
            ui.label(egui::RichText::new(format!("{} {s}", l("Cítala en un texto o en otra fórmula con", "Refer to it from a text or another formula as"))).font(theme::regular(11.5)).color(t.text_dim));
            if kit::texto(ui, l("Copiar la cita", "Copy the reference"), false, ui.available_width()).clicked() {
                ui.ctx().copy_text(s);
            }
        }
        if f != antes {
            self.recuerda();
            if let Some(i) = self.muta(i.id) {
                i.ficha = (f != Ficha::default()).then(|| Box::new(f));
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn las_citas_se_cambian_sin_tocar_lo_demas() {
        let mut f = |t: &str| (t == "M").then(|| "(1)".to_string());
        assert_eq!(cambia("véase @M: y a@b, @M", &mut f), "véase (1): y a@b, (1)");
        assert_eq!(limpia(" @fuerza cortante "), "fuerza_cortante");
    }
}
