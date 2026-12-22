<p align="center"><img src="app/assets/app-icon/icono-256.png" width="112" alt="Logo de Tiza"></p>
<h1 align="center">Tiza</h1>
<p align="center">Una pizarra infinita para Windows que calcula, dibuja y representa.</p>

![Pizarra con el cálculo de una viga, una integral, matrices, una ecuación y dos gráficos](docs/pizarra.png)

Escribes una fórmula donde quieras, pulsas Intro y Tiza la compone y la calcula. Los valores que defines sirven para el resto de la pizarra, con sus unidades.

## Descargar

Baja el zip de la [última versión](https://github.com/LorGIOO/Tiza/releases/latest), descomprímelo y abre `Tiza.exe`. No hay instalador. Hace falta Windows de 64 bits.

El programa no está firmado, así que Windows puede avisar la primera vez que lo abras.

## Qué hace

- **Fórmulas en LaTeX**, con unidades, matrices, ecuaciones, derivadas, integrales y pasos intermedios. Eliges la unidad del resultado, el formato y los decimales.
- **Bloques de programa** con `if`, `elif`, `else`, `for` y `while`, como en Python.
- **Cajas de cálculo** unidas con cables: datos, deslizadores, condiciones, conversiones, comprobaciones y gráficos.
- **Hojas de cálculo** dentro de la pizarra, con acceso a sus variables.
- **29 tipos de gráfico** en dos y tres dimensiones.
- **Dibujo a mano** con pluma, marcador y tiza, y con regla, escuadra, cartabón, transportador y compás.
- **Capas**: cada una es otra pizarra, con su propio fondo.
- **Importa** PDF e imágenes, y **exporta** a SVG, PDF y PNG.

![Veinte gráficos distintos en una pizarra](docs/graficos.png)

## Primeros pasos

1. Pulsa en la pizarra y empieza a escribir.
2. Escribe `q = 12\,kN/m` y pulsa Intro. Haz lo mismo con `L = 6\,m`.
3. Escribe `M = \frac{q L^2}{8}` y pulsa Intro: sale `54 kN·m`.
4. Cambia `q` y verás cambiar `M`.

Si acabas con un `=`, como en `K^{-1} =`, te da el resultado. Una ecuación como `x^2-5x+6=0` se resuelve sola.

F1 enseña los atajos de teclado. Las pizarras se guardan como `.tiza`.

## Compilar

Necesitas Rust 1.95.0 para MSVC, Visual Studio Build Tools y el Windows SDK. En PowerShell, desde esta carpeta:

```powershell
./compilar.ps1
```

Deja `Tiza.exe` en esta misma carpeta. Para pasar las pruebas, `./compilar.ps1 test`.

| Carpeta | Contenido |
|---|---|
| `app/apps/tiza` | La aplicación |
| `app/crates/plot`, `app/crates/calc` | Los gráficos y las hojas de cálculo |
| `nucleo` | El motor de cálculo |
| `calculo`, `gridcraft-main`, `egui-…`, `winit-…` | Bibliotecas de las que depende |

## Licencia y créditos

El código es MIT o Apache 2.0, a tu elección ([MIT](app/LICENSE-MIT), [Apache 2.0](app/LICENSE-APACHE)), salvo `calculo`, que es sólo Apache 2.0.

Tiza deriva de [Strix](https://github.com/nabre/strix), que a su vez deriva de [WordCraft](https://github.com/storytold/wordcraft), y usa partes de [mathr](https://github.com/yingkitw/mathr). Los detalles están en [CREDITOS.txt](CREDITOS.txt), [NOTICE](app/NOTICE) y [ATTRIBUTION.md](app/ATTRIBUTION.md).
