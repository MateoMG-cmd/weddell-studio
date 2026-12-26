import { el, texto, campo, selector, cabecera, selectorIA, botonPrincipal, compositor, campoArchivo, panelResultado, vacio, video, accionesArchivo, VIDEO } from "../componentes.js";
import { estado, modeloEnUso, emitir } from "../estado.js";
import { IDIOMAS } from "../formato.js";
import { invocar } from "../puente.js";
import { vozPorId, vocesPara, modeloDeVoz, vozQueHabla, queFaltaDe, esClonada } from "../voz/catalogo.js";
import { botonDeVoz } from "../voz/generar.js";

export default function doblar() {
  let trabajo = null;
  let vozId = "";
  const archivo = campoArchivo({ etiqueta: "Video", extensiones: VIDEO, nombreFiltro: "Video", ayuda: "Sirven MP4, MOV, MKV, WEBM y AVI.", al: () => emitir(), grande: true });
  const idioma = selector(Object.entries(IDIOMAS), "en", () => {
    const r = vozQueHabla(vozId, idioma.value);
    vozId = r.voz;
    texto(cambio, r.frase);
    emitir();
  });
  const cambio = el("p", { class: "ayuda", role: "status" });
  const vozBoton = botonDeVoz({
    elegida: () => vozId,
    idioma: () => idioma.value,
    alElegir: (id) => { vozId = id; texto(cambio, ""); emitir(); },
  });
  const fondo = el("input", { type: "checkbox", checked: true });

  const iaTexto = selectorIA("transcribir", "Para escuchar");
  const iaTraducir = selectorIA("traducir", "Para traducir");
  const iaClonar = selectorIA("clonar", "Para narrar");

  const principal = botonPrincipal({
    etiqueta: "Doblar video",
    modelos: () => [modeloEnUso("transcribir"), modeloEnUso("traducir"), modeloDeVoz(vozPorId(vozId), idioma.value)].filter(Boolean),
    queFalta: queFaltaDe,
    alCrear: async () => {
      trabajo = await invocar("doblar", { peticion: { video: archivo.valor(), idioma: idioma.value, voz: vozId || null, conservar_fondo: fondo.checked } });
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
    franja: [campo("Doblar al", idioma), el("div", { class: "campo ancho" }, el("span", { class: "etiqueta", text: "Voz" }), vozBoton),
      el("label", { class: "casilla" }, fondo, el("span", { text: "Conservar el audio de fondo (música y ambiente)" }))],
    extra: [cambio],
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Doblar video", "Vuelve a narrar tu video en otro idioma."),
    el("div", { class: "selectores", role: "group", "aria-label": "IA en uso" }, iaTexto, iaTraducir, iaClonar),
    el("div", { class: "taller al-lado" }, form, panel));
  return {
    nodo,
    actualizar() {
      if (!vozPorId(vozId)) vozId = vocesPara(idioma.value)[0]?.id || "";
      vozBoton.pintar();
      iaClonar.hidden = !esClonada(vozPorId(vozId));
      for (const s of [iaTexto, iaTraducir, iaClonar]) s.actualizar();
      principal.actualizar();
      panel.pintar(estado.trabajos.get(trabajo) || null);
    },
  };
}
