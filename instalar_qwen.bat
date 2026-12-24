@echo off
chcp 65001 >nul
cd /d "%~dp0"
title Weddell Studio - motor de voz Qwen3
echo.
echo  Instalando el motor de voz Qwen3. La primera vez descarga unos 3 GB.
echo  Va en un entorno aparte: no cambia nada de lo que ya tienes.
echo.
set "UV=uv"
where uv >nul 2>nul || set "UV=%USERPROFILE%\.local\bin\uv.exe"
if not exist .venv-qwen\Scripts\python.exe "%UV%" venv --python 3.12 .venv-qwen || goto error
set "IDX=https://download.pytorch.org/whl/cpu"
where nvidia-smi >nul 2>nul && set "IDX=https://download.pytorch.org/whl/cu128"
"%UV%" pip install -p .venv-qwen\Scripts\python.exe torch --index-url %IDX% || goto error
"%UV%" pip install -p .venv-qwen\Scripts\python.exe qwen-tts==0.1.1 soundfile || goto error
echo.
echo  Listo. Cierra y vuelve a abrir Weddell Studio y elige Qwen3 en Texto a voz.
echo.
pause
exit /b 0
:error
echo.
echo  Algo fallo. Toma una captura de esta ventana.
pause
exit /b 1
