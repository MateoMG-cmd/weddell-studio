#!/usr/bin/env bash
# Lo llaman instalar.sh y actualizar.sh. Solo hace algo en Linux con tarjeta NVIDIA.
# En Mac la voz usa el chip de Apple con el PyTorch normal, y no hay motor local de imágenes y video.
set -euo pipefail
cd "$(dirname "$0")"
UV="${UV:-uv}"

[ "$(uname -s)" = "Linux" ] || exit 0
command -v nvidia-smi >/dev/null || exit 0

TV="2.6.0"; CU="cu124"; CUV="cu126"
if nvidia-smi --query-gpu=name --format=csv,noheader | grep -qi "RTX 50"; then
  TV="2.7.1"; CU="cu128"; CUV="cu128"
fi

echo
echo "  Tarjeta NVIDIA detectada."
if ! .venv/bin/python -c "import torch,sys; sys.exit(0 if torch.__version__.startswith('$TV') and torch.version.cuda else 1)" 2>/dev/null; then
  echo "  Instalando la versión de PyTorch para tu tarjeta..."
  "$UV" pip install -p .venv/bin/python --no-deps --reinstall-package torch --reinstall-package torchaudio \
    "torch==$TV" "torchaudio==$TV" --index-url "https://download.pytorch.org/whl/$CU"
fi

echo "  Instalando el motor local de imágenes y video para tu tarjeta..."
[ -x .venv-visual/bin/python ] || "$UV" venv --python 3.11 .venv-visual
"$UV" pip install -p .venv-visual/bin/python "torch==2.7.1" --index-url "https://download.pytorch.org/whl/$CUV"
"$UV" pip install -p .venv-visual/bin/python -r requirements-visual.txt
