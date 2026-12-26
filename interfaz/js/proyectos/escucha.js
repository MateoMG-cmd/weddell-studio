// Un solo reproductor para escuchar un párrafo o todos seguidos, con la pausa del proyecto.
import { tocar, aviso } from "../componentes.js";
import { urlDe } from "../puente.js";
import { estadoDe } from "./modelo.js";

export function crearEscucha({ proyecto, alCambiar }) {
  const audio = new Audio();
  let modo = null; // "uno" | "todo"
  let id = null;
  let indice = 0;
  let espera = null; // la pausa entre dos párrafos
  let pausado = false;

  const listo = (p) => estadoDe(p, proyecto.idioma) === "listo";

  function parar() {
    clearTimeout(espera);
    espera = null;
    audio.pause();
    modo = id = null;
    pausado = false;
    alCambiar();
  }

  function sonar(p) {
    clearTimeout(espera);
    espera = null;
    id = p.id;
    indice = proyecto.parrafos.indexOf(p);
    pausado = false;
    audio.src = urlDe(p.audio.ruta);
    tocar(audio);
    alCambiar(true);
  }

  function siguiente() {
    const aqui = proyecto.parrafos.findIndex((p) => p.id === id);
    const desde = aqui >= 0 ? aqui + 1 : indice;
    return proyecto.parrafos.slice(desde).find(listo);
  }

  audio.addEventListener("ended", () => {
    const p = modo === "todo" && siguiente();
    if (!p) { parar(); return; }
    espera = setTimeout(() => sonar(p), proyecto.pausa * 1000);
  });
  // Otro audio de la app lo puede pausar.
  audio.addEventListener("pause", () => { if (modo && !audio.ended && audio.paused) { pausado = true; alCambiar(); } });
  audio.addEventListener("play", () => { pausado = false; alCambiar(); });
  audio.addEventListener("error", () => { if (modo) { aviso("No se pudo reproducir el audio.", "error"); parar(); } });

  function pausar() {
    pausado = true;
    if (espera) { clearTimeout(espera); espera = null; }
    else audio.pause();
    alCambiar();
  }

  function seguir() {
    pausado = false;
    if (audio.ended) {
      const p = siguiente();
      if (p) sonar(p); else parar();
      return;
    }
    tocar(audio);
    alCambiar();
  }

  return {
    parar,
    pausar,
    sonandoId: () => id,
    modo: () => modo,
    pausado: () => pausado,
    // El botón de un párrafo: lo reproduce, lo pausa o lo sigue.
    alternar(p) {
      if (id === p.id) { if (pausado) seguir(); else pausar(); return; }
      modo = "uno";
      sonar(p);
    },
    todo(desde) {
      const empieza = (desde ? proyecto.parrafos.slice(proyecto.parrafos.indexOf(desde)) : proyecto.parrafos).find(listo);
      if (!empieza) { aviso("Todavía no hay párrafos listos para escuchar."); return; }
      modo = "todo";
      sonar(empieza);
    },
    botonTodo() {
      if (modo !== "todo") this.todo();
      else if (pausado) seguir();
      else pausar();
    },
  };
}
