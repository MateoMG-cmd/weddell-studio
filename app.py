"""Weddell Studio: texto a voz, clonación de voz, transcripción y doblaje de video.
Todo corre en esta computadora con modelos de código abierto:
  - Chatterbox Multilingual (Resemble AI, MIT): voz y clonación
  - Qwen3-TTS 0.6B (Alibaba, Apache-2.0): voz más natural, opcional (motor_qwen.py)
  - faster-whisper (MIT): transcripción
  - Argos Translate (MIT): traducción para el doblaje
"""
import functools
import json
import os
import re
import shutil
import traceback
import subprocess
import tempfile
import threading
import time
from pathlib import Path

BASE = Path(__file__).resolve().parent
os.environ.setdefault("GRADIO_ANALYTICS_ENABLED", "False")
os.environ.setdefault("HF_HOME", str(BASE / "modelos"))
os.environ.setdefault("ARGOS_PACKAGES_DIR", str(BASE / "modelos" / "argos"))
# en Mac con chip Apple, lo que la GPU no sepa hacer pasa solo al procesador
os.environ.setdefault("PYTORCH_ENABLE_MPS_FALLBACK", "1")

import gradio as gr
import imageio_ffmpeg
import librosa
import numpy as np
import soundfile as sf
import torch

if torch.cuda.is_available():
    DEV = "cuda"
elif getattr(torch.backends, "mps", None) and torch.backends.mps.is_available():
    DEV = "mps"  # Mac con chip Apple (M1 o más nuevo)
else:
    DEV = "cpu"
GPU = torch.cuda.get_device_name(0) if DEV == "cuda" else None
VOCES = BASE / "voces"
SALIDAS = BASE / "salidas"
VOCES.mkdir(exist_ok=True)
SALIDAS.mkdir(exist_ok=True)
FFMPEG = imageio_ffmpeg.get_ffmpeg_exe()

IDIOMAS = {"Español": "es", "Inglés": "en", "Portugués": "pt", "Francés": "fr", "Alemán": "de",
           "Italiano": "it", "Japonés": "ja", "Coreano": "ko", "Chino": "zh", "Ruso": "ru",
           "Árabe": "ar", "Hindi": "hi", "Turco": "tr", "Neerlandés": "nl", "Polaco": "pl"}
DEFAULT_VOZ = "Voz por defecto"
VOZ_ORIGINAL = "La voz original del video"
ASR_MODELOS = {"Rápido (small)": "small", "Preciso (medium)": "medium", "Máximo (large-v3-turbo)": "turbo"}

_lock = threading.Lock()
_tts = None
_tts_default = None
_asr = {}


# ---------- modelos ----------
def tts_model():
    global _tts, _tts_default
    if _tts is None:
        import perth
        if perth.PerthImplicitWatermarker is None:
            # sin pkg_resources la marca de agua no carga; se sigue sin ella
            perth.PerthImplicitWatermarker = perth.DummyWatermarker
        from chatterbox.mtl_tts import ChatterboxMultilingualTTS
        try:
            _tts = ChatterboxMultilingualTTS.from_pretrained(device=DEV)
        except Exception:
            if DEV != "mps":
                raise
            traceback.print_exc()  # si la GPU de la Mac falla, la voz sigue en el procesador
            _tts = ChatterboxMultilingualTTS.from_pretrained(device="cpu")
        _tts_default = _tts.conds
    return _tts


def asr_model(size, device=None):
    # faster-whisper solo usa tarjetas NVIDIA; en Mac y sin tarjeta va en el procesador
    device = device or ("cuda" if DEV == "cuda" else "cpu")
    key = (size, device)
    if key not in _asr:
        from faster_whisper import WhisperModel
        try:
            _asr[key] = WhisperModel(size, device=device, compute_type="float16" if device == "cuda" else "int8")
        except Exception:
            if device == "cpu":
                raise
            return asr_model(size, "cpu")
    return _asr[key]


def transcribir_segs(path, lang, size):
    try:
        segs, info = asr_model(size).transcribe(str(path), language=lang, vad_filter=True)
        segs = list(segs)
    except Exception:
        if DEV != "cuda":
            raise
        # sin librerías CUDA para whisper: se repite en el procesador
        segs, info = asr_model(size, "cpu").transcribe(str(path), language=lang, vad_filter=True)
        segs = list(segs)
    return segs, info.language


# ---------- utilidades ----------
def lista_voces():
    return sorted(p.stem for p in VOCES.glob("*.wav"))


def trozos(texto, n=260):
    """Parte el texto en frases de hasta n caracteres para que la voz no se trabe."""
    texto = re.sub(r"\s+", " ", texto).strip()
    salida, actual = [], ""
    for frase in re.split(r"(?<=[.!?…;])\s+", texto):
        while len(frase) > n:
            corte = frase.rfind(",", 0, n)
            if corte < n // 3:
                corte = frase.rfind(" ", 0, n)
            if corte <= 0:
                corte = n
            if actual:
                salida.append(actual)
                actual = ""
            salida.append(frase[:corte + 1].strip())
            frase = frase[corte + 1:].strip()
        if not frase:
            continue
        if len(actual) + len(frase) + 1 <= n:
            actual = (actual + " " + frase).strip()
        else:
            if actual:
                salida.append(actual)
            actual = frase
    if actual:
        salida.append(actual)
    return salida


# Voces de muestra de Resemble AI (las mismas de su demo de Chatterbox). No vienen en el
# proyecto: se bajan la primera vez que eliges cada una y quedan en modelos/voces-muestra.
_MUESTRAS_URL = "https://storage.googleapis.com/chatterbox-demo-samples/mtl_prompts/"
VOCES_MUESTRA = {
    "Valeria · mujer, español": "es_f1.flac",
    "Emma · mujer, inglés": "en_f1.flac",
    "Chloé · mujer, francés": "fr_f1.flac",
    "Lena · mujer, alemán": "de_f1.flac",
    "Ananya · mujer, hindi": "hi_f1.flac",
    "Ji-woo · mujer, coreano": "ko_f.flac",
    "Mei · mujer, chino": "zh_f2.flac",
    "Tiago · hombre, portugués": "pt_m1.flac",
    "Luca · hombre, italiano": "it_m1.flac",
    "Dmitri · hombre, ruso": "ru_m.flac",
    "Emre · hombre, turco": "tr_m.flac",
    "Piotr · hombre, polaco": "pl_m.flac",
    "Daan · hombre, neerlandés": "nl_m.flac",
}
MUESTRAS = BASE / "modelos" / "voces-muestra"


def opciones_voz(primera):
    """Lista para los menús de voz: la opción base, las voces clonadas y las de muestra."""
    return [primera] + lista_voces() + list(VOCES_MUESTRA)


def bajar_muestra(voz):
    import urllib.request
    MUESTRAS.mkdir(parents=True, exist_ok=True)
    destino = MUESTRAS / VOCES_MUESTRA[voz]
    if not destino.exists():
        tmp = destino.with_suffix(".part")
        try:
            with urllib.request.urlopen(_MUESTRAS_URL + VOCES_MUESTRA[voz], timeout=60) as r:
                tmp.write_bytes(r.read())
            tmp.replace(destino)
        except Exception as e:
            tmp.unlink(missing_ok=True)
            raise gr.Error(f"No se pudo descargar la voz «{voz}». Revisa tu conexión a internet "
                           f"e inténtalo otra vez.") from e
    return destino


def ruta_voz(voz):
    if voz in VOCES_MUESTRA:
        return bajar_muestra(voz)
    p = VOCES / f"{voz}.wav"
    return p if p.exists() else None


def poner_voz(model, voz, emocion):
    ref = ruta_voz(voz) if voz and voz != DEFAULT_VOZ else None
    if ref:
        model.prepare_conditionals(str(ref), exaggeration=emocion)
    else:
        model.conds = _tts_default


def sintetizar(model, texto, lang, emocion, ritmo):
    # Tope de duración según el largo del texto: evita que el modelo siga
    # "hablando" de más (25 tokens = 1 s; se deja holgura de sobra).
    tope = int(min(1000, 60 + 2.2 * len(texto)))
    original = model.t3.inference

    def con_tope(*a, **k):
        k["max_new_tokens"] = min(k.get("max_new_tokens") or 1000, tope)
        return original(*a, **k)

    model.t3.inference = con_tope
    try:
        w = model.generate(texto, language_id=lang, exaggeration=emocion, cfg_weight=ritmo)
    finally:
        del model.t3.inference
    return w.squeeze(0).detach().cpu().numpy().astype(np.float32)


# ---------- motor Qwen3-TTS ----------
# Vive en su propio entorno (.venv-qwen) porque usa otras versiones de librerías que Chatterbox.
# Se arranca una vez como proceso aparte y se le piden frases por líneas JSON (motor_qwen.py).
CHATTERBOX = "Chatterbox"
QWEN = "Qwen3 · más natural"
MOTORES = [CHATTERBOX, QWEN]
PY_QWEN = BASE / ".venv-qwen" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
QWEN_IDIOMAS = {"es": "Spanish", "en": "English", "pt": "Portuguese", "fr": "French", "de": "German",
                "it": "Italian", "ja": "Japanese", "ko": "Korean", "zh": "Chinese", "ru": "Russian"}
_qwen = None


def qwen_instalado():
    return PY_QWEN.exists()


class ProcesoQwen:
    def __init__(self):
        self.err = open(SALIDAS / "qwen_errores.txt", "a", encoding="utf-8")
        self.p = subprocess.Popen(
            [str(PY_QWEN), str(BASE / "motor_qwen.py")], cwd=BASE, text=True, encoding="utf-8",
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.err,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))

    def vivo(self):
        return self.p.poll() is None

    def pedir(self, pedido, avance):
        self.p.stdin.write(json.dumps(pedido, ensure_ascii=False) + "\n")
        self.p.stdin.flush()
        while True:
            linea = self.p.stdout.readline()
            if not linea:
                raise gr.Error("El motor Qwen3 se cerró. El detalle quedó en salidas/qwen_errores.txt.")
            try:
                msg = json.loads(linea)
            except ValueError:
                continue
            if "progreso" in msg:
                avance(msg["progreso"], msg["total"])
            elif msg.get("ok"):
                return msg
            else:
                raise gr.Error("Qwen3: " + msg.get("error", "error desconocido"))


def proceso_qwen():
    global _qwen
    if not qwen_instalado():
        raise gr.Error("El motor Qwen3 no está instalado. Ve a Ajustes y da clic en «Instalar Qwen3».")
    if _qwen is None or not _qwen.vivo():
        _qwen = ProcesoQwen()
    return _qwen


def texto_de_referencia(ref):
    """Qwen3 copia mejor la voz si sabe qué dice el audio de referencia: se transcribe una vez y se guarda."""
    ref = Path(ref)
    txt = ref.with_suffix(".txt")
    if txt.exists() and txt.stat().st_mtime >= ref.stat().st_mtime:
        return txt.read_text(encoding="utf-8").strip()
    segs, _ = transcribir_segs(ref, None, "small")
    texto = " ".join(s.text.strip() for s in segs).strip()
    txt.write_text(texto, encoding="utf-8")
    return texto


def hablar_qwen(partes, lang, voz, progress):
    if lang not in QWEN_IDIOMAS:
        raise gr.Error("Qwen3 no habla ese idioma. Usa el motor Chatterbox, que tiene 15 idiomas.")
    ref = ruta_voz(voz) if voz and voz not in (DEFAULT_VOZ, VOZ_ORIGINAL) else None
    if not ref:
        raise gr.Error("Qwen3 necesita una voz: elige una voz clonada o una de muestra.")
    progress(0, desc="Leyendo la voz de referencia…")
    ref_texto = texto_de_referencia(ref)
    progress(0.05, desc="Cargando Qwen3 (la primera vez tarda unos minutos)…")
    ruta = nombre_salida("voz", "wav")
    with _lock:
        proceso_qwen().pedir(
            {"textos": partes, "idioma": QWEN_IDIOMAS[lang], "ref": str(ref), "ref_texto": ref_texto,
             "salida": str(ruta)},
            lambda i, n: progress(i / (n + 1), desc=f"Generando frase {i} de {n}"))
    return str(ruta)


def nombre_salida(prefijo, ext):
    return SALIDAS / f"{prefijo}_{time.strftime('%Y%m%d_%H%M%S')}.{ext}"


def ffmpeg(*args):
    r = subprocess.run([FFMPEG, "-y", "-loglevel", "error", *map(str, args)], capture_output=True, text=True)
    if r.returncode:
        raise gr.Error("ffmpeg: " + (r.stderr.strip().splitlines() or ["error"])[-1])


def srt_tiempo(t):
    ms = int(round(t * 1000))
    h, ms = divmod(ms, 3_600_000)
    m, ms = divmod(ms, 60_000)
    s, ms = divmod(ms, 1000)
    return f"{h:02}:{m:02}:{s:02},{ms:03}"


def escribir_srt(segs, textos, ruta):
    bloques = [f"{i}\n{srt_tiempo(s.start)} --> {srt_tiempo(s.end)}\n{t.strip()}\n"
               for i, (s, t) in enumerate(zip(segs, textos), 1)]
    ruta.write_text("\n".join(bloques), encoding="utf-8")
    return ruta


def colocar(pista, w, inicio, hueco, sr, max_vel=1.6):
    """Acelera un poco la frase si no cabe en su hueco y la suma a la pista."""
    dur = len(w) / sr
    if hueco > 0.2 and dur > hueco * 1.02:
        w = librosa.effects.time_stretch(w, rate=min(dur / hueco, max_vel))
    a = int(inicio * sr)
    b = min(len(pista), a + len(w))
    if b > a:
        pista[a:b] += w[: b - a]



def con_registro(fn):
    """Guarda el detalle de cualquier falla en salidas/errores.txt y la muestra en pantalla."""
    @functools.wraps(fn)
    def envoltura(*a, **k):
        try:
            return fn(*a, **k)
        except gr.Error:
            raise
        except Exception as e:
            with open(SALIDAS / "errores.txt", "a", encoding="utf-8") as f:
                f.write(f"--- {time.strftime('%Y-%m-%d %H:%M:%S')} {fn.__name__}\n{traceback.format_exc()}\n")
            raise gr.Error(f"{type(e).__name__}: {e}") from e
    return envoltura


# ---------- funciones de cada pestaña ----------
@con_registro
def fn_hablar(texto, idioma, voz, emocion, ritmo, motor=CHATTERBOX, progress=gr.Progress()):
    if not texto or not texto.strip():
        raise gr.Error("Escribe el texto que quieres escuchar.")
    if motor == QWEN:
        return hablar_qwen(trozos(texto), IDIOMAS[idioma], voz, progress)
    progress(0, desc="Cargando el modelo de voz (la primera vez se descarga)…")
    model = tts_model()
    partes = trozos(texto)
    audio, pausa = [], np.zeros(int(model.sr * 0.25), np.float32)
    with _lock:
        poner_voz(model, voz, emocion)
        for i, p in enumerate(partes):
            progress((i + 1) / (len(partes) + 1), desc=f"Generando frase {i + 1} de {len(partes)}")
            audio += [sintetizar(model, p, IDIOMAS[idioma], emocion, ritmo), pausa]
    ruta = nombre_salida("voz", "wav")
    sf.write(ruta, np.concatenate(audio), model.sr)
    return str(ruta)


@con_registro
def fn_clonar(audio, nombre, idioma, prueba, motor=CHATTERBOX, progress=gr.Progress()):
    if not audio:
        raise gr.Error("Sube o graba un audio de la voz que quieres clonar.")
    nombre = re.sub(r"[^\w\- ]", "", (nombre or "").strip())[:40]
    if not nombre:
        raise gr.Error("Ponle un nombre a la voz.")
    y, sr = librosa.load(audio, sr=24000, mono=True)
    y, _ = librosa.effects.trim(y, top_db=35)
    if len(y) < sr * 5:
        raise gr.Error("El audio es muy corto: usa al menos 5 segundos de voz clara.")
    y = y[: sr * 20]
    y = y / max(1e-6, np.abs(y).max()) * 0.9
    sf.write(VOCES / f"{nombre}.wav", y, sr)
    (VOCES / f"{nombre}.txt").unlink(missing_ok=True)  # la transcripción de una voz anterior con ese nombre ya no sirve
    ruta = fn_hablar(prueba or "Hola, esta es mi voz clonada.", idioma, nombre, 0.5, 0.5, motor, progress=progress)
    voces = opciones_voz(DEFAULT_VOZ)
    msg = f"Voz «{nombre}» guardada ({len(y) / sr:.0f} s). Ya la puedes elegir en Texto a voz y en Doblar video."
    return (msg, ruta, gr.update(choices=voces, value=nombre),
            gr.update(choices=opciones_voz(VOZ_ORIGINAL)))


@con_registro
def fn_transcribir(archivo, idioma, modelo, progress=gr.Progress()):
    if not archivo:
        raise gr.Error("Sube un audio o un video.")
    progress(0.1, desc="Cargando el modelo de transcripción (la primera vez se descarga)…")
    lang = None if idioma == "Detectar solo" else IDIOMAS[idioma]
    segs, detectado = transcribir_segs(archivo, lang, ASR_MODELOS[modelo])
    textos = [s.text.strip() for s in segs]
    base = nombre_salida("transcripcion", "txt")
    base.write_text("\n".join(textos), encoding="utf-8")
    srt = escribir_srt(segs, textos, base.with_suffix(".srt"))
    nombre_idioma = next((k for k, v in IDIOMAS.items() if v == detectado), detectado)
    return f"Idioma: {nombre_idioma}", "\n".join(textos), [str(base), str(srt)]


_indice_argos = False


def traducir(textos, src, dst):
    if src == dst:
        return list(textos)
    import argostranslate.package as P
    import argostranslate.translate as T
    global _indice_argos

    def instalar(a, b):
        if any(p.from_code == a and p.to_code == b for p in P.get_installed_packages()):
            return True
        global _indice_argos
        if not _indice_argos:
            P.update_package_index()
            _indice_argos = True
        pk = [p for p in P.get_available_packages() if p.from_code == a and p.to_code == b]
        if not pk:
            return False
        P.install_from_path(pk[0].download())
        return True

    if not instalar(src, dst) and not (instalar(src, "en") and instalar("en", dst)):
        raise gr.Error(f"No hay traductor de «{src}» a «{dst}».")
    return [T.translate(t, src, dst) if t.strip() else t for t in textos]


@con_registro
def fn_doblar(video, idioma, voz, fondo, modelo, progress=gr.Progress()):
    if not video:
        raise gr.Error("Sube un video.")
    dst = IDIOMAS[idioma]
    tmp = Path(tempfile.mkdtemp(dir=SALIDAS))
    orig = tmp / "original.wav"
    progress(0.02, desc="Sacando el audio del video…")
    ffmpeg("-i", video, "-vn", "-ac", "1", "-ar", "24000", orig)
    y, sr_o = sf.read(orig, dtype="float32")
    dur = len(y) / sr_o

    progress(0.08, desc="Transcribiendo lo que se dice…")
    segs, src = transcribir_segs(orig, None, ASR_MODELOS[modelo])
    segs = [s for s in segs if s.text.strip()]
    if not segs:
        raise gr.Error("No se escucha a nadie hablar en el video.")

    progress(0.25, desc="Traduciendo (la primera vez se descarga el traductor)…")
    originales = [s.text.strip() for s in segs]
    trad = traducir(originales, src, dst)

    if voz == VOZ_ORIGINAL:
        partes, total = [], 0.0
        for s in segs:
            trozo = y[int(s.start * sr_o): int(s.end * sr_o)]
            partes.append(trozo)
            total += len(trozo) / sr_o
            if total >= 12:
                break
        ref = tmp / "referencia.wav"
        sf.write(ref, np.concatenate(partes)[: sr_o * 15], sr_o)
    else:
        ref = ruta_voz(voz)

    progress(0.3, desc="Cargando el modelo de voz…")
    model = tts_model()
    sr = model.sr
    pista = np.zeros(int((dur + 3) * sr), np.float32)
    with _lock:
        if ref:
            model.prepare_conditionals(str(ref), exaggeration=0.5)
        else:
            model.conds = _tts_default
        for i, (s, t) in enumerate(zip(segs, trad)):
            progress(0.3 + 0.6 * i / len(segs), desc=f"Narrando frase {i + 1} de {len(segs)}")
            fin = segs[i + 1].start if i + 1 < len(segs) else dur
            w = np.concatenate([sintetizar(model, p, dst, 0.5, 0.5) for p in trozos(t)])
            colocar(pista, w, s.start, max(fin, s.end) - s.start, sr)
    pista = np.clip(pista[: int(dur * sr) + sr], -1, 1)
    doblaje = tmp / "doblaje.wav"
    sf.write(doblaje, pista, sr)

    progress(0.93, desc="Uniendo la voz nueva con el video…")
    final = nombre_salida(f"{Path(video).stem[:30]}_{dst}", "mp4")
    if fondo:
        ffmpeg("-i", video, "-i", doblaje, "-filter_complex",
               "[0:a]volume=0.12[f];[1:a][f]amix=inputs=2:duration=first:normalize=0[a]",
               "-map", "0:v", "-map", "[a]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest", final)
    else:
        ffmpeg("-i", video, "-i", doblaje, "-map", "0:v", "-map", "1:a",
               "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-shortest", final)
    shutil.rmtree(tmp, ignore_errors=True)
    srt = escribir_srt(segs, trad, final.with_suffix(".srt"))
    guion = "\n".join(f"[{int(s.start // 60):02}:{int(s.start % 60):02}] {o}\n        → {t}"
                      for s, o, t in zip(segs, originales, trad))
    return str(final), guion, [str(final), str(srt)]


# ---------- crear imágenes y videos (GPU gratis de Hugging Face) ----------
import json

CONFIG = BASE / "config.json"
IMAGENES = SALIDAS / "imagenes"
VIDEOS = SALIDAS / "videos"
CACHE = SALIDAS / ".descargas"
for _d in (IMAGENES, VIDEOS, CACHE):
    _d.mkdir(exist_ok=True)

ESPACIO_IMAGEN = "black-forest-labs/FLUX.1-schnell"
ESPACIO_VIDEO = "zerogpu-aoti/wan2-2-fp8da-aoti-faster"
FORMATOS = {"Cuadrado 1:1": (1024, 1024), "Horizontal 16:9": (1344, 768),
            "Vertical 9:16": (768, 1344), "Retrato 4:5": (896, 1120)}
ESTILOS = {
    "Sin estilo": "",
    "Foto realista": ", photorealistic, natural light, 50mm lens, high detail, sharp focus",
    "Cinematográfico": ", cinematic still, dramatic lighting, anamorphic, film grain, color graded",
    "Producto": ", studio product photography, soft shadows, clean background, commercial",
    "Arquitectura": ", architectural photography, golden hour, wide angle, ultra detailed",
    "Ilustración": ", detailed digital illustration, clean lines, rich colors",
}


def leer_config():
    try:
        return json.loads(CONFIG.read_text(encoding="utf-8"))
    except Exception:
        return {}


def token_hf():
    return leer_config().get("hf_token") or None


# --- motor local (solo con tarjeta NVIDIA) ---
VRAM = round(torch.cuda.get_device_properties(0).total_memory / 2**30, 1) if DEV == "cuda" else 0.0
INSTALADOR = "instalar.bat" if os.name == "nt" else "instalar.sh"
PY_VISUAL = BASE / ".venv-visual" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
DONDE = {"nube": "En la nube (Hugging Face)", "pc": "En esta PC (tu tarjeta)", "auto": "Automático"}


def nivel_imagen():
    """Versión de FLUX que cabe en la tarjeta: completa, Q8 o Q5; None si no alcanza."""
    if VRAM >= 31:
        return "F16"
    if VRAM >= 15.5:
        return "Q8_0"
    if VRAM >= 11.5:
        return "Q5_K_S"
    return None


def puede_local(tipo):
    if not PY_VISUAL.exists():
        return False
    return bool(nivel_imagen()) if tipo == "imagen" else VRAM >= 23


def donde():
    return leer_config().get("donde", "nube")


def usar_local(tipo):
    modo = donde()
    if modo == "nube":
        return False
    if puede_local(tipo):
        return True
    if modo == "pc":
        falta = (f"instala el motor local con {INSTALADOR}" if not PY_VISUAL.exists() else
                 f"tu tarjeta tiene {VRAM} GB y {'las imágenes piden 12' if tipo == 'imagen' else 'los videos piden 24'} GB")
        raise gr.Error(f"No se puede generar en esta PC: {falta}. Cambia a «Automático» en Ajustes.")
    return False


_motor = None
_motor_lock = threading.Lock()


def motor():
    global _motor
    if _motor is None or _motor.poll() is not None:
        extra = {"creationflags": subprocess.CREATE_NO_WINDOW} if os.name == "nt" else {}
        _motor = subprocess.Popen([str(PY_VISUAL), str(BASE / "motor_visual.py")], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, stderr=open(SALIDAS / "motor.log", "a", encoding="utf-8"),
                                  text=True, encoding="utf-8", bufsize=1, cwd=str(BASE), **extra)
        primera = _motor.stdout.readline()
        if not primera.startswith("LISTO_MOTOR"):
            raise RuntimeError("El motor local no arrancó; revisa salidas/motor.log")
    return _motor


def pedir_local(job, progress):
    with _motor_lock:
        m = motor()
        m.stdin.write(json.dumps(job) + "\n")
        m.stdin.flush()
        for linea in m.stdout:
            tipo, _, resto = linea.rstrip("\n").partition(" ")
            if tipo == "PROGRESO":
                valor, _, texto = resto.partition(" ")
                progress(float(valor), desc=texto)
            elif tipo == "RESULTADO":
                return json.loads(resto)["ruta"]
            elif tipo == "ERROR":
                if resto == "SIN_MEMORIA":
                    raise RuntimeError("Tu tarjeta se quedó sin memoria")
                raise RuntimeError(resto)
    raise RuntimeError("El motor local se cerró; revisa salidas/motor.log")


def cliente(espacio):
    from gradio_client import Client
    try:
        return Client(espacio, token=token_hf(), download_files=str(CACHE), verbose=False)
    except Exception as e:
        raise gr.Error(f"No se pudo conectar con el modelo en Hugging Face. Revisa tu internet. ({e})")


def ruta_de(resultado):
    """gradio_client puede regresar una ruta o un dict con la ruta."""
    if isinstance(resultado, (list, tuple)):
        resultado = resultado[0]
    if isinstance(resultado, dict):
        resultado = resultado.get("video") or resultado.get("path") or resultado.get("value")
        if isinstance(resultado, dict):
            resultado = resultado.get("path")
    return resultado


def error_nube(e):
    msg = str(e)
    if re.search(r"quota|ZeroGPU|exceeded|GPU", msg, re.I):
        return gr.Error("Se acabó la GPU gratis de Hugging Face por ahora. Pon tu token en Ajustes "
                        "para tener más cuota, o intenta en un rato.")
    return gr.Error(f"Hugging Face respondió: {msg[:300]}")


def recientes(carpeta, ext, n=12):
    archivos = sorted((p for p in carpeta.glob("*") if p.suffix.lower() in ext),
                      key=lambda p: p.stat().st_mtime, reverse=True)
    return [str(p) for p in archivos[:n]]


@con_registro
def fn_imagen(prompt, estilo, formato, pasos, semilla, progress=gr.Progress()):
    if not prompt or not prompt.strip():
        raise gr.Error("Describe la imagen que quieres.")
    ancho, alto = FORMATOS[formato]
    texto = prompt.strip() + ESTILOS[estilo]
    semilla = int(semilla or 0) or int.from_bytes(os.urandom(3), "big")
    destino = IMAGENES / f"imagen_{time.strftime('%Y%m%d_%H%M%S')}.png"
    hecho = False
    if usar_local("imagen"):
        try:
            pedir_local({"tipo": "imagen", "nivel": nivel_imagen(), "prompt": texto, "ancho": ancho,
                         "alto": alto, "pasos": int(pasos), "semilla": semilla, "destino": str(destino)}, progress)
            hecho = True
        except Exception as e:
            if donde() == "pc":
                raise
            gr.Warning(f"No se pudo en tu tarjeta ({e}). Se usó la nube.")
    if not hecho:
        progress(0.1, desc="Conectando con Hugging Face…")
        c = cliente(ESPACIO_IMAGEN)
        progress(0.3, desc="Creando la imagen en la nube (unos segundos)…")
        try:
            res = c.predict(prompt=texto, seed=semilla, randomize_seed=False, width=ancho, height=alto,
                            num_inference_steps=int(pasos), api_name="/infer")
        except Exception as e:
            raise error_nube(e)
        origen = Path(ruta_de(res))
        destino = destino.with_suffix(origen.suffix or ".webp")
        shutil.copy(origen, destino)
    return str(destino), recientes(IMAGENES, {".webp", ".png", ".jpg", ".jpeg"}), str(destino)


@con_registro
def fn_video(imagen, prompt, duracion, pasos, progress=gr.Progress()):
    if not imagen:
        raise gr.Error("Elige la imagen con la que empieza el video.")
    movimiento = (prompt or "").strip() or "cinematic motion, smooth camera movement"
    destino = VIDEOS / f"video_{time.strftime('%Y%m%d_%H%M%S')}.mp4"
    if usar_local("video"):
        try:
            # el modelo local necesita más pasos que el de la nube para verse bien
            pedir_local({"tipo": "video", "imagen": str(imagen), "prompt": movimiento,
                         "duracion": float(duracion), "pasos": max(20, int(pasos) * 4),
                         "destino": str(destino)}, progress)
            return str(destino)
        except Exception as e:
            if donde() == "pc":
                raise
            gr.Warning(f"No se pudo en tu tarjeta ({e}). Se usó la nube.")
    from gradio_client import handle_file
    progress(0.05, desc="Conectando con Hugging Face…")
    c = cliente(ESPACIO_VIDEO)
    progress(0.2, desc="Animando la imagen en la nube (1 a 3 minutos)…")
    try:
        res = c.predict(input_image=handle_file(imagen), prompt=movimiento, steps=int(pasos),
                        duration_seconds=float(duracion), randomize_seed=True, api_name="/generate_video")
    except Exception as e:
        raise error_nube(e)
    shutil.copy(Path(ruta_de(res)), destino)
    return str(destino)


def fn_archivos():
    todos = sorted((p for p in SALIDAS.rglob("*") if p.is_file() and not p.name.startswith(".")
                    and p.suffix.lower() in {".wav", ".mp4", ".srt", ".txt", ".webp", ".png", ".jpg"}
                    and ".descargas" not in p.parts and p.name not in {"errores.txt", "registro.txt"}),
                   key=lambda p: p.stat().st_mtime, reverse=True)[:40]
    imgs = [str(p) for p in todos if p.suffix.lower() in {".webp", ".png", ".jpg"}][:12]
    return imgs, [str(p) for p in todos]


def fn_abrir_carpeta():
    try:
        os.startfile(SALIDAS)  # Windows
    except Exception:
        pass


def fn_guardar_ajustes(tok, donde_txt):
    cfg = leer_config()
    cfg["hf_token"] = (tok or "").strip()
    cfg["donde"] = next(k for k, v in DONDE.items() if v == donde_txt)
    CONFIG.write_text(json.dumps(cfg), encoding="utf-8")
    return f"Guardado. Imágenes y videos: {donde_txt.lower()}."


def estado_local():
    if DEV == "mps":
        return ("En Mac, la voz usa el chip de Apple, y las imágenes y los videos se hacen en la nube.")
    if DEV != "cuda":
        return ("Esta computadora no tiene tarjeta NVIDIA, así que imágenes y videos se hacen en la nube.")
    partes = [f"Tarjeta: {GPU} con {VRAM} GB."]
    if not PY_VISUAL.exists():
        partes.append(f"El motor local no está instalado: corre {INSTALADOR} para agregarlo.")
    partes.append(f"Imágenes en esta PC: {'sí, FLUX ' + nivel_imagen() if nivel_imagen() else 'no, piden 12 GB'}.")
    partes.append(f"Videos en esta PC: {'sí, Wan 2.2 5B' if VRAM >= 23 else 'no, piden 24 GB'}.")
    partes.append("La primera vez se descargan los modelos: unos 20 GB para imágenes y 34 GB para videos.")
    return "\n\n".join(partes)


def fn_instalar_qwen():
    if qwen_instalado():
        return "Qwen3 ya está instalado. Elígelo en Texto a voz."
    if os.name == "nt":
        os.startfile(BASE / "instalar_qwen.bat")  # abre una ventana con el avance
        return "Se abrió la ventana de instalación. Cuando diga «Listo», cierra y vuelve a abrir Weddell Studio."
    log = open(SALIDAS / "qwen_instalacion.txt", "a", encoding="utf-8")
    subprocess.Popen(["bash", str(BASE / "instalar_qwen.sh")], cwd=BASE, stdout=log, stderr=subprocess.STDOUT)
    return ("Instalando en segundo plano; el avance queda en salidas/qwen_instalacion.txt. "
            "Cuando termine, cierra y vuelve a abrir Weddell Studio.")


def refrescar_voces(seccion):
    if seccion not in ("Texto a voz", "Doblar video"):
        return gr.update(), gr.update()
    return gr.update(choices=opciones_voz(DEFAULT_VOZ)), gr.update(choices=opciones_voz(VOZ_ORIGINAL))


MOTOR_INICIAL = QWEN if qwen_instalado() else CHATTERBOX
NOTA_TIEMPO = ("Con tarjeta de video, cada frase sale en segundos." if DEV == "cuda" else
               "En el procesador, 10 segundos de voz tardan cerca de 1 minuto y medio con Qwen3 "
               "y de 2 a 3 minutos con Chatterbox.")


# ---------- interfaz ----------
EQUIPO = (f"GPU · {GPU} · {VRAM} GB" if GPU else
          "Chip Apple · GPU integrada" if DEV == "mps" else "Procesador · sin GPU NVIDIA")
SECCIONES = ["Texto a voz", "Clonar voz", "Transcribir", "Doblar video",
             "Crear imagen", "Crear video", "Mis archivos", "Ajustes"]
DESCRIPCION = {
    "Texto a voz": "Escribe un texto y escúchalo con una voz natural, en 15 idiomas.",
    "Clonar voz": "Con 10 a 20 segundos de audio, guarda una voz para usarla en todo el estudio.",
    "Transcribir": "Convierte audio o video en texto, con subtítulos listos para usar.",
    "Doblar video": "Transcribe, traduce y vuelve a narrar tu video en otro idioma.",
    "Crear imagen": "Genera imágenes con FLUX, en tu tarjeta de video o en la nube.",
    "Crear video": "Anima una imagen con Wan 2.2: un clip de hasta 5 segundos.",
    "Mis archivos": "Todo lo que has creado, en un solo lugar.",
    "Ajustes": "Conexiones y datos de este equipo.",
}
LOGO = """<div class="wv-logo"><span class="wv-marca" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>
<div><b>Weddell Studio</b><small>Voz, imagen y video</small></div></div>"""


def cabecera(nombre):
    return f'<div class="wv-sec"><h2>{nombre}</h2><p>{DESCRIPCION[nombre]}</p></div>'


ICONOS = {  # trazos estilo lucide, en blanco, para la máscara CSS
    1: '<path d="M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3Z"/><path d="M19 11a7 7 0 0 1-14 0M12 18v3"/>',
    2: '<circle cx="9" cy="8" r="4"/><path d="M2 21a7 7 0 0 1 14 0M19 8a4 4 0 0 1 0 6M21.5 5.5a8 8 0 0 1 0 11"/>',
    3: '<path d="M4 6h16M4 12h10M4 18h13"/>',
    4: '<rect x="2" y="5" width="15" height="14" rx="2"/><path d="m17 10 5-3v10l-5-3"/>',
    5: '<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-5-5L5 21"/>',
    6: '<path d="M4 4h16v16H4zM8 4v16M16 4v16M4 9h4M4 15h4M16 9h4M16 15h4"/>',
    7: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>',
    8: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 0 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 0 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 0 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 0 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1Z"/>',
}


def _icono_css(n, trazo):
    import urllib.parse
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="white" '
           f'stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{trazo}</svg>')
    return (f'#wv-menu label:nth-of-type({n})::before{{-webkit-mask-image:url("data:image/svg+xml,'
            f'{urllib.parse.quote(svg)}");mask-image:url("data:image/svg+xml,{urllib.parse.quote(svg)}")}}')


import inspect as _inspect
_PARAMS = set(_inspect.signature(gr.themes.Base.set).parameters)
TEMA = gr.themes.Base(
    primary_hue=gr.themes.colors.green, neutral_hue=gr.themes.colors.zinc, radius_size="md",
    font=[gr.themes.GoogleFont("Hanken Grotesk"), "Segoe UI", "system-ui", "sans-serif"],
).set(**{k + sfx: v for k, v in {
    "body_background_fill": "#0b0b0e", "body_text_color": "#ece8e1", "body_text_color_subdued": "#8f8e97",
    "background_fill_primary": "#121216", "background_fill_secondary": "#0e0e12",
    "block_background_fill": "#121216", "block_border_color": "#202027", "block_border_width": "1px",
    "block_label_background_fill": "transparent", "block_label_text_color": "#8f8e97",
    "block_title_text_color": "#cfccc6", "block_label_border_width": "0px", "border_color_primary": "#202027",
    "block_shadow": "none", "block_radius": "12px", "layout_gap": "14px",
    "input_background_fill": "#0c0c10", "input_border_color": "#26262e", "input_border_color_focus": "#5ee08a",
    "input_shadow": "none", "button_primary_background_fill": "#ece8e1",
    "button_primary_background_fill_hover": "#ffffff", "button_primary_text_color": "#0b0b0e",
    "button_secondary_background_fill": "#1a1a20", "button_secondary_background_fill_hover": "#22222a",
    "button_secondary_text_color": "#ece8e1", "button_secondary_border_color": "#26262e",
    "slider_color": "#5ee08a", "color_accent": "#5ee08a", "color_accent_soft": "#17241b",
    "checkbox_background_color_selected": "#5ee08a", "loader_color": "#5ee08a",
}.items() for sfx in ("", "_dark") if k + sfx in _PARAMS})

import base64 as _b64
_OCTOBER = _b64.b64encode((BASE / "fuentes" / "october-crow.woff2").read_bytes()).decode()
CSS = """
@font-face{font-family:'October Crow';src:url(data:font/woff2;base64,""" + _OCTOBER + """) format('woff2');font-display:block}
@import url('https://fonts.googleapis.com/css2?family=Barlow+Condensed:wght@700;800&display=swap');
html,body{overflow-x:hidden}
.gradio-container{max-width:none!important;width:100%!important;min-width:0!important;margin:0!important;padding:0!important}
footer{display:none!important}
.gradio-container .main.fillable{padding:0!important;margin:0!important;max-width:none!important}
.wv-panel{display:none!important}
.wv-panel.activo{display:flex!important}
.wv-nota,.wv-nota *{color:#8f8e97!important}
#wv-app{gap:0!important;min-height:100vh;flex-wrap:nowrap!important}
#wv-lado{background:#0e0e12;border-right:1px solid #1d1d23;padding:22px 14px!important;position:sticky;top:0;
  height:100vh;display:flex;flex-direction:column;gap:6px}
#wv-main{padding:34px clamp(20px,4vw,56px) 48px!important;max-width:1360px;margin:0 auto!important}
.wv-logo{display:flex;align-items:center;gap:11px;padding:2px 10px 22px}
.wv-logo b{display:block;white-space:nowrap;font:400 24px/1 'October Crow','Barlow Condensed',sans-serif;text-transform:uppercase;letter-spacing:.02em}
.wv-logo small{color:#8f8e97;font-size:12px}
.wv-marca{width:36px;height:36px;border-radius:10px;background:#17241b;display:flex;align-items:center;justify-content:center;gap:3px}
.wv-marca i{width:3px;border-radius:2px;background:#5ee08a}
.wv-marca i:nth-child(1){height:9px}.wv-marca i:nth-child(2){height:17px}.wv-marca i:nth-child(3){height:24px}
.wv-marca i:nth-child(4){height:14px}.wv-marca i:nth-child(5){height:8px}
#wv-menu{background:transparent!important;border:0!important;padding:0!important}
#wv-menu .wrap{display:flex!important;flex-direction:column!important;gap:2px!important}
#wv-menu label{position:relative;display:flex!important;align-items:center;gap:12px;width:100%;margin:0!important;
  padding:11px 12px!important;border-radius:9px!important;border:0!important;background:transparent!important;
  box-shadow:none!important;color:#a3a2ab!important;font-size:15px;cursor:pointer;transition:background .15s,color .15s}
#wv-menu label input{position:absolute;opacity:0;pointer-events:none}
#wv-menu label::before{content:"";width:19px;height:19px;flex:none;background:currentColor;
  -webkit-mask-size:contain;mask-size:contain;-webkit-mask-repeat:no-repeat;mask-repeat:no-repeat}
#wv-menu label:hover{background:#17171c!important;color:#ece8e1!important}
#wv-menu label.selected,#wv-menu label:has(input:checked){background:#1b1b21!important;color:#ece8e1!important}
#wv-menu label.selected::after,#wv-menu label:has(input:checked)::after{content:"";position:absolute;left:-14px;top:9px;bottom:9px;width:3px;border-radius:0 3px 3px 0;background:#5ee08a}
#wv-menu label:nth-of-type(5),#wv-menu label:nth-of-type(7){margin-top:16px!important}
#wv-lado{transition:min-width .25s ease,width .25s ease,padding .25s ease}
#wv-plegar{position:relative!important;width:100%!important;min-width:0!important;min-height:40px;margin-top:8px!important;
  justify-content:flex-start!important;padding:0 12px 0 43px!important;border-radius:9px!important;border:0!important;
  background:transparent!important;box-shadow:none!important;color:#8f8e97!important;font-size:15px!important;font-weight:500!important}
#wv-plegar::before{content:"";position:absolute;left:12px;top:50%;margin-top:-9.5px;width:19px;height:19px;background:currentColor;
  -webkit-mask:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='white' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Crect x='3' y='3' width='18' height='18' rx='2'/%3E%3Cpath d='M9 3v18'/%3E%3Cpath d='m16 15-3-3 3-3'/%3E%3C/svg%3E") center/contain no-repeat;
  mask:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='white' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Crect x='3' y='3' width='18' height='18' rx='2'/%3E%3Cpath d='M9 3v18'/%3E%3Cpath d='m16 15-3-3 3-3'/%3E%3C/svg%3E") center/contain no-repeat}
#wv-plegar:hover{background:#17171c!important;color:#ece8e1!important}
.wv-plegado #wv-lado{min-width:72px!important;width:72px!important;max-width:72px!important;padding:22px 10px!important}
.wv-plegado .wv-logo{padding:2px 8px 22px!important}
.wv-plegado .wv-logo>div{display:none}
.wv-plegado #wv-plegar{margin-top:auto!important;padding:0!important;font-size:0!important;justify-content:center!important}
.wv-plegado #wv-plegar::before{left:50%;margin-left:-9.5px;transform:scaleX(-1)}
.wv-plegado #wv-menu label{justify-content:center;padding:11px 0!important;font-size:0!important;gap:0}
.wv-plegado #wv-menu label span{display:none!important}
.wv-plegado #wv-menu label::after{left:-10px!important}
.wv-plegado .wv-equipo{display:none}
.wv-equipo{margin-top:auto;padding:12px;border:1px solid #1d1d23;border-radius:10px;font-size:12.5px;color:#8f8e97;line-height:1.4}
.wv-equipo b{display:block;color:#5ee08a;font-weight:600;margin-bottom:2px}
.wv-sec{margin:0 0 22px}
.wv-sec h2{font:400 clamp(38px,4.4vw,54px)/1 'October Crow','Barlow Condensed',sans-serif;text-transform:uppercase;letter-spacing:.01em;margin:0;color:#ece8e1}
.wv-sec p{margin:8px 0 0;color:#8f8e97;font-size:15.5px}
button.primary{font:800 18px 'Barlow Condensed','Bahnschrift',sans-serif!important;text-transform:uppercase;letter-spacing:.05em;min-height:50px}
button.secondary{font-weight:600}
.wv-nota{color:#8f8e97;font-size:13.5px}
.file-preview tr,.file-preview td,.file-preview tbody tr:nth-child(odd){background:#121216!important;color:#cfccc6!important}
.file-preview tr:hover td{background:#1a1a20!important}
.file-preview a{color:#ece8e1!important}
.wv-nota p{margin:0}
@media(max-width:820px){#wv-app{flex-direction:column!important}#wv-lado{position:static;height:auto;border-right:0;border-bottom:1px solid #1d1d23}
  #wv-menu .wrap{flex-direction:row!important;flex-wrap:wrap!important}#wv-menu label{width:auto}
  #wv-menu label:nth-of-type(5),#wv-menu label:nth-of-type(7){margin-top:0!important}.wv-equipo{display:none}#wv-plegar{display:none!important}
  .gradio-container .row{flex-direction:column!important}.gradio-container .row>*{min-width:0!important;width:100%!important}}
""" + "\n".join(_icono_css(n, t) for n, t in ICONOS.items())

ONDA = gr.WaveformOptions(waveform_color="#3c3c45", waveform_progress_color="#5ee08a")
MODELO_ASR = "Máximo (large-v3-turbo)" if GPU else "Rápido (small)"

with gr.Blocks(title="Weddell Studio", fill_height=True) as demo:
    with gr.Row(elem_id="wv-app", equal_height=False):
        with gr.Column(scale=0, min_width=236, elem_id="wv-lado"):
            gr.HTML(LOGO)
            menu = gr.Radio(SECCIONES, value=SECCIONES[0], show_label=False, container=False, elem_id="wv-menu")
            gr.HTML(f'<div class="wv-equipo"><b>{EQUIPO}</b>Voz y transcripción corren en esta '
                    f'computadora. Imágenes y videos: {DONDE[donde()].split(" (")[0].lower()}.</div>')
            plegar = gr.Button("Ocultar menú", elem_id="wv-plegar", size="sm")

        with gr.Column(scale=1, elem_id="wv-main"):
            paneles = []

            with gr.Column(elem_classes=['wv-panel', 'activo']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Texto a voz"))
                with gr.Row():
                    with gr.Column(scale=3):
                        t_texto = gr.Textbox(label="Texto", lines=8,
                                             value="Hola, soy Weddell Studio. Escribe aquí lo que quieras que diga.")
                        with gr.Row():
                            t_idioma = gr.Dropdown(list(IDIOMAS), value="Español", label="Idioma")
                            t_voz = gr.Dropdown(opciones_voz(DEFAULT_VOZ), value=DEFAULT_VOZ, label="Voz",
                                                info="Tus voces clonadas y 13 voces de muestra")
                        t_motor = gr.Radio(MOTORES, value=MOTOR_INICIAL, label="Motor de voz",
                                           info="Qwen3 suena más natural en 10 idiomas. Chatterbox tiene 15 "
                                                "idiomas y controles de expresividad y ritmo.")
                        with gr.Row():
                            t_emo = gr.Slider(0.25, 1.5, 0.5, step=0.05, label="Expresividad",
                                              visible=MOTOR_INICIAL == CHATTERBOX)
                            t_ritmo = gr.Slider(0.0, 1.0, 0.5, step=0.05, label="Ritmo",
                                                visible=MOTOR_INICIAL == CHATTERBOX)
                        t_btn = gr.Button("Generar voz", variant="primary")
                    with gr.Column(scale=2):
                        t_out = gr.Audio(label="Resultado", type="filepath", waveform_options=ONDA, interactive=False)
                        gr.Markdown(NOTA_TIEMPO + "\n\n"
                                    "Las voces de muestra se descargan la primera vez que las eliges. Como "
                                    "vienen de otros idiomas, en español pueden conservar algo de acento; "
                                    "para un acento natural, clona una voz.", elem_classes="wv-nota")

            with gr.Column(elem_classes=['wv-panel']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Clonar voz"))
                with gr.Row():
                    with gr.Column(scale=3):
                        c_audio = gr.Audio(label="Voz de referencia: una sola persona, sin música",
                                           sources=["upload", "microphone"], type="filepath", waveform_options=ONDA)
                        with gr.Row():
                            c_nombre = gr.Textbox(label="Nombre de la voz", placeholder="Ej. Mateo")
                            c_idioma = gr.Dropdown(list(IDIOMAS), value="Español", label="Idioma de la prueba")
                        c_prueba = gr.Textbox(label="Frase de prueba", value="Hola, esta es mi voz clonada con Weddell Studio.")
                        c_btn = gr.Button("Guardar y probar", variant="primary")
                    with gr.Column(scale=2):
                        c_msg = gr.Markdown()
                        c_out = gr.Audio(label="Prueba", type="filepath", waveform_options=ONDA, interactive=False)
                        gr.Markdown("Clona solo tu voz o la de alguien que te dio permiso.", elem_classes="wv-nota")

            with gr.Column(elem_classes=['wv-panel']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Transcribir"))
                with gr.Row():
                    with gr.Column(scale=2):
                        r_file = gr.File(label="Audio o video", file_types=["audio", "video"], type="filepath")
                        r_idioma = gr.Dropdown(["Detectar solo"] + list(IDIOMAS), value="Detectar solo", label="Idioma")
                        r_modelo = gr.Dropdown(list(ASR_MODELOS), value=MODELO_ASR, label="Modelo")
                        r_btn = gr.Button("Transcribir", variant="primary")
                    with gr.Column(scale=3):
                        r_info = gr.Markdown()
                        r_texto = gr.Textbox(label="Texto", lines=14, buttons=["copy"])
                        r_files = gr.File(label="Descargar .txt y subtítulos .srt")

            with gr.Column(elem_classes=['wv-panel']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Doblar video"))
                with gr.Row():
                    with gr.Column(scale=2):
                        d_video = gr.Video(label="Video original")
                        d_idioma = gr.Dropdown(list(IDIOMAS), value="Inglés", label="Doblar al")
                        d_voz = gr.Dropdown(opciones_voz(VOZ_ORIGINAL), value=VOZ_ORIGINAL, label="Voz")
                        d_modelo = gr.Dropdown(list(ASR_MODELOS), value=MODELO_ASR, label="Modelo de transcripción")
                        d_fondo = gr.Checkbox(False, label="Dejar el audio original bajito de fondo")
                        d_btn = gr.Button("Doblar video", variant="primary")
                    with gr.Column(scale=3):
                        d_out = gr.Video(label="Video doblado", interactive=False)
                        d_guion = gr.Textbox(label="Guion: original y traducción", lines=9)
                        d_files = gr.File(label="Descargar video y subtítulos")

            with gr.Column(elem_classes=['wv-panel']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Crear imagen"))
                with gr.Row():
                    with gr.Column(scale=2):
                        i_prompt = gr.Textbox(label="Describe la imagen", lines=5,
                                              placeholder="Ej. una torre residencial de lujo al atardecer en Polanco, "
                                                          "balcones con plantas, cielo despejado")
                        i_estilo = gr.Dropdown(list(ESTILOS), value="Foto realista", label="Estilo")
                        i_formato = gr.Radio(list(FORMATOS), value="Horizontal 16:9", label="Formato")
                        with gr.Row():
                            i_pasos = gr.Slider(1, 8, 4, step=1, label="Calidad (pasos)")
                            i_semilla = gr.Number(0, label="Semilla (0 = al azar)", precision=0)
                        i_btn = gr.Button("Crear imagen", variant="primary")
                    with gr.Column(scale=3):
                        i_out = gr.Image(label="Resultado", type="filepath", interactive=False, buttons=["download", "fullscreen"])
                        i_animar = gr.Button("Animar esta imagen", variant="secondary")
                        i_gal = gr.Gallery(label="Recientes", columns=4, height=200,
                                           value=recientes(IMAGENES, {".webp", ".png", ".jpg", ".jpeg"}))
                i_ultima = gr.State(None)

            with gr.Column(elem_classes=['wv-panel']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Crear video"))
                with gr.Row():
                    with gr.Column(scale=2):
                        v_img = gr.Image(label="Imagen inicial", type="filepath", sources=["upload", "clipboard"])
                        v_prompt = gr.Textbox(label="Movimiento", lines=3,
                                              value="slow cinematic camera push-in, gentle natural motion")
                        with gr.Row():
                            v_dur = gr.Slider(1, 5, 3.5, step=0.5, label="Duración (segundos)")
                            v_pasos = gr.Slider(4, 12, 6, step=1, label="Calidad (pasos)")
                        v_btn = gr.Button("Crear video", variant="primary")
                    with gr.Column(scale=3):
                        v_out = gr.Video(label="Resultado", autoplay=True, loop=True, interactive=False)
                        gr.Markdown("Escribe el movimiento en inglés para mejores resultados. En la nube tarda de 1 a 3 minutos; en tu tarjeta, de 5 a 15.",
                                    elem_classes="wv-nota")

            with gr.Column(elem_classes=['wv-panel']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Mis archivos"))
                with gr.Row():
                    a_refrescar = gr.Button("Actualizar", variant="secondary")
                    a_abrir = gr.Button("Abrir la carpeta", variant="secondary")
                a_gal = gr.Gallery(label="Imágenes", columns=6, height=220)
                a_lista = gr.File(label="Archivos recientes", file_count="multiple")

            with gr.Column(elem_classes=['wv-panel']) as p:
                paneles.append(p)
                gr.HTML(cabecera("Ajustes"))
                with gr.Row():
                    with gr.Column(scale=3):
                        s_token = gr.Textbox(label="Token de Hugging Face", type="password",
                                             value=token_hf() or "", placeholder="hf_…")
                        gr.Markdown("Opcional. Con tu token gratis de huggingface.co/settings/tokens tienes más "
                                    "cuota de GPU en la nube. Se guarda solo en esta computadora.",
                                    elem_classes="wv-nota")
                        s_donde = gr.Radio(list(DONDE.values()), value=DONDE[donde()],
                                           label="Dónde crear imágenes y videos")
                        gr.Markdown("Automático usa tu tarjeta si le alcanza la memoria y, si falla, la nube.",
                                    elem_classes="wv-nota")
                        s_btn = gr.Button("Guardar", variant="primary")
                        s_msg = gr.Markdown()
                        gr.Markdown("**Motor de voz Qwen3.** Suena más natural que Chatterbox, sobre todo en "
                                    "español. Se instala aparte y descarga unos 3 GB la primera vez.",
                                    elem_classes="wv-nota")
                        q_btn = gr.Button("Qwen3 ya está instalado" if qwen_instalado() else "Instalar Qwen3",
                                          variant="secondary", interactive=not qwen_instalado())
                        q_msg = gr.Markdown()
                    with gr.Column(scale=2):
                        gr.Markdown(estado_local())
                        gr.Markdown("**Voz:** Chatterbox Multilingual y Qwen3-TTS 0.6B\n\n**Transcripción:** faster-whisper\n\n"
                                    "**Traducción:** Argos Translate\n\n**Imagen:** FLUX.1 schnell\n\n"
                                    "**Video:** Wan 2.2", elem_classes="wv-nota")

    plegar.click(None, None, None, js="""() => {
        const app = document.getElementById('wv-app');
        const p = !app.classList.contains('wv-plegado');
        app.classList.toggle('wv-plegado', p);
        const b = document.getElementById('wv-plegar');
        b.title = b.ariaLabel = p ? 'Mostrar menú' : 'Ocultar menú';
        b.textContent = p ? 'Mostrar menú' : 'Ocultar menú';
        try { localStorage.setItem('wv-plegado', p ? '1' : '0'); } catch (e) {}
    }""", show_progress="hidden")
    demo.load(None, None, None, js="""() => {
        let p = false;
        try { p = localStorage.getItem('wv-plegado') === '1'; } catch (e) {}
        const app = document.getElementById('wv-app');
        if (app) app.classList.toggle('wv-plegado', p);
        const b = document.getElementById('wv-plegar');
        if (b) { b.title = b.ariaLabel = p ? 'Mostrar menú' : 'Ocultar menú'; b.textContent = p ? 'Mostrar menú' : 'Ocultar menú'; }
        document.querySelectorAll('#wv-menu label').forEach(l => { l.title = l.textContent.trim(); });
    }""")
    menu.change(None, menu, None, js="""(sec) => {
        const orden = %s;
        document.querySelectorAll('.wv-panel').forEach((p, k) => p.classList.toggle('activo', orden[k] === sec));
        window.scrollTo(0, 0);
    }""" % json.dumps(SECCIONES), show_progress="hidden")
    t_btn.click(fn_hablar, [t_texto, t_idioma, t_voz, t_emo, t_ritmo, t_motor], t_out)
    t_motor.change(lambda m: (gr.update(visible=m == CHATTERBOX),) * 2, t_motor, [t_emo, t_ritmo],
                   queue=False, show_progress="hidden")
    c_btn.click(fn_clonar, [c_audio, c_nombre, c_idioma, c_prueba, t_motor], [c_msg, c_out, t_voz, d_voz])
    q_btn.click(fn_instalar_qwen, None, q_msg)
    # las voces que se agregan a la carpeta mientras la app está abierta aparecen sin reiniciar
    menu.change(refrescar_voces, menu, [t_voz, d_voz], queue=False, show_progress="hidden")
    demo.load(lambda: refrescar_voces("Texto a voz"), None, [t_voz, d_voz], queue=False, show_progress="hidden")
    r_btn.click(fn_transcribir, [r_file, r_idioma, r_modelo], [r_info, r_texto, r_files])
    d_btn.click(fn_doblar, [d_video, d_idioma, d_voz, d_fondo, d_modelo], [d_out, d_guion, d_files])
    i_btn.click(fn_imagen, [i_prompt, i_estilo, i_formato, i_pasos, i_semilla], [i_out, i_gal, i_ultima])
    i_animar.click(lambda img: (img, "Crear video"), i_out, [v_img, menu])
    v_btn.click(fn_video, [v_img, v_prompt, v_dur, v_pasos], v_out)
    a_refrescar.click(fn_archivos, None, [a_gal, a_lista])
    a_abrir.click(fn_abrir_carpeta)
    s_btn.click(fn_guardar_ajustes, [s_token, s_donde], s_msg)
    menu.change(lambda s: fn_archivos() if s == "Mis archivos" else (gr.update(), gr.update()), menu, [a_gal, a_lista],
                queue=False, show_progress="hidden")


def lanzar(**kw):
    """Arranca el servidor local y regresa su dirección."""
    opciones = dict(server_name="127.0.0.1", server_port=7860, show_error=True, theme=TEMA, css=CSS)
    opciones.update(kw)
    _, url, _ = demo.queue(default_concurrency_limit=1).launch(**opciones)
    return url


if __name__ == "__main__":
    lanzar(inbrowser=True)
