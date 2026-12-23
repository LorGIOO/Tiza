//! Idioma de la interfaz, español o inglés, y cómo se escriben los números.
use std::sync::atomic::{AtomicBool, Ordering};
use strix_plot::fig::{COMA, MILES};
static INGLES: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy)]
pub struct Idioma(bool);
impl Idioma {
    pub fn code(self) -> &'static str {
        if self.0 { "en" } else { "es" }
    }
}
pub fn current() -> Idioma {
    Idioma(INGLES.load(Ordering::Relaxed))
}
/// Coma decimal en vez de punto.
pub fn coma() -> bool {
    COMA.load(Ordering::Relaxed)
}
/// Separador de miles: 0 ninguno, 1 espacio, 2 punto, 3 coma.
pub fn miles() -> u8 {
    MILES.load(Ordering::Relaxed)
}
/// `coma`: 0 la del idioma, 1 coma, 2 punto.
pub fn pon(ingles: bool, coma: u8, miles: u8) {
    INGLES.store(ingles, Ordering::Relaxed);
    COMA.store(if coma == 0 { !ingles } else { coma == 1 }, Ordering::Relaxed);
    MILES.store(miles, Ordering::Relaxed);
}
