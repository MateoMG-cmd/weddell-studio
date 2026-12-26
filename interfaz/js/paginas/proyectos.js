// Proyectos: la lista y, al abrir uno, su editor.
import { el, intentar } from "../componentes.js";
import { invocar } from "../puente.js";
import { crearListaProyectos } from "../proyectos/lista.js";
import { crearEditor } from "../proyectos/editor.js";

// El proyecto que Inicio pide continuar.
let pedido = null;
export function pedirProyecto(id) { pedido = id; location.hash = "proyectos"; }

export default function proyectos() {
  let editor = null;
  let abriendo = false;
  const nodo = el("div");
  const lista = crearListaProyectos({ alAbrir: abrir, alCrear: mostrar });
  nodo.append(lista.nodo);

  function mostrar(proyecto) {
    editor = crearEditor(proyecto, { alVolver: volver });
    lista.nodo.hidden = true;
    nodo.append(editor.nodo);
    nodo.closest(".contenido").scrollTop = 0;
    editor.actualizar();
    editor.enfocar();
  }
  async function abrir(id) {
    if (abriendo || editor) return;
    abriendo = true;
    const p = await intentar(() => invocar("abrir_proyecto", { id }));
    abriendo = false;
    if (p) mostrar(p);
  }
  async function volver(id) {
    editor.nodo.remove();
    editor = null;
    lista.nodo.hidden = false;
    await lista.cargar();
    lista.enfocar(id);
  }

  async function entrar() {
    const id = pedido;
    pedido = null;
    if (!id) { if (!editor) lista.cargar(); return; }
    if (editor?.id === id) return;
    if (editor) {
      // Si no se puede guardar, se queda el que estaba abierto.
      if (!(await editor.guardar())) return;
      editor.alSalir();
      editor.nodo.remove();
      editor = null;
      lista.nodo.hidden = false;
    }
    await abrir(id);
    if (!editor) lista.cargar();
  }

  // Lo pendiente no espera los 600 ms si la ventana pierde el foco o se cierra.
  for (const e of ["blur", "pagehide"]) window.addEventListener(e, () => editor?.guardar());

  return {
    nodo,
    actualizar: () => (editor || lista).actualizar(),
    alEntrar: entrar,
    alSalir: () => editor?.alSalir(),
  };
}
