//! Idioma de la interfaz: español o inglés.
use std::sync::atomic::{AtomicBool, Ordering};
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
pub fn pon(ingles: bool) {
    INGLES.store(ingles, Ordering::Relaxed);
    strix_plot::fig::COMA.store(!ingles, Ordering::Relaxed);
}
