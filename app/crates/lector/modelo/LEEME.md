# El lector de fórmulas

`mira.onnx`, `escribe.onnx` y `piezas.txt` salen de [Pix2Text MFR 1.5](https://huggingface.co/breezedeus/pix2text-mfr-1.5), de Breezedeus, publicado con licencia MIT.

`reduce.py` los hace a partir de los archivos originales:

- guarda los pesos en 8 bits, con una escala por salida (de 120 MB a 31 MB);
- vuelve a montar el descodificador para que recuerde lo ya escrito, y así cada pieza cuesta lo mismo.

Para comprobarlo con una carpeta de imágenes: `LEER=<carpeta> cargo test -p lector --release --test lee -- --ignored --nocapture`.

