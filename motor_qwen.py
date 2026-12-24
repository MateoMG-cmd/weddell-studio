"""Motor de voz Qwen3-TTS (Alibaba, Apache-2.0) para Weddell Studio.

Corre en su propio entorno (.venv-qwen) porque pide versiones de librerías distintas a las de
Chatterbox. La app lo arranca como proceso aparte y le habla por líneas JSON:

  entrada:  {"textos": [...], "idioma": "Spanish", "ref": "voz.wav", "ref_texto": "...", "salida": "x.wav"}
  salida:   {"progreso": 1, "total": 3}   (una por frase)
            {"ok": true, "duracion": 7.2} o {"ok": false, "error": "..."}
"""
import json
import os
import sys
import traceback
from pathlib import Path

MODELO = os.environ.get("WEDDELL_QWEN_MODELO", "Qwen/Qwen3-TTS-12Hz-0.6B-Base")
PAUSA_S = 0.25


def usar_cache_existente():
    """Si el modelo ya se bajó al caché normal de Hugging Face, se usa ese y no se baja otra vez."""
    nombre = "models--" + MODELO.replace("/", "--")
    comun = Path.home() / ".cache" / "huggingface"
    actual = Path(os.environ.get("HF_HOME", comun))
    if not (actual / "hub" / nombre).exists() and (comun / "hub" / nombre).exists():
        os.environ["HF_HOME"] = str(comun)


def cargar():
    usar_cache_existente()
    import torch
    from qwen_tts import Qwen3TTSModel
    if torch.cuda.is_available():
        return Qwen3TTSModel.from_pretrained(MODELO, device_map="cuda:0", dtype=torch.bfloat16)
    return Qwen3TTSModel.from_pretrained(MODELO, device_map="cpu", dtype=torch.float32)


class Motor:
    def __init__(self, cargador=cargar):
        self._cargador = cargador
        self._modelo = None
        self._prompts = {}

    def modelo(self):
        if self._modelo is None:
            self._modelo = self._cargador()
        return self._modelo

    def prompt(self, ref, ref_texto):
        clave = (ref, os.path.getmtime(ref), ref_texto)
        if clave not in self._prompts:
            self._prompts[clave] = self.modelo().create_voice_clone_prompt(
                ref_audio=ref, ref_text=ref_texto or None, x_vector_only_mode=not ref_texto)
        return self._prompts[clave]

    def generar(self, pedido, avisar):
        import numpy as np
        import soundfile as sf
        textos = [t for t in pedido["textos"] if t.strip()]
        if not textos:
            raise ValueError("No hay texto para leer.")
        prompt = self.prompt(pedido["ref"], pedido.get("ref_texto", ""))
        partes, sr = [], None
        for i, texto in enumerate(textos, 1):
            wavs, sr = self.modelo().generate_voice_clone(
                text=texto, language=pedido["idioma"], voice_clone_prompt=prompt)
            partes += [np.asarray(wavs[0], dtype=np.float32), np.zeros(int(sr * PAUSA_S), np.float32)]
            avisar({"progreso": i, "total": len(textos)})
        audio = np.concatenate(partes)
        sf.write(pedido["salida"], audio, sr)
        return {"ok": True, "duracion": round(len(audio) / sr, 2)}


def atender(entrada, salida, motor):
    def avisar(msg):
        salida.write(json.dumps(msg) + "\n")
        salida.flush()

    for linea in entrada:
        if not linea.strip():
            continue
        try:
            avisar(motor.generar(json.loads(linea), avisar))
        except Exception as e:
            traceback.print_exc(file=sys.stderr)
            avisar({"ok": False, "error": f"{type(e).__name__}: {e}"})


if __name__ == "__main__":
    sys.stdin.reconfigure(encoding="utf-8")
    canal = sys.stdout
    canal.reconfigure(encoding="utf-8")
    sys.stdout = sys.stderr  # lo que impriman las librerías no se mezcla con las respuestas
    atender(sys.stdin, canal, Motor())
