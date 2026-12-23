; Instalador de Tiza para Windows. Se instala para el usuario actual, sin permisos de administrador.
; makensis /DVERSION=1.1.0 /DPROGRAMA=C:\ruta\tiza.exe /DSALE=C:\ruta\Tiza_1.1.0_x64-setup.exe tiza.nsi
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"
!define CLAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\Tiza"

Name "Tiza"
BrandingText " "
OutFile "${SALE}"
InstallDir "$LOCALAPPDATA\Tiza"
InstallDirRegKey HKCU "Software\Tiza" "carpeta"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Tiza"
VIAddVersionKey "FileDescription" "Tiza"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "LorGIOO"

!define MUI_ICON "..\app\assets\app-icon\icono.ico"
!define MUI_UNICON "..\app\assets\app-icon\icono.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION abre
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(ESCRITORIO)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION escritorio
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SpanishInternational"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "English"
!macro texto n es en
  LangString ${n} ${LANG_SPANISHINTERNATIONAL} "${es}"
  LangString ${n} ${LANG_SPANISH} "${es}"
  LangString ${n} ${LANG_ENGLISH} "${en}"
!macroend
!insertmacro texto ESCRITORIO "Poner un icono en el escritorio" "Put an icon on the desktop"
!insertmacro texto ABIERTA "Tiza está abierta. Guarda tu trabajo, ciérrala y pulsa Reintentar." "Tiza is open. Save your work, close it and press Retry."
!insertmacro texto BITS "Tiza necesita Windows de 64 bits." "Tiza needs 64-bit Windows."
!insertmacro texto PIZARRA "Pizarra de Tiza" "Tiza whiteboard"

; Un programa abierto no se puede sustituir: se espera a que se cierre, sin cerrarlo por la fuerza.
!macro espera un
Function ${un}cerrada
  otra:
  IfFileExists "$INSTDIR\Tiza.exe" 0 libre
  ClearErrors
  FileOpen $0 "$INSTDIR\Tiza.exe" a
  IfErrors 0 cierra
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ABIERTA)" /SD IDCANCEL IDRETRY otra
  SetErrorLevel 2
  Quit
  cierra:
  FileClose $0
  libre:
FunctionEnd
!macroend
!insertmacro espera ""
!insertmacro espera "un."

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "$(BITS)" /SD IDOK
    Quit
  ${EndIf}
FunctionEnd
Function abre
  ExecShell "" "$INSTDIR\Tiza.exe"
FunctionEnd
Function escritorio
  CreateShortcut "$DESKTOP\Tiza.lnk" "$INSTDIR\Tiza.exe"
FunctionEnd

Section
  Call cerrada
  SetOutPath "$INSTDIR"
  File "/oname=Tiza.exe" "${PROGRAMA}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Tiza.lnk" "$INSTDIR\Tiza.exe"
  WriteRegStr HKCU "Software\Tiza" "carpeta" "$INSTDIR"
  ; Doble clic en un .tiza.
  WriteRegStr HKCU "Software\Classes\.tiza" "" "Tiza.Pizarra"
  WriteRegStr HKCU "Software\Classes\Tiza.Pizarra" "" "$(PIZARRA)"
  WriteRegStr HKCU "Software\Classes\Tiza.Pizarra\DefaultIcon" "" "$INSTDIR\Tiza.exe,0"
  WriteRegStr HKCU "Software\Classes\Tiza.Pizarra\shell\open\command" "" '"$INSTDIR\Tiza.exe" "%1"'
  ; Aplicaciones instaladas.
  WriteRegStr HKCU "${CLAVE}" "DisplayName" "Tiza"
  WriteRegStr HKCU "${CLAVE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${CLAVE}" "Publisher" "LorGIOO"
  WriteRegStr HKCU "${CLAVE}" "DisplayIcon" "$INSTDIR\Tiza.exe"
  WriteRegStr HKCU "${CLAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CLAVE}" "URLInfoAbout" "https://github.com/LorGIOO/Tiza"
  WriteRegStr HKCU "${CLAVE}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${CLAVE}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${CLAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CLAVE}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${CLAVE}" "EstimatedSize" $0
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

; Las pizarras y los ajustes (%APPDATA%\Tiza) se quedan.
Section "Uninstall"
  Call un.cerrada
  Delete "$INSTDIR\Tiza.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Tiza.lnk"
  Delete "$DESKTOP\Tiza.lnk"
  ReadRegStr $0 HKCU "Software\Classes\.tiza" ""
  ${If} $0 == "Tiza.Pizarra"
    DeleteRegKey HKCU "Software\Classes\.tiza"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\Tiza.Pizarra"
  DeleteRegKey HKCU "Software\Tiza"
  DeleteRegKey HKCU "${CLAVE}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
