//! Motor de cálculo de la app: álgebra simbólica exacta, números con unidades, matrices,
//! condicionales, ecuaciones y programas. Lee la notación escrita (LaTeX o lineal) y devuelve
//! los resultados también en LaTeX, para que lo que se ve sea lo que se calcula.
pub mod analisis;
pub mod expr;
pub mod funciones;
pub mod hoja;
pub mod lector;
pub mod matriz;
pub mod numerico;
pub mod polinomio;
mod python;
pub mod resolver;
pub mod tex;
pub mod unidades;

pub use expr::{E, Op, R};
pub use hoja::{Formato, Hoja, Pide, Salida, Tipo};
pub use python::es_bloque;
pub use tex::{Miles, Modo};

#[cfg(test)]
mod pruebas;
