// Las reglas de un proyecto, sin pantalla: estados, cuentas y cambios en los párrafos.
import { estado } from "../estado.js";

export const LIMITE_LETRAS = 200000;
export const LIMITE_PARRAFOS = 2000;

export const vozDe = (id) => estado.voces.find((v) => v.id === id);
export const esClonada = (id) => vozDe(id)?.origen === "clonada";

// vacio | falta | cambio | listo. Con voz clonada la velocidad no cuenta.
export function estadoDe(p, idioma) {
  const dicho = p.texto.trim();
  if (!dicho) return "vacio";
  const a = p.audio;
  if (!a) return "falta";
  const igual = a.texto.trim() === dicho && a.voz === p.voz && a.idioma === idioma
    && (esClonada(p.voz) || Math.abs(a.velocidad - p.velocidad) < 0.001);
  return igual ? "listo" : "cambio";
}

export function cuentas(proyecto) {
  const c = { listos: 0, total: 0, pendientes: [], letras: 0 };
  for (const p of proyecto.parrafos) {
    c.letras += p.texto.length;
    const e = estadoDe(p, proyecto.idioma);
    if (e === "vacio") continue;
    c.total++;
    if (e === "listo") c.listos++;
    else c.pendientes.push(p);
  }
  return c;
}

// El motor es el dueño del audio: de sus respuestas no se toma nada más.
export function copiarAudios(proyecto, respuesta) {
  const audios = new Map(respuesta.parrafos.map((p) => [p.id, p.audio]));
  for (const p of proyecto.parrafos) if (audios.has(p.id)) p.audio = audios.get(p.id);
}

export const nuevoParrafo = (voz, velocidad = 1, texto = "") => ({ id: crypto.randomUUID(), texto, voz, velocidad, audio: null });

// Devuelve false si el cursor no deja texto a los dos lados.
export function dividir(lista, i, posicion) {
  const p = lista[i];
  const antes = p.texto.slice(0, posicion).trimEnd();
  const despues = p.texto.slice(posicion).trimStart();
  if (!antes || !despues) return false;
  p.texto = antes;
  lista.splice(i + 1, 0, nuevoParrafo(p.voz, p.velocidad, despues));
  return true;
}

// Une el párrafo i con el siguiente y devuelve dónde quedó la costura.
export function unir(lista, i) {
  const a = lista[i];
  const [b] = lista.splice(i + 1, 1);
  const antes = a.texto.trimEnd();
  a.texto = [antes, b.texto.trimStart()].filter(Boolean).join(" ");
  return antes.length;
}

export function mover(lista, i, paso) {
  const j = i + paso;
  if (j < 0 || j >= lista.length) return false;
  [lista[i], lista[j]] = [lista[j], lista[i]];
  return true;
}
