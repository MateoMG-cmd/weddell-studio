import { el, vaciar, texto, boton, segmentos, campo, selector, ponerOpciones, barra, ponerBarra, estadoIA, listaViva, vacio, nota, dialogo, confirmar, intentar, aviso, descargarModelo, elegir, etiquetaBeta, NOTA_BETA, nuevoId } from "../componentes.js";
import { icono } from "../iconos.js";
import { estado, refrescar, descargaDe, bytesPorBajar, bytesQueLibera, modeloEnUso } from "../estado.js";
import { APARTADOS, tamano, idiomasTexto, porciento, nombreDe } from "../formato.js";
import { invocar, elegirArchivo } from "../puente.js";

// La familia es el id de una IA del catálogo que sirve de plantilla (ver propias.rs).
const plantillas = (apartado) => estado.modelos
  .filter((m) => m.apartado === apartado && !m.propia && m.archivos.some((a) => a.rol === "difusion" || a.rol === "modelo"))
  .map((m) => [m.id, m.nombre]);

function fila(inicial) {
  let m = inicial;
  const nivel = el("span", { class: "estado-ia" });
  const titulo = el("h2");
  const marcas = el("span", { class: "marca-texto" });
  const aviso = el("span", { class: "marca-texto nc" });
  const resumen = el("p", { class: "modelo-resumen" });
  const tam = el("p", { class: "modelo-tam" });
  const acciones = el("div", { class: "modelo-acciones" });
  const detalle = el("div", { class: "modelo-detalle", id: nuevoId("detalle") });
  detalle.hidden = true;
  const mas = boton("", {
    clase: "discreto solo-icono plegable", icono: "desplegar", "aria-expanded": "false", "aria-controls": detalle.id,
    onclick: () => { detalle.hidden = !detalle.hidden; mas.setAttribute("aria-expanded", String(!detalle.hidden)); },
  });
  const progreso = barra(0, `Descarga de ${m.nombre}`);
  const info = el("div", { class: "modelo-info" }, el("div", { class: "modelo-titulo" }, titulo, marcas, aviso), resumen);
  const nodo = el("li", { class: "modelo" }, nivel, info, tam, acciones, mas, progreso, detalle);
  let firma = "";

  async function borrar() {
    const libera = bytesQueLibera(m);
    const si = await confirmar({
      titulo: `¿Borrar ${m.nombre}?`,
      mensaje: `Libera ${tamano(libera)}. Los archivos que usa otra IA instalada se conservan. Para usarla otra vez habrá que descargarla.`,
      accion: "Borrar", peligro: true,
    });
    if (si) await intentar(async () => { await invocar("borrar_modelo", { id: m.id }); await refrescar("modelos", "equipo"); });
  }
  async function quitar() {
    const si = await confirmar({ titulo: `¿Quitar ${m.nombre} de tu biblioteca?`, mensaje: "La añadiste tú. Dejará de aparecer en la lista.", accion: "Quitar", peligro: true });
    if (si) await intentar(async () => { await invocar("quitar_propio", { id: m.id }); await refrescar("modelos"); });
  }
  const conNombre = (t, extra = {}) => ({ "aria-label": `${t} ${m.nombre}`, ...extra });

  return {
    nodo,
    actualizar(nuevo) {
      m = nuevo;
      const t = descargaDe(m.id);
      // Las voces se eligen por voz e idioma: ninguna IA de voz se marca «en uso».
      const elegible = m.apartado !== "voz";
      const usado = elegible && m.instalado && modeloEnUso(m.apartado)?.id === m.id;
      const parcial = !m.instalado && m.bytes_descargados > 0;
      const nueva = JSON.stringify([m.nombre, m.instalado, Boolean(t), parcial, usado, m.recomendado, m.evaluacion, m.propia, m.beta]);
      if (nueva !== firma) {
        const teniaFoco = acciones.contains(document.activeElement);
        firma = nueva;
        const medida = estadoIA(m.evaluacion);
        nivel.className = medida.className;
        vaciar(nivel, ...medida.childNodes);
        vaciar(titulo, m.nombre, m.beta ? " " : null, m.beta ? etiquetaBeta() : null);
        const estadoTexto = m.instalado ? "Instalada" : t ? "Descargando" : parcial ? "En pausa" : "Sin descargar";
        texto(marcas, [APARTADOS[m.apartado], m.recomendado && "Recomendada", usado ? "En uso" : m.instalado && "Instalada", parcial && !t && "En pausa", m.propia && "Añadida por ti"].filter(Boolean).join(" · "));
        const condicion = m.comercial ? "" : m.propia ? "Revisa su licencia" : "No comercial";
        texto(aviso, condicion);
        aviso.hidden = !condicion;
        texto(resumen, m.beta ? `${m.resumen} ${NOTA_BETA}.` : m.resumen);
        texto(tam, tamano(m.bytes_total));
        mas.setAttribute("aria-label", `Más datos de ${m.nombre}`);
        vaciar(detalle,
          el("p", { text: m.evaluacion.motivo }),
          el("p", { text: `${estadoTexto} · Licencia ${m.licencia || "sin especificar"} · Idiomas: ${idiomasTexto(m.idiomas)}` }),
          m.comercial ? null : el("p", { class: "nc", text: m.propia ? "Revisa su licencia antes de usarla en algo comercial." : "No permite uso comercial." }));
        const lista = [];
        if (t) lista.push(boton("Pausar", conNombre("Pausar", { icono: "pausa", onclick: () => intentar(async () => { await invocar("pausar_descarga", { id: m.id }); await refrescar("modelos"); }) })));
        else if (!m.instalado) lista.push(boton(parcial ? "Continuar" : "Descargar", conNombre(parcial ? "Continuar" : "Descargar", { icono: "descargar", onclick: () => descargarModelo(m) })));
        else if (elegible && !usado) lista.push(boton("Usar", conNombre("Usar", { onclick: () => elegir(m.apartado, m.id) })));
        if (m.instalado || parcial) lista.push(boton("", conNombre("Borrar", { clase: "discreto peligro solo-icono", icono: "borrar", title: "Borrar", onclick: borrar })));
        if (m.propia && !t) lista.push(boton("Quitar", conNombre("Quitar", { clase: "discreto", onclick: quitar })));
        vaciar(acciones, lista);
        if (teniaFoco) acciones.querySelector("button")?.focus();
      }
      progreso.hidden = !t;
      if (t) ponerBarra(progreso, t.progreso);
    },
  };
}

// ---------- añadir IA ----------
function anadir() {
  const datos = { ruta: null, enlace: "", repo: null, archivo: null };
  const pasos = ["Origen", "Archivo", "Apartado", "Listo"].map((t) => el("li", { text: t }));
  const cuerpo = el("div", { class: "dialogo" });
  const error = el("p", { class: "error-campo", role: "alert" });
  const d = dialogo("Añadir IA", [el("ol", { class: "pasos" }, pasos), cuerpo, error], []);
  const pie = d.querySelector(".dialogo-pie");
  const cerrar = () => boton("Cancelar", { clase: "discreto", onclick: () => d.close() });
  function paso(n, contenido, botones) {
    pasos.forEach((p, i) => (i === n ? p.setAttribute("aria-current", "step") : p.removeAttribute("aria-current")));
    texto(error, "");
    vaciar(cuerpo, contenido);
    vaciar(pie, botones);
    cuerpo.querySelector("input, select, button")?.focus();
  }
  const fallo = (e) => texto(error, String(e?.message || e));

  function origen() {
    const enlace = el("input", { class: "entrada", type: "url", value: datos.enlace, placeholder: "https://huggingface.co/autor/modelo" });
    const revisar = boton("Revisar enlace", {
      clase: "primario",
      onclick: async () => {
        if (!enlace.value.trim()) { fallo("Pega el enlace del modelo."); return; }
        datos.enlace = enlace.value.trim();
        revisar.disabled = true;
        texto(revisar.firstChild, "Revisando…");
        try {
          datos.repo = await invocar("inspeccionar_hf", { enlace: datos.enlace });
          datos.ruta = null;
          archivos();
        } catch (e) {
          fallo(e);
          revisar.disabled = false;
          texto(revisar.firstChild, "Revisar enlace");
        }
      },
    });
    enlace.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); revisar.click(); } });
    paso(0, [
      nota("Añade solo modelos de fuentes que conozcas y en las que confíes.", "aviso"),
      campo("Enlace de Hugging Face", enlace),
      el("div", { class: "acciones" }, el("span", { class: "ayuda", text: "¿Ya lo tienes en tu equipo?" }), boton("Elegir archivo", {
        icono: "carpeta",
        onclick: async () => {
          const r = await intentar(() => elegirArchivo([{ name: "Modelos", extensions: ["gguf", "safetensors", "onnx", "bin"] }]));
          if (!r) return;
          datos.ruta = r;
          datos.repo = null;
          clasificar();
        },
      })),
    ], [cerrar(), revisar]);
  }

  function archivos() {
    const repo = datos.repo;
    const lista = el("div", { class: "opciones-archivo", role: "radiogroup", "aria-label": "Archivos del repositorio" },
      repo.archivos.map((a) => el("label", { class: "casilla" },
        el("input", { type: "radio", name: "archivo-hf", value: a.ruta, disabled: !a.compatible, checked: a.ruta === datos.archivo }),
        el("span", {}, a.ruta, el("small", { text: `${tamano(a.bytes)} · ${a.compatible ? "Compatible" : "No compatible"}${a.motivo ? `. ${a.motivo}` : ""}` })))));
    const alguno = repo.archivos.some((a) => a.compatible);
    paso(1, [el("p", { class: "ayuda", text: `${repo.repo} · Licencia ${repo.licencia || "sin especificar"}` }),
      alguno ? lista : nota("Este repositorio no tiene archivos compatibles.", "aviso")],
    [boton("Atrás", { onclick: origen }), alguno ? boton("Continuar", {
      clase: "primario",
      onclick: () => {
        const r = lista.querySelector("input:checked");
        if (!r) { fallo("Elige un archivo."); return; }
        datos.archivo = r.value;
        clasificar();
      },
    }) : cerrar()]);
  }

  function clasificar() {
    const archivo = datos.ruta || datos.archivo;
    // Se propone la plantilla cuyo id comparte más palabras con el nombre del archivo.
    const pista = nombreDe(archivo).toLowerCase();
    const apartados = Object.entries(APARTADOS).filter(([a]) => plantillas(a).length);
    const [parecida, puntos] = apartados.flatMap(([a]) => plantillas(a).map(([id]) => [[a, id], id.split(/[-_]/).filter((p) => p.length > 1 && pista.includes(p)).length]))
      .sort((x, y) => y[1] - x[1])[0] || [];
    const inicial = puntos ? parecida : [plantillas("imagen").length ? "imagen" : apartados[0]?.[0], null];
    const nombre = el("input", { class: "entrada", maxlength: "60", value: nombreDe(archivo).replace(/\.[^.]+$/, "") });
    const familia = selector(plantillas(inicial[0]), inicial[1]);
    const apartado = selector(apartados, inicial[0], (a) => ponerOpciones(familia, plantillas(a)));
    const guardar = boton("Añadir", {
      clase: "primario",
      onclick: async () => {
        if (!nombre.value.trim()) { fallo("Ponle un nombre."); return; }
        guardar.disabled = true;
        const propuesta = { nombre: nombre.value.trim(), apartado: apartado.value, familia: familia.value };
        if (datos.ruta) propuesta.ruta_local = datos.ruta;
        else propuesta.archivo_url = `https://huggingface.co/${datos.repo.repo}/resolve/main/${datos.archivo.split("/").map(encodeURIComponent).join("/")}`;
        try {
          await invocar("anadir_modelo", { propuesta });
          await refrescar("modelos");
          paso(3, [el("p", { text: datos.ruta
            ? `«${propuesta.nombre}» ya está en tu biblioteca.`
            : `«${propuesta.nombre}» ya está en tu biblioteca. Descárgala cuando quieras usarla.` })],
          [boton("Listo", { clase: "primario", onclick: () => d.close() })]);
        } catch (e) { fallo(e); guardar.disabled = false; }
      },
    });
    paso(2, [campo("Nombre", nombre), el("div", { class: "duo" }, campo("Apartado", apartado), campo("Familia", familia, "La IA del mismo tipo. De ella se toma lo demás que necesita para funcionar."))],
      [boton("Atrás", { onclick: datos.ruta ? origen : archivos }), guardar]);
  }

  origen();
}

export default function biblioteca() {
  const filtro = segmentos("Apartado", [["", "Todas"], ...Object.entries(APARTADOS)], "", () => actualizar(), { oculta: true });
  const soloBien = el("input", { type: "checkbox", role: "switch", onchange: () => actualizar() });
  const buscar = el("input", { class: "entrada buscar", type: "search", placeholder: "Buscar por nombre o uso", "aria-label": "Buscar IA", oninput: () => actualizar() });
  const lista = el("ul", { class: "lista" });
  const pintar = listaViva(lista, fila);
  const sin = vacio("Ninguna IA coincide", "Cambia el apartado, borra la búsqueda o apaga el filtro de tu equipo.");
  const nodo = el("div", { class: "panel" },
    el("div", { class: "panel-cabeza" }, el("p", { class: "ayuda", text: "Descarga, cambia o añade las IA del estudio." }),
      boton("Añadir IA", { icono: "mas", onclick: anadir })),
    el("div", { class: "filtros" }, filtro,
      el("div", { class: "filtros-fila" }, buscar, el("label", { class: "casilla interruptor" }, soloBien, el("span", { text: "Solo las que van bien en mi equipo" })))),
    sin, lista);

  function actualizar() {
    const q = buscar.value.trim().toLowerCase();
    const orden = Object.keys(APARTADOS);
    const visibles = estado.modelos.filter((m) =>
      (!filtro.valor() || m.apartado === filtro.valor())
      && (!soloBien.checked || m.evaluacion.estado === "ideal" || m.evaluacion.estado === "justo")
      && (!q || `${m.nombre} ${m.resumen} ${APARTADOS[m.apartado]}`.toLowerCase().includes(q)))
      .sort((a, b) => orden.indexOf(a.apartado) - orden.indexOf(b.apartado));
    sin.hidden = visibles.length > 0;
    pintar(visibles, (m) => m.id);
  }
  return { nodo, actualizar };
}
