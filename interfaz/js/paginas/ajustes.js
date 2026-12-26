import { el, texto, boton, ponerBoton, segmentos, cabecera, intentar, aviso } from "../componentes.js";
import { estado, refrescar, buscarVersion } from "../estado.js";
import { actualizarApp } from "../actualizar.js";
import { invocar, version } from "../puente.js";

// Voces: origen y licencia.
const CREDITOS = [
  "Lola y Giovanni: Common Voice (CC0).",
  "Estelle: grabación de Kyutai (CC0).",
  "Alba: Alba MacKenna (CC BY 4.0).",
  "Anna, Azelma, Charles, Eponine, Eve, Fantine, George, Jane, Mary, Michael, Paul y Vera: VCTK (CC BY 4.0).",
  "Bill, Caro, Peter y Stuart: LibriVox, por Voice-Zero (CC0).",
  "Marius: donación a Kyutai (CC0).",
];

export default function ajustes() {
  const guardar = (cambio, mensaje) => intentar(async () => {
    await invocar("guardar_ajustes", { ajustes: { ...estado.ajustes, ...cambio } });
    await refrescar("ajustes");
    if (mensaje) aviso(mensaje);
  });

  const donde = segmentos("Dónde crear imágenes y videos", [["auto", "Automático"], ["pc", "En mi equipo"], ["nube", "En la nube"]],
    estado.ajustes.donde_visual, (v) => guardar({ donde_visual: v }, "Guardado."), { oculta: true });
  const tema = segmentos("Tema", [["sistema", "Igual que el sistema"], ["claro", "Claro"], ["oscuro", "Oscuro"]],
    estado.ajustes.tema, (v) => guardar({ tema: v }), { oculta: true });

  const token = el("input", { class: "entrada", type: "password", id: "token-hf", autocomplete: "off", spellcheck: "false", placeholder: "hf_…", "aria-describedby": "token-ayuda" });
  token.value = estado.ajustes.token_hf || "";
  const formToken = el("form", {
    class: "fila-token",
    onsubmit: (e) => { e.preventDefault(); guardar({ token_hf: token.value.trim() }, "Token guardado en este equipo."); },
  }, token, Object.assign(boton("Guardar"), { type: "submit" }));

  const carpeta = boton("Mostrar mis creaciones", {
    icono: "carpeta",
    onclick: () => intentar(() => invocar("mostrar_en_carpeta", { ruta: estado.archivos[0].ruta })),
  });
  const datos = el("p", { class: "ayuda" });
  invocar("carpeta_datos").then((c) => texto(datos, c)).catch(() => {});
  const abrirDatos = boton("Abrir la carpeta de datos", { icono: "carpeta", onclick: () => intentar(() => invocar("abrir_carpeta_datos")) });
  const acerca = el("p");
  version().then((v) => texto(acerca, `Weddell Rustudio ${v}`));

  const avisar = el("input", { type: "checkbox", onchange: () => guardar({ sin_avisos_version: !avisar.checked }) });
  const novedad = el("p", { class: "ayuda", role: "status" });
  const descargar = boton("Actualizar", { icono: "descargar", clase: "primario", onclick: actualizarApp });
  let alDia = false;
  const buscar = boton("Buscar una versión nueva", {
    onclick: async () => {
      buscar.disabled = true;
      alDia = false;
      texto(novedad, "Buscando…");
      const r = await intentar(buscarVersion);
      buscar.disabled = false;
      alDia = r === null;
      pintarVersion();
    },
  });
  function pintarVersion() {
    if (buscar.disabled) return;
    const n = estado.novedad;
    texto(novedad, n ? `Ya está disponible la ${n.version}.${n.bytes ? "" : " Se descarga desde su página, en el navegador."}` : alDia ? "Tienes la versión más reciente." : "");
    novedad.hidden = !novedad.textContent;
    descargar.hidden = !n;
    ponerBoton(descargar, n && !n.bytes ? "Descargar" : "Actualizar", "descargar");
  }

  const bloque =
 (titulo, ...hijos) => el("section", { class: "ajuste" }, el("h2", { text: titulo }), ...hijos);
  const nodo = el("div", { class: "pagina ajustes" },
    cabecera("Ajustes", "Cómo trabaja el estudio en este equipo."),
    bloque("Imágenes y videos", el("p", { class: "ayuda", text: "En automático se crea en tu equipo; nada sale de él salvo que elijas «En la nube» en la pantalla. En la nube, la descripción y la imagen se envían a Hugging Face." }), donde),
    bloque("Token de Hugging Face",
      el("p", { class: "ayuda", id: "token-ayuda", text: "Es opcional. Da más uso de la nube y permite descargar modelos que piden cuenta. Se guarda en este equipo y solo se envía a Hugging Face." }),
      el("label", { class: "solo-lector", for: "token-hf", text: "Token de Hugging Face" }), formToken,
      el("p", {}, el("button", { type: "button", class: "enlace", text: "Crear un token en huggingface.co", onclick: () => intentar(() => invocar("abrir_enlace", { url: "https://huggingface.co/settings/tokens" })) }))),
    bloque("Apariencia", tema),
    bloque("Carpeta de datos",
      el("p", { class: "ayuda", text: "Aquí se guardan las IA, las voces y lo que creas:" }),
      datos,
      el("div", { class: "acciones" }, abrirDatos, carpeta)),
    bloque("Créditos de las voces",
      el("p", { class: "ayuda", text: "Las voces en español usan Pocket TTS de Kyutai. El modelo tiene licencia CC BY 4.0." }),
      el("ul", { class: "ayuda creditos" }, CREDITOS.map((t) => el("li", { text: t }))),
      el("p", { class: "ayuda", text: "No uses estas voces para hacerte pasar por otra persona ni para engañar a nadie." })),
    bloque("Acerca de", acerca, novedad,
      el("div", { class: "acciones" }, descargar, buscar),
      el("label", { class: "casilla interruptor" }, avisar, el("span", { text: "Avisarme cuando haya una versión nueva" })),
      el("p", { class: "ayuda", text: "Estudio de voz, imagen y video. No envía telemetría; para avisarte solo pregunta a GitHub cuál es la última versión. Cada IA tiene su propia licencia; revísala en IA y equipo, en Biblioteca." })));

  return {
    nodo,
    actualizar() {
      donde.fijar(estado.ajustes.donde_visual);
      tema.fijar(estado.ajustes.tema);
      avisar.checked = !estado.ajustes.sin_avisos_version;
      pintarVersion();
      carpeta.disabled = !estado.archivos.length;
    },
  };
}
