"""Motor local de imágenes y video de Weddell Studio.

Corre en su propio entorno (.venv-visual) porque necesita una versión de diffusers
más nueva que la de la librería de voz. Weddell Studio lo arranca una vez y le manda
trabajos por la entrada estándar, uno por línea en JSON. Responde por la salida:
  PROGRESO <0..1> <texto>
  RESULTADO {"ruta": "..."}
  ERROR <mensaje>
"""
import gc
import json
import os
import sys
import time
import traceback
from pathlib import Path

BASE = Path(__file__).resolve().parent
os.environ.setdefault("HF_HOME", str(BASE / "modelos"))
SALIDAS = BASE / "salidas"
FALSO = os.environ.get("WEDDELL_MOTOR_FALSO") == "1"  # para probar sin tarjeta ni modelos

import torch

REPO_FLUX = "black-forest-labs/FLUX.1-schnell"
GGUF_FLUX = "https://huggingface.co/city96/FLUX.1-schnell-gguf/blob/main/flux1-schnell-{}.gguf"
REPO_WAN = "Wan-AI/Wan2.2-TI2V-5B-Diffusers"
NEGATIVO_WAN = ("static, blurred details, low quality, worst quality, JPEG artifacts, deformed, "
                "disfigured, extra fingers, poorly drawn hands, poorly drawn faces, messy background")

_pipe = None
_clave = None


def decir(*partes):
    print(*partes, flush=True)


def liberar():
    global _pipe, _clave
    _pipe, _clave = None, None
    gc.collect()
    if torch.cuda.is_available():
        torch.cuda.empty_cache()


def cargar_imagen(nivel):
    from diffusers import FluxPipeline, FluxTransformer2DModel, GGUFQuantizationConfig
    if nivel == "F16":
        pipe = FluxPipeline.from_pretrained(REPO_FLUX, torch_dtype=torch.bfloat16)
    else:
        transformer = FluxTransformer2DModel.from_single_file(
            GGUF_FLUX.format(nivel), config=REPO_FLUX, subfolder="transformer",
            quantization_config=GGUFQuantizationConfig(compute_dtype=torch.bfloat16),
            torch_dtype=torch.bfloat16)
        pipe = FluxPipeline.from_pretrained(REPO_FLUX, transformer=transformer, torch_dtype=torch.bfloat16)
    pipe.enable_model_cpu_offload()
    return pipe


def cargar_video():
    from diffusers import AutoencoderKLWan, WanImageToVideoPipeline
    vae = AutoencoderKLWan.from_pretrained(REPO_WAN, subfolder="vae", torch_dtype=torch.float32)
    pipe = WanImageToVideoPipeline.from_pretrained(REPO_WAN, vae=vae, torch_dtype=torch.bfloat16)
    pipe.enable_model_cpu_offload()
    return pipe


def avance(total, desde, hasta, texto):
    def cb(pipe, paso, t, kw):
        decir("PROGRESO", f"{desde + (hasta - desde) * (paso + 1) / total:.3f}", f"{texto} {paso + 1}/{total}")
        return kw
    return cb


def encuadre(img, horizontal):
    """Recorta y escala la imagen a 1280x704 (o 704x1280) sin deformarla."""
    from PIL import Image
    ancho, alto = (1280, 704) if horizontal else (704, 1280)
    escala = max(ancho / img.width, alto / img.height)
    img = img.resize((round(img.width * escala), round(img.height * escala)), Image.LANCZOS)
    x, y = (img.width - ancho) // 2, (img.height - alto) // 2
    return img.crop((x, y, x + ancho, y + alto)), ancho, alto


def hacer_imagen(job):
    destino = Path(job["destino"])
    if FALSO:
        from PIL import Image
        for i in range(job["pasos"]):
            decir("PROGRESO", f"{0.3 + 0.7 * (i + 1) / job['pasos']:.3f}", f"Paso {i + 1}/{job['pasos']}")
        Image.new("RGB", (job["ancho"], job["alto"]), (30, 90, 60)).save(destino)
        return destino
    gen = torch.Generator("cpu").manual_seed(int(job["semilla"]))
    img = _pipe(job["prompt"], width=job["ancho"], height=job["alto"], num_inference_steps=int(job["pasos"]),
                guidance_scale=0.0, max_sequence_length=256, generator=gen,
                callback_on_step_end=avance(int(job["pasos"]), 0.3, 1.0, "Paso")).images[0]
    img.save(destino)
    return destino


def hacer_video(job):
    from PIL import Image
    destino = Path(job["destino"])
    img = Image.open(job["imagen"]).convert("RGB")
    img, ancho, alto = encuadre(img, img.width >= img.height)
    cuadros = int(float(job["duracion"]) * 24) // 4 * 4 + 1  # Wan pide 4k+1 cuadros
    if FALSO:
        import imageio
        for i in range(job["pasos"]):
            decir("PROGRESO", f"{0.3 + 0.7 * (i + 1) / job['pasos']:.3f}", f"Paso {i + 1}/{job['pasos']}")
        imageio.mimsave(destino, [__import__("numpy").asarray(img)] * 24, fps=24)
        return destino
    from diffusers.utils import export_to_video
    frames = _pipe(image=img, prompt=job["prompt"], negative_prompt=NEGATIVO_WAN, height=alto, width=ancho,
                   num_frames=cuadros, num_inference_steps=int(job["pasos"]), guidance_scale=5.0,
                   callback_on_step_end=avance(int(job["pasos"]), 0.3, 0.97, "Paso")).frames[0]
    export_to_video(frames, str(destino), fps=24)
    return destino


def atender(job):
    global _pipe, _clave
    clave = (job["tipo"], job.get("nivel"))
    if clave != _clave:
        liberar()
        decir("PROGRESO", "0.05", "Cargando el modelo en tu tarjeta (la primera vez se descarga)…")
        if not FALSO:
            _pipe = cargar_imagen(job["nivel"]) if job["tipo"] == "imagen" else cargar_video()
        _clave = clave
    return hacer_imagen(job) if job["tipo"] == "imagen" else hacer_video(job)


def main():
    decir("LISTO_MOTOR", json.dumps({"cuda": torch.cuda.is_available()}))
    for linea in sys.stdin:
        if not linea.strip():
            continue
        try:
            ruta = atender(json.loads(linea))
            decir("RESULTADO", json.dumps({"ruta": str(ruta)}))
        except torch.cuda.OutOfMemoryError:
            liberar()
            decir("ERROR", "SIN_MEMORIA")
        except Exception as e:
            traceback.print_exc(file=sys.stderr)
            sys.stderr.flush()
            liberar()
            decir("ERROR", f"{type(e).__name__}: {str(e)[:300]}".replace("\n", " "))


if __name__ == "__main__":
    main()
