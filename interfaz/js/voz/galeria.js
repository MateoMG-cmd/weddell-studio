// Galería de voces: buscador, filtros y tarjetas. La usan la página Voces y el diálogo de elegir.
import { el, vaciar, texto, boton } from "../componentes.js";
import { estado } from "../estado.js";
import { nombreIdioma } from "../formato.js";
import { crearTarjetas } from "./tarjetas.js";
import { vocesPara, esClonada, esFavorita, puedeOir, modeloDeVoz, queFaltaDe, tonoDe } from "./catalogo.js";

const FILTROS = [["", "Todas"], ["femenina", "Mujer"], ["masculina", "Hombre"], ["favoritas", "Favoritas"], ["mias", "Mis voces"]];
const entra = (v, filtro) => !filtro || (filtro === "mias" ? esClonada(v) : filtro === "favoritas" ? esFavorita(v.id) : v.tono === filtro);
const plano = (s) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

// idioma() -> código; alPulsar(voz); junto: control al lado del buscador; separarMias: las clonadas en su apartado;
// preparar(tarjeta): retoques de cada una; alSalir(): al seguir un enlace a otra pantalla.
export function crearGaleria({ idioma, alPulsar, junto, separarMias = false, preparar, alSalir }) {
  let grupo = null;
  let firma = "";
  let filtro = "";
  let elegida = null;

  const buscar = el("input", { class: "entrada", type: "search", placeholder: "Buscar una voz", "aria-label": "Buscar una voz por nombre", oninput: () => filtrar() });
  const chips = FILTROS.map(([valor, rotulo]) => boton(rotulo, {
    "aria-pressed": String(!valor),
    onclick: () => {
      filtro = valor;
      chips.forEach((c, i) => c.setAttribute("aria-pressed", String(FILTROS[i][0] === filtro)));
      filtrar();
    },
  }));
  const ayudaFalta = el("p", {});
  const falta = el("div", { class: "nota aviso" }, ayudaFalta, el("a", { class: "boton", href: "#ia", text: "Ir a descargar", onclick: () => alSalir?.() }));
  const lista = el("ul", { class: "eleccion-lista" });
  const mias = el("ul", { class: "eleccion-lista" });
  const sinMias = el("p", { class: "ayuda", text: "Todavía no tienes voces propias. Con «Crear mi voz» aparecen aquí." });
  const apartadoMias = el("section", { class: "mis-voces", "aria-label": "Mis voces" }, el("h2", { text: "Mis voces" }), sinMias, mias);
  const enlace = el("a", { class: "boton", href: "#clonar", text: "Crear mi voz", onclick: () => alSalir?.() });
  const sinNada = el("p", {});
  const vacia = el("div", { class: "vacio eleccion-vacia" }, sinNada, enlace);
  const cuenta = el("p", { class: "solo-lector", role: "status" });
  const avisos = el("div");

  const nodo = el("div", { class: "galeria-de-voces" },
    el("div", { class: "galeria-barra" }, buscar, junto),
    el("div", { class: "filtro-voces", role: "group", "aria-label": "Mostrar voces" }, chips),
    falta, lista, separarMias ? apartadoMias : null, vacia, cuenta, avisos);

  function filtrar() {
    if (!grupo) return;
    const q = plano(buscar.value.trim());
    let visibles = 0;
    let propias = 0;
    let incluidas = 0;
    const faltan = new Set();
    for (const t of grupo.tarjetas) {
      const oculta = !entra(t.v, filtro) || !plano(t.v.nombre).includes(q);
      if (oculta && t.nodo.contains(document.activeElement)) chips[FILTROS.findIndex(([v]) => v === filtro)].focus();
      t.nodo.hidden = oculta;
      if (oculta) { if (grupo.sonandoId() === t.v.id) grupo.parar(); continue; }
      visibles++;
      if (esClonada(t.v)) propias++; else incluidas++;
      if (!puedeOir(t.v, idioma())) { const m = modeloDeVoz(t.v, idioma()); if (m) faltan.add(m); }
    }
    falta.hidden = !faltan.size;
    texto(ayudaFalta, faltan.size ? `Para escuchar algunas voces, primero descarga ${queFaltaDe([...faltan])}.` : "");

    const hayPropias = grupo.tarjetas.some((t) => esClonada(t.v));
    // En «Todas», sin buscar, «Mis voces» se ve aunque esté vacío.
    const invitar = separarMias && !filtro && !q && !hayPropias;
    lista.hidden = separarMias ? !incluidas : !visibles;
    if (separarMias) {
      mias.hidden = !propias;
      sinMias.hidden = !invitar;
      apartadoMias.hidden = !propias && !invitar;
    }
    vacia.hidden = visibles > 0 || invitar;
    const lengua = nombreIdioma(idioma()).toLowerCase();
    let mensaje = `No hay voces en ${lengua}.`;
    if (filtro === "favoritas" && !estado.voces.some((v) => esFavorita(v.id))) mensaje = "Todavía no tienes favoritas. Marca la estrella de una voz para tenerla aquí.";
    else if (filtro === "mias" && !hayPropias) mensaje = "Todavía no tienes voces propias.";
    else if (q) mensaje = `No hay voces que coincidan con «${buscar.value.trim()}»${filtro ? " en este filtro" : ""}.`;
    else if (filtro === "favoritas") mensaje = `Ninguna de tus favoritas habla ${lengua}.`;
    else if (filtro) mensaje = "No hay voces de este tipo.";
    texto(sinNada, mensaje);
    enlace.hidden = filtro !== "mias" || hayPropias;
    texto(cuenta, visibles === 1 ? "1 voz" : `${visibles} voces`);
  }

  // Las tarjetas se rehacen solo cuando cambia lo que muestran; si no, se actualizan y el foco se queda.
  function pintar() {
    const cuales = vocesPara(idioma());
    const nueva = JSON.stringify([idioma(), cuales.map((v) => [v.id, v.nombre, tonoDe(v)])]);
    if (nueva !== firma) {
      firma = nueva;
      grupo?.parar();
      grupo = crearTarjetas({ voces: cuales, idioma: idioma(), alPulsar: (v) => alPulsar(v, marcar), alFavorita: filtrar });
      if (preparar) grupo.tarjetas.forEach(preparar);
      vaciar(lista, grupo.tarjetas.filter((t) => !separarMias || !esClonada(t.v)).map((t) => t.nodo));
      vaciar(mias, separarMias && grupo.tarjetas.filter((t) => esClonada(t.v)).map((t) => t.nodo));
      vaciar(avisos, grupo.estadoMuestra);
      if (elegida !== null) grupo.marcar(elegida);
    } else grupo.pintar();
    filtrar();
  }
  function marcar(id) {
    elegida = id;
    grupo?.marcar(id);
  }

  return {
    nodo,
    pintar,
    marcar,
    parar: () => grupo?.parar(),
    enfocar() {
      const t = grupo?.tarjetas.find((x) => x.v.id === elegida);
      (t ? t.elegirB : buscar).focus();
    },
  };
}
