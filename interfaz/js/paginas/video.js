import { el, vaciar, texto, campo, segmentos, cabecera, selectorIA, botonPrincipal, compositor, campoArchivo, panelResultado, vacio, video as verVideo, accionesArchivo, nota } from "../componentes.js";
import { estado, modeloEnUso, emitir } from "../estado.js";
import { invocar, urlDe } from "../puente.js";
import { dondeInicial, TEXTO_NUBE } from "./imagen.js";

let pendiente = null;
let recibir = null;
export function paraAnimar(ruta) {
  pendiente = ruta;
  if (recibir) recibir();
}

// opciones.imagen_inicial: false/"no" la oculta, "requerida" la exige; lo demás es opcional.
function modoImagen(modelo) {
  const v = modelo?.opciones?.imagen_inicial;
  if (v === false || v === "no") return "no";
  if (v === "requerida" || v === "obligatoria") return "requerida";
  return "opcional";
}

export default function video() {
  let trabajo = null;
  const ia = selectorIA("video");
  const muestra = el("div");
  const inicial = campoArchivo({
    etiqueta: "Imagen inicial", extensiones: ["png", "jpg", "jpeg", "webp", "svg"], nombreFiltro: "Imagen",
    ayuda: "El video empieza en esta imagen.",
    al: (ruta) => { vaciar(muestra, ruta ? el("img", { class: "vista", src: urlDe(ruta), alt: "Imagen inicial elegida" }) : null); emitir(); },
  });
  const desc = el("textarea", { class: "entrada", placeholder: "Qué se mueve. Por ejemplo, las olas rompen y la cámara se acerca despacio." });
  const segundos = el("input", { type: "range", min: "2", max: "5", step: "1", value: "3" });
  const segTexto = el("span", { class: "ayuda contador", text: "3 segundos" });
  segundos.addEventListener("input", () => { texto(segTexto, `${segundos.value} segundos`); segundos.setAttribute("aria-valuetext", segTexto.textContent); });
  const donde = segmentos("Dónde crearlo", [["pc", "En mi equipo"], ["nube", "En la nube"]], dondeInicial("video"), () => emitir());
  const nube = nota(TEXTO_NUBE, "aviso");
  const modo = () => (donde.valor() === "nube" ? "opcional" : modoImagen(modeloEnUso("video")));

  const principal = botonPrincipal({
    etiqueta: "Crear video",
    apartados: () => (donde.valor() === "pc" ? ["video"] : []),
    alCrear: async () => {
      trabajo = await invocar("crear_video", { peticion: {
        imagen: modo() === "no" ? null : inicial.valor(), texto: desc.value.trim(), segundos: Number(segundos.value),
        donde: donde.valor(), modelo_id: donde.valor() === "pc" ? modeloEnUso("video")?.id : undefined,
      } });
    },
  });

  const panel = panelResultado({
    vacio: () => vacio("Aquí aparecerá tu video", "Son clips cortos. Hacer uno puede tardar varios minutos (estimado, depende de tu equipo)."),
    listo: (t) => { const ruta = t.resultado.archivos[0]; return [el("h2", { text: "Listo" }), verVideo(ruta), accionesArchivo(ruta)]; },
  });

  const form = compositor(principal, () => {
    if (modo() === "requerida" && !inicial.valor()) return "Esta IA necesita una imagen inicial.";
    if (!desc.value.trim()) return "Describe qué debe pasar en el video.";
    return null;
  }, {
    lienzo: [campo("Descripción", desc), inicial, muestra],
    franja: [Object.assign(campo("Duración", segundos, null, segTexto), { className: "campo ancho" }), donde],
    extra: [nube],
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Crear video", "Anima una imagen o crea un clip corto a partir de un texto.", ia),
    el("div", { class: "taller al-lado" }, form, panel));

  recibir = () => { if (pendiente) { const r = pendiente; pendiente = null; inicial.fijar(r); } };
  recibir();
  return {
    nodo,
    actualizar() {
      ia.hidden = donde.valor() === "nube";
      ia.actualizar();
      nube.hidden = donde.valor() !== "nube";
      const m = modo();
      inicial.hidden = muestra.hidden = m === "no";
      texto(inicial.querySelector(".etiqueta"), m === "opcional" ? "Imagen inicial (opcional)" : "Imagen inicial");
      principal.actualizar();
      panel.pintar(estado.trabajos.get(trabajo) || null);
    },
  };
}
