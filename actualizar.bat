@echo off
chcp 65001 >nul
cd /d "%~dp0"
title Weddell Studio - actualizar
set "UV=uv"
where uv >nul 2>nul || set "UV=%USERPROFILE%\.local\bin\uv.exe"
echo  Actualizando Weddell Studio...
"%UV%" pip install -p .venv\Scripts\python.exe -r requirements.txt || goto error
call "%~dp0instalar_gpu.bat" || goto error
powershell -ExecutionPolicy Bypass -NoProfile -File "%~dp0crear_acceso.ps1" || goto error
echo  Listo: ya tienes el icono Weddell Studio en el escritorio.
start "" ".venv\Scripts\pythonw.exe" "%~dp0WeddellStudio.pyw"
timeout /t 4 >nul
exit /b 0
:error
echo  Algo fallo. Toma una captura de esta ventana.
pause
exit /b 1
