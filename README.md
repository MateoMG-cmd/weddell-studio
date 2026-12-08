# Weddell Studio

**Voz, imagen y video con inteligencia artificial, en tu computadora. Gratis y de código abierto.**

Weddell Studio es una app de escritorio para Windows que junta en un solo lugar:

- **Texto a voz** con voz natural en 15 idiomas.
- **Clonar voz** con 10 a 20 segundos de audio.
- **Transcribir** audio o video a texto, con subtítulos `.srt`.
- **Doblar video**: transcribe, traduce y vuelve a narrar en otro idioma, con la voz original o una clonada.
- **Crear imagen** con FLUX.1 schnell.
- **Crear video** a partir de una imagen con Wan 2.2.

La voz y la transcripción corren siempre en tu computadora. Las imágenes y los videos se hacen en tu tarjeta de video si le alcanza la memoria, o en la GPU gratis de Hugging Face si no.

![Texto a voz](docs/texto-a-voz.jpg)

▶ [Ver el video de anuncio](docs/anuncio.mp4) (35 s; la narración la hizo Weddell Studio).

## Descarga e instalación

### Con el instalador (recomendado)

1. Descarga `WeddellStudio-Setup-1.0.0.exe` desde [Releases](../../releases/latest).
2. Ábrelo. Windows puede mostrar «Windows protegió tu PC» porque el instalador no tiene firma digital: da clic en **Más información** y luego en **Ejecutar de todas formas**.
3. Sigue los pasos. Al final se abre una ventana negra que instala Python y las librerías; descarga unos 3 GB y tarda varios minutos. Si tienes tarjeta NVIDIA, también instala el motor local de imágenes y video.
4. Abre **Weddell Studio** desde el icono del escritorio o del menú Inicio.

No necesitas permisos de administrador: se instala en `%LOCALAPPDATA%\Programs\WeddellStudio`.

### Desde el código

```bat
git clone https://github.com/MateoMG-cmd/weddell-studio.git
cd weddell-studio
instalar.bat
```

`instalar.bat` instala [uv](https://github.com/astral-sh/uv) si no lo tienes, crea un entorno con Python 3.11, instala las librerías y crea los accesos directos. Después abre la app con el icono o con `iniciar.bat`. Para actualizar, abre `actualizar.bat`.

## Requisitos

| | Mínimo | Recomendado |
|---|---|---|
| Sistema | Windows 10 u 11 de 64 bits | Windows 11 |
| Memoria | 8 GB | 16 GB o más |
| Disco | 10 GB libres | 60 GB si vas a generar imágenes y videos en tu tarjeta |
| Tarjeta de video | No hace falta | NVIDIA con 12 GB o más |
| Internet | Para instalar y la primera vez que usas cada función | |

Sin tarjeta NVIDIA todo funciona, pero en el procesador: 10 segundos de voz tardan de 2 a 3 minutos. Con tarjeta tardan segundos.

## Qué se hace en tu computadora y qué en la nube

La app revisa tu tarjeta al abrir y lo muestra abajo del menú.

| Memoria de video | Voz y transcripción | Imágenes (FLUX) | Videos (Wan 2.2) |
|---|---|---|---|
| Sin NVIDIA | Procesador | Nube | Nube |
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
- **Algo falla**: el detalle queda en `salidas\errores.txt`, `salidas\registro.txt` y, para el motor local, `salidas\motor.log`. Adjúntalos al abrir un [Issue](../../issues).

## Estructura

```
app.py                 interfaz y funciones (Gradio)
WeddellStudio.pyw      ventana de escritorio (pywebview)
motor_visual.py        motor local de imágenes y video (entorno aparte)
instalar.bat           instalación completa
instalar_gpu.bat       PyTorch para la tarjeta y motor local (solo con NVIDIA)
actualizar.bat         actualiza librerías y accesos directos
instalador/            script de NSIS para el .exe
fuentes/               October Crow
docs/                  capturas
```

Para compilar el instalador: `makensis instalador/weddell-studio.nsi`. El archivo queda en `dist/`.

## Licencia

[MIT](LICENSE) · Hecho por [Weddell Technologies](https://weddell.lat).
