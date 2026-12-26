// Exportar el proyecto a un solo audio y mostrar lo que salió.
import { el, boton, segmentos, dialogo, confirmar, nota, reproductor, intentar } from "../componentes.js";
import { MOSTRAR_EN_CARPETA, nombreDe } from "../formato.js";
import { invocar } from "../puente.js";
import { tenerConversor, mostrarEnCarpeta } from "../voz/acciones.js";

// Si faltan párrafos, lo dice. Devuelve true si la persona pide generarlos.
export function explicarPendientes(cuantos) {
  return confirmar({
    titulo: "Todavía no se puede exportar",
    mensaje: cuantos === 1 ? "Falta 1 párrafo por generar." : `Faltan ${cuantos} párrafos por generar.`,
    accion: cuantos === 1 ? "Generarlo ahora" : "Generarlos ahora",
  });
}

export function elegirFormato() {
  return new Promise((ok) => {
    let formato = null;
    const opciones = segmentos("Formato", [["wav", "WAV (máxima calidad)"], ["mp3", "MP3 (ocupa menos)"]], "wav");
    const si = boton("Exportar", { clase: "primario", onclick: () => { formato = opciones.valor(); d.close(); } });
    const d = dialogo("Exportar audio", opciones, [boton("Cancelar", { onclick: () => d.close() }), si]);
    d.addEventListener("close", () => ok(formato));
  });
}

// Pide el formato, baja el conversor si hace falta y devuelve { formato } o null.
export async function prepararExportacion() {
  const formato = await elegirFormato();
  if (!formato) return null;
  if (formato === "mp3" && !(await intentar(tenerConversor))) return null;
  return formato;
}

export const pedirExportacion = (id, formato) => invocar("exportar_proyecto", { id, formato });

export function panelExportado({ ruta, clonada }, alCerrar) {
  const audio = reproductor(ruta);
  if (clonada) audio.querySelector(".etiqueta-clon")?.remove(); // el aviso de abajo ya lo dice
  const nodo = el("div", { class: "exportado" },
    el("div", { class: "exportado-cabeza" }, el("h2", { text: "Audio exportado", tabindex: "-1" }), el("span", { class: "ayuda", text: nombreDe(ruta) })),
    clonada ? nota("Contiene una voz clonada con IA", "aviso") : null,
    audio,
    el("div", { class: "acciones" },
      boton(MOSTRAR_EN_CARPETA, { icono: "carpeta", onclick: () => mostrarEnCarpeta(ruta) }),
      boton("Cerrar", { clase: "discreto", onclick: () => { audio.audio.pause(); alCerrar(); } })));
  nodo.pausar = () => audio.audio.pause();
  return nodo;
}
