# Tiza

Pizarra infinita para Windows, Linux, Android y la web (egui/eframe, Rust 1.95.0, edición 2024). Nada de procesador de textos: sólo la pizarra. Responder y comentar en español.

## Dónde está cada cosa

- `apps/tiza/src/pizarra.rs`: estado, archivo, cálculo de la capa y órdenes. `lienzo.rs`: dibujo y gestos. `barras.rs`: barra de ventana, herramientas y panel. `kit.rs`: botones, deslizadores y colores.
- `flechas.rs`: recorrido de los conectores y cómo se doblan. `formula.rs`: campo LaTeX y composición del desarrollo. `mates/`: lector de LaTeX, composición y editor montado. `nodos.rs`: cajas con cables. `unidades.rs`: ventana de unidades.
- `grafica.rs`: panel de gráficos; el dibujo está en `crates/plot/src/fig.rs` y `mas.rs`. `hoja.rs`: hojas de cálculo.
- `parametrica.rs`: SVG y HTML con medidas entre llaves; lee, calcula y compone. `taller.rs`: cómo se ven en la pizarra, su panel y su editor. La app no trae dibujos hechos, por deseo de lorgio: se empieza en blanco; los de `pruebas/` son sólo para los tests. Lo que entra tiene topes (`TOPE`, `copias`, `foto`): no quitarlos.
- `tiza.rs`, `instrumentos.rs`, `fondo.rs`, `texto.rs`, `pdf.rs`, `exporta.rs`: lo que dice su nombre.
- `estudio.rs`: ventana grande de un gráfico. `fuentes.rs` y `crates/datos`: tablas de Excel, CSV, texto y SQLite. `fichas.rs`: descripción, número y etiqueta. `marcos.rs`: marcos y alinear. `importa.rs`: lo que entra de fuera. `atajos.rs`: teclas.
- `foto.rs`: sacar el LaTeX de una imagen. Lee `crates/lector` (red en `modelo/`, limpieza del código en `limpia.rs`) en un hilo; en la web, `web/lector-hilo.js` con `crates/lector-web`, que se descarga aparte.
- `compartida.rs`: pizarra compartida. La red está en `crates/sesion`: sólo por repetidor, sin puertos abiertos. Quien comparte ordena los cambios y comprueba los permisos.
- `sistema.rs`: lo que cambia entre escritorio y navegador. `../web`: la página. `../android`: la misma página dentro de una app.
- `../nucleo`: motor simbólico. Sus pruebas están en `src/pruebas.rs`.

## Reglas

- Grises neutros con lienzo `#191919`. Colores sólo desde `theme::Tokens`; ni azul ni verde en la interfaz.
- `:=` no existe: se define con `=`. Palabras clave en inglés, como en Python.
- LaTeX se queda como texto hasta pulsar Intro.
- Resultados en la mayor de las unidades usadas, salvo que se elija otra.
- Textos de la interfaz con `l("español", "English")`.
- Sin `unwrap`, `expect` ni `panic` fuera de las pruebas. `unsafe` prohibido.
- Ningún recurso de terceros sin licencia abierta; cada archivo, una fila en `ATTRIBUTION.md`. No borrar NOTICE ni licencias.
- Lo que llega de otra persona o de un archivo se comprueba con `modelo::item_de`; nada se cree sin mirar.
- Al cambiar dependencias, `python ../licencias.py`.
- Nunca `ctx.fonts(…)` dentro de `ctx.fonts_mut(…)`: se queda colgado.

## Comprobar

`../compilar.ps1 test` y `../compilar.ps1 app`. Para ver la interfaz sin abrir ventana, `cargo run -p tiza --example tiro -- guion.jsonl` (el formato está al principio de `examples/tiro.rs`). Todo cambio visible se comprueba con una captura, en oscuro y en claro.
