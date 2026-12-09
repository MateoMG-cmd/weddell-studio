; Instalador de Weddell Studio (NSIS). Se compila con: makensis instalador/weddell-studio.nsi
Unicode true
!include "MUI2.nsh"

!define NOMBRE "Weddell Studio"
!define VERSION "1.3.0"
Name "${NOMBRE}"
OutFile "../dist/WeddellStudio-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\WeddellStudio"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Weddell Studio ${VERSION} · código abierto"

!define MUI_ICON "../weddell-studio.ico"
!define MUI_UNICON "../weddell-studio.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Instalar Weddell Studio"
!define MUI_WELCOMEPAGE_TEXT "Texto a voz, clonación de voz, transcripción, doblaje, imágenes y video, en tu computadora.$\r$\n$\r$\nAl terminar de copiar los archivos se abre una ventana que instala Python y los modelos. Descarga unos 3 GB y tarda varios minutos; si tienes tarjeta NVIDIA, también instala el motor local de imágenes y video."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Abrir Weddell Studio"
!define MUI_FINISHPAGE_RUN_FUNCTION Abrir

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "../LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=${LANG_SPANISH} "ProductName" "${NOMBRE}"
VIAddVersionKey /LANG=${LANG_SPANISH} "FileDescription" "Instalador de ${NOMBRE}"
VIAddVersionKey /LANG=${LANG_SPANISH} "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=${LANG_SPANISH} "LegalCopyright" "MIT · Weddell Technologies"

Section "Weddell Studio"
  SetOutPath "$INSTDIR"
  File "../app.py"
  File "../motor_visual.py"
  File "../motor_qwen.py"
  File "../instalar_qwen.bat"
  File "../WeddellStudio.pyw"
  File "../requirements.txt"
  File "../requirements-visual.txt"
  File "../instalar.bat"
  File "../instalar_gpu.bat"
  File "../actualizar.bat"
  File "../iniciar.bat"
  File "../crear_acceso.ps1"
  File "../weddell-studio.ico"
  File "../LICENSE"
  File "../README.md"
  SetOutPath "$INSTDIR\fuentes"
  File "../fuentes/*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WeddellStudio" "DisplayName" "${NOMBRE}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WeddellStudio" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WeddellStudio" "Publisher" "Weddell Technologies"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WeddellStudio" "DisplayIcon" "$INSTDIR\weddell-studio.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WeddellStudio" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WeddellStudio" "NoModify" 1
  ; instala Python, las librerías y crea los accesos directos (ventana visible con el avance)
  ExecWait '"$SYSDIR\cmd.exe" /c ""$INSTDIR\instalar.bat""' $0
  StrCmp $0 0 +2
    MessageBox MB_ICONEXCLAMATION "La instalación de Python o de las librerías no terminó bien. Puedes repetirla abriendo instalar.bat en $INSTDIR."
SectionEnd

Function Abrir
  ExecShell "" "$INSTDIR\.venv\Scripts\pythonw.exe" '"$INSTDIR\WeddellStudio.pyw"'
FunctionEnd

Section "Uninstall"
  Delete "$DESKTOP\Weddell Studio.lnk"
  Delete "$SMPROGRAMS\Weddell Studio.lnk"
  MessageBox MB_YESNO "¿Borrar también tus voces clonadas, tus archivos creados y los modelos descargados?" IDNO solo_programa
    RMDir /r "$INSTDIR"
    Goto fin
  solo_programa:
    RMDir /r "$INSTDIR\.venv"
    RMDir /r "$INSTDIR\.venv-visual"
    RMDir /r "$INSTDIR\.venv-qwen"
    Delete "$INSTDIR\*.py"
    Delete "$INSTDIR\*.pyw"
    Delete "$INSTDIR\*.bat"
    Delete "$INSTDIR\*.ps1"
    Delete "$INSTDIR\*.txt"
    Delete "$INSTDIR\Desinstalar.exe"
  fin:
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WeddellStudio"
SectionEnd
