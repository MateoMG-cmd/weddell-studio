// Guardado automático: 600 ms sin escribir, de uno en uno y siempre con lo último.
import { invocar } from "../puente.js";

const ESPERA = 600;

export function crearGuardado({ instantanea, alGuardar, alEstado }) {
  let cambios = 0;
  let hechos = 0;
  let reloj = null;
  let enCurso = null;

  function paso() {
    if (enCurso) return enCurso;
    if (hechos >= cambios) return Promise.resolve(true);
    const hasta = cambios;
    alEstado("guardando");
    enCurso = invocar("guardar_proyecto", instantanea()).then(
      (r) => {
        hechos = hasta;
        alGuardar(r);
        alEstado(hechos >= cambios ? "guardado" : "guardando");
        return true;
      },
      (e) => { alEstado("error", String(e?.message || e)); return false; },
    ).finally(() => { enCurso = null; });
    return enCurso;
  }

  async function automatico() {
    const mio = reloj;
    if (enCurso) await enCurso;
    if (mio === reloj) paso();
  }

  return {
    marcar() {
      cambios++;
      alEstado("guardando");
      clearTimeout(reloj);
      reloj = setTimeout(automatico, ESPERA);
    },
    // Guarda ya y espera hasta que no quede nada pendiente. false si no se pudo.
    async ahora() {
      clearTimeout(reloj);
      while (hechos < cambios || enCurso) if (!(await paso())) return false;
      return true;
    },
    pendiente: () => hechos < cambios,
  };
}
