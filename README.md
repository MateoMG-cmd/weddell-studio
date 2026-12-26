<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="marca/nombre-para-fondo-oscuro.png"><img src="marca/nombre-para-fondo-claro.png" width="560" alt="Weddell Rustudio"></picture></p>

<p align="center"><strong>Voz, imagen y video con IA en tu computadora.</strong><br>
La app mira tu equipo y te dice qué IA le va mejor. Gratis y de código abierto.</p>

**[Descargar para Windows](https://github.com/MateoMG-cmd/weddell-rustudio/releases/latest)** · Windows 10 o más nuevo, de 64 bits

En la página que se abre, descarga el archivo que termina en `_x64-setup.exe` y ábrelo. Desde ahí, la app avisa cuando hay una versión nueva y se actualiza con un clic.

Para Mac y Linux todavía no hay instalador de Weddell Rustudio. La versión anterior, Weddell Studio 1.2.0, sigue disponible en [Releases](https://github.com/MateoMG-cmd/weddell-rustudio/releases/tag/v1.2.0), y su código está en la rama [v1](https://github.com/MateoMG-cmd/weddell-rustudio/tree/v1).

![Pantalla de inicio](docs/v2/inicio.png)

<sub>La app en una laptop con Ryzen 5 y 16 GB de RAM, sin tarjeta dedicada.</sub>

## Qué hace

| Apartado | Para qué sirve |
|---|---|
| **Texto a voz** | Lee un texto en voz alta: 21 voces con nombre en español y otras en 30 idiomas más |
| **Proyectos** | Cuentos y guiones largos, párrafo por párrafo, cada uno con su voz |
| **Voces** | Escucha las voces, guarda tus favoritas y elige |
| **Crear mi voz** (beta) | Habla con tu voz, o con la de alguien que te dio permiso |
| **Transcribir** | Pasa audio o video a texto, con subtítulos `.srt` |
| **Doblar video** | Transcribe, traduce y vuelve a narrar en otro idioma |
| **Crear imagen** | Dibuja lo que describes |
| **Crear video** | Crea un clip a partir de un texto o una imagen |

![Galería de voces](docs/v2/voces.png)

## La IA correcta para tu equipo

En **IA y equipo**, la app revisa tu tarjeta de video, su memoria (VRAM), la RAM, el procesador y el disco. Con eso marca cada IA:

| Estado | Qué significa |
|---|---|
| **Ideal** | Tu equipo la mueve con holgura |
| **Va justo** | Funciona, repartida entre la tarjeta y la RAM |
| **Lento** | Funciona en el procesador; hay que tener paciencia |
| **No alcanza** | Le falta memoria o disco, y te dice cuánto |

La recomendación es un punto de partida. En la **Biblioteca** puedes descargar otra o borrar las que no uses. Los estados se calculan con los requisitos de cada modelo: son una estimación, no una medición de tu equipo.

![Biblioteca](docs/v2/biblioteca.png)

### Añade tus propias IA

En **IA y equipo → Biblioteca → Añadir IA**, pega un enlace de Hugging Face o elige un archivo de tu disco. Tiene que ser de una familia compatible con los motores de la app. Por seguridad no se aceptan archivos `.ckpt`, `.pt` ni `.pth`, porque pueden ejecutar código. Añade solo modelos de fuentes en las que confíes.

## Qué necesitas

- 8 GB de RAM y uno de los sistemas de la tabla de abajo.
- Espacio en disco según las IA que elijas: desde cientos de MB para voz hasta más de 10 GB para video.
- Tarjeta de video opcional: NVIDIA, AMD o Intel. En Mac se usa la gráfica del chip Apple.
- Internet para descargar cada IA. Después, lo que creas en tu equipo funciona sin conexión.

No hace falta instalar Python.

| Sistema | Desde | Para crear imágenes y video en tu equipo |
|---|---|---|
| **Windows** de 64 bits | Windows 10 | Lo mismo |
| **Linux** x86_64 | Ubuntu 22.04 o similar | Ubuntu 24.04, Fedora 39 o más nuevo |
| **Mac** con chip Apple | macOS 13.3 | macOS 26 o más nuevo |

Si tu sistema es anterior, el resto de la app funciona y las imágenes y videos se pueden hacer en la nube. Las Mac con procesador Intel no son compatibles.

Las versiones de Mac y Linux son experimentales: todavía no se han probado en equipos reales y hay que compilarlas desde el código. El instalador de Windows no tiene firma de pago, así que Windows avisa la primera vez: pulsa **Más información → Ejecutar de todas formas**.

## Privacidad

Lo que haces en tu equipo se queda en tu equipo, y la app no envía estadísticas de uso. Al abrirse pregunta a GitHub si hay una versión nueva, sin enviar datos tuyos. Solo la descarga e instala si tú lo aceptas, y puedes apagar el aviso en **Ajustes**. Solo si eliges **En la nube** al crear imágenes o videos, tu descripción y tu imagen se envían a Hugging Face. Tu token, si pones uno, se guarda en tu computadora.

## Uso responsable

- Clona solo tu voz o la de alguien que te dio permiso.
- No uses la app para engañar, suplantar a otras personas ni hacer contenido ilegal.
- Las voces incluidas son de personas reales que las cedieron: no las uses para hacerte pasar por nadie.
- Cada IA tiene su licencia. La biblioteca la muestra y avisa si no permite uso comercial.

## Compilar desde el código

Necesitas [Rust](https://rustup.rs) y, en Windows, las herramientas de compilación de C++ de Visual Studio.

```powershell
git clone https://github.com/MateoMG-cmd/weddell-rustudio.git
cd weddell-rustudio
cargo test --workspace
cargo run -p weddell-rustudio
```

Para crear el instalador: `cargo install tauri-cli --locked` y, dentro de `app/`, `cargo tauri build`.

```
nucleo/     detección del equipo, recomendador, descargas y motores (Rust)
app/        ventana de escritorio (Tauri)
interfaz/   pantallas (HTML, CSS y JavaScript, sin paso de compilación)
marca/      logo
```

El diseño está explicado en [docs/diseno](docs/diseno/2026-12-23-weddell-studio-2.md).

## Con qué está hecha

[stable-diffusion.cpp](https://github.com/leejet/stable-diffusion.cpp), [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [llama.cpp](https://github.com/ggml-org/llama.cpp), [CrispASR](https://github.com/CrispStrobe/CrispASR), [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), [Pocket TTS](https://github.com/kyutai-labs/pocket-tts), [FFmpeg](https://ffmpeg.org) y [Tauri](https://tauri.app). Tipografía [Figtree](https://github.com/erikdkennedy/figtree). Cada proyecto y cada modelo conserva su licencia.

### Créditos de las voces

Las voces en español usan [Pocket TTS](https://github.com/kyutai-labs/pocket-tts), de Kyutai (programa MIT, modelo CC BY 4.0).

| Voces | Origen | Licencia |
|---|---|---|
| Lola, Giovanni | Common Voice | CC0 |
| Estelle | Kyutai | CC0 |
| Alba | Alba MacKenna | CC BY 4.0 |
| Anna, Azelma, Charles, Eponine, Eve, Fantine, George, Jane, Mary, Michael, Paul, Vera | VCTK | CC BY 4.0 |
| Bill, Caro, Peter, Stuart | LibriVox | CC0 |
| Marius | donación a Kyutai | CC0 |

## Ayuda y licencia

¿Algo falla o falta una IA? Abre un [Issue](https://github.com/MateoMG-cmd/weddell-rustudio/issues) e incluye tu tarjeta de video y cuánta RAM tienes.

[MIT](LICENSE) · Hecho por [Weddell Technologies](https://weddell.lat)
