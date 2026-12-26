; The installer players get, and it keeps the plain name: one file, run it, hexlite is on the PC.
; It is the same exe, compressed, about 9 MB instead of 26, which is how it fits where a website file
; may not. It asks once whether hexlite should start with Windows, offers the folder, and gives what a
; loose file never had: a Start menu entry, a place in Windows' apps list, a real uninstaller, and an
; update that can replace a running hexlite.
;   makensis /DPRODUCT_VERSION=0.2.0 /DAPPEXE=<hexlite.exe> /DOUTDIR=<where to write> tools/hexlite.nsi
Unicode true
SetCompressor /SOLID lzma
; This account only, and no administrator prompt: an unsigned program that asks for admin looks worse.
RequestExecutionLevel user

!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef PRODUCT_VERSION
  !define PRODUCT_VERSION "0.0.0"
!endif
; makensis runs in this folder, so the build's copy is two up. release.yml passes the real paths.
!ifndef APPEXE
  !define APPEXE "..\target\release\hexlite.exe"
!endif
!ifndef OUTDIR
  !define OUTDIR "..\target\dist"
!endif

!define APP "hexlite"
!define APPS "Software\${APP}"
!define LIST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APP}"
OutFile "${OUTDIR}\hexlite.exe"
InstallDir "$LOCALAPPDATA\${APP}"
; The folder the player picked last time, so an update lands where they put it and /S upgrades work.
InstallDirRegKey HKCU "${APPS}" "InstallDir"
BrandingText "${APP} ${PRODUCT_VERSION}"

!define MUI_ABORTWARNING
!define MUI_DIRECTORYPAGE_TEXT_TOP "${APP} installs for this Windows account only, so it never asks to be an administrator. Pick a folder you can write in; the one it starts with always works."
!define MUI_FINISHPAGE_RUN "$INSTDIR\hexlite.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--tray"
!define MUI_FINISHPAGE_RUN_TEXT "Keep ${APP} ready in the tray"

!insertmacro MUI_PAGE_WELCOME
; The one question, asked once: the box is unticked unless the player asks for it.
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "hexlite" SecApp
  ; A copy running from an old folder holds the file and keeps its path in Windows' startup list.
  ; This only ever names our own program, and stops nothing when none is running.
  nsExec::Exec 'taskkill /F /IM hexlite.exe'
  Pop $0

  SetOutPath "$INSTDIR"
  File "${APPEXE}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS"
  CreateShortcut "$SMPROGRAMS\hexlite.lnk" "$INSTDIR\hexlite.exe" "--open" "$INSTDIR\hexlite.exe" 0

  WriteRegStr HKCU "${APPS}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${LIST}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${LIST}" "DisplayVersion" "${PRODUCT_VERSION}"
  WriteRegStr HKCU "${LIST}" "DisplayIcon" '"$INSTDIR\hexlite.exe"'
  WriteRegStr HKCU "${LIST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${LIST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${LIST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${LIST}" "NoModify" 1
  WriteRegDWORD HKCU "${LIST}" "NoRepair" 1
SectionEnd

; Off unless the player ticks it: an unsigned program that adds itself to startup without a click
; looks like malware, to players and to antivirus. The app's own switch in Settings does the same job
; later, and repairs this entry if the exe ever moves.
Section /o "Start with Windows" SecAutostart
  WriteRegStr HKCU "${RUN}" "${APP}" '"$INSTDIR\hexlite.exe" --tray'
SectionEnd

; An update must not silently turn the player's choice off, so the box starts as it was left.
Function .onInit
  ReadRegStr $0 HKCU "${RUN}" "${APP}"
  ${If} $0 != ""
    SectionSetFlags ${SecAutostart} 1
  ${EndIf}
FunctionEnd

; Unticking the box takes the startup entry back again, which no section above does on its own.
Function .onInstSuccess
  ${IfNot} ${SectionIsSelected} ${SecAutostart}
    DeleteRegValue HKCU "${RUN}" "${APP}"
  ${EndIf}
FunctionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "hexlite itself, in the folder you pick."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAutostart} "Starts in the tray when Windows does, and waits there for League."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ; The window or the tray copy holds the file, so it goes first. Our own program only.
  nsExec::Exec 'taskkill /F /IM hexlite.exe'
  Pop $0

  ; hexlite starts with Windows only if the player asked for that: take it back either way.
  DeleteRegValue HKCU "${RUN}" "${APP}"
  Delete "$SMPROGRAMS\hexlite.lnk"
  ; The builds, the pictures, the settings, and any report that was never sent.
  RMDir /r "$LOCALAPPDATA\hexlite"
  DeleteRegKey HKCU "${APPS}"
  DeleteRegKey HKCU "${LIST}"

  ; Windows locks the program that runs, and this one runs from the folder it has to empty. A copy in
  ; Temp does the last two lines once this has gone, and leaves the folder clean.
  ${If} $EXEDIR == $INSTDIR
    CopyFiles /SILENT "$INSTDIR\Uninstall.exe" "$TEMP\hexlite-uninstall.exe"
    Exec '"$TEMP\hexlite-uninstall.exe" _?=$INSTDIR'
    Quit
  ${EndIf}
  Delete "$INSTDIR\hexlite.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
