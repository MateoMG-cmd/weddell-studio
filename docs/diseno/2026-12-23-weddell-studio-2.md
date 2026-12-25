# Weddell Rustudio 2: diseño y plan

**Meta:** app de escritorio en Rust para cualquier persona, sin Python, que mira el equipo, recomienda una IA por apartado con su motivo, y deja descargar, cambiar o añadir otras.

**Enfoque elegido:** núcleo en Rust que descarga motores nativos ya compilados y los ejecuta como procesos. Descartados: Rust sobre el Python actual (3 GB de librerías, solo NVIDIA) y compilar los motores dentro de la app (compilaciones enormes por tarjeta; un fallo del motor tumbaría la app).

**Público:** gente sin conocimientos técnicos, con equipos desde 8 GB de RAM sin tarjeta hasta 24 GB de VRAM o más. Windows, macOS (Apple Silicon) y Linux; tarjetas NVIDIA, AMD e Intel, o sin tarjeta.

## Reglas globales

- Todo el texto visible en español claro, de tú. Nada de jerga sin explicar.
- Nunca mostrar como medido lo que es estimado: se dice "estimado".
- La app de Python (v1) no se toca: Mac y Linux la siguen usando.
- Sin telemetría. El token de Hugging Face solo se guarda en `ajustes.json` y solo se envía a `huggingface.co` y `*.hf.space`.
- Descargas solo por HTTPS. Extraer zip sin permitir rutas fuera de la carpeta destino.
- Procesos: argumentos como lista (nunca una línea de shell), sin ventana de consola en Windows (`CREATE_NO_WINDOW`), se matan al cancelar y al cerrar la app.
- Compilar con `CARGO_TARGET_DIR=una carpeta fuera del repositorio` (fuera de OneDrive). No guardar esa ruta en el repo.
- No hacer commit ni push.

## Archivos

```
Cargo.toml            workspace: nucleo, app
nucleo/               crate weddell-nucleo (sin Tauri, con pruebas)
  catalogo.json       motores y modelos (datos, no código)
  src/{equipo,catalogo,recomendador,ajustes,descargas,propias,rutas,motores,trabajos,nube,archivos}.rs
  src/tareas/{voz,transcribir,doblar,imagen,video}.rs
app/                  crate weddell-rustudio (Tauri 2.13): comandos finos sobre el núcleo
interfaz/             HTML, CSS y JS sin paso de compilación
marca/                logo
```

Datos del usuario: `WEDDELL_DATOS` si existe, o `<data_local_dir>/WeddellRustudio`: `motores/<id>/`, `modelos/<carpeta>/<archivo>`, `voces/`, `salidas/{voz,transcripciones,doblajes,imagenes,videos}/`, `ajustes.json`, `propias.json`, `registro.txt`.
Los archivos de modelos se comparten entre modelos (mismo `destino`); al borrar un modelo solo se borran los que ningún otro instalado usa.

## Tipos (JSON en snake_case)

```
Equipo { so:"windows|macos|linux", arquitectura, cpu, nucleos, hilos, ram_gb, ram_libre_gb, disco_libre_gb,
         gpus:[Gpu{nombre, marca:"nvidia|amd|intel|apple|otra", vram_gb, integrada}], gpu_principal: índice|null,
         nivel:"basico|medio|alto|estudio" }
Archivo { url, destino, bytes, sha256? , rol }      rol: difusion|vae|texto|clip_l|t5|lora|modelo|paquete|...
Motor   { id, nombre, version, licencia, variantes:[{so, arquitectura, aceleracion:"cpu|vulkan|cuda|metal", archivos:[Archivo], ejecutable}], integrado: bool }
Modelo  { id, apartado:"voz|clonar|transcribir|traducir|imagen|video", nombre, resumen, motor, archivos:[Archivo],
          licencia, comercial: bool, idiomas:[códigos], calidad:1..5, velocidad:1..5,
          vram_min_gb, vram_ideal_gb, ram_min_gb, cpu:"bien|lento|no", aceleraciones:[...], opciones:{...libre por motor}, propia: bool,
          auxiliares:[ids de motor], oculto: bool, beta: bool }
Motor    { …, integrado: bool, solo_dedicada: bool } · Variante { …, licencia? }
Equipo   { …, sin_vulkan: bool, sin_motor_visual: texto }
Evaluacion { estado:"ideal|justo|lento|no_alcanza", donde:"gpu|mixto|cpu", motivo }
ModeloVista = Modelo + { evaluacion, bytes_total, bytes_descargados, instalado, descargando, recomendado, elegido }
Trabajo { id, tipo:"voz|clonar|transcribir|doblar|imagen|video|descarga", titulo, estado:"en_cola|en_marcha|listo|error|cancelado|pausado",
          progreso: 0..1|null, mensaje, resultado: {archivos:[ruta], texto?, datos?}|null, error: texto|null, modelo_id? }
```

## Recomendador (función pura)

`evaluar(&Modelo, &Equipo) -> Evaluacion`, `recomendar(apartado, &[Modelo], &Equipo) -> Option<id>`

1. GPU utilizable = la principal dedicada (o Apple, contando el 70 % de la RAM como VRAM) si el modelo admite su aceleración: NVIDIA→cuda o vulkan, AMD/Intel→vulkan, Apple→metal.
2. `vram >= vram_ideal` y `ram >= ram_min` → **ideal**, gpu.
3. `vram >= vram_min` y `ram >= ram_min` → **justo**, mixto.
4. Si no, por procesador: con `ram >= ram_min`, cpu "bien" → **ideal**; "lento" → **lento**; "no" → **no_alcanza**. La GPU integrada no cuenta como VRAM.
5. RAM insuficiente o disco libre menor que lo que falta por bajar + 2 GB → **no_alcanza**, diciendo cuánto falta.
6. Tolerancia de 0.9 GB en RAM y VRAM (un equipo de 16 GB informa 15.3).
7. Recomendado: solo `comercial`, no propios. Mejor estado; empate → en ideal/justo mayor calidad, en lento mayor velocidad; luego menor tamaño. Si nada alcanza → null (en imagen y video se ofrece la nube).
8. `motivo`: una frase con números reales, p. ej. «Cabe completo en los 12 GB de tu RTX 3060».

## Comandos de Tauri

```
equipo() · biblioteca() -> [ModeloVista] · descargar(id) -> trabajo_id · pausar_descarga(id) · borrar_modelo(id) · elegir_modelo(apartado, id)
inspeccionar_hf(enlace) -> {repo, licencia, archivos:[{ruta, bytes, compatible, motivo}]}
anadir_modelo(propuesta:{nombre, apartado, familia, archivo_url|ruta_local}) -> id · quitar_propio(id)
hablar({texto, idioma, voz, velocidad, modelo_id?}) · transcribir({archivo, idioma|null, nombres|null, modelo_id?}) · corregir_transcripcion(ruta, segmentos) -> {texto, segmentos}
doblar({video, idioma, voz|null, conservar_fondo, modelo_id?}) · crear_imagen({texto, estilo, ancho, alto, pasos?, semilla?, donde:"pc|nube", modelo_id?})
crear_video({imagen|null, texto, segundos, pasos?, donde, modelo_id?})      todos -> trabajo_id
trabajos() · cancelar(id) · voces() -> [{id, nombre, idioma, origen:"modelo|clonada", modelo_id?, tono?:"femenina|masculina"}] · guardar_voz({nombre, audio, texto_ref, idioma, consentimiento}) · borrar_voz(id)
historial_voz() -> [{ruta, nombre, fecha, bytes, mp3|null, texto, idioma, voz, voz_nombre, velocidad, modelo_id}]   (datos en historial/<wav>.json; null si no hay)
muestra_voz({voz, idioma, modelo_id?}) -> ruta WAV (se guarda en muestras/; la clonada da su referencia)
mp3_disponible() -> {listo, bytes} · descargar_mp3() -> trabajo_id · guardar_mp3(ruta) -> ruta del MP3 (192 kbps, junto al WAV)
archivos() -> [{ruta, nombre, tipo, bytes, fecha}] · abrir_archivo(ruta) · mostrar_en_carpeta(ruta) · borrar_archivo(ruta) · abrir_enlace(url)
ajustes() · guardar_ajustes(ajustes:{donde_visual:"auto|pc|nube", token_hf, tema:"sistema|claro|oscuro", bienvenida_vista, lateral_plegado, sin_avisos_version}) · buscar_version() -> {version, enlace, bytes|null}|null · descargar_actualizacion() -> trabajo_id · instalar_actualizacion() (cierra la app; `bytes` null = se descarga desde la página)
carpeta_datos() -> ruta · abrir_carpeta_datos()
```
Evento `trabajo` con el `Trabajo` completo en cada cambio (máximo 10 por segundo). Los errores son textos listos para mostrar.
Los trabajos de IA van de uno en uno; las descargas van en otra cola, hasta 2 a la vez, reanudables con `Range`, archivo `.part`, y comprobación de tamaño y sha256 (para Hugging Face, el de `x-linked-etag`).
El motor que falte se descarga junto con el modelo, eligiendo la variante según la GPU; si CUDA o Vulkan falla al arrancar, se repite en CPU y se avisa.

## Interfaz

Barra lateral: Inicio · Texto a voz · Clonar voz · Transcribir · Doblar video · Crear imagen · Crear video · Biblioteca de IA · Mis archivos · Ajustes.
Inicio: el equipo en una franja y, por apartado, la IA recomendada con motivo, tamaño y descarga; un botón descarga todas. Cada apartado: formulario a la izquierda, resultado a la derecha, y arriba la IA en uso, que se puede cambiar ahí mismo. Si falta el modelo, el botón principal pasa a «Descargar IA (x GB)».
Biblioteca: filtros por apartado y «Solo las que van bien en mi equipo»; estado con texto además de color. Añadir IA: enlace de Hugging Face o archivo local, familia detectada o elegida.
Tema claro y oscuro. Verde #5ee08a para acción y progreso, #101014 y #ece8e1 de base. Teclado, foco visible y `prefers-reduced-motion`.

## Tareas

1. Núcleo A: rutas, equipo, catálogo, recomendador, ajustes, descargas, propias, archivos. Pruebas del recomendador con equipos de 8 GB sin GPU, 16 GB AMD integrada, GTX 1650 4 GB, RTX 3060 12 GB, RTX 4090 24 GB, Mac M2 16 GB y disco lleno.
2. Interfaz con datos simulados cuando no hay Tauri.
3. Núcleo B: motores y tareas (voz, transcribir, doblar, imagen, video, nube).
4. App Tauri: comandos, eventos, cierre limpio.
5. Prueba real con modelos, instalador NSIS, README, flujo de GitHub Actions.

## Casos que más pueden fallar

- Ruta de usuario con espacios y acentos, en datos y en archivos de entrada.
- Internet se corta a mitad de una descarga de 5 GB: reanuda, no empieza de cero.
- Texto vacío, de 20 000 caracteres, o con comillas y saltos de línea.
- Cerrar la app durante un trabajo: no quedan procesos vivos.
- Controlador de video viejo: se pasa a CPU con aviso, sin error críptico.

## Decisiones tomadas al construir

- Clonar voz (Qwen3 TTS 1.7B en CrispASR) sale como **beta**: etiqueta de texto "Beta", no entra en «Descargar las recomendadas», exige la casilla de permiso (se guarda con la voz), deja la marca de agua siempre activa y nombra cada resultado `voz-clonada-ia_…` con el aviso visible "Voz clonada con IA". El 0.6B sigue oculto.
- A la nube solo se va si la persona elige «En la nube» en esa pantalla.
- La voz corre en un proceso hijo (`--motor-voz`) que se cierra tras 2 minutos sin uso.
- En Windows la app se compila con el CRT estático (`.cargo/config.toml`).
- El logo: barras verdes y barra central naranja `#f27a3f` en ambos temas. El naranja es solo del logo.

## AMD, macOS y Linux

- **Integrada o dedicada**: Windows, `UMA` de Direct3D 12; Linux, para AMD el sensor `vddnb` o el puente `00:08.1`, y para Intel el id y la posición PCI. El tamaño de la VRAM solo decide si no hay otra señal.
- **Motores**: AMD e Intel usan Vulkan (sin ROCm). Transcribir usa whisper.cpp en CPU y en CUDA de Windows, y CrispASR (modo Whisper) en AMD/Intel dedicadas, Linux CUDA y Mac.
- **macOS**: solo chip de Apple; la app pide macOS 13.3. Imagen y video en el equipo piden macOS 26 (lo exige el programa de stable-diffusion.cpp).
- **Linux**: paquetes compilados en Ubuntu 22.04. Imagen y video en el equipo piden glibc 2.38 (Ubuntu 24.04, Fedora 39); la CUDA de llama.cpp también, y sin ella usa el procesador.
- **Paquetes**: NSIS (Windows), deb y AppImage (Linux), app y dmg (macOS, firma local sin notarizar: la primera vez hay que abrirla con clic derecho → Abrir, o permitirla en Privacidad y seguridad).
