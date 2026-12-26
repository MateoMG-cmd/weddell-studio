// Qué voces hay para cada idioma, qué IA las hace hablar, sus muestras y las favoritas.
// La persona elige voz e idioma; el modelo sale de ahí.
import { estado, refrescar, modeloEnUso, modeloPorId, emitir } from "../estado.js";
import { nombreIdioma } from "../formato.js";
import { intentar } from "../componentes.js";
import { invocar } from "../puente.js";

// Muestras que vienen dentro de la app: muestras/<idioma>/<voz sin «pocket-»>.mp3
const INCLUIDAS = {
  es: ["alba", "anna", "azelma", "bill_boerst", "caro_davy", "charles", "eponine", "estelle", "eve", "fantine", "george",
    "giovanni", "jane", "lola", "marius", "mary", "michael", "paul", "peter_yearsley", "stuart_bell", "vera"],
};
const TONOS = { femenina: "Mujer", masculina: "Hombre" };

export const vozPorId = (id) => estado.voces.find((v) => v.id === id);
export const esClonada = (v) => v?.origen === "clonada";
export const tonoDe = (v) => (esClonada(v) ? "Clonada" : TONOS[v?.tono] || "");
export function hablaIdioma(v, idioma) {
  if (!esClonada(v)) return Boolean(v?.modelos?.[idioma]);
  const suyos = modeloEnUso("clonar")?.idiomas;
  return !suyos?.length || suyos.includes(idioma);
}

// Las de un idioma, en el orden del motor; las clonadas al final.
export function vocesPara(idioma) {
  const lista = estado.voces.filter((v) => hablaIdioma(v, idioma));
  return [...lista.filter((v) => !esClonada(v)), ...lista.filter(esClonada)];
}

// [[código, nombre]] de todo lo que se puede hablar, con el español primero. `otro` se añade si falta.
export function idiomasDisponibles(otro) {
  const codigos = new Set(estado.voces.flatMap((v) => Object.keys(v.modelos || {})));
  if (otro) codigos.add(otro);
  if (!codigos.size) codigos.add("es");
  return [...codigos].map((c) => [c, nombreIdioma(c)])
    .sort(([a, x], [b, y]) => (b === "es") - (a === "es") || x.localeCompare(y, "es"));
}

// Sin voz (o con una que ya no existe) cuenta la que el motor pondría por defecto.
export function modeloDeVoz(v, idioma) {
  if (esClonada(v)) return modeloEnUso("clonar");
  const voz = v || vocesPara(idioma).find((x) => !esClonada(x));
  // `modelo_id` es para lo hecho antes: voces que ya no se ofrecen en ese idioma.
  return modeloPorId(voz?.modelos?.[idioma] || voz?.modelo_id) || null;
}

// Si la voz no habla ese idioma, la primera que sí y la línea que lo cuenta.
export function vozQueHabla(id, idioma) {
  const v = vozPorId(id);
  if (v && hablaIdioma(v, idioma)) return { voz: id, frase: "" };
  const nueva = vocesPara(idioma)[0];
  if (!v) return { voz: nueva?.id || "", frase: "" };
  const lengua = nombreIdioma(idioma).toLowerCase();
  return nueva
    ? { voz: nueva.id, frase: `${v.nombre} no habla ${lengua}. Ahora se usa ${nueva.nombre}.` }
    : { voz: "", frase: `${v.nombre} no habla ${lengua}. Se usará la voz por defecto.` };
}

// Para el botón que ofrece descargar lo que falta.
export function queFaltaDe(faltan) {
  if (faltan.length && faltan.every((m) => m.motor === "pocket")) {
    return faltan.length === 1 ? `las voces en ${nombreIdioma(faltan[0].idiomas[0]).toLowerCase()}` : "las voces";
  }
  if (faltan.every((m) => m.apartado === "voz")) return "la IA de voz";
  if (faltan.every((m) => m.apartado === "clonar")) return "la IA para tu voz";
  return "IA";
}

export function muestraIncluida(v, idioma) {
  const nombre = !esClonada(v) && v.id.startsWith("pocket-") ? v.id.slice("pocket-".length) : "";
  return INCLUIDAS[idioma]?.includes(nombre) ? `muestras/${idioma}/${nombre}.mp3` : null;
}
export const peticionMuestra = (v, idioma) => ({ voz: v.id, idioma, modelo_id: modeloDeVoz(v, idioma)?.id });
// La muestra de una clonada es su propia grabación: no necesita ninguna IA.
export const puedeOir = (v, idioma) => Boolean(esClonada(v) || muestraIncluida(v, idioma) || modeloDeVoz(v, idioma)?.instalado);

export const esFavorita = (id) => (estado.ajustes.voces_favoritas || []).includes(id);
export async function alternarFavorita(id) {
  const antes = estado.ajustes.voces_favoritas || [];
  const voces_favoritas = antes.includes(id) ? antes.filter((x) => x !== id) : [...antes, id];
  estado.ajustes = { ...estado.ajustes, voces_favoritas };
  emitir();
  await intentar(() => invocar("guardar_ajustes", { ajustes: estado.ajustes }));
  await intentar(() => refrescar("ajustes"));
}
