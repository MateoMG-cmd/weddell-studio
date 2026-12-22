#!/usr/bin/env bash
# Instala el motor de voz Qwen3 en un entorno aparte (.venv-qwen). macOS y Linux.
set -euo pipefail
cd "$(dirname "$0")"
UV="$(command -v uv || echo "$HOME/.local/bin/uv")"
echo "  Instalando el motor de voz Qwen3. La primera vez descarga unos 3 GB."
[ -x .venv-qwen/bin/python ] || "$UV" venv --python 3.12 .venv-qwen
SIN_NVIDIA=0
if [ "$(uname -s)" = "Linux" ] && ! command -v nvidia-smi >/dev/null; then SIN_NVIDIA=1; fi
if [ "$SIN_NVIDIA" = 1 ]; then
"$UV" pip install -p .venv-qwen/bin/python "torch==2.11.0" "torchaudio==2.11.0" --index-url https://download.pytorch.org/whl/cpu
else
"$UV" pip install -p .venv-qwen/bin/python torch
fi
"$UV" pip install -p .venv-qwen/bin/python qwen-tts==0.1.1 soundfile
# qwen-tts puede traer un torchaudio de NVIDIA que no carga con torch de CPU: volver al de CPU
if [ "$SIN_NVIDIA" = 1 ]; then
"$UV" pip install -p .venv-qwen/bin/python --index-url https://download.pytorch.org/whl/cpu "torch==2.11.0" "torchaudio==2.11.0"
fi
echo "  Listo. Vuelve a abrir Weddell Studio y elige Qwen3 en Texto a voz."
