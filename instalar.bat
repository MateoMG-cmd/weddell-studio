@echo off
chcp 65001 >nul
cd /d "%~dp0"
title Weddell Studio - instalacion
echo.
echo  Instalando Weddell Studio. Tarda varios minutos y descarga unos 3 GB.
echo.
set "UV=uv"
where uv >nul 2>nul || (
  echo  Instalando uv, el instalador de Python...
  powershell -ExecutionPolicy Bypass -NoProfile -Command "irm https://astral.sh/uv/install.ps1 | iex" || goto error
  set "UV=%USERPROFILE%\.local\bin\uv.exe"
)
"%UV%" venv --python 3.11 .venv || goto error
"%UV%" pip install -p .venv\Scripts\python.exe -r requirements.txt || goto error
call "%~dp0instalar_gpu.bat" || goto error
powershell -ExecutionPolicy Bypass -NoProfile -File "%~dp0crear_acceso.ps1"
echo.
echo  Listo. Abre Weddell Studio desde el icono del escritorio.
echo.
pause
exit /b 0
:error
echo.
echo  Algo fallo. Toma una captura de esta ventana.
pause
exit /b 1
