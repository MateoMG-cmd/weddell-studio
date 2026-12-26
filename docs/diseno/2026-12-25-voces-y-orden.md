# Galería de voces y nuevo orden de la app

**Para qué:** que la persona elija voces, no IA, y que la app empiece por lo que se puede crear.

**Aprobado por el usuario** con los dibujos de Inicio y Voces del 25 de diciembre de 2026.

## Enfoque

- **Elegido:** Pocket TTS con el programa oficial de Kyutai (Rust, MIT, `pocket-tts` v4.0.1), un proceso aparte como los demás motores. Modelo de español de octubre de 2026. En una laptop sin tarjeta gráfica habla unas 4 veces más rápido que lo que dura el audio con `--quantize`.
- **Supertonic 3** se queda solo para los idiomas que Pocket no tenga en el catálogo, y para proyectos e historial viejos.
- **Descartado, CrispASR y ONNX:** usan conversiones viejas del modelo; con siete frases variadas fallaban 19 de 20 voces. Con el programa oficial pasan 21 de 22.

## Voces

Un modelo del catálogo por idioma (`pocket-es`, más adelante `pocket-en`…), con el modelo, el tokenizador y sus 21 voces: unos 350 MB en una sola descarga. Un idioma entra en el catálogo solo después de examinar sus voces (siete frases variadas, dos semillas, sin silencios de más de un segundo).

| Voces | Origen | Licencia |
|---|---|---|
| Lola, Giovanni | Common Voice | CC0 |
| Estelle | grabación de Kyutai | CC0 |
| Alba | Alba MacKenna | CC BY 4.0 |
| Anna, Azelma, Charles, Eponine, Eve, Fantine, George, Jane, Mary, Michael, Paul, Vera | VCTK | CC BY 4.0 |
| Bill, Caro, Peter, Stuart | LibriVox (Voice-Zero) | CC0 |
| Marius | donación a Kyutai | CC0 |

**Fuera:** Cosette y Jean (no comercial); Rafael, Juergen y Daan (sin licencia clara); Javert (no pasó el examen). El modelo es CC BY 4.0.

Mujer: Lola, Estelle, Anna, Azelma, Eponine, Eve, Fantine, Jane, Mary, Vera, Caro. Hombre: Giovanni, Charles, George, Michael, Paul, Bill, Peter, Stuart. Alba y Marius salen sin etiqueta.

## Contrato entre motor y pantalla

- Id: `pocket-<voz>` (`pocket-lola`, `pocket-bill_boerst`). Las viejas siguen siendo `sid-0..9`. Todo lo demás es clonada: `origen` manda, no la forma del id.
- `voces` devuelve `{ id, nombre, idioma, origen: "modelo"|"clonada", tono?, modelo_id?, modelos }`. `modelos` es un mapa idioma -> id del modelo que la hace hablar: `{"es":"pocket-es"}`. Las de Supertonic llevan ahí todos sus idiomas menos los que tenga Pocket en el catálogo; `modelo_id` sigue siendo `supertonic-3`, para lo viejo. En las clonadas, `modelos` va vacío.
- Orden: Lola primero, luego las demás de Pocket, luego Supertonic, luego clonadas.
- `hablar`, `muestra_voz`, proyectos y doblar eligen solos el modelo a partir de voz e idioma; `modelo_id` se ignora en las voces `pocket-*`. Si falta, el error dice «Falta descargar las voces en español.».
- Voz vacía: Lola si el idioma tiene Pocket; si no, `sid-0`.
- Ajustes: `voces_favoritas: [id]`.
- Muestras incluidas: `interfaz/muestras/<idioma>/<voz>.mp3`, con `<voz>` sin el prefijo.

## Comportamiento

- Al elegir idioma, la galería muestra solo las voces con ese idioma en `modelos`, más las clonadas. En español salen las 21 de Pocket y ninguna de Supertonic.
- Escuchar: suena una muestra corta que viene dentro de la app, sin descargar nada. Si no hay muestra incluida, se genera cuando la voz ya está instalada.
- Si falta el modelo del idioma, el botón principal dice qué se baja y cuánto pesa («Descargar las voces en español (358 MB)»). Una descarga trae las 21. Nada se descarga sin ese clic.
- La persona elige voz e idioma, nunca la IA: Texto a voz y Proyectos ya no muestran «IA en uso» para las voces incluidas.
- Favoritas: se guardan en los ajustes. Las que ya no existan se ignoran.
- «Mis voces» son las clonadas; siguen solo en el equipo. «Crear mi voz» abre la pantalla de Clonar voz.
- Funciona igual en Texto a voz, Proyectos y Doblar: el mismo selector.
- Pocket arranca un proceso por trozo de texto; no queda nada abierto. No tiene velocidad propia: se cambia el audio después, sin cambiar el tono.
- Las voces clonadas siguen usando Qwen3-TTS. El modelo de Pocket no se ofrece para clonar en esta etapa.

## Orden de la app

- **Menú:** Inicio · *Voz:* Texto a voz, Proyectos, Voces · *Audio y video:* Transcribir, Doblar video · *Crear:* Crear imagen, Crear video · abajo: Mis archivos, IA y equipo, Ajustes. Se conservan los iconos y la barra plegable; plegada, los títulos de grupo se vuelven una línea.
- **Inicio:** «¿Qué quieres crear?», caja de texto con voz e idioma y botón Escuchar; seis herramientas con una frase; lo último que se hizo (hasta 5, de historial y proyectos). Sin nada hecho, esa parte no sale.
- La caja usa la misma generación e historial que Texto a voz; el texto pasa a esa pantalla al pulsar «Más opciones».
- **IA y equipo:** dos pestañas. «Tu equipo» lleva las columnas y las IA recomendadas que hoy están en Inicio; «Biblioteca» es la actual.
- Direcciones viejas: `#biblioteca` abre la pestaña Biblioteca; `#clonar` sigue funcionando y marca «Voces» en el menú.
- La primera vez, Inicio muestra una línea de bienvenida y el botón para bajar la voz recomendada, con su tamaño.

## Terminado cuando

- Las pruebas pasan y hay pruebas nuevas de: ids viejos, voz no instalada, idioma no cubierto, favoritas perdidas y archivo de voz dañado.
- En la app real: elegir una voz nueva, escuchar, generar, usarla en un proyecto junto a una de Supertonic y cambiar de idioma.
- Revisado a 1200 y 800 px de ancho, con la barra plegada y solo con teclado.
