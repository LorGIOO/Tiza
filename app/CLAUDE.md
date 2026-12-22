# Tiza

Pizarra infinita de escritorio (egui/eframe, Rust 1.95.0, edición 2024). Nada de procesador de textos: sólo la pizarra. Responder y comentar en español.

## Dónde está cada cosa

- `apps/tiza/src/pizarra.rs`: estado, archivo, cálculo de la capa y órdenes. `lienzo.rs`: dibujo y gestos. `barras.rs`: barra de ventana, herramientas y panel. `kit.rs`: botones, deslizadores y colores.
- `formula.rs`: campo LaTeX y composición del desarrollo. `mates/`: lector de LaTeX, composición y editor montado. `nodos.rs`: cajas con cables. `unidades.rs`: ventana de unidades.
- `grafica.rs`: panel de gráficos; el dibujo está en `crates/plot/src/fig.rs` y `mas.rs`. `hoja.rs`: hojas de cálculo.
- `tiza.rs`, `instrumentos.rs`, `fondo.rs`, `texto.rs`, `pdf.rs`, `exporta.rs`: lo que dice su nombre.
- `../nucleo`: motor simbólico. Sus pruebas están en `src/pruebas.rs`.

## Reglas

- Grises neutros con lienzo `#191919`. Colores sólo desde `theme::Tokens`; ni azul ni verde en la interfaz.
- `:=` no existe: se define con `=`. Palabras clave en inglés, como en Python.
- LaTeX se queda como texto hasta pulsar Intro.
- Resultados en la mayor de las unidades usadas, salvo que se elija otra.
- Textos de la interfaz con `l("español", "English")`.
- Sin `unwrap`, `expect` ni `panic` fuera de las pruebas. `unsafe` prohibido.
- Ningún recurso de terceros sin licencia abierta; cada archivo, una fila en `ATTRIBUTION.md`. No borrar NOTICE ni licencias.
- Nunca `ctx.fonts(…)` dentro de `ctx.fonts_mut(…)`: se queda colgado.

## Comprobar

`../compilar.ps1 test` y `../compilar.ps1 app`. Para ver la interfaz sin abrir ventana, `cargo run -p tiza --example tiro -- guion.jsonl` (el formato está al principio de `examples/tiro.rs`). Todo cambio visible se comprueba con una captura, en oscuro y en claro.
