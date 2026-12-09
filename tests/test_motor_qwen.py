import io
import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import motor_qwen  # noqa: E402


class ModeloFalso:
    def __init__(self):
        self.prompts = 0
        self.textos = []

    def create_voice_clone_prompt(self, ref_audio, ref_text, x_vector_only_mode):
        self.prompts += 1
        self.x_vector = x_vector_only_mode
        return "prompt"

    def generate_voice_clone(self, text, language, voice_clone_prompt):
        assert voice_clone_prompt == "prompt"
        self.textos.append((text, language))
        return [np.ones(1000, np.float32) * 0.1], 1000


def pedido(tmp_path, textos, ref_texto="hola"):
    ref = tmp_path / "ref.wav"
    sf.write(ref, np.zeros(100, np.float32), 1000)
    return {"textos": textos, "idioma": "Spanish", "ref": str(ref), "ref_texto": ref_texto,
            "salida": str(tmp_path / "out.wav")}


def correr(lineas, motor):
    entrada = io.StringIO("".join(json.dumps(l) + "\n" for l in lineas))
    salida = io.StringIO()
    motor_qwen.atender(entrada, salida, motor)
    return [json.loads(l) for l in salida.getvalue().splitlines()]


def test_genera_todas_las_frases_con_pausas(tmp_path):
    falso = ModeloFalso()
    msgs = correr([pedido(tmp_path, ["Uno.", "Dos."])], motor_qwen.Motor(lambda: falso))
    assert msgs[:2] == [{"progreso": 1, "total": 2}, {"progreso": 2, "total": 2}]
    assert msgs[2]["ok"] is True
    audio, sr = sf.read(tmp_path / "out.wav")
    assert sr == 1000 and len(audio) == 2 * (1000 + 250)
    assert falso.textos == [("Uno.", "Spanish"), ("Dos.", "Spanish")]


def test_reusa_el_prompt_de_la_misma_voz(tmp_path):
    falso = ModeloFalso()
    p = pedido(tmp_path, ["Hola."])
    correr([p, p], motor_qwen.Motor(lambda: falso))
    assert falso.prompts == 1


def test_sin_transcripcion_usa_solo_el_timbre(tmp_path):
    falso = ModeloFalso()
    correr([pedido(tmp_path, ["Hola."], ref_texto="")], motor_qwen.Motor(lambda: falso))
    assert falso.x_vector is True


def test_un_error_no_tumba_el_proceso(tmp_path):
    falso = ModeloFalso()
    malo = pedido(tmp_path, ["   "])
    bueno = pedido(tmp_path, ["Hola."])
    msgs = correr([malo, bueno], motor_qwen.Motor(lambda: falso))
    assert msgs[0]["ok"] is False and "texto" in msgs[0]["error"]
    assert msgs[-1]["ok"] is True
