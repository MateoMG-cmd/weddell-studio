// Única puerta hacia el núcleo. Sin Tauri, responde el simulador.
const tauri = window.__TAURI__;
export const simulado = !tauri;
const sim = tauri ? null : await import("./simulado.js");

export function invocar(comando, args) {
  return tauri ? tauri.core.invoke(comando, args) : sim.invocar(comando, args);
}

export function alTrabajo(cb) {
  if (tauri) tauri.event.listen("trabajo", (e) => cb(e.payload));
  else sim.alTrabajo(cb);
}

export async function elegirArchivo(filtros) {
  if (!tauri) return sim.elegirArchivo(filtros);
  const r = await tauri.dialog.open({ multiple: false, directory: false, filters: filtros });
  return Array.isArray(r) ? r[0] ?? null : r;
}

export function urlDe(ruta) {
  return tauri ? tauri.core.convertFileSrc(ruta) : sim.urlDe(ruta);
}

// Archivos arrastrados sobre la ventana: cb(tipo, ruta, posición).
export function alSoltar(cb) {
  if (tauri) {
    const escala = () => window.devicePixelRatio || 1;
    const punto = (p) => (p ? { x: p.x / escala(), y: p.y / escala() } : null);
    tauri.event.listen("tauri://drag-over", (e) => cb("encima", null, punto(e.payload.position)));
    tauri.event.listen("tauri://drag-leave", () => cb("fuera", null, null));
    tauri.event.listen("tauri://drag-drop", (e) => cb("soltar", e.payload.paths?.[0] ?? null, punto(e.payload.position)));
    return;
  }
  const punto = (e) => ({ x: e.clientX, y: e.clientY });
  window.addEventListener("dragover", (e) => { e.preventDefault(); cb("encima", null, punto(e)); });
  window.addEventListener("dragleave", (e) => { if (!e.relatedTarget) cb("fuera", null, null); });
  window.addEventListener("drop", (e) => {
    e.preventDefault();
    const archivo = e.dataTransfer?.files?.[0];
    cb("soltar", archivo ? sim.registrarSoltado(archivo.name) : null, punto(e));
  });
}

export async function version() {
  try { return tauri?.app ? await tauri.app.getVersion() : "2.0"; } catch { return "2.0"; }
}
