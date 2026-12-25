// "Tus audios": el historial de Texto a voz en la misma pantalla.
import { el, texto, boton, listaViva, reproductor, vacio } from "../componentes.js";
import { estado } from "../estado.js";
import { fecha, nombreIdioma, MOSTRAR_EN_CARPETA } from "../formato.js";
import { botonMp3, mostrarEnCarpeta, borrarAudio } from "./acciones.js";

const PASO = 10;

export function historial({ alUsar, alBorrar }) {
  let limite = PASO;
  const titulo = el("h2", { text: "Tus audios", tabindex: "-1" });
  const lista = el("ul", { class: "lista" });
  const sin = vacio("Todavía no tienes audios", "Los que generes aparecerán aquí.");
  const mas = boton("Ver más", {
    onclick: () => {
      const primeraNueva = limite;
      limite += PASO;
      actualizar();
      if (mas.hidden) lista.children[primeraNueva]?.querySelector("button")?.focus();
    },
  });

  function fila(dato) {
    let a = dato;
    let player = null;
    const nombre = a.texto || a.nombre;
    const corto = nombre.length > 60 ? `${nombre.slice(0, 60)}…` : nombre;
    const dicho = el("p", { class: "historial-texto" });
    const info = el("p", { class: "ayuda" });
    const extra = el("div", { class: "historial-escucha" });
    extra.hidden = true;
    const escuchar = boton("Escuchar", {
      icono: "reproducir", "aria-expanded": "false", "aria-label": `Escuchar: ${corto}`,
      onclick: () => {
        extra.hidden = !extra.hidden;
        escuchar.setAttribute("aria-expanded", String(!extra.hidden));
        if (extra.hidden) { player?.audio.pause(); return; }
        if (!player) { player = reproductor(a.ruta); extra.append(player); }
      },
    });
    const usar = boton("Usar de nuevo", { icono: "repetir", "aria-label": `Usar de nuevo: ${corto}`, onclick: () => alUsar(a) });
    const mp3 = botonMp3(a.ruta, corto);
    const nodo = el("li", { class: "historial-fila" },
      el("div", { class: "historial-dato" }, dicho, info),
      el("div", { class: "acciones" }, escuchar, usar, mp3,
        boton("", { clase: "solo-icono", icono: "carpeta", title: MOSTRAR_EN_CARPETA, "aria-label": `${MOSTRAR_EN_CARPETA}: ${corto}`, onclick: () => mostrarEnCarpeta(a.ruta) }),
        boton("", {
          clase: "solo-icono discreto peligro", icono: "borrar", title: "Borrar", "aria-label": `Borrar: ${corto}`,
          onclick: async () => {
            if (!(await borrarAudio(a.ruta, a.nombre))) return;
            player?.audio.pause();
            alBorrar(a.ruta);
            titulo.focus();
          },
        })),
      extra);
    return {
      nodo,
      actualizar(x) {
        a = x;
        texto(dicho, x.texto || x.nombre);
        texto(info, [x.voz_nombre, x.idioma && nombreIdioma(x.idioma), fecha(x.fecha)].filter(Boolean).join(" · "));
        usar.hidden = !x.texto;
        mp3.actualizar();
      },
    };
  }

  const pintar = listaViva(lista, fila);
  const raiz = el("section", { class: "historial", "aria-label": "Tus audios" }, titulo, sin, lista, el("div", { class: "acciones" }, mas));
  function actualizar() {
    const todos = estado.historial;
    sin.hidden = todos.length > 0;
    lista.hidden = !todos.length;
    mas.hidden = todos.length <= limite;
    pintar(todos.slice(0, limite), (a) => a.ruta);
  }
  raiz.actualizar = actualizar;
  return raiz;
}
