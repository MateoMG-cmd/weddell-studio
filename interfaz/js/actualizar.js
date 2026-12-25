// Actualizar la app: con un clic en Windows; en Mac y Linux se abre la página.
import { confirmar, intentar, aviso } from "./componentes.js";
import { estado, trabajosVivos, esperarTrabajo } from "./estado.js";
import { tamano } from "./formato.js";
import { invocar } from "./puente.js";

let ocupado = false;

export async function actualizarApp() {
  const n = estado.novedad;
  if (!n || ocupado) return;
  if (!n.bytes) { await intentar(() => invocar("abrir_enlace", { url: n.enlace })); return; }
  ocupado = true;
  try { await intentar(() => conUnClic(n)); } finally { ocupado = false; }
}

async function conUnClic(n) {
  const si = await confirmar({
    titulo: `¿Actualizar a la ${n.version}?`,
    mensaje: `Se descargan ${tamano(n.bytes)}. Después la app se cierra, se instala y vuelve a abrirse sola. Tus IA, voces y creaciones se conservan; el texto que no hayas generado se pierde.`,
    accion: "Actualizar",
  });
  if (!si) return;
  const t = await esperarTrabajo(await invocar("descargar_actualizacion"));
  if (t.estado !== "listo") { if (t.error) aviso(t.error, "error"); return; }
  if (trabajosVivos().length) {
    const ya = await confirmar({
      titulo: "Hay trabajos en marcha",
      mensaje: "La versión nueva ya está descargada. Si la instalas ahora, lo que se está creando o descargando se detiene.",
      accion: "Instalar ahora",
    });
    if (!ya) { aviso("Cuando termines, pulsa otra vez en la versión nueva para instalarla."); return; }
  }
  await invocar("instalar_actualizacion");
}
