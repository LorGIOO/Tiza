//! Fórmulas que se escriben tal como se ven: el árbol, su LaTeX, la composición y el editor, que
//! se usa igual en la pizarra y en los campos de los paneles.
pub(crate) mod arbol;
pub(crate) mod asistente;
pub(crate) mod caja;
pub(crate) mod compone;
pub(crate) mod cursor;
pub(crate) mod grupos;
pub(crate) mod tex;
pub(crate) mod visor;

/// Texto en español o en inglés según el idioma de la interfaz.
pub(crate) fn l(es: &'static str, en: &'static str) -> &'static str {
    if crate::i18n::current().code().starts_with("es") { es } else { en }
}

/// Color de los avisos de error.
pub(crate) const ERROR: egui::Color32 = egui::Color32::from_rgb(214, 48, 49);
