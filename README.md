<p align="center"><img src="app/assets/app-icon/icono-256.png" width="112" alt="Logo de Tiza"></p>
<h1 align="center">Tiza</h1>
<p align="center">Una pizarra infinita que calcula, dibuja y representa.</p>
<p align="center"><a href="https://lorgioo.github.io/Tiza/"><b>Abrir la pizarra en el navegador</b></a> · <a href="https://github.com/LorGIOO/Tiza/releases/latest">Descargar para Windows, Linux y Android</a></p>

![Pizarra con el cálculo de una viga, una integral, matrices, una ecuación y dos gráficos](docs/pizarra.png)

Escribes una fórmula donde quieras, pulsas Intro y Tiza la compone. Si acaba en `=`, además la calcula. Los valores que defines sirven para el resto de la pizarra, con sus unidades.

## Usarla

| | |
|---|---|
| **Web** | [lorgioo.github.io/Tiza](https://lorgioo.github.io/Tiza/). No hay que instalar nada ni registrarse, y tu trabajo se queda en tu navegador. |
| **Windows** | Descarga el instalador `Tiza_…_x64-setup.exe` de la [última versión](https://github.com/LorGIOO/Tiza/releases/latest) y ábrelo. Deja Tiza en el menú Inicio y, si quieres, en el escritorio. No pide permisos de administrador. No está firmado, así que Windows puede avisar la primera vez. |
| **Linux** | En la [última versión](https://github.com/LorGIOO/Tiza/releases/latest): `.deb` para Debian y Ubuntu, `.rpm` para Fedora, y `.AppImage` para las demás, que se abre sin instalar. |
| **Android** | [Tiza-android.apk](https://github.com/LorGIOO/Tiza/releases/latest/download/Tiza-android.apk), para Android 10 o posterior. El móvil te pedirá permiso para instalar apps de fuera de la tienda. |

## Qué hace

- **Fórmulas en LaTeX**, con unidades, matrices, ecuaciones, derivadas, integrales y pasos intermedios. Eliges la unidad del resultado, el formato, los decimales y cómo se separan los miles.
- **Descripción, número y etiqueta** en cada fórmula, para citarla desde cualquier texto.
- **Código de una imagen**: pegas la foto o la captura de una fórmula y sale su LaTeX, para copiarlo o seguir con ella en la pizarra.
- **Bloques de programa** con `if`, `elif`, `else`, `for` y `while`, como en Python.
- **Cajas de cálculo** unidas con cables, con deslizadores de rango, paso y decimales a tu medida, y **hojas de cálculo** dentro de la pizarra.
- **Imágenes paramétricas**: un SVG o un HTML que toma sus medidas de las cajas y las fórmulas.
- **41 tipos de gráfico** en dos y tres dimensiones, con una ventana grande para moverlos, medir y rotular. Leen datos de Excel, CSV, texto y bases de datos SQLite.
- **Dibujo a mano** con pluma, tiza y marcador, que también subraya el texto de un PDF, y con regla, escuadra, cartabón, transportador y compás. En la tableta, dibuja el lápiz y el dedo mueve la vista.
- **Marcos** de tamaño A0 a A5, pantalla o el que quieras, y herramientas para alinear y repartir.
- **Capas**: cada una es otra pizarra, con su propio fondo.
- **Pizarra compartida** en directo, entre la web y las apps.
- **Importa** PDF, imágenes, SVG y HTML, adjunta cualquier documento como una tarjeta y **exporta** a SVG, PDF y PNG.

![Gráficos distintos en una pizarra](docs/graficos.png)

## Primeros pasos

1. Pulsa en la pizarra y empieza a escribir.
2. Escribe `q = 12\,kN/m` y pulsa Intro. Haz lo mismo con `L = 6\,m`.
3. Escribe `M = \frac{q L^2}{8} =` y pulsa Intro: sale `54 kN·m`.
4. Cambia `q` y verás cambiar `M`.

Sin el `=` del final, la fórmula se queda como está escrita. Para escribir texto, empieza con comillas.

F1 enseña los atajos de teclado, que se pueden cambiar. Las pizarras se guardan como `.tiza`.

## Imágenes paramétricas

![La sección de una columna conectada a siete deslizadores](docs/parametrica.png)

En la barra, empieza una en blanco o abre un SVG o un HTML tuyo. La de la imagen es sólo una muestra de lo que se puede hacer: la app no trae dibujos hechos. También puedes arrastrar el archivo o pegar su código.

Cada medida es una entrada: conéctale una caja, define una variable con el mismo nombre en la pizarra o deja el valor que trae el dibujo. El panel pone de una vez una caja por cada medida. Con doble clic se abre el editor: pulsas una parte y, donde había un número, escribes `b` o `h/2 - 5`.

En el código, lo que va entre llaves se calcula:

```xml
<svg xmlns="http://www.w3.org/2000/svg">
  <param name="b" value="300 mm"/>
  <param name="n" value="4"/>
  <rect width="{b}" height="{b/2}" fill="none" stroke="currentColor" stroke-width="2"/>
  <circle for="i in 1..n" if="n > 1" cx="{i*b/(n + 1)}" cy="{b/4}" r="8"/>
  <cota x1="0" y1="0" x2="{b}" y2="0" texto="{b}"/>
</svg>
```

- `param` declara una medida con su valor de partida.
- `for` repite un elemento e `if` lo pone sólo cuando se cumple algo.
- `cota` dibuja una cota entre dos puntos.
- Una unidad del dibujo es un milímetro, y se puede cambiar a cm, m o pulgadas.

De un HTML se usa el SVG que lleve dentro. Si no tiene ninguno, se dibujan sus cajas con tamaño, borde, fondo y texto. No se ejecuta su JavaScript ni se cargan archivos o direcciones de fuera.

## Sacar el código de una imagen

![Una fórmula con letra de mano y el código LaTeX que se ha sacado de ella](docs/foto.png)

En la barra, pulsa el recuadro con la x y pega, arrastra o elige una imagen. Tiza compone la fórmula que ha leído debajo de la imagen, para compararlas, y te deja corregir el código, copiarlo o poner la fórmula en la pizarra. Si hay varias fórmulas, rodea la que quieras. Con el botón derecho sobre una imagen o una página de PDF que ya esté en la pizarra se hace lo mismo.

Acierta casi siempre con fórmulas impresas. Con las escritas a mano puede confundir letras parecidas, así que compáralas antes de usarlas. La imagen se lee en tu equipo y no se envía a ningún sitio. En la web, el lector se descarga la primera vez que lo usas (34 MB).

## Compartir una pizarra

El botón de las dos personas, arriba a la derecha, da un enlace para editar y otro que sólo deja mirar. Quien lo abra entra desde el navegador, sin instalar nada, o lo pega en la pizarra de su app. Cada uno ve el puntero de los demás y los cambios al momento. Quien comparte acepta a cada persona, le cambia el permiso o la echa cuando quiera.

Cómo se protege:

- Tu equipo no abre ningún puerto ni aparece en ninguna lista. Los dos extremos salen hacia un repetidor público de [iroh](https://www.iroh.computer/) y se encuentran allí.
- Todo va cifrado de extremo a extremo con TLS 1.3. El repetidor no puede leer la pizarra, aunque sí ve las direcciones IP, la hora y cuánto se envía.
- Cada sesión tiene claves nuevas y el enlace deja de valer al terminarla. Pásalo sólo a quien quieras que entre.
- Los permisos se comprueban en el equipo de quien comparte, no en el de quien mira.

El repetidor es gratuito y no lo mantiene este proyecto, así que puede ir lento o no estar disponible.

## Compilar

Necesitas Rust 1.95.0 para MSVC, Visual Studio Build Tools y el Windows SDK. En PowerShell, desde esta carpeta:

```powershell
./compilar.ps1
```

Deja `Tiza.exe` en esta misma carpeta. `./compilar.ps1 instalador` hace además el instalador, con [NSIS](https://nsis.sourceforge.io/) 3. Para pasar las pruebas, `./compilar.ps1 test`. En Linux, `cargo +1.95.0 build --release -p tiza` desde `app`; los paquetes que hacen falta están en [publica.yml](.github/workflows/publica.yml).

La web se hace con `bash web/compila.sh <carpeta>` y se publica sola con cada cambio. La app de Android, con `python android/compila.py`, a partir de la web ya hecha.

| Carpeta | Contenido |
|---|---|
| `app/apps/tiza` | La aplicación |
| `app/crates/plot`, `app/crates/calc` | Los gráficos y las hojas de cálculo |
| `app/crates/datos`, `app/crates/sesion` | La lectura de datos y las pizarras compartidas |
| `app/crates/lector`, `app/crates/lector-web` | El lector de fórmulas en imágenes |
| `web`, `android` | La página y la app de Android |
| `instalador` | El instalador de Windows y los paquetes de Linux |
| `nucleo` | El motor de cálculo |
| `calculo`, `gridcraft-main`, `egui-…`, `winit-…` | Bibliotecas de las que depende |

## Licencia y créditos

El código es MIT o Apache 2.0, a tu elección ([MIT](app/LICENSE-MIT), [Apache 2.0](app/LICENSE-APACHE)), salvo `calculo`, que es sólo Apache 2.0.

Tiza deriva de [Strix](https://github.com/nabre/strix), que a su vez deriva de [WordCraft](https://github.com/storytold/wordcraft), y usa partes de [mathr](https://github.com/yingkitw/mathr). Los detalles están en [CREDITOS.txt](CREDITOS.txt), [NOTICE](app/NOTICE) y [ATTRIBUTION.md](app/ATTRIBUTION.md), y las licencias de todas las bibliotecas, en [LICENCIAS.txt](LICENCIAS.txt).
