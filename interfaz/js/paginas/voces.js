// Voces: escucharlas y elegir con cuál hablar.
import { el, selector, ponerOpciones, cabecera } from "../componentes.js";
import { crearGaleria } from "../voz/galeria.js";
import { idiomasDisponibles, tonoDe } from "../voz/catalogo.js";
import { llevarATextoAVoz } from "../voz/generar.js";

export default function voces() {
  const idioma = selector([["es", "Español"]], "es", () => galeria.pintar());
  idioma.setAttribute("aria-label", "Idioma de las voces");
  const galeria = crearGaleria({
    idioma: () => idioma.value,
    junto: idioma,
    separarMias: true,
    alPulsar: (v) => llevarATextoAVoz({ voz: v.id, idioma: idioma.value }),
    preparar: (t) => t.elegirB.setAttribute("aria-label", [`Usar ${t.v.nombre} en Texto a voz`, tonoDe(t.v).toLowerCase()].filter(Boolean).join(", ")),
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Voces", "Escúchalas y elige la que más te guste.", el("a", { class: "boton primario", href: "#clonar", text: "Crear mi voz" })),
    galeria.nodo);

  return {
    nodo,
    actualizar() {
      ponerOpciones(idioma, idiomasDisponibles());
      galeria.pintar();
    },
    alSalir: galeria.parar,
  };
}
