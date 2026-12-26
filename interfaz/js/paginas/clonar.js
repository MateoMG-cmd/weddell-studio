import { el, vaciar, texto, boton, campo, selector, ponerOpciones, cabecera, selectorIA, botonPrincipal, compositor, campoArchivo, reproductor, listaViva, confirmar, intentar, aviso, duracionDe, nota, AUDIO, etiquetaBeta, NOTA_BETA } from "../componentes.js";
import { icono } from "../iconos.js";
import { estado, refrescar, modeloEnUso, esperarTrabajo, emitir } from "../estado.js";
import { IDIOMAS } from "../formato.js";
import { invocar } from "../puente.js";

export default function clonar() {
  const ia = selectorIA("clonar");
  let duracion = null;
  let transcribiendo = false;

  const escucha = el("div");
  const medida = el("p", { class: "ayuda", role: "status" });
  const audio = campoArchivo({
    etiqueta: "Audio de la voz",
    extensiones: AUDIO,
    nombreFiltro: "Audio",
    ayuda: "Entre 5 y 20 segundos, una sola persona y sin música.",
    grande: true,
    al: async (ruta) => {
      duracion = null;
      vaciar(escucha, ruta ? reproductor(ruta) : null);
      texto(medida, "");
      emitir();
      if (!ruta) return;
      duracion = await duracionDe(ruta);
      if (ruta === audio.valor() && duracion !== null) {
        const fuera = duracion < 5 || duracion > 20;
        medida.className = fuera ? "error-campo" : "ayuda";
        texto(medida, `Dura ${Math.round(duracion)} segundos.${fuera ? " Recorta el audio para que quede entre 5 y 20." : ""}`);
      }
      emitir();
    },
  });
  const nombre = el("input", { class: "entrada", maxlength: "60", placeholder: "Por ejemplo, Mi voz" });
  const idioma = selector([["es", "Español"]], "es");
  const dicho = el("textarea", { class: "entrada corto", placeholder: "Lo que se oye en el audio, tal cual." });
  const transcribirB = boton("Transcribirlo solo", {
    clase: "discreto", icono: "transcribir",
    onclick: async () => {
      const ruta = audio.valor();
      if (!ruta) { aviso("Primero elige el audio.", "error"); return; }
      if (!modeloEnUso("transcribir")?.instalado) { aviso("Para esto descarga antes una IA de Transcribir en la Biblioteca.", "error"); return; }
      transcribiendo = true;
      actualizar();
      await intentar(async () => {
        const id = await invocar("transcribir", { peticion: { archivo: ruta, idioma: idioma.value } });
        const t = await esperarTrabajo(id);
        if (t.estado === "listo") dicho.value = t.resultado?.texto || "";
        else if (t.error) aviso(t.error, "error");
      });
      transcribiendo = false;
      actualizar();
    },
  });
  const permiso = el("input", { type: "checkbox" });

  const principal = botonPrincipal({
    etiqueta: "Guardar voz",
    apartados: () => ["clonar"],
    alCrear: async () => {
      await invocar("guardar_voz", { peticion: { nombre: nombre.value.trim(), audio: audio.valor(), texto_ref: dicho.value.trim(), idioma: idioma.value, consentimiento: permiso.checked } });
      aviso(`Se guardó la voz «${nombre.value.trim()}». Ya puedes usarla en Texto a voz.`);
      audio.fijar(null);
      nombre.value = "";
      dicho.value = "";
      permiso.checked = false;
      await refrescar("voces");
    },
  });

  const form = compositor(principal, () => {
    if (!audio.valor()) return "Elige el audio con la voz.";
    if (duracion !== null && (duracion < 5 || duracion > 20)) return "El audio debe durar entre 5 y 20 segundos.";
    if (!nombre.value.trim()) return "Ponle un nombre a la voz.";
    if (!permiso.checked) return "Confirma que es tu voz o que tienes permiso para usarla.";
    return null;
  }, {
    lienzo: [audio, escucha, medida, campo("Texto de lo que dice (opcional)", dicho, "Ayuda a que la copia suene más parecida.", transcribirB)],
    franja: [campo("Nombre", nombre), campo("Idioma del audio", idioma),
      el("label", { class: "casilla" }, permiso, el("span", { text: "Es mi voz o tengo permiso de su dueño para usarla." }))],
  });

  const voces = el("ul", { class: "voces" });
  const sinVoces = el("p", { class: "ayuda", text: "Todavía no tienes voces. Guarda la primera y aparecerá aquí y en Texto a voz." });
  const pintar = listaViva(voces, (v) => {
    const nom = el("span");
    const nodo = el("li", {}, nom, boton("Borrar", {
      clase: "discreto peligro", "aria-label": `Borrar la voz ${v.nombre}`,
      onclick: async () => {
        const si = await confirmar({ titulo: `¿Borrar la voz «${v.nombre}»?`, mensaje: "Se borra de este equipo y no se puede recuperar. Los audios que ya generaste se quedan.", accion: "Borrar voz", peligro: true });
        if (si) await intentar(async () => { await invocar("borrar_voz", { id: v.id }); await refrescar("voces"); });
      },
    }));
    return { nodo, actualizar: (x) => texto(nom, `${x.nombre} · ${IDIOMAS[x.idioma] || x.idioma}`) };
  });

  const nodo = el("div", { class: "pagina" },
    el("a", { class: "boton discreto volver-voces", href: "#voces" }, icono("volver"), el("span", { text: "Volver a Voces" })),
    cabecera("Crear mi voz", "Con unos segundos de audio, guarda una voz para usarla en todo el estudio.", ia),
    el("p", { class: "ayuda" }, etiquetaBeta(), ` ${NOTA_BETA}.`),
    el("div", { class: "taller al-lado" }, form,
      el("section", { class: "resultado", "aria-label": "Voces guardadas" }, el("h2", { text: "Voces guardadas" }), sinVoces, voces)));

  function actualizar() {
    ia.actualizar();
    const m = modeloEnUso("clonar");
    ponerOpciones(idioma, (m?.idiomas?.length ? m.idiomas : Object.keys(IDIOMAS)).map((c) => [c, IDIOMAS[c] || c]));
    transcribirB.disabled = transcribiendo;
    principal.actualizar();
    const propias = estado.voces.filter((v) => v.origen === "clonada");
    sinVoces.hidden = propias.length > 0;
    pintar(propias, (v) => v.id);
  }
  return { nodo, actualizar };
}
