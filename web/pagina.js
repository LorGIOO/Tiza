// Lo que la pizarra le pide al navegador: recordar el trabajo, descargar archivos y pegar imágenes.
import abre from "./tiza.js";

const espera = document.getElementById("espera");
const mensaje = document.getElementById("mensaje");
const ingles = !(navigator.language || "es").toLowerCase().startsWith("es");
const di = (es, en) => { espera.hidden = false; mensaje.textContent = ingles ? en : es; };
di("Abriendo la pizarra…", "Opening the whiteboard…");
document.documentElement.lang = ingles ? "en" : "es";

// ---- Memoria del navegador. Se lee entera al empezar, porque la pizarra la pide sin esperar.
const memoria = new Map();
const base = await new Promise((bien) => {
  try {
    const p = indexedDB.open("tiza", 1);
    p.onupgradeneeded = () => p.result.createObjectStore("archivos");
    p.onsuccess = () => bien(p.result);
    p.onerror = p.onblocked = () => bien(null);
  } catch { bien(null); }
});
if (base) {
  await new Promise((bien) => {
    const c = base.transaction("archivos").objectStore("archivos").openCursor();
    c.onsuccess = () => {
      if (!c.result) return bien();
      memoria.set(c.result.key, c.result.value);
      c.result.continue();
    };
    c.onerror = () => bien();
  });
  navigator.storage?.persist?.().catch(() => {});
}

// Hace que la pizarra se vuelva a dibujar: quieta, no mira si ha llegado algo.
const despierta = () => window.dispatchEvent(new Event("pageshow"));

// ---- Imágenes pegadas.
let pegada = null;
document.addEventListener("paste", (e) => {
  const f = [...(e.clipboardData?.files ?? [])].find((f) => f.type.startsWith("image/"));
  if (f) f.arrayBuffer().then((b) => { pegada = new Uint8Array(b); despierta(); });
}, true);

// ---- Enlace a una pizarra compartida. Se quita de la barra de direcciones para que no quede en el historial.
let enlace = null;
const mira = () => {
  if (location.hash.length < 40) return;
  enlace = location.hash.slice(1);
  history.replaceState(null, "", location.pathname);
  despierta();
};
mira();
window.addEventListener("hashchange", mira);

// ---- Lápiz de pantalla. Mientras se escribe con él, la mano apoyada no cuenta.
let ultimo = "mouse";
const dedos = new Map();
window.addEventListener("pointerdown", (e) => { ultimo = e.pointerType; }, true);
// Un toque llega además como puntero: se queda sólo uno, o contaría como dos pulsaciones. En Windows, el lápiz no manda toques.
const doble = (e) => e.pointerType === "touch" || (e.pointerType === "pen" && /Android|iPhone|iPad|Macintosh/.test(navigator.userAgent));
if (window.TouchEvent) for (const t of ["pointerdown", "pointerup"]) window.addEventListener(t, (e) => { if (e.target instanceof HTMLCanvasElement && doble(e)) e.stopImmediatePropagation(); }, true);
const filtra = (e) => {
  if (e.mia || !(e.target instanceof HTMLCanvasElement)) return;
  if (e.type === "touchstart") for (const t of e.changedTouches) dedos.set(t.identifier, { es: ultimo, t, fuera: false });
  const es = (t) => dedos.get(t.identifier) ?? { es: "touch", fuera: false };
  const pluma = [...dedos.values()].some((d) => d.es === "pen");
  const manda = (tipo, cambian, quedan) => {
    const n = new TouchEvent(tipo, { bubbles: true, cancelable: true, changedTouches: cambian, touches: quedan, targetTouches: quedan });
    n.mia = true;
    e.target.dispatchEvent(n);
  };
  if (pluma && e.type === "touchstart") {
    const palma = [...dedos.values()].filter((d) => d.es !== "pen" && !d.fuera);
    const antes = palma.filter((d) => ![...e.changedTouches].includes(d.t)).map((d) => d.t);
    palma.forEach((d) => { d.fuera = true; });
    if (antes.length) manda("touchcancel", antes, []);
  }
  const vale = (l) => [...l].filter((t) => !es(t).fuera);
  const [cambian, todos] = [vale(e.changedTouches), vale(e.touches)];
  if (cambian.length !== e.changedTouches.length || todos.length !== e.touches.length) {
    e.stopImmediatePropagation();
    e.preventDefault();
    if (cambian.length) manda(e.type, cambian, todos);
  }
  if (e.type === "touchend" || e.type === "touchcancel") for (const t of e.changedTouches) dedos.delete(t.identifier);
};
if (window.TouchEvent) for (const t of ["touchstart", "touchmove", "touchend", "touchcancel"]) window.addEventListener(t, filtra, { capture: true, passive: false });

// La versión de Android guarda los archivos por su cuenta.
const movil = window.TizaMovil;
if (movil) window.open = (u) => { movil.abre(String(u)); return null; };
// Al tocar un campo se pide el teclado, que en Android no siempre sale solo.
let toque = -1e9;
window.addEventListener("touchend", () => { toque = performance.now(); }, true);
document.addEventListener("focusin", (e) => {
  const campo = e.target;
  if (campo.tagName !== "INPUT" || performance.now() - toque > 900) return;
  setTimeout(() => {
    if (document.activeElement !== campo) return;
    if (movil) movil.teclado(); else navigator.virtualKeyboard?.show();
  }, 60);
});
// ---- Lector de fórmulas: se carga la primera vez que se usa.
let hilo = null;
const leidos = [];
const lee = (n, ancho, alto, puntos) => {
  const llega = (m) => { leidos.push(m); despierta(); };
  if (!hilo) {
    hilo = new Worker(new URL("lector-hilo.js", import.meta.url), { type: "module" });
    hilo.onmessage = (e) => llega(e.data);
    // Si no arranca, se empieza de cero la próxima vez.
    hilo.onerror = () => { hilo = null; llega([lee.ultimo, "mal", 0, ""]); };
  }
  lee.ultimo = n;
  hilo.postMessage({ n, ancho, alto, puntos }, [puntos.buffer]);
};
const en64 = (b) => {
  let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
};
window.tiza = {
  descarga(nombre, b) {
    if (movil) return movil.guarda(nombre, en64(b));
    const u = URL.createObjectURL(new Blob([b]));
    const a = document.createElement("a");
    a.href = u;
    a.download = nombre;
    a.click();
    setTimeout(() => URL.revokeObjectURL(u), 60000);
    return true;
  },
  recuerda(nombre, b) {
    if (!base) return false;
    const copia = new Uint8Array(b);
    memoria.set(nombre, copia);
    base.transaction("archivos", "readwrite").objectStore("archivos").put(copia, nombre);
    return true;
  },
  recordado: (nombre) => memoria.get(nombre) ?? null,
  puntero: () => ultimo,
  tactil: () => matchMedia("(hover: none) and (pointer: coarse)").matches,
  enlace() { const e = enlace; enlace = null; return e; },
  pegada() { const p = pegada; pegada = null; return p; },
  lee,
  leido: () => leidos.shift() ?? null,
  lista(bien) {
    if (bien) espera.hidden = true;
    else di("Este navegador no puede mostrar la pizarra: necesita WebGL. Prueba con otro o actualízalo.", "This browser can't show the whiteboard: it needs WebGL. Try another one or update it.");
  },
};

// Si algo se rompe, el trabajo sigue guardado: basta con volver a cargar.
const roto = () => {
  di("Ha fallado algo. Tu pizarra está guardada: toca para volver a abrirla.", "Something went wrong. Your whiteboard is saved: tap to open it again.");
  espera.style.pointerEvents = "auto";
  espera.style.background = "#191919";
  espera.onclick = () => location.reload();
};
window.addEventListener("error", (e) => { if (e.error instanceof WebAssembly.RuntimeError) roto(); });
window.addEventListener("unhandledrejection", (e) => { if (e.reason instanceof WebAssembly.RuntimeError) roto(); });
document.addEventListener("contextmenu", (e) => e.preventDefault());

try {
  // Se cuenta lo que va llegando: la primera vez puede tardar.
  const r = await fetch(new URL("tiza_bg.wasm", import.meta.url));
  if (!r.ok) throw new Error(String(r.status));
  const total = Number(document.documentElement.dataset.peso);
  let va = 0;
  const cuenta = new TransformStream({
    transform(b, c) {
      va += b.length;
      if (total && !movil) di(`Abriendo la pizarra… ${Math.min(99, Math.floor((va / total) * 100))} %`, `Opening the whiteboard… ${Math.min(99, Math.floor((va / total) * 100))} %`);
      c.enqueue(b);
    },
  });
  await abre({ module_or_path: new Response(r.body.pipeThrough(cuenta), { headers: { "Content-Type": "application/wasm" } }) });
} catch (e) {
  console.error(e);
  if (!(e instanceof WebAssembly.RuntimeError)) di("No se ha podido descargar la pizarra. Comprueba la conexión y vuelve a cargar.", "The whiteboard couldn't be downloaded. Check the connection and reload.");
  else roto();
}
if ("serviceWorker" in navigator && location.protocol === "https:" && !movil) navigator.serviceWorker.register("sw.js").catch(() => {});
