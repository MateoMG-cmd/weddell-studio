// Tarjetas de voz: nombre, tono, usar, marcar favorita y escuchar. Las pinta la galería.
import { el, vaciar, texto, boton, tocar, intentar } from "../componentes.js";
import { icono } from "../iconos.js";
import { invocar, urlDe } from "../puente.js";
import { nombreIdioma } from "../formato.js";
import { tonoDe, esClonada, muestraIncluida, peticionMuestra, puedeOir, modeloDeVoz, queFaltaDe, esFavorita, alternarFavorita } from "./catalogo.js";

export function crearTarjetas({ voces, idioma, alPulsar, alFavorita }) {
  let actual = null; // la muestra que se prepara o suena: { id, audio }
  const estadoMuestra = el("p", { class: "solo-lector", role: "status" });
  const detalleDe = (v) => (esClonada(v) ? "Clonada · solo en tu equipo" : tonoDe(v));
  const tarjetas = voces.map((v) => {
    const detalle = el("span", { class: "eleccion-tono", text: detalleDe(v) });
    const marca = el("span", { class: "eleccion-marca" }, icono("bien"), el("span", { text: "Elegida" }));
    marca.hidden = true;
    const elegirB = el("button", { type: "button", class: "eleccion-elegir", onclick: () => alPulsar(v) },
      el("span", { class: "eleccion-inicial", "aria-hidden": "true", text: v.nombre.slice(0, 1).toUpperCase() }),
      el("span", { class: "eleccion-datos" }, el("b", { text: v.nombre }), detalle, marca));
    const fav = boton("", {
      clase: "solo-icono discreto eleccion-fav", icono: "estrella", "aria-label": `Favorita: ${v.nombre}`,
      onclick: () => { alternarFavorita(v.id); pintarFavoritas(); alFavorita?.(); },
    });
    const oir = boton("", { clase: "solo-icono eleccion-oir", icono: "reproducir", onclick: () => escuchar(v) });
    const nodo = el("li", { class: "eleccion-voz" }, elegirB, fav, oir);
    return { v, nodo, elegirB, fav, oir, detalle, marca };
  });

  function marcar(elegida) {
    for (const t of tarjetas) {
      const si = t.v.id === elegida;
      t.nodo.classList.toggle("elegida", si);
      t.elegirB.setAttribute("aria-pressed", String(si));
      t.marca.hidden = !si;
    }
  }

  function pintarFavoritas() {
    for (const t of tarjetas) {
      const si = esFavorita(t.v.id);
      t.fav.setAttribute("aria-pressed", String(si));
      t.fav.title = si ? "Quitar de favoritas" : "Marcar como favorita";
    }
  }

  function pintarMuestra() {
    for (const t of tarjetas) {
      const mia = actual?.id === t.v.id;
      const preparando = mia && !actual.audio;
      const sonando = mia && actual.audio && !actual.audio.paused;
      const puede = puedeOir(t.v, idioma);
      const modelo = puede ? null : modeloDeVoz(t.v, idioma);
      const motivo = puede ? "" : modelo ? `Para escucharla, descarga ${queFaltaDe([modelo])}` : `No hay muestra en ${nombreIdioma(idioma).toLowerCase()}`;
      const etiqueta = !puede ? `Escuchar ${t.v.nombre}. ${motivo}`
        : preparando ? `Cancelar la muestra de ${t.v.nombre}` : `${sonando ? "Pausar" : "Escuchar"} ${t.v.nombre}`;
      t.oir.setAttribute("aria-label", etiqueta);
      t.oir.setAttribute("aria-disabled", String(!puede));
      t.oir.title = motivo;
      t.oir.setAttribute("aria-busy", String(preparando));
      const ic = sonando || preparando ? "pausa" : "reproducir";
      if (t.oir.dataset.ic !== ic) { t.oir.dataset.ic = ic; vaciar(t.oir, icono(ic)); }
      texto(t.detalle, preparando ? "Preparando…" : detalleDe(t.v));
    }
  }

  function parar() {
    actual?.audio?.pause();
    actual = null;
    texto(estadoMuestra, "");
    pintarMuestra();
  }

  async function escuchar(v) {
    if (!puedeOir(v, idioma)) return;
    if (actual?.id === v.id && actual.audio) {
      if (actual.audio.paused) tocar(actual.audio); else actual.audio.pause();
      return;
    }
    const repetida = actual?.id === v.id;
    parar();
    if (repetida) return;
    const mia = actual = { id: v.id, audio: null };
    let url = muestraIncluida(v, idioma);
    if (!url) {
      texto(estadoMuestra, `Preparando la muestra de ${v.nombre}`);
      pintarMuestra();
      const ruta = await intentar(() => invocar("muestra_voz", { peticion: peticionMuestra(v, idioma) }));
      if (actual !== mia) return; // ya se pidió otra o se cerró lo que las muestra
      if (!ruta) { parar(); return; }
      url = urlDe(ruta);
    }
    mia.audio = new Audio(url);
    for (const e of ["play", "pause", "ended"]) mia.audio.addEventListener(e, pintarMuestra);
    texto(estadoMuestra, "");
    tocar(mia.audio);
    pintarMuestra();
  }

  pintarFavoritas();
  pintarMuestra();
  return { tarjetas, estadoMuestra, marcar, parar, pintar() { pintarFavoritas(); pintarMuestra(); }, sonandoId: () => actual?.id };
}
