// Diálogo para elegir voz escuchándola, entre las que hablan el idioma en uso.
import { el, boton, dialogo } from "../componentes.js";
import { nombreIdioma } from "../formato.js";
import { crearGaleria } from "./galeria.js";

export function elegirVoz({ idioma, elegida, alElegir }) {
  const galeria = crearGaleria({
    idioma: () => idioma,
    alPulsar: (v, marcar) => { marcar(v.id); alElegir(v.id); },
    alSalir: () => d.close(),
  });
  galeria.marcar(elegida);
  galeria.pintar();

  const cerrar = boton("Listo", { clase: "primario", onclick: () => d.close() });
  const d = dialogo("Elegir voz", el("div", { class: "dialogo" },
    el("p", { class: "ayuda", text: `Voces en ${nombreIdioma(idioma).toLowerCase()}.` }), galeria.nodo), [cerrar]);
  d.classList.add("dialogo-voces");
  d.addEventListener("close", galeria.parar);
  galeria.enfocar();
  return d;
}
