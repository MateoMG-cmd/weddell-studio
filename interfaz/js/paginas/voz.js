import { el, texto, boton, ponerBoton, campo, selector, ponerOpciones, cabecera, selectorIA, botonPrincipal, compositor, panelResultado, listaViva, confirmar, intentar, aviso, vacio, reproductor, nota } from "../componentes.js";
import { icono } from "../iconos.js";
import { estado, refrescar, modeloEnUso, modeloPorId, estaVivo, emitir } from "../estado.js";
import { IDIOMAS, nombreDe, nombreIdioma, MOSTRAR_EN_CARPETA } from "../formato.js";
import { invocar } from "../puente.js";
import { elegirVoz, tonoDe } from "../voz/elegir.js";
import { historial } from "../voz/historial.js";
import { botonMp3, mostrarEnCarpeta, borrarAudio } from "../voz/acciones.js";

const LIMITE = 20000;
const textoVelocidad = (v) => (v === 1 ? "Normal" : `${v.toFixed(2)} veces`);

export default function voz() {
  // Las tomas de una misma petición: { peticion, vozNombre, trabajo, tomas, cuantas }
  let grupo = null;
  let vozId = "";
  let ultimoTexto = ""; // el último que se generó o se trajo del historial
  let pidiendo = false;

  const ia = selectorIA("voz");
  const cuadro = el("textarea", { class: "entrada alto", maxlength: LIMITE, placeholder: "Escribe o pega aquí lo que quieres escuchar.", oninput: contar });
  const cuenta = el("span", { class: "ayuda contador" });
  function contar() { texto(cuenta, `${cuadro.value.length.toLocaleString("es-MX")} de ${LIMITE.toLocaleString("es-MX")}`); }
  contar();
  const idioma = selector([["es", "Español"]], "es", () => actualizar());
  const velocidad = el("input", { type: "range", min: "0.7", max: "1.3", step: "0.05", value: "1" });
  const velTexto = el("span", { class: "ayuda contador" });
  function pintarVelocidad() {
    texto(velTexto, textoVelocidad(Number(velocidad.value)));
    velocidad.setAttribute("aria-valuetext", velTexto.textContent);
  }
  velocidad.addEventListener("input", pintarVelocidad);
  pintarVelocidad();
  const avisoClon = nota("");

  // ---------- voz ----------
  const vocesEnUso = () => {
    const m = modeloEnUso("voz");
    const lista = estado.voces.filter((v) => v.origen === "clonada" || !v.modelo_id || v.modelo_id === m?.id);
    return [...lista.filter((v) => v.origen !== "clonada"), ...lista.filter((v) => v.origen === "clonada")];
  };
  const vozElegida = () => estado.voces.find((v) => v.id === vozId);
  const esClonada = () => vozElegida()?.origen === "clonada";
  const vozNombre = el("b");
  const vozTono = el("small");
  const vozBoton = el("button", {
    type: "button", class: "boton boton-voz", "aria-haspopup": "dialog",
    onclick: () => elegirVoz({
      voces: vocesEnUso(),
      elegida: vozId,
      muestraDe: (v) => ({ voz: v.id, idioma: idioma.value, modelo_id: modeloEnUso(v.origen === "clonada" ? "clonar" : "voz")?.id }),
      puedeOir: (v) => v.origen === "clonada" || Boolean(modeloEnUso("voz")?.instalado),
      alElegir: (id) => { vozId = id; actualizar(); },
    }),
  }, icono("voz"), el("span", { class: "boton-voz-texto" }, vozNombre, vozTono), icono("desplegar"));
  const campoVoz = el("div", { class: "campo ancho" }, el("span", { class: "etiqueta", text: "Voz" }), vozBoton);

  // ---------- generar ----------
  const generar = (peticion) => invocar("hablar", { peticion });
  const principal = botonPrincipal({
    etiqueta: "Generar voz",
    apartados: () => [esClonada() ? "clonar" : "voz"],
    listo: () => !pidiendo,
    alCrear: async () => {
      const peticion = {
        texto: cuadro.value, idioma: idioma.value, voz: vozId, velocidad: Number(velocidad.value),
        modelo_id: modeloEnUso(esClonada() ? "clonar" : "voz")?.id,
      };
      const nombre = vozElegida()?.nombre || "Voz por defecto";
      const trabajo = await generar(peticion);
      grupo?.tomas.forEach((t) => t.audio?.pause());
      grupo = { peticion, vozNombre: nombre, trabajo, tomas: [], cuantas: 0 };
      ultimoTexto = peticion.texto;
    },
  });

  const regenerar = boton("Regenerar", {
    icono: "repetir",
    onclick: async () => {
      if (pidiendo || ocupado()) return;
      const g = grupo;
      pidiendo = true;
      actualizar();
      await intentar(async () => { g.trabajo = await generar(g.peticion); });
      pidiendo = false;
      emitir();
    },
  });
  // Hay una toma en camino.
  const ocupado = () => Boolean(grupo?.trabajo) && (!estado.trabajos.has(grupo.trabajo) || estaVivo(estado.trabajos.get(grupo.trabajo)));

  // ---------- resultado y tomas ----------
  const progreso = panelResultado({
    etiqueta: "Avance",
    vacio: () => vacio("Aquí aparecerá tu audio", "Escribe el texto, elige una voz y genera. Podrás escucharlo, repetirlo y compararlo."),
    listo: () => [],
  });
  const titulo = el("h2", { tabindex: "-1" });
  const datos = el("p", { class: "ayuda" });
  const encabezado = el("div", { class: "tomas-cabeza" }, el("div", {}, titulo, datos), regenerar);
  const lista = el("ol", { class: "tomas-lista", reversed: true });
  const pintarTomas = listaViva(lista, (toma) => {
    const nombre = `Toma ${toma.n}`;
    const audio = reproductor(toma.ruta);
    toma.audio = audio.audio;
    const mp3 = botonMp3(toma.ruta, nombre);
    const nodo = el("li", { class: "toma" },
      el("div", { class: "toma-cabeza" }, el("h3", { text: nombre }), el("span", { class: "ayuda", text: nombreDe(toma.ruta) })),
      audio,
      el("div", { class: "acciones" }, mp3,
        boton(MOSTRAR_EN_CARPETA, { icono: "carpeta", "aria-label": `${MOSTRAR_EN_CARPETA}: ${nombre}`, onclick: () => mostrarEnCarpeta(toma.ruta) }),
        boton("Borrar", {
          clase: "discreto peligro", icono: "borrar", "aria-label": `Borrar la ${nombre.toLowerCase()}`,
          onclick: async () => {
            if (!(await borrarAudio(toma.ruta, nombreDe(toma.ruta)))) return;
            quitarToma(toma.ruta);
            if (grupo) titulo.focus(); else cuadro.focus();
          },
        })));
    return { nodo, actualizar: () => mp3.actualizar() };
  });
  const resultado = el("section", { class: "resultado tomas", "aria-label": "Resultado" }, progreso, encabezado, lista);

  function quitarToma(ruta) {
    if (!grupo) return;
    grupo.tomas.filter((t) => t.ruta === ruta).forEach((t) => t.audio?.pause());
    grupo.tomas = grupo.tomas.filter((t) => t.ruta !== ruta);
    if (!grupo.tomas.length && !ocupado()) grupo = null;
    actualizar();
  }

  function pintarResultado() {
    let t = grupo?.trabajo ? estado.trabajos.get(grupo.trabajo) : null;
    if (t?.estado === "listo") {
      grupo.tomas.unshift({ n: ++grupo.cuantas, ruta: t.resultado.archivos[0] });
      grupo.trabajo = null;
      t = null;
    }
    const tomas = grupo?.tomas || [];
    for (const toma of tomas) if (estado.historial.some((a) => a.ruta === toma.ruta)) toma.enHistorial = true;
    progreso.pintar(t || null);
    progreso.hidden = !t && tomas.length > 0;
    encabezado.hidden = !tomas.length;
    lista.hidden = !tomas.length;
    if (tomas.length) {
      const p = grupo.peticion;
      texto(titulo, tomas.length > 1 ? "Compara tus tomas" : "Listo");
      texto(datos, `${grupo.vozNombre} · ${nombreIdioma(p.idioma)} · Velocidad: ${textoVelocidad(p.velocidad).toLowerCase()}`);
    }
    const enCamino = pidiendo || ocupado();
    ponerBoton(regenerar, enCamino ? "Creando otra toma…" : "Regenerar", "repetir");
    regenerar.setAttribute("aria-disabled", String(enCamino));
    pintarTomas(tomas, (x) => x.ruta);
  }

  // ---------- historial ----------
  async function usarDeNuevo(a) {
    const actual = cuadro.value;
    if (actual.trim() && actual !== a.texto && actual !== ultimoTexto) {
      const si = await confirmar({ titulo: "¿Reemplazar el texto?", mensaje: "Lo que escribiste y no has generado se perderá.", accion: "Reemplazar" });
      if (!si) return;
    }
    cuadro.value = a.texto;
    ultimoTexto = a.texto;
    contar();
    const voces = vocesEnUso();
    const misma = voces.find((v) => v.id === a.voz);
    vozId = misma?.id || voces[0]?.id || "";
    if (a.voz && !misma) aviso(`La voz de ese audio ya no está disponible. Se usará ${voces[0]?.nombre || "la voz por defecto"}.`);
    velocidad.value = String(a.velocidad ?? 1);
    pintarVelocidad();
    actualizar(); // deja los idiomas de la voz elegida
    if (a.idioma && [...idioma.options].some((o) => o.value === a.idioma)) idioma.value = a.idioma;
    cuadro.focus();
    cuadro.scrollIntoView({ block: "center" });
  }
  const audios = historial({ alUsar: usarDeNuevo, alBorrar: quitarToma });

  const form = compositor(principal, () => (cuadro.value.trim() ? null : "Escribe un texto antes de generar la voz."), {
    lienzo: [campo("Texto", cuadro, null, cuenta)],
    franja: [campo("Idioma", idioma), campoVoz, campo("Velocidad", velocidad, null, velTexto)],
    extra: [avisoClon],
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Texto a voz", "Escribe un texto y escúchalo con una voz natural.", ia),
    el("div", { class: "taller" }, form, resultado),
    audios);

  function actualizar() {
    ia.actualizar();
    const voces = vocesEnUso();
    if (!voces.some((v) => v.id === vozId)) vozId = voces[0]?.id || "";
    const v = vozElegida();
    texto(vozNombre, v?.nombre || "Voz por defecto");
    texto(vozTono, tonoDe(v));
    vozBoton.setAttribute("aria-label", `Voz: ${[v?.nombre || "Voz por defecto", tonoDe(v).toLowerCase()].filter(Boolean).join(", ")}. Cambiar voz`);
    vozBoton.disabled = !voces.length;
    const usado = modeloEnUso(esClonada() ? "clonar" : "voz");
    const codigos = usado?.idiomas?.length ? usado.idiomas : Object.keys(IDIOMAS);
    ponerOpciones(idioma, codigos.map((c) => [c, nombreIdioma(c)]));
    avisoClon.hidden = !esClonada();
    texto(avisoClon.lastChild, `Las voces clonadas usan ${modeloPorId(usado?.id)?.nombre || "la IA de Clonar voz"}.`);
    principal.actualizar();
    pintarResultado();
    audios.actualizar();
  }

  // Lo que se borró desde Mis archivos deja de verse también aquí.
  async function alEntrar() {
    try { await refrescar("historial"); } catch { aviso("No se pudo leer tu historial de audios.", "error"); return; }
    for (const t of grupo?.tomas || []) if (t.enHistorial && !estado.historial.some((a) => a.ruta === t.ruta)) quitarToma(t.ruta);
  }

  return { nodo, actualizar, alEntrar };
}
