// Lo común de Texto a voz, la caja de Inicio y Doblar: el botón de la voz y pedir el audio.
import { el, texto } from "../componentes.js";
import { icono } from "../iconos.js";
import { invocar } from "../puente.js";
import { elegirVoz } from "./elegir.js";
import { vozPorId, vocesPara, modeloDeVoz, tonoDe } from "./catalogo.js";

export const peticionDeVoz = ({ texto: dicho, idioma, voz, velocidad = 1 }) =>
  ({ texto: dicho, idioma, voz, velocidad, modelo_id: modeloDeVoz(vozPorId(voz), idioma)?.id });
export const hablar = (peticion) => invocar("hablar", { peticion });

// El botón que muestra la voz elegida y abre el diálogo para cambiarla.
export function botonDeVoz({ elegida, idioma, alElegir }) {
  const nombre = el("b");
  const tono = el("small");
  const b = el("button", {
    type: "button", class: "boton boton-voz", "aria-haspopup": "dialog",
    onclick: () => elegirVoz({ idioma: idioma(), elegida: elegida(), alElegir }),
  }, icono("voz"), el("span", { class: "boton-voz-texto" }, nombre, tono), icono("desplegar"));
  b.pintar = () => {
    const v = vozPorId(elegida());
    const dicho = v?.nombre || "Voz por defecto";
    texto(nombre, dicho);
    texto(tono, tonoDe(v));
    b.setAttribute("aria-label", `Voz: ${[dicho, tonoDe(v).toLowerCase()].filter(Boolean).join(", ")}. Cambiar voz`);
    b.disabled = !vocesPara(idioma()).length;
  };
  return b;
}

// Lo que otra pantalla le pasa a Texto a voz: { texto, idioma, voz, velocidad }, todo opcional.
let traido = null;
export function llevarATextoAVoz(datos) { traido = datos; location.hash = "voz"; }
export function tomarLoTraido() { const d = traido; traido = null; return d; }
