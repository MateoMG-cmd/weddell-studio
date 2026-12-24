import { el, vaciar, texto, boton, ponerBoton, listaViva, estadoIA, descargarModelo, elegir, cabecera, nota, etiquetaBeta, NOTA_BETA } from "../componentes.js";
import { icono } from "../iconos.js";
import { estado, refrescar, modelosDe, modeloEnUso, descargaDe, bytesPorBajar } from "../estado.js";
import { APARTADOS, tamano, gigas, porciento } from "../formato.js";
import { invocar } from "../puente.js";

// El mismo texto que da el recomendador.
const MAC_INTEL = "Las Mac con procesador Intel no son compatibles: hace falta un chip de Apple (M1 o más nuevo), porque los motores de IA para Mac se publican para él.";

const ICONOS = { traducir: "traducir" };

// Cada columna dice qué parte de una escala fija llena; las escalas se explican debajo.
const ESCALAS = { vram: 24, ram: 64, hilos: 32, disco: 500 };
const sabe = (n) => typeof n === "number" && n > 0;

function columnas(eq) {
  const gpu = eq.gpu_principal == null ? null : eq.gpus[eq.gpu_principal];
  const apple = gpu?.marca === "apple";
  const dedicada = gpu && !gpu.integrada && !apple;
  const col = (nombre, dato, escala, unidad, frase) => ({
    nombre, frase: sabe(dato) || dato === 0 ? frase : "No se pudo leer en este equipo.",
    valor: sabe(dato) || dato === 0 ? (unidad === "hilos" ? `${dato} hilos` : gigas(dato)) : "desconocido",
    llena: sabe(dato) ? Math.min(1, dato / escala) : 0,
    conocido: sabe(dato) || dato === 0,
  });
  const vram = apple ? eq.ram_gb * 0.7 : dedicada ? (sabe(gpu.vram_gb) ? gpu.vram_gb : null) : 0;
  return [
    col(apple ? "Memoria gráfica" : "VRAM", vram, ESCALAS.vram, "GB", apple ? "Se comparte con la memoria del equipo."
      : !dedicada ? "Sin tarjeta dedicada." : vram >= 9.4 ? "Las imágenes salen rápido." : "Para IA de imagen ligeras."),
    col("Memoria", eq.ram_gb, ESCALAS.ram, "GB", eq.ram_gb >= 15 ? "De sobra para voz y texto." : eq.ram_gb >= 7 ? "Alcanza para lo básico." : "Justa: usa IA ligeras."),
    col("Libre ahora", eq.ram_libre_gb, ESCALAS.ram, "GB", "Memoria sin usar en este momento."),
    col("Procesador", eq.hilos, ESCALAS.hilos, "hilos", eq.hilos >= 12 ? "Rápido para voz y texto." : eq.hilos >= 8 ? "Cumple bien." : "Tomará su tiempo."),
    col("Disco libre", eq.disco_libre_gb, ESCALAS.disco, "GB", eq.disco_libre_gb >= 100 ? "Caben muchas IA." : eq.disco_libre_gb >= 20 ? "Caben algunas IA." : "Queda poco espacio."),
  ];
}

function veredicto(eq) {
  const gpu = eq.gpu_principal == null ? null : eq.gpus[eq.gpu_principal];
  if (!gpu || gpu.integrada) return "Sin tarjeta dedicada: la voz irá bien; las imágenes tardarán o conviene hacerlas en la nube.";
  if (gpu.vram_gb >= 23) return "Equipo muy potente: puedes hacer voz, imágenes y video aquí mismo.";
  if (gpu.vram_gb >= 10) return "Buen equipo: voz e imágenes irán bien. El video exige más y puede ir justo.";
  return "Tu tarjeta ayuda, con memoria limitada: la voz irá bien y las imágenes en modelos ligeros.";
}

export default function inicio() {
  const saludo = el("div", { class: "saludo" },
    el("p", { text: "Te damos la bienvenida. Weddell Rustudio crea voz, texto, imágenes y video en tu computadora, con la IA que mejor le va a tu equipo." }),
    boton("Entendido", {
      onclick: async () => {
        await invocar("guardar_ajustes", { ajustes: { ...estado.ajustes, bienvenida_vista: true } });
        await refrescar("ajustes");
      },
    }));
  const datos = el("dl", { class: "medidor" });
  const juicio = el("p", { class: "veredicto" });
  const nombres = el("p", { class: "equipo-nombre" });
  const franja = el("section", { class: "equipo", "aria-label": "Tu equipo" },
    el("div", {}, el("h2", { text: "Tu equipo" }), nombres), datos, juicio,
    el("p", { class: "escala", text: `Columna llena: ${ESCALAS.vram} GB de VRAM, ${ESCALAS.ram} GB de memoria, ${ESCALAS.hilos} hilos de procesador o ${ESCALAS.disco} GB de disco libre.` }));

  let recomendadas = [];
  const todas = boton("Descargar las recomendadas", {
    clase: "primario", icono: "descargar",
    onclick: async () => { for (const m of recomendadas) if (!m.instalado && !descargaDe(m.id)) await descargarModelo(m); },
  });
  const lista = el("ul", { class: "lista" });

  const pintarLista = listaViva(lista, ({ apartado }) => {
    const ia = el("div", { class: "rec-ia" });
    const tam = el("div", { class: "rec-tam" });
    const accion = el("div", { class: "rec-accion" });
    let firma = "";
    let avance = null;
    const nodo = el("li", { class: "rec" },
      el("div", { class: "rec-apartado" }, icono(ICONOS[apartado] || apartado), APARTADOS[apartado]), ia, tam, accion);
    return {
      nodo,
      actualizar({ modelo: m }) {
        const bajando = m && descargaDe(m.id);
        const usado = modeloEnUso(apartado)?.id === m?.id;
        const nueva = `${m?.id}|${m?.instalado}|${Boolean(bajando)}|${usado}|${m?.evaluacion.estado}|${m?.evaluacion.motivo}`;
        if (nueva !== firma) {
          firma = nueva;
          avance = null;
          if (!m) {
            const visual = apartado === "imagen" || apartado === "video";
            vaciar(ia, el("strong", { text: visual ? "Mejor en la nube" : "Sin una IA que le quede" }),
              el("p", { text: visual
                ? "Tu equipo no alcanza para hacerlo aquí. En la nube se hace con Hugging Face: se envían tu descripción y tu imagen."
                : "Ninguna IA de la biblioteca cabe en tu equipo. Libera memoria o espacio en disco." }));
            tam.textContent = "";
            vaciar(accion, el("a", { class: "boton", href: visual ? `#${apartado}` : "#biblioteca", text: visual ? "Usar la nube" : "Ver biblioteca" }));
          } else {
            vaciar(ia, el("strong", { text: m.nombre }), m.beta ? etiquetaBeta() : null, estadoIA(m.evaluacion),
              el("p", { text: m.beta ? `${m.evaluacion.motivo} ${NOTA_BETA}.` : m.evaluacion.motivo }));
            tam.textContent = tamano(m.bytes_total);
            if (bajando) {
              avance = boton("", { disabled: true });
              vaciar(accion, avance);
            } else if (!m.instalado) {
              vaciar(accion, boton(m.bytes_descargados ? "Continuar" : "Descargar", {
                icono: "descargar", "aria-label": `Descargar ${m.nombre}`, onclick: () => descargarModelo(m),
              }));
            } else if (usado) {
              vaciar(accion, apartado === "traducir"
                ? el("a", { class: "boton", href: "#doblar", text: "Ir a doblar" })
                : el("a", { class: "boton", href: `#${apartado}`, text: "Abrir" }));
            } else vaciar(accion, boton("Usar", { "aria-label": `Usar ${m.nombre}`, onclick: () => elegir(apartado, m.id) }));
          }
        }
        if (avance && bajando) ponerBoton(avance, `Bajando ${porciento(bajando.progreso)}`);
      },
    };
  });

  const nodo = el("div", { class: "pagina" },
    cabecera("Inicio", "Esto es lo que le recomendamos a tu equipo."),
    saludo, franja,
    el("section", { "aria-label": "IA recomendada por apartado" },
      el("div", { class: "titulo-lista" }, el("h2", { text: "IA recomendada" }), todas), lista));

  let firmaEquipo = "";
  return {
    nodo,
    actualizar() {
      saludo.hidden = estado.ajustes.bienvenida_vista;
      const eq = estado.equipo;
      const firma = JSON.stringify(eq);
      if (firma !== firmaEquipo) {
        firmaEquipo = firma;
        const gpu = eq.gpu_principal == null ? null : eq.gpus[eq.gpu_principal];
        const tarjeta = !gpu ? "Sin tarjeta dedicada" : gpu.integrada ? `${gpu.nombre} (integrada)` : gpu.nombre;
        texto(nombres, [tarjeta, eq.cpu].filter(Boolean).join(" · "));
        vaciar(datos, columnas(eq).map((c) => {
          const nivel = el("i");
          nivel.style.height = `${Math.round(c.llena * 100)}%`;
          return el("div", { class: "columna" },
            el("dt", { text: c.nombre }),
            el("dd", { class: "tubo", "aria-hidden": "true" }, nivel),
            el("dd", { class: c.conocido ? "valor" : "valor desconocido", text: c.valor }),
            el("dd", { class: "frase", text: c.frase }));
        }));
        const macIntel = eq.so === "macos" && eq.arquitectura === "x86_64";
        texto(juicio, macIntel ? MAC_INTEL : veredicto(eq));
      }
      const filas = Object.keys(APARTADOS).filter((a) => modelosDe(a).length)
        .map((apartado) => ({ apartado, modelo: modelosDe(apartado).find((m) => m.recomendado) || null }));
      pintarLista(filas, (f) => f.apartado);
      // Lo experimental se baja solo si la persona lo pide.
      recomendadas = filas.map((f) => f.modelo).filter((m) => m && !m.beta);
      const faltan = recomendadas.filter((m) => !m.instalado && !descargaDe(m.id));
      const bytes = bytesPorBajar(faltan);
      todas.disabled = !faltan.length;
      todas.hidden = !recomendadas.length;
      const bajando = recomendadas.some((m) => descargaDe(m.id));
      ponerBoton(todas, faltan.length ? `Descargar las recomendadas (${tamano(bytes)})`
        : bajando ? "Descargando las recomendadas" : "Ya tienes las recomendadas", "descargar");
    },
  };
}
