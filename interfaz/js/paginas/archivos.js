import { el, vaciar, texto, boton, segmentos, listaViva, cabecera, vacio, confirmar, intentar, reproductor, video, dialogo, etiquetaClon } from "../componentes.js";
import { icono } from "../iconos.js";
import { estado, refrescar } from "../estado.js";
import { claseArchivo, tamano, fecha, esClonada, MOSTRAR_EN_CARPETA } from "../formato.js";
import { invocar, urlDe } from "../puente.js";

const CLASES = [["", "Todo"], ["audio", "Audio"], ["texto", "Textos y subtítulos"], ["imagen", "Imágenes"], ["video", "Videos"], ["proyectos", "Proyectos"]];
const ICONOS = { audio: "voz", texto: "transcribir", imagen: "imagen", video: "video" };

function ver(a, clase) {
  const cerrar = boton("Cerrar", { onclick: () => d.close() });
  const contenido = clase === "imagen" ? el("img", { class: "vista", src: urlDe(a.ruta), alt: a.nombre }) : video(a.ruta);
  const d = dialogo(a.nombre, contenido, [cerrar]);
}

function fila(a) {
  const clase = claseArchivo(a.ruta);
  const extra = el("div", { class: "archivo-extra" });
  extra.hidden = true;
  const miniatura = el("div", { class: "archivo-vista" }, clase === "imagen" ? el("img", { src: urlDe(a.ruta), alt: "" }) : icono(ICONOS[clase]));
  const info = el("p", { class: "ayuda" });
  const acciones = el("div", { class: "acciones" });
  if (clase === "audio") {
    const escuchar = boton("Escuchar", {
      "aria-expanded": "false", "aria-label": `Escuchar ${a.nombre}`,
      onclick: () => {
        extra.hidden = !extra.hidden;
        escuchar.setAttribute("aria-expanded", String(!extra.hidden));
        if (!extra.hidden && !extra.firstChild) extra.append(reproductor(a.ruta));
      },
    });
    acciones.append(escuchar);
  } else if (clase === "texto") {
    acciones.append(boton("Abrir", { "aria-label": `Abrir ${a.nombre}`, onclick: () => intentar(() => invocar("abrir_archivo", { ruta: a.ruta })) }));
  } else acciones.append(boton("Ver", { "aria-label": `Ver ${a.nombre}`, onclick: () => ver(a, clase) }));
  acciones.append(
    boton("", { clase: "solo-icono", icono: "carpeta", title: MOSTRAR_EN_CARPETA, "aria-label": `${MOSTRAR_EN_CARPETA}: ${a.nombre}`, onclick: () => intentar(() => invocar("mostrar_en_carpeta", { ruta: a.ruta })) }),
    boton("", {
      clase: "solo-icono discreto peligro", icono: "borrar", title: "Borrar", "aria-label": `Borrar ${a.nombre}`,
      onclick: async () => {
        const si = await confirmar({ titulo: "¿Borrar este archivo?", mensaje: `«${a.nombre}» se borra de tu equipo y libera ${tamano(a.bytes)}. No se puede recuperar.`, accion: "Borrar", peligro: true });
        if (si) await intentar(async () => { await invocar("borrar_archivo", { ruta: a.ruta }); await refrescar("archivos", "equipo"); refrescar("historial").catch(() => {}); });
      },
    }));
  const nodo = el("li", { class: "archivo" }, miniatura, el("div", {}, el("p", { class: "archivo-nombre", text: a.nombre }), esClonada(a.ruta) ? etiquetaClon() : null, info), acciones, extra);
  return { nodo, actualizar: (x) => texto(info, [x.tipo === "proyectos" && "Proyecto", fecha(x.fecha), tamano(x.bytes)].filter(Boolean).join(" · ")) };
}

export default function archivos() {
  const filtro = segmentos("Tipo de archivo", CLASES, "", () => actualizar(), { oculta: true });
  const lista = el("ul", { class: "lista" });
  const pintar = listaViva(lista, fila);
  const sin = vacio("Todavía no hay nada aquí", "Lo que crees se guarda solo y aparece en esta lista.", el("a", { class: "boton", href: "#voz", text: "Crear mi primer audio" }));
  const nodo = el("div", { class: "pagina" }, cabecera("Mis archivos", "Todo lo que has creado, en un solo lugar."), filtro, sin, lista);
  function actualizar() {
    const visibles = estado.archivos.filter((a) => !filtro.valor() || (filtro.valor() === "proyectos" ? a.tipo === "proyectos" : claseArchivo(a.ruta) === filtro.valor()));
    sin.hidden = visibles.length > 0;
    lista.hidden = !visibles.length;
    pintar(visibles, (a) => a.ruta);
  }
  return { nodo, actualizar, alEntrar: () => refrescar("archivos").catch(() => {}) };
}
