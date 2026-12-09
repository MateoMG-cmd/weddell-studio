# Weddell Studio

**Voz, imagen y video con inteligencia artificial, en tu computadora. Gratis y de código abierto.**

Weddell Studio es una app de escritorio para **Windows, macOS y Linux** que junta en un solo lugar:

- **Texto a voz** con voz natural en 15 idiomas y 13 voces de muestra de hombre y de mujer.
- **Clonar voz** con 10 a 20 segundos de audio.
- **Transcribir** audio o video a texto, con subtítulos `.srt`.
- **Doblar video**: transcribe, traduce y vuelve a narrar en otro idioma, con la voz original o una clonada.
- **Crear imagen** con FLUX.1 schnell.
- **Crear video** a partir de una imagen con Wan 2.2.

La voz y la transcripción corren siempre en tu computadora. Las imágenes y los videos se hacen en tu tarjeta de video si le alcanza la memoria, o en la GPU gratis de Hugging Face si no.

![Texto a voz](docs/texto-a-voz.jpg)

▶ [Ver el video de anuncio](docs/anuncio.mp4) (35 s; la narración la hizo Weddell Studio).

## Descarga e instalación

Descarga el instalador de tu sistema desde [Releases](../../releases/latest):

| Sistema | Archivo |
|---|---|
| Windows 10 u 11 | `WeddellStudio-Setup-1.2.0.exe` |
| Mac con chip Apple (M1 o más nuevo) | `WeddellStudio-1.2.0-Mac.zip` |
| Ubuntu, Debian, Linux Mint, Pop!_OS y derivadas | `weddell-studio_1.2.0_amd64.deb` |
| Cualquier otro Linux de 64 bits | `WeddellStudio-1.2.0-Linux.sh` |

Todos instalan lo mismo: Python 3.11, las librerías (unos 3 GB) y, si tienes tarjeta NVIDIA, el motor local de imágenes y video. Ninguno pide contraseña de administrador, salvo el `.deb`, que instala el acceso para todo el equipo.

### Windows

1. Abre `WeddellStudio-Setup-1.2.0.exe`. Windows puede mostrar «Windows protegió tu PC» porque el instalador no tiene firma digital: da clic en **Más información** y luego en **Ejecutar de todas formas**.
2. Sigue los pasos. Al final se abre una ventana negra que instala Python y las librerías; tarda varios minutos.
3. Abre **Weddell Studio** desde el icono del escritorio o del menú Inicio.

Se instala en `%LOCALAPPDATA%\Programs\WeddellStudio`.

### Mac

1. Abre `WeddellStudio-1.2.0-Mac.zip`; aparece **Weddell Studio**. Arrástrala a **Aplicaciones**.
2. Ábrela. Como la app no tiene firma de Apple, la primera vez macOS la bloquea: ve a **Ajustes del Sistema → Privacidad y seguridad**, baja hasta el aviso de Weddell Studio y da clic en **Abrir de todos modos**. En macOS 14 o anterior basta con clic derecho en la app → **Abrir**.
3. La primera vez se abre la Terminal e instala todo. Al terminar, la app se abre sola. Las siguientes veces abre directo.

Se instala en `~/Library/Application Support/WeddellStudio`. Las Mac con procesador Intel no son compatibles, porque PyTorch ya no publica versiones para ellas.

### Linux

**Ubuntu, Debian y derivadas:** abre `weddell-studio_1.2.0_amd64.deb` con doble clic (se abre el Centro de software) o instálalo con:

```bash
sudo apt install ./weddell-studio_1.2.0_amd64.deb
```

Después abre **Weddell Studio** desde el menú de aplicaciones. La primera vez se abre una terminal que instala todo en tu usuario; al terminar, la app se abre sola.

**Otras distribuciones:** en la carpeta donde lo descargaste corre:

```bash
bash WeddellStudio-1.2.0-Linux.sh
```

O sin descargar nada antes:

```bash
curl -fsSL https://raw.githubusercontent.com/MateoMG-cmd/weddell-studio/main/instalar.sh | bash
```

Queda **Weddell Studio** en el menú de aplicaciones y en el escritorio. Se instala en `~/.local/share/weddell-studio`.

### Actualizar y desinstalar en Mac y Linux

En la carpeta de instalación, `bash actualizar.sh` baja el código nuevo y actualiza las librerías, y `bash desinstalar.sh` quita la app (antes te ofrece respaldar tus voces y archivos). Si instalaste el `.deb`, quita también el acceso con `sudo apt remove weddell-studio`.

### Desde el código en Windows

```bat
git clone https://github.com/MateoMG-cmd/weddell-studio.git
cd weddell-studio
instalar.bat
```

`instalar.bat` instala [uv](https://github.com/astral-sh/uv) si no lo tienes, crea un entorno con Python 3.11, instala las librerías y crea los accesos directos. Después abre la app con el icono o con `iniciar.bat`. Para actualizar, abre `actualizar.bat`.

## Requisitos

| | Mínimo | Recomendado |
|---|---|---|
| Sistema | Windows 10 u 11 de 64 bits · macOS 12 o más nuevo con chip Apple (M1 o más) · Linux de 64 bits (x86_64) con escritorio | Windows 11, una Mac con M2 o más, o Linux con NVIDIA |
| Memoria | 8 GB | 16 GB o más |
| Disco | 10 GB libres | 60 GB si vas a generar imágenes y videos en tu tarjeta |
| Tarjeta de video | No hace falta | NVIDIA con 12 GB o más |
| Internet | Para instalar y la primera vez que usas cada función | |

Sin tarjeta NVIDIA todo funciona, pero en el procesador: 10 segundos de voz tardan de 2 a 3 minutos. Con tarjeta tardan segundos.

En Mac, la voz usa la GPU del chip Apple y la transcripción va en el procesador. Las Mac con procesador Intel no son compatibles, porque PyTorch ya no publica versiones para ellas.

## Motor de voz Qwen3 (opcional)

Además de Chatterbox, la voz puede salir de [Qwen3-TTS 0.6B](https://github.com/QwenLM/Qwen3-TTS), que entona mejor y suena más natural, sobre todo en español. Habla 10 idiomas: español, inglés, portugués, francés, alemán, italiano, japonés, coreano, chino y ruso.

- **Instalar:** en **Ajustes** da clic en **Instalar Qwen3**, o abre `instalar_qwen.bat` (Windows) o `./instalar_qwen.sh` (Mac y Linux). Va en un entorno aparte (`.venv-qwen`) y descarga unos 3 GB la primera vez.
- **Usar:** en **Texto a voz**, elige **Qwen3 · más natural** en *Motor de voz* y una voz clonada o de muestra.
- **Cómo copia la voz:** la primera vez que usas una voz, la app transcribe su audio de referencia y guarda el texto junto a ella (`voces/<nombre>.txt`). Con el audio y su texto, Qwen3 imita mejor el timbre y la forma de hablar.
- **Velocidad:** en el procesador, 10 segundos de voz tardan cerca de 1 minuto y medio, más rápido que Chatterbox.
- El doblaje de video sigue usando Chatterbox.

## Qué se hace en tu computadora y qué en la nube

La app revisa tu tarjeta al abrir y lo muestra abajo del menú.

| Memoria de video | Voz y transcripción | Imágenes (FLUX) | Videos (Wan 2.2) |
|---|---|---|---|
| Sin NVIDIA | Procesador | Nube | Nube |
| Mac con chip Apple | Chip Apple (voz) y procesador (transcripción) | Nube | Nube |
| Menos de 12 GB | Tarjeta | Nube | Nube |
| 12 a 15 GB | Tarjeta | Tarjeta, FLUX comprimido Q5 | Nube |
| 16 a 23 GB | Tarjeta | Tarjeta, FLUX comprimido Q8 | Nube |
| 24 a 30 GB | Tarjeta | Tarjeta, FLUX comprimido Q8 | Tarjeta, Wan 2.2 TI2V 5B |
| 31 GB o más | Tarjeta | Tarjeta, FLUX completo | Tarjeta, Wan 2.2 TI2V 5B |

En **Ajustes → Dónde crear imágenes y videos** eliges:

- **En la nube** (de fábrica): usa los espacios gratis de Hugging Face. No descarga modelos grandes.
- **En esta PC**: usa tu tarjeta; si no le alcanza, te dice por qué.
- **Automático**: usa tu tarjeta si puede y, si falla o se queda sin memoria, pasa a la nube y te avisa.

La primera vez que generas en tu tarjeta se descargan unos 20 GB para imágenes y 34 GB para videos.

> **Beta:** la generación local de imágenes y videos está programada y probada con un motor de prueba, pero todavía no en una tarjeta real. Si la usas, cuéntanos cómo te fue en [Issues](../../issues).

### Cuota gratis de Hugging Face

Sin cuenta, la GPU gratis se acaba rápido. Crea un token gratis en [huggingface.co/settings/tokens](https://huggingface.co/settings/tokens) y pégalo en **Ajustes**. Se guarda solo en tu computadora, en `config.json`.

## Capturas

| | |
|---|---|
| ![Clonar voz](docs/clonar-voz.jpg) | ![Transcribir](docs/transcribir.jpg) |
| ![Doblar video](docs/doblar-video.jpg) | ![Crear imagen](docs/crear-imagen.jpg) |
| ![Crear video](docs/crear-video.jpg) | ![Mis archivos](docs/mis-archivos.jpg) |

## Uso responsable

- Clona solo tu voz o la de alguien que te dio permiso.
- La librería de voz agrega una marca de agua inaudible (Perth, de Resemble AI) a todo lo que genera, para que se pueda identificar como audio hecho con IA. No la quites.
- No uses la app para engañar, suplantar a otras personas ni hacer contenido ilegal.

## Modelos y licencias

| Función | Modelo | Licencia |
|---|---|---|
| Voz y clonación | [Chatterbox Multilingual](https://github.com/resemble-ai/chatterbox) | MIT |
| Voz más natural (opcional) | [Qwen3-TTS 0.6B](https://github.com/QwenLM/Qwen3-TTS) | Apache 2.0 |
| Transcripción | [faster-whisper](https://github.com/SYSTRAN/faster-whisper) | MIT |
| Traducción | [Argos Translate](https://github.com/argosopentech/argos-translate) | MIT |
| Imagen | [FLUX.1 schnell](https://huggingface.co/black-forest-labs/FLUX.1-schnell) y [versiones GGUF](https://huggingface.co/city96/FLUX.1-schnell-gguf) | Apache 2.0 |
| Video | [Wan 2.2](https://github.com/Wan-Video/Wan2.2) | Apache 2.0 |
| Interfaz | [Gradio](https://github.com/gradio-app/gradio) y [pywebview](https://github.com/r0x0r/pywebview) | Apache 2.0 y BSD |
| Fuente | October Crow, de Chad Savage ([Sinister Fonts](http://www.sinisterfonts.com)) | Gratis para cualquier uso |

Los modelos se descargan desde Hugging Face la primera vez que los usas y conservan sus propias licencias.

## Problemas comunes

- **«Windows protegió tu PC»**: es por la falta de firma digital. Da clic en *Más información* → *Ejecutar de todas formas*.
- **La voz tarda mucho**: sin tarjeta NVIDIA todo corre en el procesador. Es normal que 10 segundos de voz tarden 2 a 3 minutos.
- **«Se acabó la GPU gratis de Hugging Face»**: pon tu token en Ajustes o intenta más tarde.
- **Mac: «no se puede abrir porque Apple no puede comprobar…»**: es por la falta de firma de Apple. Ve a *Ajustes del Sistema → Privacidad y seguridad* → *Abrir de todos modos*.
- **Linux: la ventana no abre**: la app usa Qt. En distribuciones mínimas instala las librerías de escritorio de tu sistema (por ejemplo `libxkbcommon-x11-0` y `libnss3` en Ubuntu) y vuelve a abrirla.
- **Qwen3 no aparece o falla**: revisa que exista la carpeta `.venv-qwen` (si no, instálalo desde Ajustes). El detalle de sus errores queda en `salidas/qwen_errores.txt`.
- **Una voz que copiaste a la carpeta `voces` no sale en el menú**: entra a otra sección y regresa; la lista se actualiza sola.
- **Algo falla**: el detalle queda en `salidas/errores.txt`, `salidas/registro.txt` y, para el motor local, `salidas/motor.log`. Adjúntalos al abrir un [Issue](../../issues).

## Estructura

```
app.py                 interfaz y funciones (Gradio)
WeddellStudio.pyw      ventana de escritorio (pywebview)
motor_visual.py        motor local de imágenes y video (entorno aparte)
motor_qwen.py          motor de voz Qwen3 (entorno aparte, .venv-qwen)
instalar_qwen.bat/.sh  instala el motor Qwen3
tests/                 pruebas (pytest)
instalar.bat           instalación completa en Windows
instalar_gpu.bat       PyTorch para la tarjeta y motor local (Windows, solo con NVIDIA)
actualizar.bat         actualiza librerías y accesos directos (Windows)
instalar.sh            instalación en Mac y Linux (también funciona con curl | bash)
instalar_gpu.sh        PyTorch para la tarjeta y motor local (Linux, solo con NVIDIA)
crear_acceso.sh        app en ~/Applications (Mac) o entrada en el menú (Linux)
iniciar.sh             abre la app desde la terminal
actualizar.sh          baja el código nuevo y actualiza
desinstalar.sh         quita la app, con respaldo opcional de tus archivos
instalador/            script de NSIS para el .exe
empaquetar/            app de Mac, paquete .deb y script que arma todos los instaladores
fuentes/               October Crow
docs/                  capturas
```

Para armar los cuatro instaladores: `bash empaquetar/construir.sh` (en Linux, con `makensis`, `dpkg-deb` y `zip`). Quedan en `dist/`.

## Licencia

[MIT](LICENSE) · Hecho por [Weddell Technologies](https://weddell.lat).
