; Grifo — instalador con visual propia oscura tipo Glint (MUI2)
Unicode True
!ifndef VERSION
  !define VERSION "1.2.0"
!endif
Name "Grifo"
OutFile "Grifo_${VERSION}_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Grifo"
; Actualizacion encima de la anterior: misma carpeta e identificador
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "InstallLocation"
RequestExecutionLevel user
Icon "..\assets\logo-grifo.ico"
UninstallIcon "..\assets\logo-grifo.ico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Grifo"
VIAddVersionKey "FileDescription" "Grifo - control de trafico por aplicacion, gratis"
VIAddVersionKey "FileVersion" "${VERSION}.0"
VIAddVersionKey "CompanyName" "Kevin Vazquez"
SetCompressor /SOLID lzma
InstProgressFlags smooth colored

!include "MUI2.nsh"
!include "FileFunc.nsh"

; Icono de Kevin en el instalador y desinstalador (MUI pisa el Icon simple si no se define MUI_ICON)
!define MUI_ICON "..\assets\logo-grifo.ico"
!define MUI_UNICON "..\assets\logo-grifo.ico"

; --- Visual oscura tipo Glint, acento azul agua ---
!define MUI_BGCOLOR "141013"
!define MUI_TEXTCOLOR "F4EFF2"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "..\assets\installer-header.bmp"
!define MUI_HEADERIMAGE_RIGHT
!define MUI_WELCOMEFINISHPAGE_BITMAP "..\assets\installer-welcome.bmp"
!define MUI_ABORTWARNING
!define MUI_ABORTWARNING_TEXT "¿Seguro que quieres salir de la instalación de Grifo?"
!define MUI_WELCOMEPAGE_TITLE "Grifo"
!define MUI_WELCOMEPAGE_TEXT "Control de tráfico por aplicación para Windows: velocidades reales en vivo, límites, bloqueo, prioridades y cuotas.$\r$\n$\r$\nGratis, de código abierto y sin telemetría: todo se mide en tu equipo.$\r$\n$\r$\nPulsa Siguiente para instalarlo."
!define MUI_FINISHPAGE_TITLE "Grifo está listo"
!define MUI_FINISHPAGE_TEXT "Ya puedes abrir Grifo. Para medir la velocidad de cada app, ábrelo como administrador cuando te lo pida.$\r$\n$\r$\nGracias por usarlo."
!define MUI_FINISHPAGE_RUN "$INSTDIR\Grifo.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir Grifo ahora"
!define MUI_FINISHPAGE_LINK "github.com/kevxxoo/grifo"
!define MUI_FINISHPAGE_LINK_LOCATION "https://github.com/kevxxoo/grifo"
!define MUI_CUSTOMFUNCTION_GUIINIT GuiInit

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "Spanish"

Function GuiInit
  ; Barra de progreso azul agua (PBM_SETBARCOLOR = 0x0409)
  FindWindow $0 "#32770" "" $HWNDPARENT
  GetDlgItem $1 $HWNDPARENT 1004
  SendMessage $1 0x0409 0 0xE9A50E
FunctionEnd

Function .onInit
  ; Detectar instalacion previa de Grifo y actualizar ENCIMA, sin desinstalar.
  ; La 1.3.0 no escribia InstallLocation: se busca tambien por UninstallString
  ; y por la carpeta por defecto, en HKCU y HKLM.
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "InstallLocation"
  StrCmp $0 "" 0 detectada
  ReadRegStr $0 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "InstallLocation"
  StrCmp $0 "" 0 detectada
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "UninstallString"
  StrCmp $0 "" buscar_carpeta
  ${GetParent} $0 $0
  StrCmp $0 "" buscar_carpeta detectada
  buscar_carpeta:
  IfFileExists "$LOCALAPPDATA\Grifo\Grifo.exe" 0 fin_detectar
  StrCpy $0 "$LOCALAPPDATA\Grifo"
  detectada:
  StrCpy $INSTDIR $0
  fin_detectar:
  ; Cerrar Grifo en ejecucion para reemplazar el .exe en la misma carpeta
  nsExec::ExecToLog 'taskkill /IM Grifo.exe /F'
  Sleep 600
FunctionEnd

Section "Grifo" SecMain
  SetOutPath "$INSTDIR"
  ; Los ajustes/reglas viven en %USERPROFILE%\.grifo y no se tocan al actualizar.
  ; OJO: Rename de NSIS NO sobrescribe si el destino existe (ese era el fallo:
  ; la vieja Grifo.exe quedaba intacta). Se aparta la vieja (renombrar un .exe
  ; en ejecucion si se permite) y se escribe la nueva encima con /oname.
  nsExec::ExecToLog 'taskkill /IM Grifo.exe /F'
  Sleep 400
  Delete "$INSTDIR\Grifo.exe.old"
  IfFileExists "$INSTDIR\Grifo.exe" 0 escribir_nueva
  Rename "$INSTDIR\Grifo.exe" "$INSTDIR\Grifo.exe.old"
  escribir_nueva:
  File /oname=Grifo.exe "Grifo-portable.exe"
  Delete /REBOOTOK "$INSTDIR\Grifo.exe.old"
  Delete "$INSTDIR\Grifo-portable.exe"
  CreateShortcut "$DESKTOP\Grifo.lnk" "$INSTDIR\Grifo.exe" "" "$INSTDIR\Grifo.exe" 0
  CreateDirectory "$SMPROGRAMS\Grifo"
  CreateShortcut "$SMPROGRAMS\Grifo\Grifo.lnk" "$INSTDIR\Grifo.exe" "" "$INSTDIR\Grifo.exe" 0
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "DisplayName" "Grifo"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "Publisher" "Kevin Vazquez"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "DisplayIcon" "$INSTDIR\Grifo.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "UninstallString" "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\Grifo.exe"
  Delete "$DESKTOP\Grifo.lnk"
  RMDir /r "$SMPROGRAMS\Grifo"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Grifo"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
