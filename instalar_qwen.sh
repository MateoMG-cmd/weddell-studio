#!/usr/bin/env bash
# Instala el motor de voz Qwen3 en un entorno aparte (.venv-qwen). macOS y Linux.
set -euo pipefail
cd "$(dirname "$0")"
UV="$(command -v uv || echo "$HOME/.local/bin/uv")"
echo "  Instalando el motor de voz Qwen3. La primera vez descarga unos 3 GB."
[ -x .venv-qwen/bin/python ] || "$UV" venv --python 3.12 .venv-qwen
if [ "$(uname -s)" = "Linux" ] && ! command -v nvidia-smi >/dev/null; then
  "$UV" pip install -p .venv-qwen/bin/python torch --index-url https://download.pytorch.org/whl/cpu
else
  "$UV" pip install -p .venv-qwen/bin/python torch
fi
"$UV" pip install -p .venv-qwen/bin/python qwen-tts==0.1.1 soundfile
echo "  Listo. Vuelve a abrir Weddell Studio y elige Qwen3 en Texto a voz."
