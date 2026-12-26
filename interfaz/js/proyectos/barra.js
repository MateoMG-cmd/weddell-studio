// La barra de abajo del editor: escuchar todo, avance, pausa, exportar y generar.
import { el, texto, boton, ponerBoton, botonPrincipal, barra, ponerBarra, ponerOpciones } from "../componentes.js";

const PAUSAS = [0, 0.2, 0.4, 0.6, 0.8, 1, 1.5, 2, 2.5, 3];
const generarLos = (n, total) => (!total ? "Nada que generar" : n === 0 ? "Todo generado" : n === 1 ? "Generar el que falta" : `Generar los ${n} que faltan`);

export function crearBarra({ alEscuchar, alPausa, alExportar, alGenerar, alCancelar, modelos, queFalta }) {
  let pendientes = 0;
  let total = 0;
  const escuchar = boton("", { onclick: alEscuchar });
  const listos = el("span", { class: "barra-listos" });
  const pausa = el("select", { class: "entrada", "aria-label": "Pausa entre párrafos", onchange: () => alPausa(Number(pausa.value)) });
  const exportar = boton("Exportar", { onclick: alExportar });
  const principal = botonPrincipal({
    etiqueta: () => generarLos(pendientes, total),
    modelos,
    queFalta,
    listo: () => pendientes > 0,
    alCrear: alGenerar,
  });
  principal.type = "button";
  principal.addEventListener("click", () => principal.ejecutar());

  const avanceTexto = el("b", { role: "status" });
  const avanceBarra = barra(0, "Avance de la generación");
  const cancelar = boton("Cancelar", { onclick: alCancelar });
  const avance = el("div", { class: "barra-avance" }, el("div", {}, avanceTexto, avanceBarra), cancelar);
  const extra = el("div");

  const nodo = el("div", { class: "barra-proyecto" }, extra,
    el("div", { class: "barra-fila" }, escuchar, listos,
      el("label", { class: "barra-pausa" }, el("span", { text: "Pausa" }), pausa),
      el("div", { class: "barra-derecha" }, exportar, principal, avance)));

  return {
    nodo,
    extra,
    actualizar(v) {
      ({ pendientes, total } = v);
      const oyendo = v.escucha === "sonando";
      ponerBoton(escuchar, oyendo ? "Pausar" : v.escucha === "pausado" ? "Seguir" : "Escuchar todo", oyendo ? "pausa" : "reproducir");
      escuchar.setAttribute("aria-disabled", String(!v.listos && v.escucha === "nada"));
      texto(listos, `${v.listos} de ${v.total} listos`);
      const valores = PAUSAS.includes(v.pausa) ? PAUSAS : [...PAUSAS, v.pausa].sort((a, b) => a - b);
      ponerOpciones(pausa, valores.map((n) => [String(n), `${n.toLocaleString("es-MX")} s`]), String(v.pausa));
      const enMarcha = Boolean(v.avance);
      const tenia = avance.contains(document.activeElement);
      const tenerFoco = enMarcha && document.activeElement === principal;
      avance.hidden = !enMarcha;
      principal.hidden = enMarcha;
      exportar.setAttribute("aria-disabled", String(enMarcha));
      if (enMarcha) {
        texto(avanceTexto, v.avance.texto);
        ponerBarra(avanceBarra, v.avance.progreso);
      }
      principal.actualizar();
      // El foco no se pierde cuando un botón sustituye al otro.
      if (tenerFoco) cancelar.focus();
      else if (tenia && !enMarcha) (principal.disabled ? escuchar : principal).focus();
    },
  };
}
