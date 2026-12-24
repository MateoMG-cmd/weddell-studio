@echo off
rem Lo llaman instalar.bat y actualizar.bat. Necesita la variable UV.
where nvidia-smi >nul 2>nul || exit /b 0
set "CU=cu124"
set "TV=2.6.0"
set "CUV=cu126"
nvidia-smi --query-gpu=name --format=csv,noheader | findstr /i /c:"RTX 50" >nul && set "CU=cu128" && set "TV=2.7.1" && set "CUV=cu128"
echo.
echo  Tarjeta NVIDIA detectada.
.venv\Scripts\python.exe -c "import torch,sys; sys.exit(0 if torch.__version__.startswith('%TV%') and torch.version.cuda else 1)" 2>nul && goto visual
echo  Instalando la version de PyTorch para GPU...
"%UV%" pip install -p .venv\Scripts\python.exe --no-deps --reinstall-package torch --reinstall-package torchaudio torch==%TV% torchaudio==%TV% --index-url https://download.pytorch.org/whl/%CU% || exit /b 1
echo.
:visual
echo  Instalando el motor local de imagenes y video para tu tarjeta...
if not exist .venv-visual\Scripts\python.exe "%UV%" venv --python 3.11 .venv-visual || exit /b 1
"%UV%" pip install -p .venv-visual\Scripts\python.exe torch==2.7.1 --index-url https://download.pytorch.org/whl/%CUV% || exit /b 1
"%UV%" pip install -p .venv-visual\Scripts\python.exe -r requirements-visual.txt || exit /b 1
exit /b 0
