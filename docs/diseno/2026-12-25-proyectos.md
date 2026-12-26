# Proyectos: textos largos por párrafos

**Para qué:** narrar cuentos, guiones o capítulos y, al corregir algo, volver a generar solo ese párrafo.

**Enfoque elegido:** sección propia, «Proyectos», debajo de Texto a voz. Se descartó meterlo en Texto a voz porque complica la pantalla de textos cortos.

**Fuera de esta etapa:** Word y PDF, música de fondo, varias tomas guardadas por párrafo.

## Reglas

- Hasta 200 000 letras y 2 000 párrafos por proyecto. Un párrafo de más de 3 000 letras se parte al crear el proyecto.
- Separar en párrafos: una línea en blanco siempre separa. Un salto simple separa solo si la línea termina en `. ! ? … : » ” " )`; si no, las líneas se unen con un espacio (texto cortado a mano).
- Estados de un párrafo, comparando el audio con lo actual (texto sin espacios sobrantes, voz, velocidad, idioma):
  `falta` (no hay audio), `cambio` (hay audio de otra versión), `listo`. Un párrafo sin texto es `vacio`: no se genera ni impide exportar. Con voz clonada la velocidad no cuenta.
- Regenerar reemplaza el audio anterior solo cuando el nuevo ya está hecho.
- Cancelar o cerrar conserva los párrafos terminados.
- Todo se queda en `<datos>/proyectos/<id>/`: `proyecto.json` y `audio/<parrafo>-<n>.wav`.
- Lo exportado va a `salidas/proyectos/`. Si alguna voz es clonada, el nombre empieza por `voz-clonada-ia_` y la pantalla lo avisa.

## Contrato

```
Proyecto { id, nombre, idioma, pausa, creado, cambiado, parrafos:[Parrafo] }        (pausa en segundos, 0 a 3; por defecto 0.6)
Parrafo  { id, texto, voz, velocidad, audio: Audio|null }                           (velocidad 0.7 a 1.3)
Audio    { ruta, segundos, texto, voz, velocidad, idioma, modelo_id }               (cómo se hizo ese audio)

proyectos() -> [{id, nombre, idioma, cambiado, parrafos, listos, segundos}]          lo último cambiado primero
crear_proyecto({nombre, idioma, voz, velocidad?, texto}) -> Proyecto                 texto vacío = un párrafo vacío
abrir_proyecto(id) -> Proyecto
guardar_proyecto({id, nombre, idioma, pausa, parrafos:[{id, texto, voz, velocidad}]}) -> Proyecto
borrar_proyecto(id)                                                                  falla si se está generando o exportando
leer_texto(ruta) -> {nombre, texto}                                                  solo .txt y .md; nombre sin extensión
generar_proyecto({id, parrafos:[id]|null}) -> trabajo_id                             null = todos los que faltan o cambiaron
exportar_proyecto({id, formato:"wav"|"mp3"}) -> trabajo_id                           falla si falta algún párrafo
```

- El motor es el dueño de `audio`: `guardar_proyecto` ignora lo que mande la pantalla y conserva el que hay por id de párrafo. Así el guardado automático no pisa un audio recién hecho.
- Los ids de párrafos nuevos los pone la pantalla (`crypto.randomUUID()`); se aceptan solo `[a-z0-9-]`, de 1 a 40.
- Los trabajos son de tipo `proyecto`. `trabajo.resultado.datos.proyecto` lleva el id. Mientras se genera, cada párrafo terminado cambia el progreso (`mensaje`: «Párrafo 3 de 12»); la pantalla vuelve a pedir `abrir_proyecto` y copia solo los `audio`.
- Solo un trabajo a la vez por proyecto.
