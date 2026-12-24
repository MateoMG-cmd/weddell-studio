import { el, vaciar, texto, boton, campo, segmentos, cabecera, selectorIA, botonPrincipal, compositor, panelResultado, vacio, accionesArchivo, nota } from "../componentes.js";
import { estado, modeloEnUso, emitir } from "../estado.js";
import { claseArchivo, nombreDe } from "../formato.js";
import { invocar, urlDe } from "../puente.js";
import { paraAnimar } from "./video.js";

const ESTILOS = ["Foto realista", "Ilustración", "Cine", "Anime", "3D", "Sin estilo"];
const FORMATOS = [["1:1", 1024, 1024, "r11"], ["16:9", 1344, 768, "r169"], ["9:16", 768, 1344, "r916"], ["4:3", 1152, 896, "r43"], ["3:4", 896, 1152, "r34"]];

export const TEXTO_NUBE = "En la nube, tu descripción (y la imagen, si usas una) se envían a Hugging Face para crear el resultado. No se quedan solo en tu equipo.";

export function dondeInicial(apartado) {
  // A la nube solo se va si la persona lo eligió.
  return estado.ajustes.donde_visual === "nube" ? "nube" : "pc";
}

export default function imagen() {
  let trabajo = null;
  let vista = null;
  const ia = selectorIA("imagen");
  const desc = el("textarea", { class: "entrada", placeholder: "Por ejemplo, un faro junto al mar al atardecer, con gaviotas." });
  const estilo = segmentos("Estilo", ESTILOS.map((e) => [e, e]), "Foto realista");
  const formato = segmentos("Formato", FORMATOS.map(([n, , , c]) => [n, n, el("span", { class: "formato-fila", "aria-hidden": "true" }, el("span", { class: `mini ${c}` }))]), "1:1", null, { clase: "formato" });
  const donde = segmentos("Dónde crearla", [["pc", "En mi equipo"], ["nube", "En la nube"]], dondeInicial("imagen"), () => emitir());
  const nube = nota(TEXTO_NUBE, "aviso");
  const pasos = el("input", { class: "entrada", type: "number", min: "1", max: "100", inputmode: "numeric", placeholder: "Automático" });
  const semilla = el("input", { class: "entrada", type: "number", min: "0", inputmode: "numeric", placeholder: "Al azar" });
  const avanzado = el("details", { class: "avanzado" }, el("summary", { text: "Opciones avanzadas" }),
    el("div", { class: "duo" },
      campo("Pasos", pasos, "Más pasos: más detalle y más tiempo."),
      campo("Semilla", semilla, "El mismo número repite el resultado.")));

  const principal = botonPrincipal({
    etiqueta: "Crear imagen",
    apartados: () => (donde.valor() === "pc" ? ["imagen"] : []),
    alCrear: async () => {
      const [, ancho, alto] = FORMATOS.find(([n]) => n === formato.valor());
      vista = null;
      trabajo = await invocar("crear_imagen", { peticion: {
        texto: desc.value.trim(), estilo: estilo.valor(), ancho, alto,
        pasos: pasos.value ? Number(pasos.value) : undefined, semilla: semilla.value ? Number(semilla.value) : undefined,
        donde: donde.valor(), modelo_id: donde.valor() === "pc" ? modeloEnUso("imagen")?.id : undefined,
      } });
    },
  });

  const mostrar = (ruta) => [
    el("img", { class: "vista", src: urlDe(ruta), alt: `Imagen creada: ${nombreDe(ruta)}` }),
    accionesArchivo(ruta, [boton("Animar esta imagen", { icono: "video", onclick: () => { paraAnimar(ruta); location.hash = "video"; } })]),
  ];
  const panel = panelResultado({
    vacio: () => vacio("Aquí aparecerá tu imagen", "Describe qué quieres ver: el tema, el lugar y la luz. Mientras más claro, mejor sale."),
    listo: (t) => mostrar(t.resultado.archivos[0]),
  });
  const elegida = el("section", { class: "resultado", "aria-label": "Imagen elegida" });
  const galeria = el("div", { class: "galeria" });
  const recientes = el("section", { "aria-label": "Imágenes recientes" }, el("h2", { text: "Recientes" }), galeria);

  const form = compositor(principal, () => (desc.value.trim() ? null : "Describe la imagen que quieres."), {
    lienzo: [campo("Descripción", desc)],
    franja: [estilo, formato, donde],
    extra: [nube, avanzado],
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Crear imagen", "Describe lo que quieres y la IA lo dibuja.", ia),
    el("div", { class: "taller" }, form, el("div", { class: "columna-derecha" }, panel, elegida, recientes)));

  let firmaGaleria = "";
  return {
    nodo,
    actualizar() {
      ia.hidden = donde.valor() === "nube";
      ia.actualizar();
      nube.hidden = donde.valor() !== "nube";
      principal.actualizar();
      panel.hidden = Boolean(vista);
      elegida.hidden = !vista;
      panel.pintar(estado.trabajos.get(trabajo) || null);
      const imagenes = estado.archivos.filter((a) => claseArchivo(a.ruta) === "imagen").slice(0, 12);
      const firma = `${vista}|${imagenes.map((a) => a.ruta).join()}`;
      if (firma === firmaGaleria) return;
      firmaGaleria = firma;
      recientes.hidden = !imagenes.length;
      vaciar(elegida, vista ? mostrar(vista) : null);
      vaciar(galeria, imagenes.map((a) => el("button", {
        type: "button", "aria-pressed": String(a.ruta === vista), "aria-label": `Ver ${a.nombre}`, "data-ruta": a.ruta,
        onclick: () => {
          vista = vista === a.ruta ? null : a.ruta;
          emitir();
          queueMicrotask(() => queueMicrotask(() => [...galeria.children].find((b) => b.dataset.ruta === a.ruta)?.focus()));
        },
      }, el("img", { src: urlDe(a.ruta), alt: "" }))));
    },
  };
}
