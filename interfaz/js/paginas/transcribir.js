import { el, boton, campo, selector, cabecera, selectorIA, botonPrincipal, compositor, campoArchivo, panelResultado, vacio, accionesArchivo, aviso, AUDIO, VIDEO } from "../componentes.js";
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
  const principal = botonPrincipal({
    etiqueta: "Transcribir",
    apartados: () => ["transcribir"],
    alCrear: async () => {
      trabajo = await invocar("transcribir", { peticion: { archivo: archivo.valor(), idioma: idioma.value || null, modelo_id: modeloEnUso("transcribir")?.id } });
    },
  });

  const panel = panelResultado({
    vacio: () => vacio("Aquí aparecerá el texto", "Verás la transcripción completa, cada frase con su minuto y los archivos .txt y .srt para subtítulos."),
    listo: (t) => {
      const r = t.resultado || {};
      const segmentos = Array.isArray(r.datos) ? r.datos : r.datos?.segmentos || [];
      const detectado = r.datos?.idioma;
      return [
        el("h2", { text: "Texto" }),
        detectado ? el("p", { class: "ayuda", text: `Idioma: ${IDIOMAS[detectado] || detectado}` }) : null,
        el("p", { class: "texto-largo", tabindex: "0", text: r.texto || "" }),
        el("div", { class: "acciones" }, boton("Copiar texto", {
          icono: "copiar",
          onclick: () => navigator.clipboard.writeText(r.texto || "").then(() => aviso("Texto copiado."), () => aviso("No se pudo copiar. Selecciona el texto y cópialo.", "error")),
        })),
        segmentos.length ? el("h3", { text: "Por tiempo" }) : null,
        segmentos.length ? el("ol", { class: "segmentos-texto", tabindex: "0", "aria-label": "Frases con su tiempo" },
          segmentos.map((s) => el("li", {}, el("time", { text: reloj(s.inicio) }), el("span", { text: s.texto })))) : null,
        (r.archivos || []).map((ruta) => el("div", {}, el("p", { class: "ayuda", text: nombreDe(ruta) }), accionesArchivo(ruta))),
      ].flat().filter(Boolean);
    },
  });

  const form = compositor(principal, () => (archivo.valor() ? null : "Elige un audio o un video."), { lienzo: [archivo], franja: [campo("Idioma que se habla", idioma)] });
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
