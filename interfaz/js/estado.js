import { invocar, alTrabajo } from "./puente.js";

export const estado = {
  listo: false,
  error: null,
  equipo: null,
  modelos: [],
  trabajos: new Map(),
  voces: [],
  archivos: [],
  historial: [], // audios de Texto a voz, lo más nuevo primero
  novedad: null, // versión más nueva de la app: { version, enlace }
  ajustes: { donde_visual: "auto", token_hf: "", tema: "sistema", bienvenida_vista: true, voces_favoritas: [] },
};

const oyentes = new Set();
let pendiente = false;
export function suscribir(fn) { oyentes.add(fn); }
export function emitir() {
  if (pendiente) return;
  pendiente = true;
  queueMicrotask(() => { pendiente = false; oyentes.forEach((fn) => fn()); });
}

export async function refrescar(...que) {
  const fuentes = {
    equipo: async () => { estado.equipo = await invocar("equipo"); },
    modelos: async () => { estado.modelos = await invocar("biblioteca"); },
    voces: async () => { estado.voces = await invocar("voces"); },
    archivos: async () => { estado.archivos = await invocar("archivos"); },
    ajustes: async () => { estado.ajustes = await invocar("ajustes"); },
    historial: async () => { estado.historial = await invocar("historial_voz"); },
  };
  await Promise.all(que.map((q) => fuentes[q]()));
  emitir();
}

export async function buscarVersion() {
  estado.novedad = await invocar("buscar_version");
  emitir();
  return estado.novedad;
}

const vivo = (t) => t.estado === "en_marcha" || t.estado === "en_cola";
export const trabajosVivos = () => [...estado.trabajos.values()].filter(vivo);
export const estaVivo = (t) => Boolean(t) && vivo(t);
export const descargaDe = (modeloId) => trabajosVivos().find((t) => t.tipo === "descarga" && t.modelo_id === modeloId);

const esperas = new Map();
export function esperarTrabajo(id) {
  const t = estado.trabajos.get(id);
  if (t && !vivo(t)) return Promise.resolve(t);
  return new Promise((ok) => esperas.set(id, ok));
}

export async function iniciar() {
  alTrabajo((t) => {
    const antes = estado.trabajos.get(t.id)?.estado;
    estado.trabajos.set(t.id, t);
    if (!vivo(t) && antes !== t.estado) {
      esperas.get(t.id)?.(t);
      esperas.delete(t.id);
      refrescar(...(t.tipo === "descarga" ? ["modelos", "equipo", "voces"] : ["archivos"])).catch(() => {});
      // Aparte: si el historial falla, lo demás se actualiza igual.
      if (t.tipo === "voz" || t.tipo === "clonar") refrescar("historial").catch(() => {});
    } else if (t.tipo === "descarga" && antes !== t.estado) {
      refrescar("modelos").catch(() => {});
    }
    emitir();
  });
  try {
    await refrescar("equipo", "modelos", "voces", "archivos", "ajustes");
    for (const t of await invocar("trabajos")) if (!estado.trabajos.has(t.id)) estado.trabajos.set(t.id, t);
    estado.listo = true;
    refrescar("historial").catch(() => {});
  } catch (e) {
    estado.error = String(e?.message || e);
  }
  emitir();
}

export const modelosDe = (apartado) => estado.modelos.filter((m) => m.apartado === apartado);
export const modeloPorId = (id) => estado.modelos.find((m) => m.id === id);
export function modeloEnUso(apartado) {
  const lista = modelosDe(apartado);
  return lista.find((m) => m.elegido) || lista.find((m) => m.recomendado && m.instalado)
    || lista.find((m) => m.instalado) || lista.find((m) => m.recomendado) || lista[0] || null;
}

// Bytes por bajar, sin contar dos veces los archivos compartidos ni los ya instalados.
export function bytesPorBajar(modelos) {
  const hechos = new Set(estado.modelos.filter((m) => m.instalado).flatMap((m) => m.archivos.map((a) => a.destino)));
  const vistos = new Set();
  const motores = new Set();
  let total = 0;
  for (const m of modelos) {
    if (!m || m.instalado) continue;
    let propios = 0;
    let nuevos = 0;
    for (const a of m.archivos) {
      propios += a.bytes;
      if (!hechos.has(a.destino) && !vistos.has(a.destino)) { vistos.add(a.destino); nuevos += a.bytes; }
    }
    // Lo que sobra en bytes_total es el motor: se cuenta una vez.
    if (m.bytes_total > propios && !motores.has(m.motor)) { motores.add(m.motor); nuevos += m.bytes_total - propios; }
    total += Math.max(0, nuevos - (m.bytes_descargados || 0));
  }
  return total;
}

export function bytesQueLibera(modelo) {
  const usados = new Set(estado.modelos.filter((m) => m.instalado && m.id !== modelo.id).flatMap((m) => m.archivos.map((a) => a.destino)));
  return modelo.archivos.filter((a) => !usados.has(a.destino)).reduce((s, a) => s + a.bytes, 0);
}
