export const APARTADOS = {
  voz: "Texto a voz",
  clonar: "Crear mi voz",
  transcribir: "Transcribir",
  traducir: "Traducir",
  imagen: "Crear imagen",
  video: "Crear video",
};

export const IDIOMAS = {
  es: "Español", en: "Inglés", pt: "Portugués", fr: "Francés", de: "Alemán", it: "Italiano",
  ja: "Japonés", ko: "Coreano", zh: "Chino", ru: "Ruso", ar: "Árabe", hi: "Hindi",
  tr: "Turco", nl: "Neerlandés", pl: "Polaco",
};

// Nombres de los idiomas que solo aparecen en algunas voces.
const OTROS = {
  bg: "Búlgaro", cs: "Checo", da: "Danés", el: "Griego", et: "Estonio", fi: "Finés", hr: "Croata", hu: "Húngaro",
  id: "Indonesio", lt: "Lituano", lv: "Letón", ro: "Rumano", sk: "Eslovaco", sl: "Esloveno", sv: "Sueco",
  uk: "Ucraniano", vi: "Vietnamita",
};
export const nombreIdioma = (c) => IDIOMAS[c] || OTROS[c] || c;

// Los audios y videos hechos con una voz copiada se llaman así.
export const esClonada = (ruta) => nombreDe(ruta).startsWith("voz-clonada-ia");

export const ESTADOS = { ideal: "Ideal", justo: "Va justo", lento: "Lento", no_alcanza: "No alcanza" };

const GB = 1024 ** 3;
const num = (n, d = 1) => n.toLocaleString("es-MX", { maximumFractionDigits: d });

export function tamano(bytes) {
  if (!bytes) return "0 MB";
  if (bytes >= GB) return `${num(bytes / GB)} GB`;
  if (bytes >= 1024 ** 2) return `${num(bytes / 1024 ** 2, 0)} MB`;
  return `${num(Math.max(bytes / 1024, 1), 0)} KB`;
}

export const gigas = (n) => (n < 0 ? "desconocido" : `${num(n, n < 10 ? 1 : 0)} GB`);
export const textoVelocidad = (v) => (v === 1 ? "Normal" : `${v.toFixed(2)} veces`);
export const porciento = (p) => `${Math.round((p || 0) * 100)} %`;

export function reloj(segundos) {
  const s = Math.max(0, Math.floor(segundos || 0));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

// Acepta segundos, milisegundos o texto ISO.
export function fecha(valor) {
  const d = new Date(typeof valor === "number" && valor < 1e12 ? valor * 1000 : valor);
  return Number.isNaN(d.getTime()) ? "" : d.toLocaleString("es-MX", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });
}

export const nombreDe = (ruta) => String(ruta || "").split(/[\\/]/).pop();
export const extension = (ruta) => (nombreDe(ruta).split(".").pop() || "").toLowerCase();

export function claseArchivo(ruta) {
  const e = extension(ruta);
  if (["wav", "mp3", "flac", "ogg", "m4a"].includes(e)) return "audio";
  if (["png", "jpg", "jpeg", "webp", "svg"].includes(e)) return "imagen";
  if (["mp4", "webm", "mov", "mkv", "avi"].includes(e)) return "video";
  return "texto";
}

export function idiomasTexto(codigos = []) {
  if (!codigos.length) return "No depende del idioma";
  if (codigos.length > 4) return `${codigos.length} idiomas`;
  return codigos.map(nombreIdioma).join(", ");
}

export const ES_MAC = /Mac/.test(navigator.platform);
export const MOSTRAR_EN_CARPETA = ES_MAC ? "Mostrar en Finder" : "Mostrar en carpeta";
