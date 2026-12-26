// Qué trabajo tiene cada proyecto. Vive fuera del editor para reengancharse al volver.
import { estado } from "../estado.js";

const trabajos = new Map(); // id del proyecto -> { id, tipo: "generar" | "exportar", antes }
export const exportados = new Map(); // id del proyecto -> { ruta, clonada }

export const trabajoDe = (proyecto) => trabajos.get(proyecto);
export const anotar = (proyecto, datos) => trabajos.set(proyecto, datos);
export const olvidar = (proyecto) => trabajos.delete(proyecto);

// Recién pedido puede que el aviso no haya llegado: cuenta como en la fila.
export function ocupado(proyecto) {
  const mio = trabajos.get(proyecto);
  if (!mio) return false;
  const t = estado.trabajos.get(mio.id);
  return !t || t.estado === "en_marcha" || t.estado === "en_cola";
}

// Qué párrafos pedidos siguen sin audio nuevo, en el orden del proyecto.
export function porHacer(proyecto) {
  const mio = trabajos.get(proyecto.id);
  if (!mio || mio.tipo !== "generar") return [];
  return proyecto.parrafos.filter((p) => mio.antes.has(p.id) && (p.audio?.ruta ?? null) === mio.antes.get(p.id));
}
