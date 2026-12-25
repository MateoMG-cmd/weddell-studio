// Diálogo para elegir voz escuchándola.
import { el, vaciar, texto, boton, segmentos, dialogo, nota, tocar, intentar } from "../componentes.js";
import { icono } from "../iconos.js";
import { invocar, urlDe } from "../puente.js";

const TONOS = { femenina: "Femenina", masculina: "Masculina" };
export const tonoDe = (v) => (v?.origen === "clonada" ? "Clonada" : TONOS[v?.tono] || "");

const FILTROS = [["", "Todas"], ["femenina", "Femeninas"], ["masculina", "Masculinas"], ["mias", "Mis voces"]];
const entra = (v, filtro) => !filtro || (filtro === "mias" ? v.origen === "clonada" : v.tono === filtro);

// muestraDe(voz) -> petición de muestra_voz; puedeOir(voz) -> la IA que necesita está instalada.
export function elegirVoz({ voces, elegida, muestraDe, puedeOir, alElegir }) {
  let actual = null; // la muestra que se prepara o suena: { id, audio }
  const estadoMuestra = el("p", { class: "solo-lector", role: "status" });
  const tarjetas = voces.map((v) => {
    const detalle = el("span", { class: "eleccion-tono", text: tonoDe(v) });
    const marca = el("span", { class: "eleccion-marca" }, icono("bien"), el("span", { text: "Elegida" }));
    const elegirB = el("button", {
      type: "button", class: "eleccion-elegir",
      onclick: () => { elegida = v.id; marcar(); alElegir(v.id); },
    }, el("b", { text: v.nombre }), detalle, marca);
    const oir = boton("", { clase: "solo-icono eleccion-oir", icono: "reproducir", onclick: () => escuchar(v) });
    oir.disabled = !puedeOir(v);
    if (oir.disabled) oir.title = "Falta descargar la IA de voz";
    const nodo = el("li", { class: "eleccion-voz" }, elegirB, oir);
    return { v, nodo, elegirB, oir, detalle, marca };
  });

  function marcar() {
    for (const t of tarjetas) {
      const si = t.v.id === elegida;
      t.nodo.classList.toggle("elegida", si);
      t.elegirB.setAttribute("aria-pressed", String(si));
      t.marca.hidden = !si;
    }
  }

  function pintarMuestra() {
    for (const t of tarjetas) {
      const mia = actual?.id === t.v.id;
      const preparando = mia && !actual.audio;
      const sonando = mia && actual.audio && !actual.audio.paused;
      const etiqueta = preparando ? `Cancelar la muestra de ${t.v.nombre}` : `${sonando ? "Pausar" : "Escuchar"} ${t.v.nombre}`;
      t.oir.setAttribute("aria-label", etiqueta);
      t.oir.setAttribute("aria-busy", String(preparando));
      const ic = sonando || preparando ? "pausa" : "reproducir";
      if (t.oir.dataset.ic !== ic) { t.oir.dataset.ic = ic; vaciar(t.oir, icono(ic)); }
      texto(t.detalle, preparando ? "Preparando…" : tonoDe(t.v));
    }
  }

  function parar() {
    actual?.audio?.pause();
    actual = null;
    texto(estadoMuestra, "");
    pintarMuestra();
  }

  async function escuchar(v) {
    if (actual?.id === v.id && actual.audio) {
      if (actual.audio.paused) tocar(actual.audio); else actual.audio.pause();
      return;
    }
    const repetida = actual?.id === v.id;
    parar();
    if (repetida) return;
    const mia = actual = { id: v.id, audio: null };
    texto(estadoMuestra, `Preparando la muestra de ${v.nombre}`);
    pintarMuestra();
    const ruta = await intentar(() => invocar("muestra_voz", { peticion: muestraDe(v) }));
    if (actual !== mia) return; // ya se pidió otra o se cerró el diálogo
    if (!ruta) { parar(); return; }
    mia.audio = new Audio(urlDe(ruta));
    for (const e of ["play", "pause", "ended"]) mia.audio.addEventListener(e, pintarMuestra);
    texto(estadoMuestra, "");
    tocar(mia.audio);
    pintarMuestra();
  }

  const lista = el("ul", { class: "eleccion-lista" }, tarjetas.map((t) => t.nodo));
  const sinMias = el("div", { class: "vacio eleccion-vacia" }, el("p", {}));
  const enlace = el("a", { class: "boton", href: "#clonar", text: "Clonar voz", onclick: () => d.close() });
  sinMias.append(enlace);
  const filtro = segmentos("Tipo de voz", FILTROS, "", () => filtrar(), { oculta: true });
  function filtrar() {
    const f = filtro.valor();
    let visibles = 0;
    for (const t of tarjetas) {
      t.nodo.hidden = !entra(t.v, f);
      if (!t.nodo.hidden) visibles++;
      else if (actual?.id === t.v.id) parar();
    }
    lista.hidden = !visibles;
    sinMias.hidden = visibles > 0;
    texto(sinMias.firstChild, f === "mias" ? "Todavía no tienes voces propias." : "No hay voces de este tipo.");
    enlace.hidden = f !== "mias";
  }

  const falta = voces.some((v) => !puedeOir(v)) ? nota("Para escuchar las voces, primero descarga la IA de voz.", "aviso") : null;
  const cerrar = boton("Listo", { clase: "primario", onclick: () => d.close() });
  const d = dialogo("Elegir voz", el("div", { class: "dialogo" }, filtro, falta, lista, sinMias, estadoMuestra), [cerrar]);
  d.classList.add("dialogo-voces");
  d.addEventListener("close", parar);
  marcar();
  pintarMuestra();
  filtrar();
  tarjetas.find((t) => t.v.id === elegida)?.elegirB.focus();
  return d;
}
