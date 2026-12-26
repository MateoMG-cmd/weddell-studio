// Lo que se puede hacer con un audio de Texto a voz, en las tomas y en el historial.
import { boton, ponerBoton, confirmar, intentar, aviso } from "../componentes.js";
import { estado, refrescar, esperarTrabajo, emitir } from "../estado.js";
import { tamano, MOSTRAR_EN_CARPETA } from "../formato.js";
import { invocar } from "../puente.js";

const hechos = new Map(); // ruta del audio -> ruta de su MP3
const guardando = new Set();
let descarga = null;

export const mostrarEnCarpeta = (ruta) => intentar(() => invocar("mostrar_en_carpeta", { ruta }));

// El conversor de MP3 se descarga una sola vez.
export async function tenerConversor() {
  const conversor = await invocar("mp3_disponible");
  if (conversor.listo) return true;
  if (descarga) return descarga;
  const si = await confirmar({
    titulo: "Falta una descarga única",
    mensaje: `Para guardar en MP3 hay que descargar un conversor de ${tamano(conversor.bytes)}. Se hace una sola vez.`,
    accion: "Descargar",
  });
  if (!si) return false;
  descarga = (async () => {
    const t = await esperarTrabajo(await invocar("descargar_mp3"));
    if (t.estado !== "listo" && t.error) aviso(t.error, "error");
    return t.estado === "listo";
  })().finally(() => { descarga = null; });
  return descarga;
}

async function guardar(ruta) {
  if (guardando.has(ruta)) return;
  guardando.add(ruta);
  emitir();
  await intentar(async () => {
    if (!(await tenerConversor())) return;
    hechos.set(ruta, await invocar("guardar_mp3", { ruta }));
    await Promise.all([refrescar("archivos"), refrescar("historial")]).catch(() => {});
    aviso("Guardado en MP3.");
  });
  guardando.delete(ruta);
  emitir();
}

export function botonMp3(ruta, nombre) {
  let mp3 = null;
  const b = boton("Guardar MP3", { icono: "descargar", onclick: () => (mp3 ? mostrarEnCarpeta(mp3) : guardar(ruta)) });
  b.actualizar = () => {
    const enHistorial = estado.historial.find((a) => a.ruta === ruta);
    mp3 = enHistorial ? enHistorial.mp3 : hechos.get(ruta) || null;
    const ocupado = guardando.has(ruta);
    const etiqueta = ocupado ? "Guardando…" : mp3 ? "Mostrar MP3" : "Guardar MP3";
    ponerBoton(b, etiqueta, mp3 ? "carpeta" : "descargar");
    // Sin `disabled`: el foco se queda en el botón mientras trabaja.
    b.setAttribute("aria-disabled", String(ocupado));
    b.setAttribute("aria-label", `${etiqueta}: ${nombre}`);
    b.title = mp3 ? MOSTRAR_EN_CARPETA : "";
  };
  b.actualizar();
  return b;
}

// Pide confirmación y borra. Devuelve true si se borró.
export async function borrarAudio(ruta, nombre) {
  const si = await confirmar({ titulo: "¿Borrar este audio?", mensaje: `«${nombre}» se borra de tu equipo. No se puede recuperar.`, accion: "Borrar", peligro: true });
  if (!si) return false;
  return Boolean(await intentar(async () => {
    await invocar("borrar_archivo", { ruta });
    hechos.delete(ruta);
    await Promise.all([refrescar("archivos", "equipo"), refrescar("historial")]).catch(() => {});
    return true;
  }));
}
