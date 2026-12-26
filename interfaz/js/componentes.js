import { icono } from "./iconos.js";
import { invocar, urlDe, elegirArchivo, alSoltar } from "./puente.js";
import { estado, emitir, refrescar, modelosDe, modeloEnUso, descargaDe, estaVivo, bytesPorBajar } from "./estado.js";
import { APARTADOS, ESTADOS, tamano, porciento, reloj, nombreDe, esClonada, MOSTRAR_EN_CARPETA } from "./formato.js";

// ---------- DOM ----------
export function el(etiqueta, atributos = {}, ...hijos) {
  const n = document.createElement(etiqueta);
  for (const [k, v] of Object.entries(atributos || {})) {
    if (v === undefined || v === null || v === false) continue;
    if (k === "class") n.className = v;
    else if (k === "text") n.textContent = v;
    else if (k.startsWith("on")) n.addEventListener(k.slice(2), v);
    else if (k === "value" || k === "checked" || k === "disabled") n[k] = v;
    else n.setAttribute(k, v === true ? "" : v);
  }
  n.append(...hijos.flat().filter((h) => h !== null && h !== undefined && h !== false));
  return n;
}
export const vaciar = (n, ...hijos) => { n.replaceChildren(...hijos.flat().filter(Boolean)); return n; };
export const texto = (n, t) => { if (n.textContent !== t) n.textContent = t; };

let contador = 0;
export const nuevoId = (base) => `${base}-${++contador}`;

export function boton(etiqueta, { clase = "", icono: ic, ...resto } = {}) {
  return el("button", { type: "button", class: `boton ${clase}`.trim(), ...resto }, ic && icono(ic), etiqueta && el("span", { text: etiqueta }));
}

export function ponerBoton(b, etiqueta, ic) {
  const firma = `${etiqueta}|${ic || ""}`;
  if (b.dataset.firma === firma) return;
  b.dataset.firma = firma;
  vaciar(b, ic && icono(ic), el("span", { text: etiqueta }));
}

export function campo(etiqueta, control, ayuda, extra) {
  const id = control.id || (control.id = nuevoId("campo"));
  const nota = ayuda ? el("p", { class: "ayuda", id: `${id}-ayuda`, text: ayuda }) : null;
  if (nota) control.setAttribute("aria-describedby", nota.id);
  const rotulo = el("label", { for: id, text: etiqueta });
  return el("div", { class: "campo" }, extra ? el("div", { class: "fila-etiqueta" }, rotulo, extra) : rotulo, control, nota);
}

export function selector(opciones, valor, al) {
  const s = el("select", { class: "entrada", onchange: () => al?.(s.value) });
  ponerOpciones(s, opciones, valor);
  return s;
}
export function ponerOpciones(s, opciones, valor) {
  const firma = JSON.stringify(opciones);
  const actual = valor ?? s.value;
  if (s.dataset.firma !== firma) {
    s.dataset.firma = firma;
    vaciar(s, opciones.map(([v, t]) => el("option", { value: v, text: t })));
  }
  if (opciones.some(([v]) => v === actual)) s.value = actual;
}

// Grupo de opciones: [[valor, texto, nodo?]]
export function segmentos(etiqueta, opciones, valor, al, { clase = "", oculta = false } = {}) {
  const nombre = nuevoId("grupo");
  const entradas = opciones.map(([v, t, adorno]) => {
    const r = el("input", { type: "radio", name: nombre, value: v, checked: v === valor, onchange: () => al?.(v) });
    return el("label", { class: "segmento" }, r, el("span", {}, adorno, t));
  });
  const raiz = el("fieldset", { class: `campo ${clase}`.trim() },
    el("legend", { class: oculta ? "solo-lector" : "", text: etiqueta }), el("div", { class: "segmentos" }, entradas));
  raiz.valor = () => raiz.querySelector("input:checked")?.value;
  raiz.fijar = (v) => raiz.querySelectorAll("input").forEach((i) => { i.checked = i.value === v; });
  return raiz;
}

export function nota(mensaje, tipo = "info") {
  return el("div", { class: `nota ${tipo}` }, icono(tipo === "info" ? "info" : "alerta"), el("p", { text: mensaje }));
}

export function barra(progreso, etiqueta) {
  const b = el("div", { class: "barra", role: "progressbar", "aria-label": etiqueta, "aria-valuemin": "0", "aria-valuemax": "100" }, el("i"));
  ponerBarra(b, progreso);
  return b;
}
export function ponerBarra(b, progreso) {
  const indefinida = progreso === null || progreso === undefined;
  b.classList.toggle("indefinida", indefinida);
  if (indefinida) { b.removeAttribute("aria-valuenow"); b.firstChild.style.transform = ""; return; }
  b.setAttribute("aria-valuenow", Math.round(progreso * 100));
  b.firstChild.style.transform = `scaleX(${progreso})`;
}

const NIVEL = { ideal: 4, justo: 3, lento: 2, no_alcanza: 1 };
export const NOTA_BETA = "Función experimental: el parecido y la pronunciación pueden variar";
export const etiquetaBeta = () => el("span", { class: "etiqueta-beta", title: NOTA_BETA, text: "Beta" });
export const etiquetaClon = () => el("p", { class: "etiqueta-clon", text: "Voz clonada con IA" });

// Nivel: cuatro barras de altura creciente, como las del logo, siempre con su texto.
export function estadoIA(evaluacion) {
  const e = evaluacion?.estado || "no_alcanza";
  const barras = el("span", { class: "nivel", "aria-hidden": "true" }, [1, 2, 3, 4].map((i) => el("i", { class: i <= NIVEL[e] && "on" })));
  return el("span", { class: `estado-ia ${e}` }, barras, el("span", { text: ESTADOS[e] }));
}

// Barras en movimiento: se encienden tantas como avance haya.
export function oleaje(etiqueta) {
  const n = el("div", { class: "oleaje", role: "progressbar", "aria-label": etiqueta, "aria-valuemin": "0", "aria-valuemax": "100" },
    Array.from({ length: 40 }, () => el("i")));
  n.poner = (progreso) => {
    const indefinido = progreso === null || progreso === undefined;
    n.classList.toggle("indefinida", indefinido);
    if (indefinido) n.removeAttribute("aria-valuenow");
    else n.setAttribute("aria-valuenow", Math.round(progreso * 100));
    [...n.children].forEach((b, i) => b.classList.toggle("on", !indefinido && i < Math.round(progreso * 40)));
  };
  return n;
}

// Lista que conserva sus nodos (y el foco) entre actualizaciones.
export function listaViva(contenedor, crear) {
  const nodos = new Map();
  return (elementos, clave) => {
    const vistas = new Set();
    elementos.forEach((dato, i) => {
      const k = clave(dato);
      vistas.add(k);
      let n = nodos.get(k);
      if (!n) { n = crear(dato); nodos.set(k, n); }
      n.actualizar(dato);
      if (contenedor.children[i] !== n.nodo) contenedor.insertBefore(n.nodo, contenedor.children[i] || null);
    });
    for (const [k, n] of nodos) if (!vistas.has(k)) { n.nodo.remove(); nodos.delete(k); }
  };
}

// ---------- avisos y diálogos ----------
export function aviso(mensaje, tipo = "info") {
  const n = el("div", { class: tipo, text: mensaje });
  document.getElementById("avisos").append(n);
  setTimeout(() => n.remove(), tipo === "error" ? 9000 : 4500);
}

export async function intentar(fn) {
  try { return await fn(); } catch (e) { aviso(String(e?.message || e), "error"); return undefined; }
}

export function dialogo(titulo, cuerpo, pie) {
  const id = nuevoId("dialogo");
  const d = el("dialog", { "aria-labelledby": id, onclose: () => d.remove() },
    el("div", { class: "dialogo" }, el("h2", { id, text: titulo }), cuerpo, el("div", { class: "dialogo-pie" }, pie)));
  document.body.append(d);
  d.showModal();
  return d;
}

export function confirmar({ titulo, mensaje, accion, peligro = false }) {
  return new Promise((ok) => {
    let respuesta = false;
    const no = boton("Cancelar", { onclick: () => d.close() });
    const si = boton(accion, { clase: peligro ? "peligro" : "primario", onclick: () => { respuesta = true; d.close(); } });
    const d = dialogo(titulo, el("p", { text: mensaje }), [no, si]);
    d.addEventListener("close", () => ok(respuesta));
    no.focus();
  });
}

// ---------- IA ----------
export async function descargarModelo(m) {
  if (m.evaluacion?.estado === "no_alcanza") {
    const si = await confirmar({
      titulo: "Tu equipo no alcanza para esta IA",
      mensaje: `${m.evaluacion.motivo} Puedes descargarla igual (${tamano(bytesPorBajar([m]))}), pero es probable que no funcione.`,
      accion: "Descargar de todos modos",
    });
    if (!si) return;
  }
  await intentar(async () => { await invocar("descargar", { id: m.id }); await refrescar("modelos"); });
}

export const elegir = (apartado, id) => intentar(async () => { await invocar("elegir_modelo", { apartado, id }); await refrescar("modelos"); });

export function selectorIA(apartado, etiqueta = "IA en uso") {
  const sel = el("select", { class: "entrada", id: nuevoId("ia"), onchange: () => elegir(apartado, sel.value) });
  const detalle = el("div", { class: "detalle" });
  const raiz = el("div", { class: "selector-ia" }, el("label", { for: sel.id, text: etiqueta }), sel, detalle);
  let firma = "";
  raiz.actualizar = () => {
    const usado = modeloEnUso(apartado);
    ponerOpciones(sel, modelosDe(apartado).map((m) => [m.id, m.instalado ? m.nombre : `${m.nombre} (sin descargar)`]), usado?.id);
    sel.disabled = !usado;
    const nueva = `${usado?.id}|${usado?.instalado}|${usado?.evaluacion.estado}`;
    if (nueva === firma) return;
    firma = nueva;
    if (!usado) { vaciar(detalle, el("span", { text: "Todavía no hay ninguna IA para esto." })); return; }
    sel.title = usado.evaluacion.motivo;
    vaciar(detalle, usado.beta ? etiquetaBeta() : null, estadoIA(usado.evaluacion), el("span", { text: usado.instalado ? "Instalada" : "Sin descargar" }));
  };
  return raiz;
}

// Botón principal de un apartado: si falta una IA, ofrece descargarla.
export function botonPrincipal({ etiqueta, apartados, modelos = () => apartados().map(modeloEnUso), alCrear, listo = () => true, queFalta = () => "IA" }) {
  let faltan = [];
  let ocupado = false;
  const rotulo = () => (typeof etiqueta === "function" ? etiqueta() : etiqueta);
  const b = boton(rotulo(), { clase: "primario grande" });
  b.type = "submit";
  b.ejecutar = async () => {
    if (faltan.length) { for (const m of faltan) if (!descargaDe(m.id)) await descargarModelo(m); return; }
    if (ocupado) return;
    ocupado = true;
    b.disabled = true;
    await intentar(alCrear);
    ocupado = false;
    emitir();
  };
  b.actualizar = () => {
    const lista = modelos();
    faltan = lista.filter((m) => m && !m.instalado);
    const bajando = faltan.map((m) => descargaDe(m.id)).filter(Boolean);
    if (faltan.length && bajando.length === faltan.length) {
      const media = bajando.reduce((s, t) => s + (t.progreso || 0), 0) / bajando.length;
      ponerBoton(b, `Descargando ${queFalta(faltan).startsWith("las voces") ? "las voces" : "IA"}, ${porciento(media)}`, "descargar");
      b.disabled = true;
    } else if (faltan.length) {
      ponerBoton(b, `Descargar ${queFalta(faltan)} (${tamano(bytesPorBajar(faltan))})`, "descargar");
      b.disabled = false;
    } else {
      ponerBoton(b, rotulo());
      b.disabled = ocupado || lista.some((m) => !m) || !listo();
    }
    b.faltan = faltan.length > 0;
  };
  return b;
}

// Formulario de un apartado: el lienzo arriba, las opciones en una franja y el botón a su derecha.
export function compositor(principal, validar, { lienzo = [], franja = [], extra = [] }) {
  const error = el("p", { class: "error-campo", role: "alert" });
  return el("form", {
    class: "compositor", novalidate: true,
    onsubmit: (e) => {
      e.preventDefault();
      const problema = principal.faltan ? null : validar?.();
      texto(error, problema || "");
      if (!problema) principal.ejecutar();
    },
    oninput: () => texto(error, ""),
  }, el("div", { class: "lienzo" }, ...lienzo), el("div", { class: "franja" }, ...franja, principal), error, ...extra);
}

// ---------- resultado de un trabajo ----------
export function panelResultado({ vacio, listo, etiqueta = "Resultado" }) {
  const raiz = el("section", { class: "resultado", "aria-label": etiqueta });
  let firma = null;
  let vivo = null;
  // Vuelve a dibujar el mismo trabajo la próxima vez.
  raiz.olvidar = () => { firma = null; };
  raiz.pintar = (t) => {
    const nueva = t ? `${t.id}|${t.estado}` : "vacio";
    if (nueva !== firma) {
      firma = nueva;
      vivo = null;
      if (!t) vaciar(raiz, vacio());
      else if (estaVivo(t)) {
        const msg = el("p", { class: "ayuda" });
        const pct = el("strong");
        const b = oleaje(t.titulo);
        vivo = { msg, b, pct };
        vaciar(raiz, el("h2", { text: t.estado === "en_cola" ? "En la fila" : "Trabajando en eso" }), b, el("div", { class: "avance" }, pct, msg),
          el("div", { class: "acciones" }, boton("Cancelar", { onclick: () => intentar(() => invocar("cancelar", { id: t.id })) })));
      } else if (t.estado === "listo") vaciar(raiz, listo(t));
      else if (t.estado === "error") vaciar(raiz, el("h2", { text: "No se pudo terminar" }), nota(t.error || "Ocurrió un error. Intenta de nuevo.", "error"));
      else vaciar(raiz, el("div", { class: "vacio" }, el("h2", { text: "Cancelado" }), el("p", { text: "No se guardó nada. Puedes intentarlo otra vez cuando quieras." })));
    }
    if (vivo) {
      const conCifra = t.progreso != null && t.estado !== "en_cola";
      vivo.b.poner(t.estado === "en_cola" ? 0 : t.progreso);
      texto(vivo.pct, conCifra ? porciento(t.progreso) : "");
      texto(vivo.msg, `${t.mensaje || "Preparando"}${conCifra ? " (estimado)" : ""}`);
    }
  };
  return raiz;
}

export const vacio = (titulo, detalle, ...extra) => el("div", { class: "vacio" }, el("h2", { text: titulo }), el("p", { text: detalle }), ...extra);

export function accionesArchivo(ruta, extra = []) {
  return el("div", { class: "acciones" },
    boton(MOSTRAR_EN_CARPETA, { icono: "carpeta", onclick: () => intentar(() => invocar("mostrar_en_carpeta", { ruta })) }),
    boton("Abrir", { icono: "abrir", onclick: () => intentar(() => invocar("abrir_archivo", { ruta })) }),
    extra);
}

export function video(ruta) {
  const url = urlDe(ruta);
  if (!url) return nota("La vista previa del video no está disponible con datos de ejemplo.");
  const v = el("video", { class: "vista", controls: true, preload: "metadata", src: url, "aria-label": nombreDe(ruta) });
  v.addEventListener("error", () => v.replaceWith(nota("No se puede mostrar este video aquí. Ábrelo con tu reproductor.", "aviso")));
  return esClonada(ruta) ? el("div", {}, etiquetaClon(), v) : v;
}

// ---------- reproductor de audio ----------
async function bytesDeAudio(url) {
  if (url.startsWith("data:")) {
    const binario = atob(url.slice(url.indexOf(",") + 1));
    const b = new Uint8Array(binario.length);
    for (let i = 0; i < binario.length; i++) b[i] = binario.charCodeAt(i);
    return b.buffer;
  }
  return (await fetch(url)).arrayBuffer();
}

async function picosDe(url, cuantos) {
  const ctx = new OfflineAudioContext(1, 1, 44100);
  const audio = await ctx.decodeAudioData(await bytesDeAudio(url));
  const datos = audio.getChannelData(0);
  const paso = Math.floor(datos.length / cuantos) || 1;
  const picos = [];
  for (let i = 0; i < cuantos; i++) {
    let max = 0;
    for (let j = i * paso; j < (i + 1) * paso && j < datos.length; j += 8) max = Math.max(max, Math.abs(datos[j]));
    picos.push(max);
  }
  const tope = Math.max(...picos, 0.01);
  return picos.map((p) => p / tope);
}

let sonando = null;
// Solo suena un audio a la vez en toda la app.
export function tocar(audio) {
  if (sonando !== audio) sonando?.pause();
  sonando = audio;
  return audio.play().catch((e) => {
    // Pausar antes de que arranque no es un fallo.
    if (e?.name !== "AbortError") aviso("No se pudo reproducir el audio.", "error");
  });
}

export function reproductor(ruta) {
  const url = urlDe(ruta);
  const audio = new Audio(url);
  audio.preload = "metadata";
  let picos = null;
  const lienzo = el("canvas", { "aria-hidden": "true" });
  const pos = el("input", { type: "range", min: "0", max: "1000", value: "0", "aria-label": `Posición en ${nombreDe(ruta)}` });
  const tiempo = el("span", { class: "tiempo", text: "0:00 / 0:00" });
  const b = boton("", { clase: "primario solo-icono", icono: "reproducir", "aria-label": "Reproducir" });
  const duracion = () => (Number.isFinite(audio.duration) ? audio.duration : 0);

  function dibujar() {
    const { clientWidth: w, clientHeight: h } = lienzo;
    if (!w || !h) return;
    const r = window.devicePixelRatio || 1;
    lienzo.width = w * r;
    lienzo.height = h * r;
    const g = lienzo.getContext("2d");
    g.scale(r, r);
    const estilo = getComputedStyle(lienzo);
    const avance = duracion() ? audio.currentTime / duracion() : 0;
    const n = Math.max(1, Math.floor(w / 5));
    for (let i = 0; i < n; i++) {
      const p = picos ? picos[Math.floor((i / n) * picos.length)] : 0.06;
      const alto = Math.max(3, p * (h - 6));
      g.fillStyle = estilo.getPropertyValue(i / n < avance ? "--acento" : "--borde-fuerte").trim();
      g.beginPath();
      g.roundRect(i * 5, (h - alto) / 2, 3, alto, 1.5);
      g.fill();
    }
    // Cabezal de reproducción.
    if (avance > 0) {
      g.fillStyle = estilo.getPropertyValue("--activo").trim();
      g.fillRect(Math.min(w - 3, avance * w), 0, 3, h);
    }
  }
  function refrescarTiempo() {
    texto(tiempo, `${reloj(audio.currentTime)} / ${reloj(duracion())}`);
    pos.value = duracion() ? String((audio.currentTime / duracion()) * 1000) : "0";
    pos.setAttribute("aria-valuetext", `${reloj(audio.currentTime)} de ${reloj(duracion())}`);
    dibujar();
  }
  const icoBoton = (ic, etiqueta) => { vaciar(b, icono(ic)); b.setAttribute("aria-label", etiqueta); };
  b.addEventListener("click", () => {
    if (audio.paused) tocar(audio);
    else audio.pause();
  });
  audio.addEventListener("play", () => icoBoton("pausa", "Pausar"));
  audio.addEventListener("pause", () => icoBoton("reproducir", "Reproducir"));
  for (const e of ["timeupdate", "loadedmetadata", "ended"]) audio.addEventListener(e, refrescarTiempo);
  pos.addEventListener("input", () => { if (duracion()) audio.currentTime = (pos.value / 1000) * duracion(); });

  new ResizeObserver(dibujar).observe(lienzo);
  window.addEventListener("temacambiado", dibujar);
  // Sin permiso para leer el archivo queda una línea plana; el audio se reproduce igual.
  // Con más de 10 minutos, decodificar la onda congela la ventana: queda plana.
  audio.addEventListener("loadedmetadata", () => {
    if (audio.duration <= 600) picosDe(url, 200).then((p) => { picos = p; dibujar(); }).catch(() => {});
  }, { once: true });
  const caja = el("div", { class: "reproductor" }, b, el("div", { class: "onda" }, lienzo, pos), tiempo);
  const raiz = esClonada(ruta) ? el("div", {}, etiquetaClon(), caja) : caja;
  raiz.audio = audio; // para pausarlo cuando se quita de la pantalla
  return raiz;
}

export function duracionDe(ruta) {
  return new Promise((ok) => {
    const a = new Audio(urlDe(ruta));
    a.preload = "metadata";
    a.addEventListener("loadedmetadata", () => ok(Number.isFinite(a.duration) ? a.duration : null));
    a.addEventListener("error", () => ok(null));
  });
}

// ---------- elegir o arrastrar un archivo ----------
const zonas = new Set();
alSoltar((tipo, ruta, punto) => {
  const visibles = [...zonas].filter((z) => z.offsetParent !== null);
  const bajo = punto && visibles.find((z) => {
    const r = z.getBoundingClientRect();
    return punto.x >= r.left && punto.x <= r.right && punto.y >= r.top && punto.y <= r.bottom;
  });
  visibles.forEach((z) => z.classList.toggle("encima", tipo === "encima" && z === bajo));
  const destino = bajo || (visibles.length === 1 ? visibles[0] : null);
  if (tipo === "soltar" && ruta && destino && !document.querySelector("dialog[open]")) destino.recibir(ruta);
});

export function campoArchivo({ etiqueta, extensiones, nombreFiltro, ayuda, al, grande = false }) {
  let ruta = null;
  const nombre = el("p", { class: "zona-texto" });
  const quitar = boton("Quitar", { clase: "discreto", onclick: () => fijar(null) });
  const elegirB = boton("Elegir archivo", {
    onclick: async () => {
      const r = await intentar(() => elegirArchivo([{ name: nombreFiltro, extensions: extensiones }]));
      if (r) recibir(r);
    },
  });
  const zona = el("div", { class: grande ? "zona grande" : "zona" }, grande && icono("subir", "zona-icono"), nombre,
    el("div", { class: "acciones" }, quitar, elegirB));
  const id = nuevoId("archivo");
  elegirB.setAttribute("aria-describedby", id);
  const raiz = el("div", { class: "campo", role: "group", "aria-label": etiqueta },
    el("span", { class: grande ? "etiqueta solo-lector" : "etiqueta", text: etiqueta }), zona, el("p", { class: "ayuda", id, text: ayuda }));
  function fijar(r) {
    ruta = r;
    nombre.textContent = r ? nombreDe(r) : "Arrastra un archivo aquí o elígelo.";
    nombre.title = r || "";
    quitar.hidden = !r;
    al?.(r);
  }
  function recibir(r) {
    const ext = r.split(".").pop().toLowerCase();
    if (!extensiones.includes(ext)) { aviso(`Ese archivo no sirve aquí. Usa ${extensiones.join(", ")}.`, "error"); return; }
    fijar(r);
  }
  zona.recibir = recibir;
  zonas.add(zona);
  ruta = null;
  nombre.textContent = "Arrastra un archivo aquí o elígelo.";
  quitar.hidden = true;
  raiz.valor = () => ruta;
  raiz.fijar = fijar;
  return raiz;
}

export const AUDIO = ["wav", "mp3", "m4a", "flac", "ogg"];
export const VIDEO = ["mp4", "mov", "mkv", "webm", "avi"];

export function cabecera(titulo, detalle, ...derecha) {
  return el("header", { class: "cabecera" },
    el("div", { class: "cabecera-texto" }, el("h1", { text: titulo, tabindex: "-1" }), el("p", { text: detalle })),
    ...derecha);
}

export const nombreApartado = (a) => APARTADOS[a] || a;
export { estado };
