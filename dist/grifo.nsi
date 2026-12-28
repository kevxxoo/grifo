; Grifo — instalador compacto de una sola pantalla (propuesta C, estilo Glint)
; Cristal oscuro, logo de Kevin, barra fina azul agua y un solo botón grande.
; Sin asistente de pasos: pulsar, instalar encima de la versión anterior y abrir.
Unicode True
!ifndef VERSION
  !define VERSION "1.3.15"
!endif
Name "Grifo"
Caption "Grifo ${VERSION}"
OutFile "Grifo_${VERSION}_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Grifo"
; Actualización encima de la anterior: misma carpeta e identificador
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "InstallLocation"
RequestExecutionLevel user
Icon "..\assets\logo-grifo.ico"
UninstallIcon "..\assets\logo-grifo.ico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Grifo"
VIAddVersionKey "FileDescription" "Grifo - control de tráfico por aplicación, gratis"
VIAddVersionKey "FileVersion" "${VERSION}.0"
VIAddVersionKey "CompanyName" "Kevin Vazquez"
VIAddVersionKey "LegalCopyright" "Kevin Vazquez"
SetCompressor /SOLID lzma
BrandingText " "
XPStyle on

!include "nsDialogs.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "WinMessages.nsh"

; --- Paleta propuesta C (azul agua sobre cristal oscuro) ---
!define BG "101218"
!define TXT "F4F6FA"
!define MUTED "9AA7B8"
!define FOOT "6B7686"
!define ACCENT "0EA5E9"
; Colores BGR para mensajes Win32
!define ACCENT_BGR "0xE9A50E"
!define TRACK_BGR "0x362D2A"

Var Dialog
Var IconCtl
Var IconHandle
Var TitleCtl
Var SubCtl
Var BarCtl
Var StatusCtl
Var PctCtl
Var BtnCtl
Var FootCtl
Var FontTitle
Var FontSub
Var FontSmall
Var FontBtn
Var Estado ; 0 = listo para instalar, 1 = instalando, 2 = instalado
Var UiReady

Page custom PaginaC
UninstPage instfiles

Function .onInit
  StrCpy $Estado 0
  StrCpy $UiReady 0
  ; Detectar instalación previa y actualizar ENCIMA, sin desinstalar.
  ; La 1.3.0 no escribía InstallLocation: se busca también por UninstallString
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
  ; Instalación silenciosa (/S): sin pantalla, instalar directo y salir
  ${If} ${Silent}
    Call Instalar
    Quit
  ${EndIf}
FunctionEnd

; Actualiza barra, porcentaje y estado (solo si la pantalla está visible)
Function Progreso
  ; $R0 = porcentaje, $R1 = texto de estado
  ${If} $UiReady == 1
    SendMessage $BarCtl ${PBM_SETPOS} $R0 0
    ${NSD_SetText} $PctCtl "$R0 %"
    ${NSD_SetText} $StatusCtl $R1
    System::Call "user32::UpdateWindow(p $Dialog)"
  ${EndIf}
FunctionEnd

Function PaginaC
  nsDialogs::Create 1018
  Pop $Dialog
  ${If} $Dialog == error
    Abort
  ${EndIf}
  StrCpy $UiReady 1

  ; Ventana compacta 560x600 de cliente, centrada; sin botones del asistente
  GetDlgItem $0 $HWNDPARENT 1
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $HWNDPARENT 2
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $HWNDPARENT 3
  ShowWindow $0 ${SW_HIDE}
  System::Call "user32::GetSystemMetrics(i 0) i .r0"
  System::Call "user32::GetSystemMetrics(i 1) i .r1"
  IntOp $0 $0 - 576
  IntOp $0 $0 / 2
  IntOp $1 $1 - 548
  IntOp $1 $1 / 2
  System::Call "user32::SetWindowPos(p $HWNDPARENT, p 0, i $0, i $1, i 576, i 548, i 0x0004)"
  System::Call "user32::SetWindowPos(p $Dialog, p 0, i 0, i 0, i 560, i 500, i 0x0004)"
  SetCtlColors $Dialog ${TXT} ${BG}

  CreateFont $FontTitle "Segoe UI" 22 700
  CreateFont $FontSub "Segoe UI" 11 400
  CreateFont $FontSmall "Segoe UI" 10 400
  CreateFont $FontBtn "Segoe UI" 13 700

  ; Logo de Kevin (recurso de icono del propio instalador), centrado
  ${NSD_CreateIcon} 232 36 96 96 ""
  Pop $IconCtl
  ${NSD_SetIconFromInstaller} $IconCtl $IconHandle
  SetCtlColors $IconCtl ${TXT} ${BG}

  ${NSD_CreateLabel} 40 152 480 40 "Instalar Grifo"
  Pop $TitleCtl
  SendMessage $TitleCtl ${WM_SETFONT} $FontTitle 1
  SetCtlColors $TitleCtl ${TXT} ${BG}
  ${NSD_AddStyle} $TitleCtl ${SS_CENTER}

  ${NSD_CreateLabel} 40 198 480 52 "Una sola pantalla, sin asistente: pulsa y listo.$\r$\nSe instala encima de la versión anterior."
  Pop $SubCtl
  SendMessage $SubCtl ${WM_SETFONT} $FontSub 1
  SetCtlColors $SubCtl ${MUTED} ${BG}
  ${NSD_AddStyle} $SubCtl ${SS_CENTER}

  ; Barra fina azul agua
  ${NSD_CreateProgressBar} 48 282 464 6 ""
  Pop $BarCtl
  SendMessage $BarCtl ${PBM_SETRANGE32} 0 100
  SendMessage $BarCtl ${PBM_SETPOS} 0 0
  SendMessage $BarCtl ${PBM_SETBARCOLOR} 0 ${ACCENT_BGR}
  SendMessage $BarCtl ${PBM_SETBKCOLOR} 0 ${TRACK_BGR}

  ${NSD_CreateLabel} 48 298 380 22 "Listo para instalar en $INSTDIR"
  Pop $StatusCtl
  SendMessage $StatusCtl ${WM_SETFONT} $FontSmall 1
  SetCtlColors $StatusCtl ${MUTED} ${BG}

  ${NSD_CreateLabel} 432 298 80 22 "0 %"
  Pop $PctCtl
  SendMessage $PctCtl ${WM_SETFONT} $FontSmall 1
  SetCtlColors $PctCtl ${TXT} ${BG}
  ${NSD_AddStyle} $PctCtl ${SS_RIGHT}

  ; Botón grande azul agua (etiqueta clicable: el botón estándar de Windows
  ; no admite color de fondo y rompería la visual de la propuesta C)
  ${NSD_CreateLabel} 48 348 464 56 "Instalar Grifo"
  Pop $BtnCtl
  SendMessage $BtnCtl ${WM_SETFONT} $FontBtn 1
  SetCtlColors $BtnCtl "FFFFFF" ${ACCENT}
  ${NSD_AddStyle} $BtnCtl ${SS_CENTER}|${SS_CENTERIMAGE}|${SS_NOTIFY}
  ${NSD_OnClick} $BtnCtl BotonPrincipal

  ${NSD_CreateLabel} 40 428 480 22 "Versión ${VERSION} · Gratis · Sin telemetría · github.com/kxxqva/grifo"
  Pop $FootCtl
  SendMessage $FootCtl ${WM_SETFONT} $FontSmall 1
  SetCtlColors $FootCtl ${FOOT} ${BG}
  ${NSD_AddStyle} $FootCtl ${SS_CENTER}

  nsDialogs::Show
FunctionEnd

Function BotonPrincipal
  ${If} $Estado == 0
    StrCpy $Estado 1
    ${NSD_SetText} $TitleCtl "Instalando Grifo"
    SetCtlColors $BtnCtl "FFFFFF" ${ACCENT}
    ${NSD_SetText} $BtnCtl "Instalando…"
    Call Instalar
    StrCpy $Estado 2
    ${NSD_SetText} $TitleCtl "Grifo está listo"
    SetCtlColors $BtnCtl "FFFFFF" ${ACCENT}
    ${NSD_SetText} $BtnCtl "Abrir Grifo"
    System::Call "user32::UpdateWindow(p $Dialog)"
  ${ElseIf} $Estado == 2
    Exec '"$INSTDIR\Grifo.exe"'
    Quit
  ${EndIf}
FunctionEnd

Function Instalar
  ; Los ajustes/reglas viven en %USERPROFILE%\.grifo y no se tocan al actualizar.
  StrCpy $R0 8
  StrCpy $R1 "Cerrando Grifo si está abierto…"
  Call Progreso
  nsExec::ExecToLog 'taskkill /IM Grifo.exe /F'
  Sleep 500

  StrCpy $R0 24
  StrCpy $R1 "Preparando $INSTDIR…"
  Call Progreso
  CreateDirectory "$INSTDIR"
  SetOutPath "$INSTDIR"
  Delete "$INSTDIR\Grifo.exe.old"
  IfFileExists "$INSTDIR\Grifo.exe" 0 escribir_nueva
  ; Rename de NSIS NO sobrescribe si el destino existe (ese era el fallo de la
  ; 1.4.0): se aparta la vieja y se escribe la nueva encima con /oname.
  Rename "$INSTDIR\Grifo.exe" "$INSTDIR\Grifo.exe.old"
  escribir_nueva:

  StrCpy $R0 64
  StrCpy $R1 "Reemplazando Grifo.exe…"
  Call Progreso
  File /oname=Grifo.exe "Grifo-portable.exe"
  ; Driver de bajada junto a Grifo.exe (WinDivert firmado, LGPLv3)
  nsExec::ExecToLog 'sc stop WinDivert'
  File /oname=WinDivert.dll "..\native\vendor\windivert\WinDivert.dll"
  File /oname=WinDivert64.sys "..\native\vendor\windivert\WinDivert64.sys"
  File /oname=LICENSE-WinDivert.txt "..\native\vendor\windivert\LICENSE-WinDivert.txt"
  Delete /REBOOTOK "$INSTDIR\Grifo.exe.old"
  Delete "$INSTDIR\Grifo-portable.exe"

  StrCpy $R0 85
  StrCpy $R1 "Creando accesos directos…"
  Call Progreso
  CreateShortcut "$DESKTOP\Grifo.lnk" "$INSTDIR\Grifo.exe" "" "$INSTDIR\Grifo.exe" 0
  CreateDirectory "$SMPROGRAMS\Grifo"
  CreateShortcut "$SMPROGRAMS\Grifo\Grifo.lnk" "$INSTDIR\Grifo.exe" "" "$INSTDIR\Grifo.exe" 0

  StrCpy $R0 95
  StrCpy $R1 "Registrando la instalación…"
  Call Progreso
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "DisplayName" "Grifo"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "Publisher" "Kevin Vazquez"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "DisplayIcon" "$INSTDIR\Grifo.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "UninstallString" "$INSTDIR\uninstall.exe"
  ; Tamaño real en KB: sin EstimatedSize, Windows deja el espacio en blanco
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo" "EstimatedSize" $0

  StrCpy $R0 100
  StrCpy $R1 "Instalado en $INSTDIR"
  Call Progreso
FunctionEnd

Section "Grifo" SecMain
  ; Vía silenciosa (/S): la pantalla C instala desde su botón y nunca llega aquí
  Call Instalar
SectionEnd

Section "Uninstall"
  nsExec::ExecToLog 'taskkill /IM Grifo.exe /F'
  nsExec::ExecToLog 'sc stop WinDivert'
  nsExec::ExecToLog 'sc delete WinDivert'
  Delete "$INSTDIR\Grifo.exe"
  Delete /REBOOTOK "$INSTDIR\WinDivert.dll"
  Delete /REBOOTOK "$INSTDIR\WinDivert64.sys"
  Delete "$INSTDIR\LICENSE-WinDivert.txt"
  Delete "$DESKTOP\Grifo.lnk"
  RMDir /r "$SMPROGRAMS\Grifo"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Grifo"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
