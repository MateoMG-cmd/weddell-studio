import { el, vaciar, texto, boton, barra, ponerBarra, intentar, aviso, etiquetaBeta } from "./componentes.js";
import { icono, logo } from "./iconos.js";
import { estado, suscribir, iniciar, trabajosVivos, emitir, modeloEnUso, buscarVersion } from "./estado.js";
import { invocar, simulado } from "./puente.js";
import { actualizarApp } from "./actualizar.js";
import { porciento, ES_MAC } from "./formato.js";
import inicio from "./paginas/inicio.js";
import voz from "./paginas/voz.js";
import clonar from "./paginas/clonar.js";
import transcribir from "./paginas/transcribir.js";
import doblar from "./paginas/doblar.js";
import imagen from "./paginas/imagen.js";
import video from "./paginas/video.js";
import biblioteca from "./paginas/biblioteca.js";
import archivos from "./paginas/archivos.js";
import ajustes from "./paginas/ajustes.js";

const SECCIONES = [
  ["inicio", "Inicio", inicio], ["voz", "Texto a voz", voz], ["clonar", "Clonar voz", clonar],
  ["transcribir", "Transcribir", transcribir], ["doblar", "Doblar video", doblar],
  ["imagen", "Crear imagen", imagen], ["video", "Crear video", video],
  ["biblioteca", "Biblioteca de IA", biblioteca], ["archivos", "Mis archivos", archivos], ["ajustes", "Ajustes", ajustes],
];

const contenido = document.getElementById("contenido");
const paginas = new Map();
const enlaces = new Map();
let actual = null;

// ---------- tema ----------
const temaForzado = new URLSearchParams(location.search).get("tema");
const sistemaClaro = matchMedia("(prefers-color-scheme: light)");
function aplicarTema() {
  const t = temaForzado || estado.ajustes.tema;
  const claro = t === "claro" || (t === "sistema" && sistemaClaro.matches);
  const nuevo = claro ? "claro" : "oscuro";
  if (document.documentElement.dataset.tema !== nuevo) {
    document.documentElement.dataset.tema = nuevo;
    window.dispatchEvent(new Event("temacambiado"));
  }
}
sistemaClaro.addEventListener("change", aplicarTema);

// ---------- barra lateral ----------
const app = document.querySelector(".app");
const lateral = document.getElementById("lateral");
const angosta = matchMedia("(max-width: 999px)");
const emergente = el("div", { class: "etiqueta-emergente", "aria-hidden": "true" });
emergente.hidden = true;
let plegadoElegido = false; // lo que se guarda en ajustes (ventanas anchas)
let abiertaEncima = false; // ventanas angostas: empieza plegada
let plegar = null;

const plegada = () => (angosta.matches ? !abiertaEncima : plegadoElegido);

function aplicarLateral() {
  app.classList.toggle("plegado", plegada());
  const nombre = plegada() ? "Mostrar menú" : "Ocultar menú";
  plegar.setAttribute("aria-expanded", String(!plegada()));
  plegar.setAttribute("aria-label", nombre);
  plegar.dataset.etiqueta = nombre;
  emergente.hidden = true;
}

function alternarLateral() {
  if (angosta.matches) abiertaEncima = !abiertaEncima;
  else {
    plegadoElegido = !plegadoElegido;
    if (estado.listo) {
      estado.ajustes.lateral_plegado = plegadoElegido;
      intentar(() => invocar("guardar_ajustes", { ajustes: { ...estado.ajustes } }));
    }
  }
  aplicarLateral();
}

function cerrarEncima(enfocar) {
  if (!angosta.matches || !abiertaEncima) return;
  abiertaEncima = false;
  aplicarLateral();
  if (enfocar) plegar.focus();
}

// Con la barra plegada, el nombre sale en una etiqueta fuera de ella para que no se corte.
function mostrarEtiqueta(e) {
  const origen = e.currentTarget;
  if (!plegada()) return;
  const caja = origen.getBoundingClientRect();
  emergente.textContent = origen.dataset.etiqueta;
  emergente.style.left = `${caja.right + 12}px`;
  emergente.style.top = `${caja.top + caja.height / 2}px`;
  emergente.hidden = false;
}
const ocultarEtiqueta = () => { emergente.hidden = true; };
function conEtiqueta(n) {
  n.addEventListener("pointerenter", mostrarEtiqueta);
  n.addEventListener("focus", mostrarEtiqueta);
  n.addEventListener("pointerleave", ocultarEtiqueta);
  n.addEventListener("blur", ocultarEtiqueta);
  return n;
}

// ---------- versión nueva ----------
let novedad = null;
function pintarNovedad() {
  const n = estado.novedad;
  if (n?.version === novedad?.dataset.version) return;
  novedad?.remove();
  novedad = null;
  if (!n) return;
  novedad = conEtiqueta(el("button", {
    type: "button", class: "nav-enlace novedad", "data-version": n.version, "data-etiqueta": `${n.bytes ? "Actualizar a" : "Descargar"} la versión ${n.version}`,
    onclick: actualizarApp,
  }, icono("descargar"), el("span", {}, el("b", { text: "Nueva versión" }), el("small", { text: `${n.bytes ? "Actualizar a" : "Descargar"} la ${n.version}` }))));
  lateral.insertBefore(novedad, lateral.querySelector(".lateral-pie"));
}

// Al abrir y una vez al día si se queda abierta. Sin internet no molesta.
function vigilarVersion() {
  const mirar = async () => {
    if (estado.ajustes.sin_avisos_version) return;
    const antes = estado.novedad?.version;
    const n = await buscarVersion().catch(() => null);
    if (n && n.version !== antes) aviso(`Ya está disponible Weddell Rustudio ${n.version}.`);
  };
  mirar();
  setInterval(mirar, 24 * 3600 * 1000);
}

// ---------- navegación ----------
function armarLateral() {
  plegar = conEtiqueta(el("button", { type: "button", class: "plegar", "aria-controls": "lateral", onclick: alternarLateral }, icono("panel")));
  lateral.append(el("div", { class: "lateral-cabeza" }, el("div", { class: "marca" }, logo(), el("span", { text: "Weddell Rustudio" })), plegar));
  for (const [id, nombre] of SECCIONES) {
    const a = conEtiqueta(el("a", { class: "nav-enlace", href: `#${id}`, "data-etiqueta": nombre, onclick: () => cerrarEncima(false) }, icono(id), el("span", { text: nombre })));
    enlaces.set(id, a);
    if (id === "biblioteca") lateral.append(el("div", { class: "nav-separa", "aria-hidden": "true" }));
    lateral.append(a);
  }
  if (simulado) lateral.append(el("p", { class: "lateral-pie", text: "Datos de ejemplo" }));
  document.body.append(emergente);
  lateral.addEventListener("scroll", ocultarEtiqueta);
  angosta.addEventListener("change", () => { abiertaEncima = false; aplicarLateral(); });
  // Tocar fuera cierra la barra puesta encima.
  app.addEventListener("click", (e) => { if (!lateral.contains(e.target)) cerrarEncima(false); });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { ocultarEtiqueta(); if (!document.querySelector("dialog[open]")) cerrarEncima(true); }
    else if ((ES_MAC ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "b") { e.preventDefault(); if (!e.repeat) alternarLateral(); }
  });
  aplicarLateral();
}

// "Beta" junto a Clonar voz mientras la IA de ese apartado sea experimental.
function marcarBeta() {
  const a = enlaces.get("clonar");
  const beta = Boolean(modeloEnUso("clonar")?.beta);
  const puesta = a.querySelector(".etiqueta-beta");
  if (beta && !puesta) a.append(etiquetaBeta());
  else if (!beta) puesta?.remove();
}

function navegar(enfocar) {
  const id = SECCIONES.some(([s]) => s === location.hash.slice(1)) ? location.hash.slice(1) : "inicio";
  if (!estado.listo) return;
  if (!paginas.has(id)) {
    const [, , crear] = SECCIONES.find(([s]) => s === id);
    const pagina = crear();
    paginas.set(id, pagina);
    contenido.append(pagina.nodo);
  }
  for (const [k, p] of paginas) p.nodo.hidden = k !== id;
  for (const [k, a] of enlaces) {
    if (k === id) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
  }
  if (actual !== id) {
    actual = id;
    contenido.scrollTop = 0;
    document.title = `${SECCIONES.find(([s]) => s === id)[1]} · Weddell Rustudio`;
    paginas.get(id).alEntrar?.();
    if (enfocar) paginas.get(id).nodo.querySelector("h1")?.focus();
  }
  paginas.get(id).actualizar();
}

// ---------- barra de actividad ----------
const actividad = document.getElementById("actividad");
let colaAbierta = false;
let firmaActividad = "";
let filas = [];

function filaTrabajo(t, extra) {
  const titulo = el("b");
  const mensaje = el("span");
  const b = barra(t.progreso, t.titulo);
  const pct = el("span", { class: "act-pct" });
  const nodo = el("div", { class: "act-fila" }, el("div", { class: "act-texto" }, titulo, mensaje), b, pct,
    boton("Cancelar", { clase: "discreto", "aria-label": `Cancelar: ${t.titulo}`, onclick: () => intentar(() => invocar("cancelar", { id: t.id })) }),
    extra || el("span"));
  const poner = (x) => {
    texto(titulo, x.titulo);
    texto(mensaje, x.estado === "en_cola" ? "En la fila" : x.mensaje || "En marcha");
    ponerBarra(b, x.estado === "en_cola" ? 0 : x.progreso);
    texto(pct, x.progreso == null || x.estado === "en_cola" ? "" : porciento(x.progreso));
  };
  return { id: t.id, nodo, poner };
}

const anuncios = document.getElementById("anuncios");
const dichos = new Map();
function anunciar() {
  for (const t of estado.trabajos.values()) {
    const paso = t.estado === "en_marcha" ? `en_marcha ${Math.floor((t.progreso || 0) * 4) * 25}` : t.estado;
    if (dichos.get(t.id) === paso) continue;
    dichos.set(t.id, paso);
    const frases = { en_cola: "en la fila", listo: "terminó", error: "falló", cancelado: "cancelado", pausado: "en pausa" };
    anuncios.textContent = `${t.titulo}: ${frases[t.estado] || `${paso.split(" ")[1]} por ciento`}`;
  }
}

function pintarActividad() {
  const vivos = trabajosVivos().sort((a, b) =>
    (a.estado === "en_cola") - (b.estado === "en_cola") || (a.tipo === "descarga") - (b.tipo === "descarga"));
  actividad.hidden = !vivos.length;
  if (!vivos.length) { colaAbierta = false; firmaActividad = ""; vaciar(actividad); return; }
  const firma = `${colaAbierta}|${vivos.map((t) => t.id).join()}`;
  if (firma !== firmaActividad) {
    firmaActividad = firma;
    const resto = vivos.slice(1);
    const ver = resto.length ? boton(`Cola (${resto.length})`, {
      "aria-expanded": String(colaAbierta),
      onclick: () => { colaAbierta = !colaAbierta; emitir(); },
    }) : null;
    const enfocado = actividad.contains(document.activeElement) && document.activeElement.getAttribute("aria-expanded") !== null;
    filas = [filaTrabajo(vivos[0], ver), ...(colaAbierta ? resto.map((t) => filaTrabajo(t)) : [])];
    vaciar(actividad, filas[0].nodo,
      colaAbierta && resto.length ? el("ul", { class: "act-cola" }, filas.slice(1).map((f) => el("li", {}, f.nodo))) : null);
    if (enfocado) ver?.focus();
  }
  filas.forEach((f) => f.poner(estado.trabajos.get(f.id)));
}

// ---------- arranque ----------
function pantallaDeCarga() {
  vaciar(contenido, el("div", { class: "pagina", "aria-busy": "true" },
    el("p", { class: "ayuda", text: "Revisando tu equipo…" }), [1, 2, 3, 4].map(() => el("div", { class: "esqueleto" }))));
}

let montado = false;
suscribir(() => {
  aplicarTema();
  if (estado.error) {
    vaciar(contenido, el("div", { class: "pagina vacio" }, el("h1", { text: "No se pudo abrir el estudio" }),
      el("p", { text: estado.error }), boton("Intentar de nuevo", { clase: "primario", onclick: () => location.reload() })));
    return;
  }
  if (!estado.listo) return;
  if (!montado) { montado = true; vaciar(contenido); plegadoElegido = Boolean(estado.ajustes.lateral_plegado); aplicarLateral(); vigilarVersion(); }
  navegar(false);
  pintarActividad();
  marcarBeta();
  pintarNovedad();
  anunciar();
});

document.getElementById("salto").addEventListener("click", (e) => { e.preventDefault(); contenido.focus(); });
window.addEventListener("hashchange", () => navegar(true));
armarLateral();
aplicarTema();
pantallaDeCarga();
iniciar();
