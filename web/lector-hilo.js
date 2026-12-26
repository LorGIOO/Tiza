// Lee fórmulas en un hilo aparte: la pizarra sigue suave y no carga nada de esto hasta que se usa.
import abre, { Lector } from "./lector.js";

const PARTES = ["lector_bg.wasm", "mira.onnx", "escribe.onnx"];
// Lo que ocupan juntas: con la descarga comprimida el servidor no lo dice bien.
const PESO = 34e6;
let lector = null;
const prepara = async (n) => {
  let va = 0, dicho = -1;
  const partes = await Promise.all(PARTES.map(async (p) => {
    const r = await fetch(new URL(p, import.meta.url));
    if (!r.ok) throw new Error(`${p}: ${r.status}`);
    return r;
  }));
  const [wasm, mira, escribe] = await Promise.all(partes.map(async (r) => {
    const trozos = [];
    for (const l = r.body.getReader(); ;) {
      const { done, value } = await l.read();
      if (done) break;
      trozos.push(value);
      va += value.length;
      const p = Math.min(99, Math.floor((va / PESO) * 100));
      if (p !== dicho) postMessage([n, "baja", (dicho = p), ""]);
    }
    return new Uint8Array(await new Blob(trozos).arrayBuffer());
  }));
  await abre({ module_or_path: wasm });
  return new Lector(mira, escribe);
};
// De uno en uno, y sólo el último: si ha llegado otro, los de antes ya no interesan.
let espera = null, ocupado = false;
onmessage = async ({ data }) => {
  espera = data;
  if (ocupado) return;
  ocupado = true;
  while (espera) {
    const { n, ancho, alto, puntos } = espera;
    espera = null;
    try {
      lector ??= await prepara(n);
      postMessage([n, "lee", 0, ""]);
      const s = lector.lee(puntos, ancho, alto, () => {});
      const c = s.indexOf(" ");
      postMessage(s ? [n, "hecho", Number(s.slice(0, c)), s.slice(c + 1)] : [n, "nada", 0, ""]);
    } catch (e) {
      console.error(e);
      postMessage([n, "mal", 0, ""]);
    }
    // Deja entrar lo que haya llegado mientras tanto.
    await new Promise((r) => setTimeout(r));
  }
  ocupado = false;
};
