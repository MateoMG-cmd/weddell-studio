// IA y equipo: dos pestañas, "Tu equipo" y "Biblioteca".
import { el, cabecera } from "../componentes.js";
import equipo from "./equipo.js";
import biblioteca from "./biblioteca.js";

// [id, rótulo, página, dirección]
const PESTANAS = [["equipo", "Tu equipo", equipo, "#ia"], ["biblioteca", "Biblioteca", biblioteca, "#biblioteca"]];

export default function ia() {
  let activa = null;
  const partes = PESTANAS.map(([id, rotulo, crear, ancla], i) => {
    const pagina = crear();
    const pestana = el("button", {
      type: "button", class: "pestana", role: "tab", id: `pestana-${id}`, "aria-controls": `panel-${id}`, text: rotulo,
      onclick: () => elegir(i),
      onkeydown: (e) => {
        const n = PESTANAS.length;
        const destino = { ArrowRight: (i + 1) % n, ArrowLeft: (i + n - 1) % n, Home: 0, End: n - 1 }[e.key];
        if (destino === undefined) return;
        e.preventDefault();
        elegir(destino);
        partes[destino].pestana.focus();
      },
    });
    const panel = el("div", { role: "tabpanel", id: `panel-${id}`, "aria-labelledby": pestana.id, tabindex: "0" }, pagina.nodo);
    return { id, ancla, pagina, pestana, panel };
  });

  function mostrar(id) {
    if (id === activa) return;
    activa = id;
    const teniaFoco = partes.some((p) => p.id !== id && p.panel.contains(document.activeElement));
    for (const p of partes) {
      const si = p.id === id;
      p.pestana.setAttribute("aria-selected", String(si));
      p.pestana.tabIndex = si ? 0 : -1;
      p.panel.hidden = !si;
      if (si && teniaFoco) p.pestana.focus();
    }
  }
  // La dirección sigue a la pestaña sin sumar pasos al historial.
  function elegir(i) {
    history.replaceState(null, "", partes[i].ancla);
    mostrar(partes[i].id);
  }

  const nodo = el("div", { class: "pagina" },
    cabecera("IA y equipo", "Lo que puede hacer tu computadora y la IA que tienes."),
    el("div", { class: "pestanas", role: "tablist", "aria-label": "IA y equipo" }, partes.map((p) => p.pestana)),
    partes.map((p) => p.panel));
  mostrar("equipo");

  return { nodo, mostrar, actualizar: () => partes.forEach((p) => p.pagina.actualizar()) };
}
