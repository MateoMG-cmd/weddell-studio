// Diálogo de proyecto nuevo.
import { el, texto, boton, campo, selector, dialogo, intentar, aviso } from "../componentes.js";
import { icono } from "../iconos.js";
import { invocar, elegirArchivo } from "../puente.js";
import { elegirVoz } from "../voz/elegir.js";
import { vocesPara, idiomasDisponibles, vozQueHabla } from "../voz/catalogo.js";
import { LIMITE_LETRAS, vozDe } from "./modelo.js";

export function proyectoNuevo(alCrear) {
  let vozId = vocesPara("es")[0]?.id || "";
  let creando = false;
  const nombre = el("input", { class: "entrada", maxlength: "120", autocomplete: "off", placeholder: "Por ejemplo, El faro de Yiyi" });
  const cambio = el("p", { class: "ayuda", role: "status" });
  const idioma = selector(idiomasDisponibles(), "es", () => {
    const r = vozQueHabla(vozId, idioma.value);
    vozId = r.voz;
    texto(cambio, r.frase);
    pintarVoz();
  });
  const vozNombre = el("span", { class: "boton-voz-texto" });
  const vozB = el("button", {
    type: "button", class: "boton boton-voz", "aria-haspopup": "dialog",
    onclick: () => elegirVoz({
      idioma: idioma.value,
      elegida: vozId,
      alElegir: (id) => { vozId = id; texto(cambio, ""); pintarVoz(); },
    }),
  }, icono("voz"), vozNombre, icono("desplegar"));
  function pintarVoz() {
    const n = vozDe(vozId)?.nombre || "Voz por defecto";
    texto(vozNombre, n);
    vozB.setAttribute("aria-label", `Voz para todo el texto: ${n}. Cambiar voz`);
  }
  pintarVoz();

  const cuadro = el("textarea", { class: "entrada", placeholder: "Pega aquí tu texto. También puedes dejarlo vacío y escribirlo después." });
  const cuenta = el("span", { class: "ayuda contador" });
  const error = el("p", { class: "error-campo", role: "alert" });
  const pasado = () => cuadro.value.length > LIMITE_LETRAS;
  function contar() {
    texto(cuenta, `${cuadro.value.length.toLocaleString("es-MX")} de ${LIMITE_LETRAS.toLocaleString("es-MX")}`);
    texto(error, pasado() ? "El texto es demasiado largo. Quita una parte o haz dos proyectos." : "");
  }
  cuadro.addEventListener("input", contar);
  nombre.addEventListener("input", () => texto(error, ""));
  contar();

  const archivo = boton("Abrir un archivo .txt", {
    icono: "abrir",
    onclick: () => intentar(async () => {
      const ruta = await elegirArchivo([{ name: "Texto", extensions: ["txt", "md"] }]);
      if (!ruta) return;
      const r = await invocar("leer_texto", { ruta });
      cuadro.value = r.texto;
      if (!nombre.value.trim()) nombre.value = r.nombre;
      contar();
      aviso(`Se abrió «${r.nombre}».`);
    }),
  });

  const crear = el("button", { type: "submit", class: "boton primario" }, el("span", { text: "Crear proyecto" }));
  const form = el("form", {
    class: "dialogo", novalidate: true,
    onsubmit: async (e) => {
      e.preventDefault();
      if (creando || pasado()) return;
      if (!nombre.value.trim()) { texto(error, "Ponle un nombre al proyecto."); nombre.focus(); return; }
      creando = true;
      crear.disabled = true;
      const p = await intentar(() => invocar("crear_proyecto", { nombre: nombre.value.trim(), idioma: idioma.value, voz: vozId, texto: cuadro.value }));
      creando = false;
      crear.disabled = false;
      if (!p) return;
      d.close();
      alCrear(p);
    },
  },
  campo("Nombre", nombre),
  el("div", { class: "nuevo-fila" }, campo("Idioma", idioma), el("div", { class: "campo" }, el("span", { class: "etiqueta", text: "Voz para todo el texto" }), vozB)),
  cambio,
  campo("Texto", cuadro, "Una línea en blanco separa un párrafo del siguiente.", cuenta),
  el("div", { class: "acciones" }, archivo),
  error,
  el("div", { class: "dialogo-pie" }, boton("Cancelar", { onclick: () => d.close() }), crear));
  const d = dialogo("Proyecto nuevo", form, []);
  d.querySelector(":scope > .dialogo > .dialogo-pie").remove();
  nombre.focus();
}
