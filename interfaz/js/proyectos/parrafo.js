// La tarjeta de un párrafo: texto, voz, velocidad, estado y sus acciones.
import { el, vaciar, texto, boton, ponerBoton, ponerOpciones } from "../componentes.js";
import { icono } from "../iconos.js";
import { reloj, textoVelocidad } from "../formato.js";

const VELOCIDADES = [0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1, 1.05, 1.1, 1.15, 1.2, 1.25, 1.3];
const rotuloVelocidad = (v) => `Velocidad ${textoVelocidad(v).toLowerCase()}`;
const ESTADOS = {
  vacio: [null, "Sin texto"],
  falta: [null, "Sin generar"],
  cambio: ["alerta", "Cambió: falta generarlo"],
  listo: ["bien", "Listo"],
  generando: ["repetir", "Generando…"],
  espera: ["lento", "En espera"],
};

// Solo hace falta donde no existe field-sizing (WebKit): crece al verse y al escribir.
const sinAutoalto = !CSS.supports("field-sizing", "content");
const ajustar = (area) => { area.style.height = "auto"; area.style.height = `${area.scrollHeight + 2}px`; };
const alVerse = sinAutoalto ? new IntersectionObserver((vistas) => vistas.forEach((v) => v.isIntersecting && ajustar(v.target))) : null;

export function crearTarjeta(parrafo, al) {
  let p = parrafo;
  let firma = "";
  const area = el("textarea", { class: "parrafo-texto", rows: "1", placeholder: "Escribe este párrafo." });
  area.value = p.texto;
  area.addEventListener("input", () => { if (sinAutoalto) ajustar(area); al.escribir(p, area.value); });
  area.addEventListener("focus", () => al.alEnfocar(p, area));
  alVerse?.observe(area);

  const vozNombre = el("span");
  const vozB = el("button", { type: "button", class: "boton parrafo-voz", "aria-haspopup": "dialog", onclick: () => al.voz(p) }, vozNombre, icono("desplegar"));
  const velocidad = el("select", { class: "entrada parrafo-velocidad", onchange: () => al.velocidad(p, Number(velocidad.value)) });
  const marca = el("span", { class: "parrafo-estado" });
  const sonando = el("span", { class: "parrafo-sonando" }, icono("voz"), el("span", { text: "Sonando" }));
  const escuchar = boton("", { onclick: () => al.escuchar(p) });
  const generar = boton("", { onclick: () => al.generar(p) });

  const menu = el("div", { class: "acciones parrafo-menu", role: "group" });
  menu.hidden = true;
  const mas = boton("", {
    clase: "solo-icono discreto", icono: "puntos", title: "Más acciones", "aria-expanded": "false",
    onclick: () => abrirMenu(menu.hidden),
  });
  function abrirMenu(si) {
    menu.hidden = !si;
    mas.setAttribute("aria-expanded", String(si));
  }
  const acciones = [
    ["subir", "Subir", "subir"], ["bajar", "Bajar", "bajar"], ["unir", "Unir con el siguiente"],
    ["dividir", "Dividir en el cursor"], ["anadir", "Añadir debajo", "mas"], ["desde", "Escuchar desde aquí", "reproducir"],
    ["borrar", "Borrar", "borrar"],
  ].map(([nombre, rotulo, ic]) => {
    const b = boton(rotulo, {
      clase: nombre === "borrar" ? "peligro" : "", icono: ic, "data-accion": nombre,
      onclick: () => { if (b.getAttribute("aria-disabled") !== "true") al.accion(nombre, p); },
    });
    menu.append(b);
    return b;
  });
  menu.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.stopPropagation(); abrirMenu(false); mas.focus(); } });

  const nodo = el("li", { class: "parrafo" }, area,
    el("div", { class: "parrafo-pie" }, vozB, velocidad, marca, sonando,
      el("div", { class: "acciones parrafo-botones" }, escuchar, generar, mas)),
    menu);
  // Al pasar a otro párrafo, el menú de este se cierra.
  nodo.addEventListener("focusout", (e) => {
    if (e.relatedTarget?.closest(".parrafo") && !nodo.contains(e.relatedTarget)) abrirMenu(false);
  });

  function actualizar(x) {
    p = x;
    const v = al.info(p);
    if (area.value !== p.texto) { area.value = p.texto; if (sinAutoalto) ajustar(area); }
    const nueva = [v.n, v.ultimo, v.estado, v.segundos, v.voz, v.clonada, p.velocidad, v.sonando, v.pausado, v.ocupado].join("|");
    if (nueva === firma) return;
    firma = nueva;
    const cual = `párrafo ${v.n}`;
    nodo.dataset.id = p.id;
    nodo.classList.toggle("sonando", v.sonando);
    area.setAttribute("aria-label", `Texto del ${cual}`);
    menu.setAttribute("aria-label", `Acciones del ${cual}`);
    mas.setAttribute("aria-label", `Más acciones del ${cual}`);

    texto(vozNombre, v.voz);
    vozB.setAttribute("aria-label", `Voz del ${cual}: ${v.voz}. Cambiar voz`);
    const valores = VELOCIDADES.includes(p.velocidad) ? VELOCIDADES : [...VELOCIDADES, p.velocidad].sort((a, b) => a - b);
    ponerOpciones(velocidad, valores.map((n) => [String(n), rotuloVelocidad(n)]), String(p.velocidad));
    velocidad.disabled = v.clonada;
    velocidad.title = v.clonada ? "Las voces clonadas no cambian de velocidad." : "";
    velocidad.setAttribute("aria-label", `Velocidad del ${cual}`);

    const [ic, rotulo] = ESTADOS[v.estado];
    marca.className = `parrafo-estado ${v.estado}`;
    vaciar(marca, ic && icono(ic), el("span", { text: v.estado === "listo" ? `${rotulo} · ${reloj(v.segundos)}` : rotulo }));
    sonando.hidden = !v.sonando;

    const oyendo = v.sonando && !v.pausado;
    escuchar.hidden = v.estado !== "listo" && !v.sonando;
    ponerBoton(escuchar, oyendo ? "Pausar" : "Escuchar", oyendo ? "pausa" : "reproducir");
    escuchar.setAttribute("aria-label", `${oyendo ? "Pausar" : "Escuchar"} el ${cual}`);
    const verbo = v.estado === "listo" ? "Regenerar" : "Generar";
    ponerBoton(generar, verbo);
    generar.setAttribute("aria-label", `${verbo} el ${cual}`);
    generar.setAttribute("aria-disabled", String(v.ocupado || v.estado === "vacio"));

    const inactivas = { subir: v.n === 1, bajar: v.ultimo, unir: v.ultimo, desde: v.estado !== "listo" };
    for (const b of acciones) b.setAttribute("aria-disabled", String(Boolean(inactivas[b.dataset.accion])));
  }

  return {
    nodo,
    area,
    actualizar,
    enfocarAccion: (nombre) => { abrirMenu(true); acciones.find((b) => b.dataset.accion === nombre)?.focus(); },
  };
}
