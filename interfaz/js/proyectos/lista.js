// La lista de proyectos.
import { el, texto, boton, cabecera, listaViva, confirmar, intentar, vacio } from "../componentes.js";
import { fecha, reloj } from "../formato.js";
import { invocar } from "../puente.js";
import { trabajoDe, ocupado, olvidar, exportados } from "./trabajo.js";
import { proyectoNuevo } from "./nuevo.js";

export function crearListaProyectos({ alAbrir, alCrear }) {
  let proyectos = null;
  const nuevo = () => boton("Proyecto nuevo", { clase: "primario grande", icono: "mas", onclick: () => proyectoNuevo(alCrear) });
  const arriba = nuevo();
  const lista = el("ul", { class: "lista" });
  const sin = vacio("Todavía no tienes proyectos", "Sirven para narrar cuentos, guiones o capítulos y volver a generar solo el párrafo que corrijas.");
  const filas = new Map();

  const pintar = listaViva(lista, (dato) => {
    let x = dato;
    const nombre = el("p", { class: "proyecto-nombre" });
    const datos = el("p", { class: "ayuda" });
    const abrir = boton("Abrir", { onclick: () => alAbrir(x.id) });
    const borrar = boton("", { clase: "solo-icono discreto peligro", icono: "borrar", title: "Borrar", onclick: () => borrarProyecto(x) });
    const nodo = el("li", { class: "proyecto" }, el("div", { class: "proyecto-dato" }, nombre, datos), el("div", { class: "acciones" }, abrir, borrar));
    filas.set(dato.id, abrir);
    return {
      nodo,
      actualizar(d) {
        x = d;
        texto(nombre, d.nombre);
        const haciendo = ocupado(d.id) && (trabajoDe(d.id).tipo === "exportar" ? "Exportando…" : "Generando…");
        texto(datos, [`${d.listos} de ${d.parrafos} listos`, `${reloj(d.segundos)} de audio`, fecha(d.cambiado), haciendo].filter(Boolean).join(" · "));
        abrir.setAttribute("aria-label", `Abrir ${d.nombre}`);
        borrar.setAttribute("aria-label", `Borrar ${d.nombre}`);
      },
    };
  });

  async function borrarProyecto(x) {
    const si = await confirmar({
      titulo: `¿Borrar «${x.nombre}»?`,
      mensaje: "Se borran el proyecto y sus audios, y no se pueden recuperar. Lo que ya exportaste se conserva.",
      accion: "Borrar proyecto", peligro: true,
    });
    if (!si) return;
    await intentar(async () => {
      await invocar("borrar_proyecto", { id: x.id });
      olvidar(x.id);
      exportados.delete(x.id);
      await cargar();
      (filas.get(proyectos[0]?.id) || arriba).focus();
    });
  }

  const nodo = el("div", { class: "pagina" },
    cabecera("Proyectos", "Textos largos, párrafo por párrafo, cada uno con su voz.", arriba), sin, lista);

  function actualizar() {
    sin.hidden = !proyectos || proyectos.length > 0;
    lista.hidden = !proyectos?.length;
    pintar(proyectos || [], (x) => x.id);
  }
  async function cargar() {
    await intentar(async () => { proyectos = await invocar("proyectos"); });
    actualizar();
  }
  actualizar();

  return { nodo, actualizar, cargar, enfocar: (id) => (filas.get(id) || arriba).focus() };
}
