// Inicio: qué se puede crear, una caja para escuchar un texto y lo último que se hizo.
import { el, vaciar, texto, boton, ponerBoton, selector, ponerOpciones, cabecera, botonPrincipal, compositor, panelResultado, listaViva, reproductor, tocar, intentar } from "../componentes.js";
import { icono } from "../iconos.js";
import { estado, refrescar, emitir } from "../estado.js";
import { fecha, nombreDe } from "../formato.js";
import { invocar, urlDe } from "../puente.js";
import { vozPorId, vocesPara, idiomasDisponibles, modeloDeVoz, vozQueHabla, queFaltaDe } from "../voz/catalogo.js";
import { peticionDeVoz, hablar, botonDeVoz, llevarATextoAVoz } from "../voz/generar.js";
import { pedirProyecto } from "./proyectos.js";

const LIMITE = 20000;
const CUANTOS = 5;

// [dirección, nombre, frase]
const HERRAMIENTAS = [
  ["proyectos", "Proyectos", "Cuentos y guiones largos, con varias voces"],
  ["transcribir", "Transcribir", "Pasa audio o video a texto"],
  ["doblar", "Doblar video", "Cambia el idioma de un video"],
  ["clonar", "Crear mi voz", "Que la app hable como tú (beta)"],
  ["imagen", "Crear imagen", "Dibuja lo que describes"],
  ["video", "Crear video", "Un clip a partir de texto o imagen"],
];

export default function inicio() {
  let vozId = "";
  let trabajo = null;
  let sonar = false; // solo suena sola si la persona sigue aquí
  let hecho = null; // el audio que se ve bajo la caja: { ruta, player, enHistorial }
  let proyectos = [];

  const bienvenida = el("div", { class: "saludo" },
    el("p", { text: "Te damos la bienvenida. Escribe algo y escúchalo, o elige una herramienta." }),
    boton("Entendido", {
      onclick: () => intentar(async () => {
        await invocar("guardar_ajustes", { ajustes: { ...estado.ajustes, bienvenida_vista: true } });
        await refrescar("ajustes");
      }),
    }));

  // ---------- la caja ----------
  const cuadro = el("textarea", { class: "entrada", maxlength: LIMITE, "aria-label": "Texto para escuchar", placeholder: "Escribe algo y escúchalo…" });
  const cambio = el("p", { class: "ayuda", role: "status" });
  const idioma = selector([["es", "Español"]], "es", () => {
    const r = vozQueHabla(vozId, idioma.value);
    vozId = r.voz;
    texto(cambio, r.frase);
    actualizar();
  });
  idioma.setAttribute("aria-label", "Idioma");
  const vozBoton = botonDeVoz({
    elegida: () => vozId,
    idioma: () => idioma.value,
    alElegir: (id) => { vozId = id; texto(cambio, ""); actualizar(); },
  });
  const mas = boton("Más opciones", {
    clase: "discreto",
    onclick: () => llevarATextoAVoz({ texto: cuadro.value, idioma: idioma.value, voz: vozId }),
  });
  const principal = botonPrincipal({
    etiqueta: "Escuchar",
    modelos: () => [modeloDeVoz(vozPorId(vozId), idioma.value)],
    queFalta: queFaltaDe,
    listo: () => !ocupado(),
    alCrear: async () => {
      hecho?.player.audio.pause();
      hecho = null;
      sonar = true;
      trabajo = await hablar(peticionDeVoz({ texto: cuadro.value, idioma: idioma.value, voz: vozId }));
    },
  });
  const ocupado = () => {
    const t = estado.trabajos.get(trabajo);
    return Boolean(trabajo) && (!t || t.estado === "en_marcha" || t.estado === "en_cola");
  };
  const form = compositor(principal, () => (cuadro.value.trim() ? null : "Escribe un texto para escucharlo."), {
    lienzo: [cuadro],
    franja: [el("div", { class: "campo ancho" }, vozBoton), el("div", { class: "campo" }, idioma), mas],
  });
  form.append(cambio);
  form.classList.add("caja-inicio");

  const resultado = panelResultado({
    etiqueta: "Tu audio",
    vacio: () => [],
    listo: (t) => {
      const ruta = t.resultado.archivos[0];
      const player = reproductor(ruta);
      hecho = { ruta, player, enHistorial: false };
      if (sonar) tocar(player.audio);
      sonar = false;
      return player;
    },
  });

  // ---------- herramientas ----------
  const herramientas = el("section", { "aria-label": "Herramientas" }, el("h2", { text: "Herramientas" }),
    el("ul", { class: "herramientas" }, HERRAMIENTAS.map(([ancla, nombre, frase]) =>
      el("li", {}, el("a", { class: "herramienta", href: `#${ancla}` }, el("b", { text: nombre }), el("span", { text: frase }))))));

  // ---------- lo último ----------
  let sonando = null; // { ruta, audio }
  function oir(ruta, alCambiar) {
    if (sonando?.ruta !== ruta) {
      sonando?.audio.pause();
      sonando = { ruta, audio: new Audio(urlDe(ruta)) };
      for (const e of ["play", "pause", "ended"]) sonando.audio.addEventListener(e, alCambiar);
    } else if (!sonando.audio.paused) { sonando.audio.pause(); return; }
    tocar(sonando.audio);
  }

  const lista = el("ul", { class: "lista" });
  const pintar = listaViva(lista, (primero) => {
    let x = primero;
    const nombre = el("p", { class: "reciente-nombre" });
    const datos = el("p", { class: "ayuda" });
    const esVoz = x.tipo === "voz";
    const play = esVoz ? boton("", { clase: "solo-icono", icono: "reproducir", onclick: () => oir(x.dato.ruta, estadoPlay) }) : el("span", { class: "reciente-hueco" });
    function estadoPlay() {
      if (!esVoz) return;
      const si = sonando?.ruta === x.dato.ruta && !sonando.audio.paused;
      if (play.dataset.ic !== String(si)) { play.dataset.ic = String(si); vaciar(play, icono(si ? "pausa" : "reproducir")); }
      play.setAttribute("aria-label", `${si ? "Pausar" : "Escuchar"}: ${nombre.textContent}`);
    }
    const abrir = boton(esVoz ? "Abrir" : "Continuar", {
      onclick: () => {
        if (!esVoz) { pedirProyecto(x.dato.id); return; }
        const { texto: dicho, idioma: lengua, voz, velocidad } = x.dato;
        llevarATextoAVoz(dicho ? { texto: dicho, idioma: lengua, voz, velocidad } : {});
      },
    });
    const nodo = el("li", { class: "reciente" }, play, el("div", { class: "reciente-dato" }, nombre, datos), abrir);
    return {
      nodo,
      actualizar(nuevo) {
        x = nuevo;
        const d = x.dato;
        const todo = esVoz ? d.texto || nombreDe(d.ruta) : d.nombre;
        const corto = todo.length > 80 ? `${todo.slice(0, 80)}…` : todo;
        texto(nombre, corto);
        texto(datos, esVoz ? `Texto a voz · ${fecha(x.fecha)}` : `Proyecto · ${d.listos} de ${d.parrafos} párrafos listos`);
        abrir.setAttribute("aria-label", `${esVoz ? "Abrir" : "Continuar"}: ${corto}`);
        estadoPlay();
      },
    };
  });
  const recientes = el("section", { "aria-label": "Lo último que hiciste" }, el("h2", { text: "Lo último que hiciste" }), lista);

  const nodo = el("div", { class: "pagina" },
    cabecera("¿Qué quieres crear?", "Las voces se crean en tu computadora."),
    bienvenida,
    el("div", { class: "inicio-voz" }, form, resultado),
    herramientas, recientes);

  function actualizar() {
    bienvenida.hidden = estado.ajustes.bienvenida_vista;
    ponerOpciones(idioma, idiomasDisponibles(idioma.value));
    if (!vozPorId(vozId)) vozId = vocesPara(idioma.value)[0]?.id || "";
    vozBoton.pintar();

    const t = trabajo ? estado.trabajos.get(trabajo) : null;
    resultado.pintar(t || null);
    // Lo que se borra del historial deja de verse aquí.
    if (hecho) {
      const sigue = estado.historial.some((a) => a.ruta === hecho.ruta);
      if (sigue) hecho.enHistorial = true;
      else if (hecho.enHistorial) { hecho.player.audio.pause(); hecho = null; trabajo = null; resultado.pintar(null); }
    }
    resultado.hidden = !trabajo || !t;
    principal.actualizar();
    ponerBoton(mas, "Más opciones");

    const ultimos = [
      ...estado.historial.map((a) => ({ tipo: "voz", clave: a.ruta, fecha: a.fecha, dato: a })),
      ...proyectos.map((p) => ({ tipo: "proyecto", clave: p.id, fecha: p.cambiado, dato: p })),
    ].sort((a, b) => b.fecha - a.fecha).slice(0, CUANTOS);
    recientes.hidden = !ultimos.length;
    pintar(ultimos, (x) => x.clave);
  }

  async function alEntrar() {
    refrescar("historial").catch(() => {});
    // Sin la lista de proyectos, Inicio sigue sirviendo con lo demás.
    proyectos = await invocar("proyectos").catch(() => []);
    emitir();
  }
  function alSalir() {
    sonar = false;
    hecho?.player.audio.pause();
    sonando?.audio.pause();
  }

  return { nodo, actualizar, alEntrar, alSalir };
}
