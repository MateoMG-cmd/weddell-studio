import { el, boton, campo, selector, cabecera, selectorIA, botonPrincipal, compositor, campoArchivo, panelResultado, vacio, accionesArchivo, aviso, intentar, AUDIO, VIDEO } from "../componentes.js";
import { estado, modeloEnUso, emitir } from "../estado.js";
import { IDIOMAS, reloj, nombreDe } from "../formato.js";
import { invocar } from "../puente.js";

export default function transcribir() {
  let trabajo = null;
  const ia = selectorIA("transcribir");
  const archivo = campoArchivo({
    etiqueta: "Audio o video", extensiones: [...AUDIO, ...VIDEO], nombreFiltro: "Audio o video",
    ayuda: "Sirven MP3, WAV, M4A, MP4, MOV y otros formatos comunes.", al: () => emitir(), grande: true,
  });
  const idioma = selector([["", "Detectar el idioma"], ...Object.entries(IDIOMAS)], "");
  const nombres = el("input", { type: "text", class: "entrada", maxlength: "300", autocomplete: "off", spellcheck: "false", placeholder: "Yiyi, Ñuñoa, Weddell" });
  const principal = botonPrincipal({
    etiqueta: "Transcribir",
    apartados: () => ["transcribir"],
    alCrear: async () => {
      trabajo = await invocar("transcribir", { peticion: { archivo: archivo.valor(), idioma: idioma.value || null, nombres: nombres.value.trim() || null, modelo_id: modeloEnUso("transcribir")?.id } });
    },
  });

  // Una caja por frase: así los subtítulos conservan sus tiempos.
  function corregir(t, ruta, segmentos) {
    const cajas = segmentos.map((s) => {
      const caja = el("textarea", { class: "entrada", rows: "1", "aria-label": `Frase en ${reloj(s.inicio)}` });
      caja.value = s.texto;
      return caja;
    });
    const cerrar = () => { panel.olvidar(); panel.pintar(t); panel.querySelector(".corregir")?.focus(); };
    const guardar = boton("Guardar cambios", { clase: "principal", onclick: async () => {
      guardar.disabled = true;
      const r = await intentar(() => invocar("corregir_transcripcion", { ruta, segmentos: segmentos.map((s, i) => ({ ...s, texto: cajas[i].value })) }));
      guardar.disabled = false;
      if (!r) return;
      t.resultado.texto = r.texto;
      t.resultado.datos.segmentos = r.segmentos;
      aviso("Cambios guardados en el texto y en los subtítulos.");
      cerrar();
    } });
    panel.replaceChildren(
      el("h2", { text: "Corregir el texto" }),
      el("p", { class: "ayuda", text: "Cambia lo que haga falta. Si dejas una frase vacía, se quita." }),
      el("ol", { class: "segmentos-texto editando" }, segmentos.map((s, i) => el("li", {}, el("time", { text: reloj(s.inicio) }), cajas[i]))),
      el("div", { class: "acciones" }, guardar, boton("Cancelar", { onclick: cerrar })));
    cajas[0]?.focus();
  }

  const panel = panelResultado({

    vacio: () => vacio("Aquí aparecerá el texto", "Verás la transcripción completa, cada frase con su minuto y los archivos .txt y .srt para subtítulos."),
    listo: (t) => {
      const r = t.resultado || {};
      const segmentos = Array.isArray(r.datos) ? r.datos : r.datos?.segmentos || [];
      const txt = (r.archivos || []).find((a) => a.toLowerCase().endsWith(".txt"));
      const detectado = r.datos?.idioma;
      return [
        el("h2", { text: "Texto" }),
        detectado ? el("p", { class: "ayuda", text: `Idioma: ${IDIOMAS[detectado] || detectado}` }) : null,
        el("p", { class: "texto-largo", tabindex: "0", text: r.texto || "" }),
        el("div", { class: "acciones" }, boton("Copiar texto", {
          icono: "copiar",
          onclick: () => navigator.clipboard.writeText(r.texto || "").then(() => aviso("Texto copiado."), () => aviso("No se pudo copiar. Selecciona el texto y cópialo.", "error")),
        }), txt && segmentos.length ? boton("Corregir", { icono: "editar", clase: "corregir", onclick: () => corregir(t, txt, segmentos) }) : null),
        segmentos.length ? el("h3", { text: "Por tiempo" }) : null,
        segmentos.length ? el("ol", { class: "segmentos-texto", tabindex: "0", "aria-label": "Frases con su tiempo" },
          segmentos.map((s) => el("li", {}, el("time", { text: reloj(s.inicio) }), el("span", { text: s.texto })))) : null,
        (r.archivos || []).map((ruta) => el("div", {}, el("p", { class: "ayuda", text: nombreDe(ruta) }), accionesArchivo(ruta))),
      ].flat().filter(Boolean);
    },
  });

  const nombresCampo = campo("Nombres o palabras difíciles (opcional)", nombres, "Escríbelos como quieres que salgan, separados por comas. Es una pista: no siempre acierta.");
  nombresCampo.classList.add("crece");

  const form = compositor(principal, () => (archivo.valor() ? null : "Elige un audio o un video."), { lienzo: [archivo], franja: [nombresCampo, campo("Idioma que se habla", idioma)] });
  const nodo = el("div", { class: "pagina" },
    cabecera("Transcribir", "Convierte un audio o un video en texto y subtítulos.", ia),
    el("div", { class: "taller al-lado" }, form, panel));
  return {
    nodo,
    actualizar() {
      ia.actualizar();
      principal.actualizar();
      panel.pintar(estado.trabajos.get(trabajo) || null);
    },
  };
}
