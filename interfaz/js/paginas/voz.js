import { el, texto, campo, selector, ponerOpciones, cabecera, selectorIA, botonPrincipal, compositor, panelResultado, vacio, reproductor, accionesArchivo, nota } from "../componentes.js";
import { estado, modeloEnUso, modeloPorId } from "../estado.js";
import { IDIOMAS, nombreDe, nombreIdioma } from "../formato.js";
import { invocar } from "../puente.js";

const LIMITE = 20000;

export default function voz() {
  let trabajo = null;
  const ia = selectorIA("voz");
  const cuadro = el("textarea", { class: "entrada alto", maxlength: LIMITE, placeholder: "Escribe o pega aquí lo que quieres escuchar.", oninput: contar });
  const cuenta = el("span", { class: "ayuda contador" });
  function contar() { texto(cuenta, `${cuadro.value.length.toLocaleString("es-MX")} de ${LIMITE.toLocaleString("es-MX")}`); }
  contar();
  const idioma = selector([["es", "Español"]], "es", () => actualizar());
  const vozSel = selector([["", "Voz por defecto"]], "", () => actualizar());
  const velocidad = el("input", { type: "range", min: "0.7", max: "1.3", step: "0.05", value: "1" });
  const velTexto = el("span", { class: "ayuda contador", text: "Normal" });
  velocidad.addEventListener("input", () => {
    const v = Number(velocidad.value);
    texto(velTexto, v === 1 ? "Normal" : `${v.toFixed(2)} veces`);
    velocidad.setAttribute("aria-valuetext", velTexto.textContent);
  });
  const avisoClon = nota("");

  const esClonada = () => estado.voces.find((v) => v.id === vozSel.value)?.origen === "clonada";
  const principal = botonPrincipal({
    etiqueta: "Generar voz",
    apartados: () => [esClonada() ? "clonar" : "voz"],
    alCrear: async () => {
      trabajo = await invocar("hablar", { peticion: {
        texto: cuadro.value, idioma: idioma.value, voz: vozSel.value, velocidad: Number(velocidad.value),
        modelo_id: modeloEnUso(esClonada() ? "clonar" : "voz")?.id,
      } });
    },
  });

  const panel = panelResultado({
    vacio: () => vacio("Aquí aparecerá tu audio", "Escribe el texto, elige una voz y genera. Podrás escucharlo y encontrarlo en Mis archivos."),
    listo: (t) => {
      const ruta = t.resultado.archivos[0];
      return [el("h2", { text: "Listo" }), reproductor(ruta), el("p", { class: "ayuda", text: nombreDe(ruta) }), accionesArchivo(ruta)];
    },
  });

  velocidad.setAttribute("aria-valuetext", "Normal");
  const form = compositor(principal, () => (cuadro.value.trim() ? null : "Escribe un texto antes de generar la voz."), {
    lienzo: [campo("Texto", cuadro, null, cuenta)],
    franja: [campo("Idioma", idioma), campo("Voz", vozSel), campo("Velocidad", velocidad, null, velTexto)],
    extra: [avisoClon],
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Texto a voz", "Escribe un texto y escúchalo con una voz natural.", ia),
    el("div", { class: "taller" }, form, panel));

  function actualizar() {
    ia.actualizar();
    const m = modeloEnUso("voz");
    const voces = estado.voces.filter((v) => v.origen === "clonada" || !v.modelo_id || v.modelo_id === m?.id);
    ponerOpciones(vozSel, [["", "Voz por defecto"], ...voces.map((v) => [v.id, v.origen === "clonada" ? `${v.nombre} (clonada)` : v.nombre])]);
    const usado = esClonada() ? modeloEnUso("clonar") : m;
    const codigos = usado?.idiomas?.length ? usado.idiomas : Object.keys(IDIOMAS);
    ponerOpciones(idioma, codigos.map((c) => [c, nombreIdioma(c)]));
    avisoClon.hidden = !esClonada();
    texto(avisoClon.lastChild, `Las voces clonadas usan ${modeloPorId(usado?.id)?.nombre || "la IA de Clonar voz"}.`);
    principal.actualizar();
    panel.pintar(estado.trabajos.get(trabajo) || null);
  }
  return { nodo, actualizar };
}
