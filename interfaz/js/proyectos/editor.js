// El editor de un proyecto: cabecera, párrafos y barra.
import { el, texto, boton, selector, ponerOpciones, selectorIA, listaViva, confirmar, intentar, aviso, nota, descargarModelo } from "../componentes.js";
import { icono } from "../iconos.js";
import { estado, descargaDe, emitir } from "../estado.js";
import { nombreIdioma } from "../formato.js";
import { invocar } from "../puente.js";
import { elegirVoz } from "../voz/elegir.js";
import { vocesPara, idiomasDisponibles, modeloDeVoz, vozQueHabla, queFaltaDe } from "../voz/catalogo.js";
import { LIMITE_LETRAS, LIMITE_PARRAFOS, vozDe, esClonada, estadoDe, cuentas, copiarAudios, nuevoParrafo, dividir, unir, mover } from "./modelo.js";
import { crearGuardado } from "./guardado.js";
import { trabajoDe, anotar, olvidar, ocupado, porHacer, exportados } from "./trabajo.js";
import { crearEscucha } from "./escucha.js";
import { crearTarjeta } from "./parrafo.js";
import { crearBarra } from "./barra.js";
import { explicarPendientes, prepararExportacion, pedirExportacion, panelExportado } from "./exportar.js";

export function crearEditor(proyecto, { alVolver }) {
  const P = proyecto;
  const lista = P.parrafos;
  if (!lista.length) lista.push(nuevoParrafo(vocesPara(P.idioma)[0]?.id || ""));
  let nombreValido = P.nombre;
  let generandoId = null;
  let faltantes = new Set();
  let pidiendoAudios = null;
  let otraVez = false;
  let ultimoAvance = "";
  let cerrando = false;
  let pidiendo = false; // entre el clic y el trabajo
  let panel = null; // lo exportado que se muestra
  let preparando = false; // eligiendo formato o bajando el conversor
  const tarjetas = new Map();

  const guardado = crearGuardado({
    instantanea: () => ({
      id: P.id, nombre: nombreValido, idioma: P.idioma, pausa: P.pausa,
      parrafos: lista.map(({ id, texto: t, voz, velocidad }) => ({ id, texto: t, voz, velocidad })),
    }),
    alGuardar: (r) => { copiarAudios(P, r); pintar(); },
    alEstado: (e, motivo) => {
      texto(marcaGuardado, e === "guardando" ? "Guardando…" : e === "guardado" ? "Guardado" : "No se pudo guardar");
      zonaGuardado.classList.toggle("error", e === "error");
      zonaGuardado.title = motivo || "";
      const tenia = document.activeElement === reintentar;
      reintentar.hidden = e !== "error";
      if (tenia && reintentar.hidden) volver.focus();
    },
  });
  function cambiado() {
    guardado.marcar();
    pintar();
  }

  const escucha = crearEscucha({
    proyecto: P,
    alCambiar: (acercar) => {
      pintar();
      if (acercar && escucha.modo() === "todo") tarjetas.get(escucha.sonandoId())?.nodo.scrollIntoView({ block: "center", behavior: "smooth" });
    },
  });

  // ---------- cabecera ----------
  const volver = boton("Proyectos", { clase: "discreto", icono: "volver", "aria-label": "Volver a Proyectos", onclick: salirALista });
  const marcaGuardado = el("span", { role: "status", text: "Guardado" });
  const reintentar = boton("Reintentar", { onclick: () => guardado.ahora() });
  reintentar.hidden = true;
  const zonaGuardado = el("div", { class: "guardado" }, marcaGuardado, reintentar);
  const nombre = el("input", { class: "nombre-proyecto", "aria-label": "Nombre del proyecto", maxlength: "120", autocomplete: "off", value: P.nombre });
  nombre.addEventListener("input", () => {
    P.nombre = nombre.value;
    nombreValido = nombre.value.trim() || nombreValido;
    guardado.marcar();
  });
  nombre.addEventListener("blur", () => { if (!nombre.value.trim()) nombre.value = P.nombre = nombreValido; });
  const cuantos = el("span");
  const idioma = selector([[P.idioma, nombreIdioma(P.idioma)]], P.idioma, (v) => {
    P.idioma = v;
    const frases = new Set();
    for (const p of lista) {
      const r = vozQueHabla(p.voz, v);
      if (!r.frase) continue;
      p.voz = r.voz;
      frases.add(r.frase);
    }
    texto(cambio, [...frases].join(" "));
    cambiado();
  });
  const cambio = el("p", { class: "ayuda", role: "status" });
  idioma.setAttribute("aria-label", "Idioma del proyecto");
  const vozTodo = boton("Cambiar la voz de todo", { icono: "voz", "aria-haspopup": "dialog", onclick: cambiarVozDeTodo });
  const iaClon = selectorIA("clonar", "IA para las voces clonadas");
  const notaClon = nota("Las voces clonadas son lentas sin tarjeta gráfica.");

  // ---------- párrafos ----------
  let posicion = new Map();
  const info = (p) => {
    const i = posicion.get(p.id);
    let e = estadoDe(p, P.idioma);
    if (p.id === generandoId) e = "generando";
    else if (faltantes.has(p.id)) e = "espera";
    return {
      n: i + 1, ultimo: i === lista.length - 1, estado: e, segundos: p.audio?.segundos,
      voz: vozDe(p.voz)?.nombre || "Voz no disponible", clonada: esClonada(p.voz),
      sonando: escucha.sonandoId() === p.id, pausado: escucha.pausado(), ocupado: pidiendo || ocupado(P.id),
    };
  };
  const alTarjeta = {
    info,
    escribir(p, valor) { p.texto = valor; guardado.marcar(); pintarUno(p); },
    // El tope de letras es de todo el proyecto.
    alEnfocar(p, area) { area.maxLength = p.texto.length + Math.max(0, LIMITE_LETRAS - cuentas(P).letras); },
    velocidad(p, v) { p.velocidad = v; cambiado(); },
    voz(p) { pedirVoz(p.voz, (id) => { p.voz = id; cambiado(); }); },
    escuchar: (p) => escucha.alternar(p),
    generar(p) {
      if (ocupado(P.id)) { aviso("Espera a que termine lo que se está haciendo en este proyecto."); return; }
      if (p.texto.trim()) generar([p]);
    },
    accion,
  };
  const ul = el("ul", { class: "parrafos", "aria-label": "Párrafos" });
  const pintarLista = listaViva(ul, (p) => {
    const t = crearTarjeta(p, alTarjeta);
    tarjetas.set(p.id, t);
    return t;
  });
  const anadirFinal = boton("Añadir párrafo", { icono: "mas", onclick: () => anadir(lista.length - 1) });

  const pie = crearBarra({
    alEscuchar: () => escucha.botonTodo(),
    alPausa: (v) => { P.pausa = v; cambiado(); },
    alExportar: exportar,
    alGenerar: () => generar(null),
    alCancelar: () => { const mio = trabajoDe(P.id); if (mio) intentar(() => invocar("cancelar", { id: mio.id })); },
    modelos: () => modelosDeParrafos(cuentas(P).pendientes),
    queFalta: queFaltaDe,
  });

  const nodo = el("div", { class: "editor" },
    el("div", { class: "editor-arriba" }, volver, zonaGuardado),
    el("header", { class: "cabecera" },
      el("div", { class: "cabecera-texto" }, el("h1", {}, nombre),
        el("div", { class: "editor-datos" }, cuantos, idioma, vozTodo)),
      el("div", { class: "editor-ia" }, iaClon)),
    cambio, notaClon, ul, el("div", { class: "acciones" }, anadirFinal), pie.nodo);

  const modelosDeParrafos = (parrafos) => [...new Set(parrafos.map((p) => modeloDeVoz(vozDe(p.voz), P.idioma)))];

  // ---------- pintar ----------
  function calcular() {
    posicion = new Map(lista.map((p, i) => [p.id, i]));
    const restan = porHacer(P);
    const t = estado.trabajos.get(trabajoDe(P.id)?.id);
    generandoId = restan.length && t?.estado === "en_marcha" ? restan[0].id : null;
    faltantes = new Set(ocupado(P.id) ? restan.map((p) => p.id) : []);
  }
  function pintarResumen() {
    const c = cuentas(P);
    texto(cuantos, lista.length === 1 ? "1 párrafo" : `${lista.length} párrafos`);
    const mio = trabajoDe(P.id);
    let avance = null;
    if (ocupado(P.id)) {
      const t = estado.trabajos.get(mio.id);
      const total = mio.antes?.size || 0;
      const hechos = total - porHacer(P).length;
      avance = {
        progreso: t?.estado === "en_marcha" ? t.progreso : 0,
        texto: !t || t.estado === "en_cola" ? "En la fila" : mio.tipo === "exportar" ? "Exportando…" : `Generando ${Math.min(total, hechos + 1)} de ${total}`,
      };
    }
    pie.actualizar({
      listos: c.listos, total: c.total, pendientes: c.pendientes.length, pausa: P.pausa, avance,
      escucha: escucha.modo() !== "todo" ? "nada" : escucha.pausado() ? "pausado" : "sonando",
    });
    const clonadas = lista.some((p) => esClonada(p.voz));
    notaClon.hidden = iaClon.hidden = !clonadas;
  }
  function pintarUno(p) {
    calcular();
    tarjetas.get(p.id)?.actualizar(p);
    pintarResumen();
  }
  function pintar() {
    calcular();
    pintarLista(lista, (p) => p.id);
    if (tarjetas.size > lista.length) for (const id of tarjetas.keys()) if (!posicion.has(id)) tarjetas.delete(id);
    pintarResumen();
  }

  // ---------- voces ----------
  function pedirVoz(elegida, alElegir) {
    return elegirVoz({ idioma: P.idioma, elegida, alElegir: (id) => { texto(cambio, ""); alElegir(id); } });
  }
  // Se aplica al cerrar: un clic de prueba no pisa las voces de cada párrafo.
  function cambiarVozDeTodo() {
    const comun = lista.every((p) => p.voz === lista[0].voz) ? lista[0].voz : "";
    let nueva = comun;
    pedirVoz(comun, (id) => { nueva = id; }).addEventListener("close", () => {
      if (nueva === comun) return;
      for (const p of lista) p.voz = nueva;
      cambiado();
      aviso(`Todos los párrafos usan ahora ${vozDe(nueva)?.nombre || "la voz elegida"}.`);
    });
  }

  // ---------- cambios en los párrafos ----------
  function enfocar(i, desde, hasta = desde) {
    const area = tarjetas.get(lista[i].id).area;
    area.focus();
    if (desde !== undefined) area.setSelectionRange(desde, hasta);
  }
  const lleno = () => {
    if (lista.length < LIMITE_PARRAFOS) return false;
    aviso(`Un proyecto admite hasta ${LIMITE_PARRAFOS.toLocaleString("es-MX")} párrafos.`, "error");
    return true;
  };
  function anadir(i) {
    if (lleno()) return;
    const base = lista[i];
    lista.splice(i + 1, 0, nuevoParrafo(base.voz, base.velocidad));
    cambiado();
    enfocar(i + 1);
  }
  async function accion(cual, p) {
    const i = lista.indexOf(p);
    const tarjeta = tarjetas.get(p.id);
    if (cual === "subir" || cual === "bajar") {
      if (!mover(lista, i, cual === "subir" ? -1 : 1)) return;
      cambiado();
      tarjeta.enfocarAccion(cual);
      tarjeta.nodo.scrollIntoView({ block: "nearest" });
    } else if (cual === "unir") {
      const costura = unir(lista, i);
      cambiado();
      enfocar(i, costura);
    } else if (cual === "dividir") {
      if (lleno()) return;
      if (!dividir(lista, i, tarjeta.area.selectionStart)) {
        aviso("Pon el cursor dentro del texto, donde quieras dividirlo.");
        tarjeta.area.focus();
        return;
      }
      cambiado();
      enfocar(i + 1, 0);
    } else if (cual === "anadir") anadir(i);
    else if (cual === "desde") escucha.todo(p);
    else if (cual === "borrar") {
      if (p.texto.trim()) {
        const si = await confirmar({ titulo: `¿Borrar el párrafo ${i + 1}?`, mensaje: "Se borran su texto y su audio. No se puede recuperar.", accion: "Borrar", peligro: true });
        if (!si) return;
      }
      const donde = lista.indexOf(p);
      if (donde < 0) return;
      if (escucha.sonandoId() === p.id) escucha.parar();
      lista.splice(donde, 1);
      if (!lista.length) lista.push(nuevoParrafo(p.voz, p.velocidad));
      cambiado();
      enfocar(Math.min(donde, lista.length - 1));
    }
  }

  // ---------- generar y exportar ----------
  async function faltaIA(parrafos) {
    const faltan = modelosDeParrafos(parrafos).filter((m) => m && !m.instalado);
    for (const m of faltan) if (!descargaDe(m.id)) await descargarModelo(m);
    return faltan.length > 0;
  }
  // Nada se genera ni exporta sin que lo último escrito esté guardado.
  async function guardadoListo() {
    if (await guardado.ahora()) return true;
    aviso("No se pudo guardar el proyecto. Intenta de nuevo.", "error");
    return false;
  }
  async function generar(cuales) {
    if (pidiendo || ocupado(P.id)) return;
    if (await faltaIA(cuales || cuentas(P).pendientes)) return;
    pidiendo = true;
    pintar();
    await intentar(async () => {
      if (!(await guardadoListo())) return;
      const pedidos = cuales || cuentas(P).pendientes;
      if (!pedidos.length) return;
      const antes = new Map(pedidos.map((p) => [p.id, p.audio?.ruta ?? null]));
      const id = await invocar("generar_proyecto", { id: P.id, parrafos: cuales ? cuales.map((p) => p.id) : null });
      anotar(P.id, { id, tipo: "generar", antes });
    });
    pidiendo = false;
    emitir();
    pintar();
  }
  async function exportar() {
    if (pidiendo || ocupado(P.id)) { aviso("Espera a que termine lo que se está haciendo en este proyecto."); return; }
    const c = cuentas(P);
    if (!c.total) { aviso("Escribe algo y genéralo antes de exportar."); return; }
    if (c.pendientes.length) {
      if (await explicarPendientes(c.pendientes.length)) generar(null);
      return;
    }
    if (preparando) return;
    preparando = true;
    const formato = await prepararExportacion();
    preparando = false;
    if (!formato) return;
    pidiendo = true;
    await intentar(async () => {
      if (!(await guardadoListo())) return;
      const faltan = cuentas(P).pendientes.length;
      if (faltan) { await explicarPendientes(faltan); return; }
      const id = await pedirExportacion(P.id, formato);
      exportados.delete(P.id);
      mostrarExportado();
      anotar(P.id, { id, tipo: "exportar" });
    });
    pidiendo = false;
    emitir();
    pintar();
  }
  function mostrarExportado() {
    const e = exportados.get(P.id);
    if (panel?.ruta === e?.ruta) return;
    panel?.nodo.remove();
    panel = null;
    if (!e) return;
    panel = { ruta: e.ruta, nodo: panelExportado(e, () => { exportados.delete(P.id); mostrarExportado(); volver.focus(); }) };
    pie.extra.append(panel.nodo);
  }

  // ---------- seguir el trabajo ----------
  // Una petición a la vez; si llega otra mientras, se repite al terminar.
  function pedirAudios() {
    if (pidiendoAudios) { otraVez = true; return pidiendoAudios; }
    pidiendoAudios = (async () => {
      do {
        otraVez = false;
        copiarAudios(P, await invocar("abrir_proyecto", { id: P.id }));
        pintar();
      } while (otraVez);
    })().catch((e) => aviso(String(e?.message || e), "error")).finally(() => { pidiendoAudios = null; });
    return pidiendoAudios;
  }
  function seguirTrabajo() {
    const mio = trabajoDe(P.id);
    const t = mio && estado.trabajos.get(mio.id);
    if (!t) return;
    if (ocupado(P.id)) {
      const avance = `${t.id}|${t.progreso}|${t.mensaje}`;
      if (mio.tipo === "generar" && avance !== ultimoAvance) { ultimoAvance = avance; pedirAudios(); }
      return;
    }
    if (cerrando) return;
    cerrando = true;
    pedirAudios().then(() => {
      olvidar(P.id);
      cerrando = false;
      if (t.estado === "error") aviso(t.error || "No se pudo terminar.", "error");
      else if (t.estado === "listo" && mio.tipo === "exportar") {
        exportados.set(P.id, { ruta: t.resultado.archivos[0], clonada: Boolean(t.resultado.datos?.clonada) });
        mostrarExportado();
        panel?.nodo.querySelector("h2")?.focus();
      }
      pintar();
    });
  }

  async function salirALista() {
    if (!(await guardado.ahora())) {
      const si = await confirmar({ titulo: "No se pudo guardar", mensaje: "Si sales ahora, se pierden los últimos cambios.", accion: "Salir sin guardar", peligro: true });
      if (!si) return;
    }
    escucha.parar();
    panel?.nodo.pausar();
    alVolver(P.id);
  }

  function actualizar() {
    iaClon.actualizar();
    ponerOpciones(idioma, idiomasDisponibles(P.idioma), P.idioma);
    pintar();
    seguirTrabajo();
  }
  mostrarExportado();

  return {
    nodo,
    id: P.id,
    actualizar,
    enfocar: () => volver.focus(),
    guardar: () => guardado.ahora(),
    alSalir() {
      if (escucha.modo()) escucha.parar();
      panel?.nodo.pausar();
      guardado.ahora();
    },
  };
}
