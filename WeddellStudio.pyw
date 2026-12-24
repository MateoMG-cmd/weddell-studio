"""Abre Weddell Studio en su propia ventana de escritorio."""
import os
import sys
import traceback
from pathlib import Path

BASE = Path(__file__).resolve().parent
os.chdir(BASE)
(BASE / "salidas").mkdir(exist_ok=True)
_registro = open(BASE / "salidas" / "registro.txt", "a", encoding="utf-8", buffering=1)
sys.stdout = sys.stderr = _registro

import base64

import webview

webview.settings["ALLOW_DOWNLOADS"] = True

_FUENTE = base64.b64encode((BASE / "fuentes" / "october-crow.woff2").read_bytes()).decode()
PORTADA = """<!DOCTYPE html><html><head><meta charset="utf-8"><style>
@font-face{font-family:'October Crow';src:url(data:font/woff2;base64,""" + _FUENTE + """) format('woff2')}
html,body{margin:0;height:100%;background:#0c0c0f;color:#ece8e1;font-family:'Segoe UI',-apple-system,system-ui,sans-serif}
body{display:grid;place-items:center}
.c{text-align:center}
h1{font:400 72px/1 'October Crow','Bahnschrift',sans-serif;letter-spacing:.02em;margin:0;text-transform:uppercase}
p{color:#a09fa8;margin:14px 0 0}
.o{display:flex;gap:6px;justify-content:center;height:46px;align-items:flex-end;margin-bottom:22px}
.o i{width:7px;background:#5ee08a;border-radius:3px;animation:a 1s ease-in-out infinite alternate}
@keyframes a{from{height:8px}to{height:46px}}
</style></head><body><div class="c"><div class="o">""" + "".join(
    f'<i style="animation-delay:{k * 0.09:.2f}s"></i>' for k in range(11)) + """</div>
<h1>Weddell Studio</h1><p>Abriendo el estudio…</p></div></body></html>"""


def error_html(msg):
    return PORTADA.split("<body>")[0] + f"""<body><div class="c"><h1>Weddell Studio</h1>
<p>No se pudo abrir: {msg}</p><p>El detalle está en salidas/registro.txt</p></div></body></html>"""


def arrancar(ventana):
    try:
        import app
        url = app.lanzar(prevent_thread_lock=True, inbrowser=False)
        ventana.load_url(url)
    except Exception as e:
        traceback.print_exc()
        ventana.load_html(error_html(type(e).__name__))


ventana = webview.create_window("Weddell Studio", html=PORTADA, width=1320, height=900,
                                min_size=(820, 620), background_color="#0c0c0f")
# En Linux la ventana usa Qt (se instala con pywebview[qt])
webview.start(arrancar, ventana, gui="qt" if sys.platform.startswith("linux") else None)
os._exit(0)
