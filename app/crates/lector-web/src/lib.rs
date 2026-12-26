//! Lo que usa `web/lector-hilo.js`. Va aparte de la pizarra para no hacerla más pesada ni frenarla.
#![cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Lector(lector::Lector);

#[wasm_bindgen]
impl Lector {
    #[wasm_bindgen(constructor)]
    pub fn nuevo(mira: Vec<u8>, escribe: Vec<u8>) -> Result<Lector, JsError> {
        lector::Lector::nuevo(mira, escribe).map(Lector).map_err(|e| JsError::new(&e.to_string()))
    }
    /// Devuelve lo seguro que está y el LaTeX, separados por un espacio. Vacío si no hay nada que leer.
    pub fn lee(&self, rgba: Vec<u8>, ancho: u32, alto: u32, va: &js_sys::Function) -> Result<String, JsError> {
        let img = image::RgbaImage::from_raw(ancho, alto, rgba).ok_or_else(|| JsError::new("medidas"))?;
        let r = self.0.lee(&img, |n| {
            let _ = va.call1(&JsValue::NULL, &JsValue::from(n as u32));
            true
        });
        Ok(r.map_err(|e| JsError::new(&e.to_string()))?.map(|r| format!("{} {}", r.seguro, r.tex)).unwrap_or_default())
    }
}
