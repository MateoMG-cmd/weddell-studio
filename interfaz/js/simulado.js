// Núcleo de mentiras para ver la interfaz en un navegador. Mismos comandos que Tauri.
import { comandosDeProyectos } from "./simulado-proyectos.js";

const GB = 1024 ** 3;
const MB = 1024 ** 2;

const gpu = (nombre, marca, vram_gb, integrada = false) => ({ nombre, marca, vram_gb, integrada });
const EQUIPOS = {
  basico: { cpu: "Intel Core i3-1115G4", nucleos: 2, hilos: 4, ram_gb: 7.8, ram_libre_gb: 3.1, disco_libre_gb: 41, gpus: [gpu("Intel UHD Graphics", "intel", 0.1, true)], gpu_principal: 0, nivel: "basico" },
  amd: { cpu: "AMD Ryzen 7 7840U", nucleos: 8, hilos: 16, ram_gb: 15.3, ram_libre_gb: 8.4, disco_libre_gb: 120, gpus: [gpu("AMD Radeon 780M", "amd", 0.5, true)], gpu_principal: 0, nivel: "medio" },
  rtx3060: { cpu: "AMD Ryzen 5 5600X", nucleos: 6, hilos: 12, ram_gb: 31.9, ram_libre_gb: 21, disco_libre_gb: 214, gpus: [gpu("NVIDIA GeForce RTX 3060", "nvidia", 12)], gpu_principal: 0, nivel: "alto" },
  rtx4090: { cpu: "Intel Core i9-14900K", nucleos: 24, hilos: 32, ram_gb: 63.8, ram_libre_gb: 48, disco_libre_gb: 900, gpus: [gpu("NVIDIA GeForce RTX 4090", "nvidia", 24)], gpu_principal: 0, nivel: "estudio" },
  rtx4070ti: { cpu: "AMD Ryzen 9 7950X3D 16-Core Processor", nucleos: 16, hilos: 32, ram_gb: 63.6, ram_libre_gb: 40, disco_libre_gb: 1800, gpus: [gpu("NVIDIA GeForce RTX 4070 Ti SUPER", "nvidia", 16)], gpu_principal: 0, nivel: "estudio" },
  sindatos: { cpu: "Procesador desconocido", nucleos: 4, hilos: 8, ram_gb: 16, ram_libre_gb: 6, disco_libre_gb: -1, gpus: [], gpu_principal: null, nivel: "medio" },
};
const clave = new URLSearchParams(location.search).get("equipo");
const equipo = { so: "windows", arquitectura: "x86_64", ...(EQUIPOS[clave] || EQUIPOS.rtx3060) };

const arch = (destino, bytes, rol = "modelo") => ({ url: `https://huggingface.co/ejemplo/${destino}`, destino, bytes: Math.round(bytes), rol });
const IDIOMAS15 = ["es", "en", "pt", "fr", "de", "it", "ja", "ko", "zh", "ru", "ar", "hi", "tr", "nl", "pl"];
const IDIOMAS10 = IDIOMAS15.slice(0, 10);
const IDIOMAS_SUPERTONIC = ["en", "pt", "fr", "de", "it", "ja", "ko", "ru", "ar", "hi", "tr", "nl", "pl"];
// Lo que pesa cada motor que se baja aparte.
const MOTORES = { pocket: 7.9 * MB };

function m(id, apartado, nombre, resumen, archivos, o) {
  return {
    id, apartado, nombre, resumen, motor: o.motor, archivos, licencia: o.lic, comercial: o.com ?? true,
    idiomas: o.idiomas || [], calidad: o.cal, velocidad: o.vel, vram_min_gb: o.vmin, vram_ideal_gb: o.vid,
    ram_min_gb: o.ram, cpu: o.cpu, aceleraciones: ["cuda", "vulkan", "cpu"], opciones: o.op || {}, propia: false, beta: Boolean(o.beta),
  };
}

const flux = [arch("flux/t5xxl_q8.gguf", 4.8 * GB, "t5"), arch("flux/clip_l.safetensors", 235 * MB, "clip_l"), arch("flux/ae.safetensors", 320 * MB, "vae")];
const MODELOS = [
  m("pocket-es", "voz", "Voces en español", "21 voces naturales que hablan sin tarjeta gráfica.", [arch("pocket/es.safetensors", 349.6 * MB)], { motor: "pocket", lic: "CC BY 4.0", cal: 5, vel: 4, vmin: 0, vid: 0, ram: 4, cpu: "bien", idiomas: ["es"] }),
  m("supertonic-3", "voz", "Supertonic 3", "Voces rápidas para otros idiomas.", [arch("supertonic/modelo.onnx", 380 * MB)], { motor: "supertonic", lic: "OpenRAIL-M", cal: 3, vel: 5, vmin: 0, vid: 0, ram: 4, cpu: "bien", idiomas: ["es", ...IDIOMAS_SUPERTONIC] }),
  m("qwen3-tts", "clonar", "Qwen3 TTS 0.6B", "Copia una voz con pocos segundos de audio. Suena muy natural.", [arch("qwen3-tts/modelo.gguf", 1.4 * GB)], { motor: "qwen-tts", lic: "Apache-2.0", cal: 4, vel: 3, vmin: 3, vid: 6, ram: 8, cpu: "lento", idiomas: IDIOMAS10, beta: true }),
  m("chatterbox", "clonar", "Chatterbox Multilingüe", "Clonación con 15 idiomas.", [arch("chatterbox/modelo.gguf", 2.1 * GB)], { motor: "chatterbox", lic: "MIT", cal: 3, vel: 2, vmin: 4, vid: 8, ram: 8, cpu: "lento", idiomas: IDIOMAS15 }),
  m("whisper-small", "transcribir", "Whisper Small", "Rápida y ligera. Suficiente para audio claro.", [arch("whisper/ggml-small.bin", 465 * MB)], { motor: "whisper", lic: "MIT", cal: 3, vel: 4, vmin: 1, vid: 2, ram: 4, cpu: "bien", idiomas: IDIOMAS15 }),
  m("whisper-turbo", "transcribir", "Whisper Large v3 Turbo", "La más precisa, también con ruido o acentos.", [arch("whisper/ggml-large-v3-turbo.bin", 1.5 * GB)], { motor: "whisper", lic: "MIT", cal: 5, vel: 3, vmin: 3, vid: 6, ram: 8, cpu: "lento", idiomas: IDIOMAS15 }),
  m("qwen-1b", "traducir", "Qwen 2.5 1.5B", "Traductor ligero para equipos modestos.", [arch("qwen/qwen2.5-1.5b.gguf", 1 * GB)], { motor: "llama", lic: "Apache-2.0", cal: 3, vel: 4, vmin: 2, vid: 3, ram: 6, cpu: "bien", idiomas: IDIOMAS15 }),
  m("qwen-7b", "traducir", "Qwen 2.5 7B", "Traducciones más naturales, con mejor contexto.", [arch("qwen/qwen2.5-7b-q4.gguf", 4.4 * GB)], { motor: "llama", lic: "Apache-2.0", cal: 5, vel: 2, vmin: 5, vid: 8, ram: 16, cpu: "lento", idiomas: IDIOMAS15 }),
  m("sd15", "imagen", "Stable Diffusion 1.5", "La más ligera para imágenes.", [arch("sd15/sd15.safetensors", 2 * GB, "difusion")], { motor: "sd", lic: "OpenRAIL-M", cal: 2, vel: 4, vmin: 3, vid: 4, ram: 8, cpu: "lento" }),
  m("flux-schnell", "imagen", "FLUX.1 schnell", "Imágenes de alta calidad en pocos pasos.", [arch("flux/schnell-q8.gguf", 6.8 * GB, "difusion"), ...flux], { motor: "sd", lic: "Apache-2.0", cal: 5, vel: 3, vmin: 8, vid: 12, ram: 16, cpu: "no" }),
  m("flux-dev", "imagen", "FLUX.1 dev", "El mayor detalle de la familia FLUX. Tarda más.", [arch("flux/dev-q8.gguf", 12 * GB, "difusion"), ...flux], { motor: "sd", lic: "FLUX dev (no comercial)", com: false, cal: 5, vel: 1, vmin: 12, vid: 20, ram: 32, cpu: "no" }),
  m("wan-5b", "video", "Wan 2.2 5B", "Anima una imagen o crea un clip desde un texto.", [arch("wan/wan22-5b-q5.gguf", 3.9 * GB, "difusion"), arch("wan/umt5.gguf", 3.5 * GB, "t5"), arch("wan/vae.safetensors", 1.4 * GB, "vae")], { motor: "sd", lic: "Apache-2.0", cal: 4, vel: 2, vmin: 8, vid: 16, ram: 16, cpu: "no", op: { imagen_inicial: "opcional" } }),
  m("wan-14b", "video", "Wan 2.2 14B", "Movimiento más fiel. Para tarjetas grandes.", [arch("wan/wan22-14b-q5.gguf", 10.5 * GB, "difusion"), arch("wan/umt5.gguf", 3.5 * GB, "t5"), arch("wan/vae.safetensors", 1.4 * GB, "vae")], { motor: "sd", lic: "Apache-2.0", cal: 5, vel: 1, vmin: 16, vid: 23, ram: 32, cpu: "no", op: { imagen_inicial: "requerida" } }),
];

// Casos: ?pocket=no (voces en español sin descargar), ?supertonic=no, ?clon=no (sin voces propias).
const pide = (n) => new URLSearchParams(location.search).get(n) !== "no";
const instalados = new Set([pide("pocket") && "pocket-es", pide("supertonic") && "supertonic-3", clave !== "basico" && "whisper-small"].filter(Boolean));
const parciales = new Map();
const elegidos = {};

const bytesDe = (x) => x.archivos.reduce((s, a) => s + a.bytes, 0);
const n = (v) => Math.round(v).toLocaleString("es-MX");

function evaluar(x) {
  const g = equipo.gpus[equipo.gpu_principal];
  const dedicada = g && !g.integrada;
  const vram = dedicada ? g.vram_gb : 0;
  const ram = equipo.ram_gb + 0.6;
  const falta = instalados.has(x.id) ? 0 : (bytesDe(x) - (parciales.get(x.id) || 0)) / GB;
  if (ram < x.ram_min_gb) return { estado: "no_alcanza", donde: "cpu", motivo: `Pide ${x.ram_min_gb} GB de RAM y tienes ${n(equipo.ram_gb)} GB.` };
  if (falta && equipo.disco_libre_gb < falta + 2) return { estado: "no_alcanza", donde: "cpu", motivo: `Faltan ${n(falta + 2 - equipo.disco_libre_gb)} GB libres en el disco.` };
  if (dedicada && x.vram_ideal_gb && vram + 0.6 >= x.vram_ideal_gb) return { estado: "ideal", donde: "gpu", motivo: `Cabe completa en los ${n(vram)} GB de tu ${g.nombre.replace("NVIDIA GeForce ", "")}.` };
  if (dedicada && x.vram_min_gb && vram + 0.6 >= x.vram_min_gb) return { estado: "justo", donde: "mixto", motivo: `Pide ${x.vram_ideal_gb} GB de VRAM para ir holgada y tienes ${n(vram)} GB; usará también la RAM.` };
  if (x.cpu === "bien") return { estado: "ideal", donde: "cpu", motivo: `Va bien en tu procesador con ${n(equipo.ram_gb)} GB de RAM.` };
  if (x.cpu === "lento") return { estado: "lento", donde: "cpu", motivo: "Funciona en el procesador, pero tardará (estimado)." };
  return { estado: "no_alcanza", donde: "cpu", motivo: `Pide una tarjeta con ${x.vram_min_gb} GB de VRAM.` };
}

function recomendar(apartado) {
  const orden = { ideal: 0, justo: 1, lento: 2 };
  return MODELOS.filter((x) => x.apartado === apartado && x.comercial && !x.propia)
    .map((x) => [x, evaluar(x).estado]).filter(([, e]) => e !== "no_alcanza")
    .sort(([a, ea], [b, eb]) => orden[ea] - orden[eb]
      || (ea === "lento" ? b.velocidad - a.velocidad : b.calidad - a.calidad) || bytesDe(a) - bytesDe(b))[0]?.[0].id ?? null;
}

const biblioteca = () => MODELOS.map((x) => ({
  ...x,
  evaluacion: evaluar(x),
  bytes_total: bytesDe(x) + (instalados.has(x.id) ? 0 : Math.round(MOTORES[x.motor] || 0)),
  bytes_descargados: instalados.has(x.id) ? bytesDe(x) : parciales.get(x.id) || 0,
  instalado: instalados.has(x.id),
  descargando: trabajos.some((t) => t.tipo === "descarga" && t.modelo_id === x.id && vivo(t)),
  recomendado: recomendar(x.apartado) === x.id,
  elegido: elegidos[x.apartado] === x.id,
}));

// ---------- archivos de ejemplo ----------
const urls = new Map();
const CARPETA = "C:\\Users\\Tú\\AppData\\Local\\WeddellRustudio\\salidas";

function wav(segundos, semilla = 1, tono = 150) {
  const fr = 8000;
  const total = Math.floor(fr * segundos);
  const buf = new DataView(new ArrayBuffer(44 + total * 2));
  const txt = (p, s) => [...s].forEach((c, i) => buf.setUint8(p + i, c.charCodeAt(0)));
  txt(0, "RIFF"); buf.setUint32(4, 36 + total * 2, true); txt(8, "WAVEfmt ");
  buf.setUint32(16, 16, true); buf.setUint16(20, 1, true); buf.setUint16(22, 1, true);
  buf.setUint32(24, fr, true); buf.setUint32(28, fr * 2, true); buf.setUint16(32, 2, true); buf.setUint16(34, 16, true);
  txt(36, "data"); buf.setUint32(40, total * 2, true);
  for (let i = 0; i < total; i++) {
    const t = i / fr;
    const silaba = Math.abs(Math.sin(t * 9 + Math.sin(t * 2.3 + semilla) * 2));
    const frase = Math.max(0, Math.sin(t * 1.7 + semilla) + 0.75) / 1.75;
    buf.setInt16(44 + i * 2, Math.sin(2 * Math.PI * (tono + 40 * Math.sin(t * 3)) * t) * silaba * frase * 5000, true);
  }
  let bin = "";
  const bytes = new Uint8Array(buf.buffer);
  for (let i = 0; i < bytes.length; i += 8192) bin += String.fromCharCode(...bytes.subarray(i, i + 8192));
  return `data:audio/wav;base64,${btoa(bin)}`;
}

function paisaje(semilla, ancho = 1024, alto = 1024) {
  const paletas = [["#f2b880", "#f7dfb5", "#3f6f7f", "#24414d"], ["#9fc6d4", "#f4f0e4", "#4d7a52", "#2c4a34"], ["#e07a5f", "#f2cc8f", "#3d405b", "#27293d"], ["#223047", "#e9e4d0", "#35546e", "#152131"]];
  const [cielo, sol, mar, tierra] = paletas[semilla % paletas.length];
  const x = 25 + ((semilla * 37) % 50);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="${ancho}" height="${alto}" preserveAspectRatio="xMidYMid slice"><rect width="100" height="100" fill="${cielo}"/><circle cx="${x}" cy="42" r="13" fill="${sol}"/><path d="M0 62h100v38H0z" fill="${mar}"/><path d="M0 100V74q22-14 45 2t55-6v30z" fill="${tierra}"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const archivos = [];
let serie = 0;
function crearArchivo(carpeta, nombre, bytes, url, fecha = Date.now() / 1000) {
  const ruta = `${CARPETA}\\${carpeta}\\${nombre}`;
  if (url !== undefined) urls.set(ruta, url);
  archivos.unshift({ ruta, nombre, tipo: carpeta, bytes, fecha: Math.round(fecha) });
  return ruta;
}
const ayer = Date.now() / 1000 - 86400;
crearArchivo("imagenes", "faro-al-atardecer.svg", 1.3 * MB, paisaje(0), ayer - 900);
crearArchivo("imagenes", "valle-en-la-manana.svg", 1.1 * MB, paisaje(1), ayer - 600);
crearArchivo("transcripciones", "entrevista.srt", 4200, undefined, ayer);

// Voces como las da el motor: las de Pocket, las de Supertonic (idiomas sin Pocket) y las clonadas.
const pocket = (voz, tono, nombre = voz[0].toUpperCase() + voz.slice(1)) =>
  ({ id: `pocket-${voz}`, nombre, idioma: "es", origen: "modelo", ...(tono && { tono }), modelo_id: "pocket-es", modelos: { es: "pocket-es" } });
const F = "femenina";
const M = "masculina";
const voces = [
  pocket("lola", F), pocket("alba"), pocket("anna", F), pocket("azelma", F), pocket("bill_boerst", M, "Bill"), pocket("caro_davy", F, "Caro"),
  pocket("charles", M), pocket("eponine", F), pocket("estelle", F), pocket("eve", F), pocket("fantine", F), pocket("george", M),
  pocket("giovanni", M), pocket("jane", F), pocket("marius"), pocket("mary", F), pocket("michael", M), pocket("paul", M),
  pocket("peter_yearsley", M, "Peter"), pocket("stuart_bell", M, "Stuart"), pocket("vera", F),
  ...Array.from({ length: 10 }, (_, i) => ({ id: `sid-${i}`, nombre: `Voz ${i + 1}`, idioma: "es", origen: "modelo", tono: i % 2 ? M : F,
    modelo_id: "supertonic-3", modelos: Object.fromEntries(IDIOMAS_SUPERTONIC.map((c) => [c, "supertonic-3"])) })),
  ...(pide("clon") ? [
    { id: "clon-1", nombre: "Mi voz", idioma: "es", origen: "clonada", modelos: {} },
    { id: "clon-2", nombre: "Abuela Rosa", idioma: "es", origen: "clonada", modelos: {} },
  ] : []),
];
const hercios = (voz) => {
  const i = voces.findIndex((v) => v.id === voz);
  return (voces[i]?.tono === "masculina" ? 110 : 200) + Math.max(i, 0) * 7;
};

// ---------- historial de Texto a voz ----------
const detalles = new Map();
const muestras = new Map();
let conversorMp3 = new URLSearchParams(location.search).get("mp3") !== "no";

function anotar(ruta, p) {
  const v = voces.find((x) => x.id === p.voz);
  detalles.set(ruta, { texto: p.texto, idioma: p.idioma, voz: p.voz, voz_nombre: v?.nombre ?? null, velocidad: p.velocidad, modelo_id: p.modelo_id ?? null });
}

crearArchivo("voz", "saludo-del-canal.wav", 96000, wav(6, 2), ayer - 90000);
[
  "Bienvenidos a nuestro canal. Hoy les traemos tres recetas fáciles para la cena.",
  "El pedido llegará entre las nueve y las doce de la mañana.",
  "Recuerda tomar agua y descansar la vista cada hora.",
  "Capítulo uno. La casa del final de la calle llevaba años cerrada, y nadie en el barrio sabía quién guardaba la llave ni por qué la luz del segundo piso se encendía algunas noches de invierno.",
  "Gracias por llamar. En un momento te atendemos.",
  "La junta de vecinos será el viernes a las siete.",
  "Oferta de fin de semana: dos panes dulces por el precio de uno.",
  "Feliz cumpleaños, abuela. Te queremos mucho.",
  "No olvides apagar las luces antes de salir.",
  "En este video aprenderás a sembrar albahaca en casa.",
  "Atención: la biblioteca cierra en quince minutos.",
].forEach((frase, i) => {
  // El audio 11 es de antes: «Voz 4» (sid-3) en español.
  const voz = i === 7 && pide("clon") ? "clon-1" : i === 10 ? "sid-3" : ["pocket-lola", "pocket-george", "pocket-eve", "pocket-paul"][i % 4];
  const clon = voz === "clon-1";
  const nombre = `${clon ? "voz-clonada-ia" : "voz"}-ejemplo-${i + 1}.wav`;
  const ruta = crearArchivo("voz", nombre, 140000 + i * 9000, wav(3 + (i % 4), i, hercios(voz)), ayer - (10 - i) * 7200);
  anotar(ruta, { texto: frase, idioma: "es", voz, velocidad: i === 2 ? 0.9 : 1, modelo_id: clon ? "qwen3-tts" : voz === "sid-3" ? "supertonic-3" : "pocket-es" });
});

const rutaMp3 = (ruta) => ruta.replace(/\.wav$/i, ".mp3");
const historialVoz = () => archivos.filter((a) => a.tipo === "voz" && /\.wav$/i.test(a.nombre))
  .sort((a, b) => b.fecha - a.fecha)
  .map(({ ruta, nombre, fecha, bytes }) => ({
    ruta, nombre, fecha, bytes, mp3: archivos.some((x) => x.ruta === rutaMp3(ruta)) ? rutaMp3(ruta) : null,
    ...(detalles.get(ruta) || { texto: null, idioma: null, voz: null, voz_nombre: null, velocidad: null, modelo_id: null }),
  }));
let ajustesActuales = { donde_visual: "auto", token_hf: "", tema: "sistema", bienvenida_vista: false, lateral_plegado: false, sin_avisos_version: false, voces_favoritas: ["pocket-ya-no-existe"] };

// ---------- trabajos ----------
const trabajos = [];
const oyentes = [];
const vivo = (t) => t.estado === "en_marcha" || t.estado === "en_cola";
const avisar = (t) => { const { _hacer, _paso, _avance, ...publico } = t; oyentes.forEach((f) => f(structuredClone(publico))); };

function encolar(tipo, titulo, segundos, hacer, modelo_id) {
  const t = { id: `t${++serie}`, tipo, titulo, estado: "en_cola", progreso: 0, mensaje: "En la fila", resultado: null, error: null, modelo_id, _hacer: hacer, _paso: 0.2 / segundos };
  trabajos.push(t);
  setTimeout(() => { avisar(t); }, 0);
  return t.id;
}

setInterval(() => {
  for (const [es, cupo] of [[(t) => t.tipo === "descarga", 2], [(t) => t.tipo !== "descarga", 1]]) {
    let libres = cupo - trabajos.filter((t) => es(t) && t.estado === "en_marcha").length;
    for (const t of trabajos) if (libres > 0 && es(t) && t.estado === "en_cola") { t.estado = "en_marcha"; libres--; }
  }
  for (const t of trabajos.filter((x) => x.estado === "en_marcha")) {
    t.progreso = Math.min(1, t.progreso + t._paso);
    t.mensaje = t.tipo === "descarga" ? "Descargando" : t.progreso < 0.25 ? "Cargando la IA" : "Creando";
    const bajando = t.tipo === "descarga" && MODELOS.find((x) => x.id === t.modelo_id);
    if (bajando) parciales.set(t.modelo_id, Math.round(bytesDe(bajando) * t.progreso));
    t._avance?.(t);
    if (t.progreso >= 1) {
      t.estado = "listo";
      t.resultado = t._hacer();
    }
    avisar(t);
  }
}, 200);

const modeloDe = (id) => MODELOS.find((x) => x.id === id);
const corto = (s) => (s.length > 40 ? `${s.slice(0, 40)}…` : s);
const nombreDeRuta = (ruta) => ruta.split(/[\\/]/).pop();
const base = (ruta) => ruta.split(/[\\/]/).pop().replace(/\.[^.]+$/, "");

const COMANDOS = {
  equipo: () => equipo,
  biblioteca,
  descargar({ id }) {
    const x = modeloDe(id);
    const ya = trabajos.find((t) => t.tipo === "descarga" && t.modelo_id === id && vivo(t));
    if (ya) return ya.id;
    const tid = encolar("descarga", `Descargando ${x.nombre}`, Math.min(40, 6 + bytesDe(x) / GB * 2), () => {
      instalados.add(id);
      parciales.delete(id);
      return { archivos: [] };
    }, id);
    const t = trabajos.at(-1);
    t.progreso = (parciales.get(id) || 0) / bytesDe(x);
    return tid;
  },
  pausar_descarga({ id }) {
    for (const t of trabajos) if (t.modelo_id === id && t.tipo === "descarga" && vivo(t)) { t.estado = "pausado"; avisar(t); }
  },
  borrar_modelo({ id }) { instalados.delete(id); parciales.delete(id); },
  elegir_modelo({ apartado, id }) { elegidos[apartado] = id; },
  inspeccionar_hf({ enlace }) {
    const r = /huggingface\.co\/([^/\s]+\/[^/\s?#]+)/.exec(enlace);
    if (!r) throw "Ese enlace no es de un modelo de Hugging Face. Debe verse como https://huggingface.co/autor/modelo.";
    return { repo: r[1], licencia: "apache-2.0", archivos: [
      { ruta: "modelo-q8.gguf", bytes: 6.4 * GB, compatible: true, motivo: "" },
      { ruta: "modelo-q4.gguf", bytes: 3.6 * GB, compatible: true, motivo: "" },
      { ruta: "pytorch_model.bin", bytes: 12 * GB, compatible: false, motivo: "Formato de Python, el estudio no lo usa." },
    ] };
  },
  anadir_modelo({ propuesta }) {
    const id = `propio-${++serie}`;
    const plantilla = MODELOS.find((x) => x.id === propuesta.familia && x.apartado === propuesta.apartado);
    if (!plantilla) throw "Elige una familia de la lista.";
    const x = m(id, propuesta.apartado, propuesta.nombre, "IA que añadiste tú.", [arch(`propias/${id}.gguf`, 3.6 * GB)], { motor: plantilla.motor, lic: "apache-2.0", com: false, cal: 3, vel: 3, vmin: 6, vid: 8, ram: 8, cpu: "lento" });
    x.propia = true;
    MODELOS.push(x);
    if (propuesta.ruta_local) instalados.add(id);
    return id;
  },
  quitar_propio({ id }) { MODELOS.splice(MODELOS.findIndex((x) => x.id === id), 1); instalados.delete(id); },
  hablar({ peticion: p }) {
    if (!p.texto.trim()) throw "Escribe un texto antes de generar la voz.";
    const usa = voces.find((v) => v.id === p.voz);
    if (usa?.id.startsWith("pocket-") && !instalados.has("pocket-es")) throw "Falta descargar las voces en español.";
    const seg = Math.min(30, Math.max(2, p.texto.length / 14 / p.velocidad));
    const prefijo = voces.find((v) => v.id === p.voz)?.origen === "clonada" ? "voz-clonada-ia" : "voz";
    const pedido = structuredClone(p);
    const id = encolar("voz", `Voz: ${corto(p.texto)}`, 5, () => {
      const toma = Number(id.slice(1));
      const ruta = crearArchivo("voz", `${prefijo}-${toma}.wav`, Math.round(seg * 48000), wav(seg, toma, hercios(pedido.voz) + (toma * 37) % 90));
      anotar(ruta, pedido);
      return { archivos: [ruta] };
    }, p.modelo_id);
    return id;
  },
  historial_voz: () => historialVoz(),
  async muestra_voz({ peticion: p }) {
    const v = voces.find((x) => x.id === p.voz);
    if (!v) throw "Esa voz ya no existe.";
    if (!instalados.has(p.modelo_id)) throw "Primero descarga la IA de voz.";
    const clave = `${p.voz}|${p.idioma}`;
    if (!muestras.has(clave)) {
      await new Promise((ok) => setTimeout(ok, 1000));
      const ruta = `${CARPETA}\\muestras\\${p.voz}-${p.idioma}.wav`;
      urls.set(ruta, wav(4, voces.indexOf(v), hercios(p.voz)));
      muestras.set(clave, ruta);
    }
    return muestras.get(clave);
  },
  mp3_disponible: () => ({ listo: conversorMp3, bytes: 24 * MB }),
  descargar_mp3() {
    return encolar("descarga", "Descargando el conversor de MP3", 3, () => { conversorMp3 = true; return { archivos: [] }; });
  },
  guardar_mp3({ ruta }) {
    if (!conversorMp3) throw "Falta descargar el conversor de MP3.";
    const origen = archivos.find((a) => a.ruta === ruta);
    if (!origen) throw "Ese audio ya no existe.";
    const mp3 = rutaMp3(ruta);
    if (!archivos.some((a) => a.ruta === mp3)) crearArchivo("voz", nombreDeRuta(mp3), Math.round(origen.bytes / 6), urls.get(ruta));
    return mp3;
  },
  transcribir({ peticion: p }) {
    return encolar("transcribir", `Transcribir ${base(p.archivo)}`, 6, () => {
      const segmentos = [
        { inicio: 0, fin: 3.4, texto: "Hola a todos, bienvenidos a un nuevo episodio." },
        { inicio: 3.4, fin: 7.9, texto: "Hoy vamos a platicar de cómo grabar en casa sin equipo caro." },
        { inicio: 7.9, fin: 12.2, texto: "Lo primero es encontrar un cuarto con poco eco." },
      ];
      const texto = segmentos.map((s) => s.texto).join(" ");
      return { texto, datos: { idioma: p.idioma || "es", segmentos }, archivos: [
        crearArchivo("transcripciones", `${base(p.archivo)}.txt`, texto.length), crearArchivo("transcripciones", `${base(p.archivo)}.srt`, texto.length + 120)] };
    }, p.modelo_id);
  },
  corregir_transcripcion({ segmentos }) {
    const buenos = segmentos.map((s) => ({ ...s, texto: s.texto.trim() })).filter((s) => s.texto);
    if (!buenos.length) throw "El texto no puede quedar vacío.";
    return { texto: buenos.map((s) => s.texto).join("\n"), segmentos: buenos };
  },
  doblar({ peticion: p }) {
    return encolar("doblar", `Doblar ${base(p.video)}`, 10, () => ({ archivos: [crearArchivo("doblajes", `${base(p.video)}-${p.idioma}.mp4`, 18 * MB, null)] }));
  },
  crear_imagen({ peticion: p }) {
    return encolar("imagen", `Imagen: ${corto(p.texto)}`, 7, () => ({ archivos: [crearArchivo("imagenes", `imagen-${serie}.svg`, 1.2 * MB, paisaje(serie + 2, p.ancho, p.alto))] }), p.modelo_id);
  },
  crear_video({ peticion: p }) {
    return encolar("video", `Video: ${corto(p.texto)}`, 12, () => ({ archivos: [crearArchivo("videos", `video-${serie}.mp4`, 9 * MB, null)] }), p.modelo_id);
  },
  trabajos: () => trabajos.map(({ _hacer, _paso, _avance, ...t }) => t),
  carpeta_datos: () => CARPETA.replace("\\salidas", ""),
  abrir_carpeta_datos() { throw "Con datos de ejemplo no hay carpeta que abrir."; },
  cancelar({ id }) {
    const t = trabajos.find((x) => x.id === id);
    if (t && vivo(t)) { t.estado = "cancelado"; avisar(t); }
  },
  voces: () => voces,
  guardar_voz({ peticion: p }) {
    const id = `voz-${++serie}`;
    voces.push({ id, nombre: p.nombre, idioma: p.idioma, origen: "clonada" });
    return id;
  },
  borrar_voz({ id }) { voces.splice(voces.findIndex((v) => v.id === id), 1); },
  archivos: () => archivos,
  abrir_archivo() { throw "Con datos de ejemplo no se abren archivos."; },
  mostrar_en_carpeta() { throw "Con datos de ejemplo no hay carpeta que mostrar."; },
  borrar_archivo({ ruta }) {
    const i = archivos.findIndex((a) => a.ruta === ruta);
    if (i < 0) throw "Ese archivo ya no existe.";
    archivos.splice(i, 1);
  },
  buscar_version() {
    const v = new URLSearchParams(location.search).get("version");
    return v ? { version: v, bytes: new URLSearchParams(location.search).get("so") === "mac" ? null : 8.5 * MB, enlace: `https://github.com/MateoMG-cmd/weddell-rustudio/releases/tag/v${v}` } : null;
  },
  descargar_actualizacion: () => encolar("descarga", "Descargando Weddell Rustudio", 3, () => ({ archivos: [] })),
  instalar_actualizacion() { document.title = "INSTALANDO"; },
  abrir_enlace({ url }) { window.open(url, "_blank", "noopener"); },
  ajustes: () => ajustesActuales,
  guardar_ajustes({ ajustes }) { ajustesActuales = { ...ajustes }; },
};

Object.assign(COMANDOS, comandosDeProyectos({
  trabajos, voces, urls, CARPETA, wav, hercios, crearArchivo, encolar, vivo,
  conversorListo: () => conversorMp3,
}));

export async function invocar(comando, args = {}) {
  await new Promise((ok) => setTimeout(ok, 40));
  if (!COMANDOS[comando]) throw `Comando desconocido: ${comando}`;
  const r = await COMANDOS[comando](args);
  return r === undefined ? null : structuredClone(r);
}
export const alTrabajo = (cb) => { oyentes.push(cb); };

const EJEMPLOS = { wav: "mi-voz.wav", mp3: "mi-voz.wav", mp4: "mi-video.mp4", png: "foto.svg", gguf: "mi-modelo-sdxl.gguf", txt: "el-regreso-del-faro.txt" };
export async function elegirArchivo(filtros) {
  const ext = filtros?.[0]?.extensions || [];
  const nombre = EJEMPLOS[ext.find((e) => EJEMPLOS[e])] || "archivo.wav";
  return registrarSoltado(nombre);
}
export function registrarSoltado(nombre) {
  const ruta = `C:\\Users\\Tú\\Documents\\${nombre}`;
  if (/\.(wav|mp3|m4a|flac|ogg)$/i.test(nombre)) urls.set(ruta, wav(9, 3));
  else if (/\.(png|jpe?g|webp|svg)$/i.test(nombre)) urls.set(ruta, paisaje(2));
  return ruta;
}
export const urlDe = (ruta) => urls.get(ruta) ?? null;
