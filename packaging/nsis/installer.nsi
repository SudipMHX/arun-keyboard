; Standalone Windows NSIS installer for Arun (GPUI Native Edition)
; Per-user installation (no admin elevation required).

!include "MUI2.nsh"
!include "hooks.nsh"

!ifndef VERSION
  !define VERSION "0.2.0"
!endif

!ifndef RELEASE_EXE
  !define RELEASE_EXE "..\..\target\release\arun-desktop.exe"
!endif

!ifndef OUT_FILE
  !define OUT_FILE "..\..\dist-release\ARUN_${VERSION}_x64-setup.exe"
!endif

!define APP_NAME "ARUN"
!define APP_DISPLAY_NAME "Arun - Bangla Keyboard"
!define APP_PUBLISHER "Mahatab Hossen Sudip"
!define APP_EXE_NAME "arun-desktop.exe"
!define UNINSTALL_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"

Name "${APP_DISPLAY_NAME} ${VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\${APP_NAME}"
InstallDirRegKey HKCU "${UNINSTALL_REG_KEY}" "InstallLocation"
RequestExecutionLevel user
Unicode True
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "FileDescription" "${APP_NAME} Installer"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 ${APP_PUBLISHER}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!define MUI_ABORTWARNING
!define MUI_ICON "..\..\assets\icons\arun-icon.ico"
!define MUI_UNICON "..\..\assets\icons\arun-icon.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE_NAME}"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "ARUN Desktop" SecMain
  SectionIn RO
  SetShellVarContext current

  ; Give an upgrading ARUN instance a short window to finish exiting and release file locks.
  IfSilent 0 +2
    Sleep 900

  SetOutPath "$INSTDIR"
  File "/oname=${APP_EXE_NAME}" "${RELEASE_EXE}"
  File "..\..\LICENSE.txt"
  File "..\..\README.md"

  SetOutPath "$INSTDIR\assets\dictionaries"
  File "..\..\assets\dictionaries\Database.db3"
  File "..\..\assets\dictionaries\autodict.dct"
  File "..\..\assets\dictionaries\LICENSE.txt"

  SetOutPath "$INSTDIR\assets\layouts"
  File "..\..\assets\layouts\LICENSE.txt"

  SetOutPath "$INSTDIR\docs"
  File "..\..\docs\SHORTCUTS.md"
  File "..\..\docs\TROUBLESHOOTING.md"

  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE_NAME}" "" "$INSTDIR\${APP_EXE_NAME}" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\uninstall.exe"

  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayName" "${APP_DISPLAY_NAME}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE_NAME},0"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoRepair" 1

  ; Relaunch automatically after a silent /S upgrade triggered from inside ARUN.
  IfSilent 0 +2
    Exec '"$INSTDIR\${APP_EXE_NAME}"'
SectionEnd

Section "Uninstall"
  SetShellVarContext current

  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  Delete "$INSTDIR\${APP_EXE_NAME}"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\uninstall.exe"

  Delete "$INSTDIR\assets\dictionaries\Database.db3"
  Delete "$INSTDIR\assets\dictionaries\autodict.dct"
  Delete "$INSTDIR\assets\dictionaries\LICENSE.txt"
  RMDir "$INSTDIR\assets\dictionaries"

  Delete "$INSTDIR\assets\layouts\LICENSE.txt"
  RMDir "$INSTDIR\assets\layouts"
  RMDir "$INSTDIR\assets"

  Delete "$INSTDIR\docs\SHORTCUTS.md"
  Delete "$INSTDIR\docs\TROUBLESHOOTING.md"
  RMDir "$INSTDIR\docs"

  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_REG_KEY}"
  !insertmacro NSIS_HOOK_POSTUNINSTALL
SectionEnd
