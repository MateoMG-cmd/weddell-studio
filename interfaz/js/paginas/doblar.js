import { el, texto, campo, selector, ponerOpciones, cabecera, selectorIA, botonPrincipal, compositor, campoArchivo, panelResultado, vacio, video, accionesArchivo, VIDEO } from "../componentes.js";
import { estado, modeloEnUso, emitir } from "../estado.js";
import { IDIOMAS } from "../formato.js";
import { invocar } from "../puente.js";

export default function doblar() {
  let trabajo = null;
  const apartadoVoz = () => {
    const v = estado.voces.find((x) => x.id === vozSel.value);
    return v?.origen === "clonada" ? "clonar" : "voz";
  };
  const archivo = campoArchivo({ etiqueta: "Video", extensiones: VIDEO, nombreFiltro: "Video", ayuda: "Sirven MP4, MOV, MKV, WEBM y AVI.", al: () => emitir(), grande: true });
  const idioma = selector(Object.entries(IDIOMAS), "en");
  const vozSel = selector([["", "Voz 1 (por defecto)"]], "", () => emitir());
  const fondo = el("input", { type: "checkbox", checked: true });

  const iaTexto = selectorIA("transcribir", "Para escuchar");
  const iaTraducir = selectorIA("traducir", "Para traducir");
  const iaClonar = selectorIA("clonar", "Para narrar");
  const iaVoz = selectorIA("voz", "Para narrar");

  const principal = botonPrincipal({
    etiqueta: "Doblar video",
    apartados: () => ["transcribir", "traducir", apartadoVoz()],
    alCrear: async () => {
      trabajo = await invocar("doblar", { peticion: { video: archivo.valor(), idioma: idioma.value, voz: vozSel.value || null, conservar_fondo: fondo.checked } });
    },
  });

  const panel = panelResultado({
    vacio: () => vacio("Aquí aparecerá tu video doblado", "Primero se transcribe, luego se traduce y al final se narra. Un video de 1 minuto puede tardar varios minutos (estimado, depende de tu equipo)."),
    listo: (t) => {
      const archivos = t.resultado?.archivos || [];
      const ruta = archivos.find((r) => /\.(mp4|mov|mkv|webm)$/i.test(r)) || archivos[0];
      return [el("h2", { text: "Listo" }), video(ruta), accionesArchivo(ruta)];
    },
  });

  const form = compositor(principal, () => (archivo.valor() ? null : "Elige el video que quieres doblar."), {
    lienzo: [archivo],
    franja: [campo("Doblar al", idioma), Object.assign(campo("Voz", vozSel), { className: "campo ancho" }),
      el("label", { class: "casilla" }, fondo, el("span", { text: "Conservar el audio de fondo (música y ambiente)" }))],
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Doblar video", "Vuelve a narrar tu video en otro idioma."),
    el("div", { class: "selectores", role: "group", "aria-label": "IA en uso" }, iaTexto, iaTraducir, iaClonar, iaVoz),
    el("div", { class: "taller al-lado" }, form, panel));
  return {
    nodo,
    actualizar() {
      ponerOpciones(vozSel, [["", "Voz 1 (por defecto)"], ...estado.voces.map((v) => [v.id, v.origen === "clonada" ? `${v.nombre} (clonada)` : v.nombre])]);
      const usa = apartadoVoz();
      iaClonar.hidden = usa !== "clonar";
      iaVoz.hidden = usa !== "voz";
      for (const s of [iaTexto, iaTraducir, iaClonar, iaVoz]) s.actualizar();
      principal.actualizar();
      panel.pintar(estado.trabajos.get(trabajo) || null);
    },
  };
}
