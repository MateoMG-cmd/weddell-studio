// Proyectos de mentira: mismos comandos y reglas que el contrato.
// En la dirección: ?parrafos=500 añade un proyecto largo; ?fallo=guardar hace fallar el primer guardado.
const TOPE = 200000;

// Una línea en blanco siempre separa; un salto simple, solo si la línea cierra la frase.
function separar(texto) {
  const salida = [];
  for (const bloque of texto.replace(/\r/g, "").split(/\n[ \t]*\n/)) {
    let actual = "";
    for (const linea of bloque.split("\n").map((l) => l.trim()).filter(Boolean)) {
      actual = actual ? `${actual} ${linea}` : linea;
      if (/[.!?…:»”")]$/.test(linea)) { salida.push(actual); actual = ""; }
    }
    if (actual) salida.push(actual);
  }
  return salida.flatMap((p) => {
    const trozos = [];
    while (p.length > 3000) {
      const corte = p.lastIndexOf(" ", 3000) > 0 ? p.lastIndexOf(" ", 3000) : 3000;
      trozos.push(p.slice(0, corte));
      p = p.slice(corte).trim();
    }
    return [...trozos, p];
  });
}

export function comandosDeProyectos({ trabajos, voces, urls, CARPETA, wav, hercios, crearArchivo, encolar, vivo, conversorListo }) {
  const guardados = new Map();
  const ocupados = new Map(); // id del proyecto -> id del trabajo
  const muestras = new Map();
  let serie = 0;
  let fallar = new URLSearchParams(location.search).get("fallo") === "guardar";
  const carpetaAudios = CARPETA.replace("\\salidas", "\\proyectos");
  const modeloDe = (voz, idioma) => {
    const v = voces.find((x) => x.id === voz);
    return v?.origen === "clonada" ? "qwen3-tts" : v?.modelos?.[idioma] || v?.modelo_id || "pocket-es";
  };
  const clonada = (voz) => voces.find((v) => v.id === voz)?.origen === "clonada";

  function hacerAudio(proyecto, p) {
    const segundos = Math.min(20, Math.max(2, Math.round(p.texto.length / 13 / p.velocidad)));
    const clave = `${p.voz}|${segundos}`;
    if (!muestras.has(clave)) muestras.set(clave, wav(segundos, serie, hercios(p.voz)));
    const ruta = `${carpetaAudios}\\${proyecto.id}\\audio\\${p.id}-${++serie}.wav`;
    urls.set(ruta, muestras.get(clave));
    return { ruta, segundos, texto: p.texto.trim(), voz: p.voz, velocidad: p.velocidad, idioma: proyecto.idioma, modelo_id: modeloDe(p.voz, proyecto.idioma) };
  }
  const listo = (pr, p) => Boolean(p.audio) && p.audio.texto === p.texto.trim() && p.audio.voz === p.voz
    && p.audio.idioma === pr.idioma && (clonada(p.voz) || p.audio.velocidad === p.velocidad);
  const conTexto = (pr) => pr.parrafos.filter((p) => p.texto.trim());
  const pendientes = (pr) => conTexto(pr).filter((p) => !listo(pr, p));
  const ahora = () => Math.round(Date.now() / 1000);

  function crear(id, nombre, textos, voz, cambiado) {
    const pr = { id, nombre, idioma: "es", pausa: 0.6, creado: cambiado, cambiado, parrafos: textos.map((texto) => ({ id: crypto.randomUUID(), texto, voz, velocidad: 1, audio: null })) };
    if (!pr.parrafos.length) pr.parrafos.push({ id: crypto.randomUUID(), texto: "", voz, velocidad: 1, audio: null });
    guardados.set(id, pr);
    return pr;
  }
  function buscar(id) {
    const pr = guardados.get(id);
    if (!pr) throw "Ese proyecto ya no existe.";
    return pr;
  }

  // ---------- ejemplos ----------
  const faro = crear("faro", "El faro de Yiyi", [
    "La noche en que se apagó el faro, todo el pueblo salió a la playa con linternas.",
    "—¿Quién va a subir? —preguntó Yiyi, mirando la escalera.",
    "Nadie respondió. Solo se oía el mar.",
  ], "pocket-george", ahora() - 3600);
  faro.parrafos[0].audio = hacerAudio(faro, faro.parrafos[0]);
  faro.parrafos[1].voz = "pocket-eve";
  faro.parrafos[1].audio = hacerAudio(faro, { ...faro.parrafos[1], voz: "pocket-george" });
  const albahaca = crear("albahaca", "Guion: sembrar albahaca", [
    "En este video aprenderás a sembrar albahaca en casa.",
    "Necesitas una maceta, tierra suelta y un puñado de semillas.",
    "Riega poco y déjala donde le dé el sol de la mañana.",
  ], "pocket-lola", ahora() - 90000);
  for (const p of albahaca.parrafos) p.audio = hacerAudio(albahaca, p);
  // Un proyecto de antes: «Voz 4» (sid-3) en español, con un párrafo por generar.
  const viejo = crear("viejo", "Cuento de antes", ["Había una vez un pueblo junto al mar.", "Y en el pueblo, un faro muy viejo."], "sid-3", ahora() - 150000);
  viejo.parrafos[0].audio = hacerAudio(viejo, viejo.parrafos[0]);
  const muchos = Number(new URLSearchParams(location.search).get("parrafos"));
  if (muchos) {
    const largo = crear("largo", `Novela de ${muchos} párrafos`, Array.from({ length: muchos }, (_, i) =>
      `Párrafo ${i + 1}. El viento soplaba desde el norte y las barcas golpeaban el muelle mientras la gente esperaba noticias.`), "pocket-anna", ahora() - 200000);
    largo.parrafos.forEach((p, i) => { if (i % 3 === 0) p.audio = hacerAudio(largo, p); });
  }

  const trabajoVivo = (id) => vivo(trabajos.find((t) => t.id === ocupados.get(id)) || {});
  function libre(id) {
    if (trabajoVivo(id)) throw "Este proyecto ya tiene algo en marcha.";
  }

  return {
    proyectos: () => [...guardados.values()].sort((a, b) => b.cambiado - a.cambiado).map((pr) => {
      const listos = conTexto(pr).filter((p) => listo(pr, p));
      return { id: pr.id, nombre: pr.nombre, idioma: pr.idioma, cambiado: pr.cambiado, parrafos: conTexto(pr).length, listos: listos.length, segundos: listos.reduce((s, p) => s + p.audio.segundos, 0) };
    }),
    crear_proyecto({ nombre, idioma, voz, velocidad = 1, texto }) {
      if (texto.length > TOPE) throw "El texto es demasiado largo.";
      const textos = separar(texto);
      if (textos.length > 2000) throw "Son más de 2 000 párrafos. Haz dos proyectos.";
      const pr = crear(`p${++serie}-${ahora()}`, nombre, textos, voz, ahora());
      pr.idioma = idioma;
      for (const p of pr.parrafos) p.velocidad = velocidad;
      return pr;
    },
    abrir_proyecto: ({ id }) => buscar(id),
    guardar_proyecto({ id, nombre, idioma, pausa, parrafos }) {
      if (fallar) { fallar = false; throw "No se pudo escribir el archivo."; }
      const pr = buscar(id);
      const audios = new Map(pr.parrafos.map((p) => [p.id, p.audio]));
      Object.assign(pr, { nombre, idioma, pausa, cambiado: ahora() });
      pr.parrafos = parrafos.map((p) => ({ ...p, audio: audios.get(p.id) || null }));
      return pr;
    },
    borrar_proyecto({ id }) { libre(id); buscar(id); guardados.delete(id); },
    leer_texto: ({ ruta }) => ({
      nombre: ruta.split("\\").pop().replace(/\.[^.]+$/, ""),
      texto: "Aquella mañana el faro volvió a encenderse.\n\nYiyi subió los ciento doce escalones\nsin mirar atrás.\nArriba la esperaba una carta.",
    }),
    generar_proyecto({ id, parrafos }) {
      libre(id);
      const pr = buscar(id);
      const cuales = structuredClone(parrafos ? conTexto(pr).filter((p) => parrafos.includes(p.id)) : pendientes(pr));
      if (!cuales.length) throw "No hay párrafos por generar.";
      let hechos = 0;
      const n = cuales.length;
      const tid = encolar("proyecto", `Proyecto: ${pr.nombre}`, n * 1.6, () => ({ archivos: [], datos: { proyecto: id } }));
      trabajos.at(-1)._avance = (t) => {
        while (hechos < Math.min(n, Math.floor(t.progreso * n + 1e-6))) {
          const hecho = cuales[hechos++];
          const actual = buscar(id).parrafos.find((p) => p.id === hecho.id);
          if (actual) actual.audio = hacerAudio(pr, hecho);
        }
        t.mensaje = `Párrafo ${Math.min(n, hechos + 1)} de ${n}`;
      };
      ocupados.set(id, tid);
      return tid;
    },
    exportar_proyecto({ id, formato }) {
      libre(id);
      const pr = buscar(id);
      if (pendientes(pr).length) throw "Faltan párrafos por generar.";
      if (formato === "mp3" && !conversorListo()) throw "Falta descargar el conversor de MP3.";
      const conClon = conTexto(pr).some((p) => clonada(p.voz));
      const limpio = pr.nombre.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "") || "proyecto";
      const tid = encolar("proyecto", `Exportar: ${pr.nombre}`, 3, () => {
        const segundos = conTexto(pr).reduce((s, p) => s + p.audio.segundos + pr.pausa, 0);
        const ruta = crearArchivo("proyectos", `${conClon ? "voz-clonada-ia_" : ""}${limpio}-${++serie}.${formato}`, Math.round(segundos * (formato === "mp3" ? 16000 : 48000)), wav(Math.min(30, segundos), serie, 170));
        return { archivos: [ruta], datos: { proyecto: id, clonada: conClon } };
      });
      ocupados.set(id, tid);
      return tid;
    },
  };
}
