; Per-user installer: makensis -DVERSION=2.0.0 -DROOT=<repository> -DOUT=<file> mediabot.nsi
; Folder and registry keys are those of version 1, so installing over it is an update.
Unicode true
SetCompressor /SOLID lzma
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!define KEY "Software\mediabot\MediaBot"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\MediaBot"
!define SITE "https://github.com/madarlevi/MediaBot"

Name "MediaBot"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\MediaBot"
InstallDirRegKey HKCU "${KEY}" ""
RequestExecutionLevel user
ManifestDPIAware true
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "MediaBot"
VIAddVersionKey FileDescription "MediaBot Setup"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey LegalCopyright "GPL-3.0-or-later"

!define MUI_ICON "${ROOT}\assets\icon.ico"
!define MUI_UNICON "${ROOT}\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_LANGDLL_REGISTRY_ROOT HKCU
!define MUI_LANGDLL_REGISTRY_KEY "${KEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"
!define MUI_FINISHPAGE_RUN "$INSTDIR\mediabot.exe"
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(DesktopIcon)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION AddDesktopIcon
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${ROOT}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Hungarian"
LangString DesktopIcon ${LANG_ENGLISH} "Create a desktop shortcut"
LangString DesktopIcon ${LANG_HUNGARIAN} "Parancsikon az asztalra"
LangString Running ${LANG_ENGLISH} "MediaBot is running. Close it, then try again."
LangString Running ${LANG_HUNGARIAN} "A MediaBot éppen fut. Zárd be, majd próbáld újra."

Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd
Function un.onInit
  !insertmacro MUI_UNGETLANGUAGE
FunctionEnd
Function AddDesktopIcon
  CreateShortcut "$DESKTOP\MediaBot.lnk" "$INSTDIR\mediabot.exe"
FunctionEnd

; a program file that is in use cannot be opened for writing
!macro WAIT_CLOSED
  ${DoWhile} ${FileExists} "$INSTDIR\mediabot.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\mediabot.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Running)" /SD IDCANCEL IDRETRY +3
    SetErrorLevel 3
    Abort
  ${Loop}
!macroend

Section
  !insertmacro WAIT_CLOSED
  SetOutPath "$INSTDIR"
  File "${ROOT}\target\release\mediabot.exe"
  File /oname=LICENSE.txt "${ROOT}\LICENSE"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\MediaBot.lnk" "$INSTDIR\mediabot.exe"
  WriteRegStr HKCU "${KEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "MediaBot"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" '"$INSTDIR\mediabot.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "MediaBot"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" '"$INSTDIR"'
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "${UNINSTALL}" "URLInfoAbout" "${SITE}"
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

; settings, history and stored keys stay
Section Uninstall
  !insertmacro WAIT_CLOSED
  Delete "$INSTDIR\mediabot.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\MediaBot.lnk"
  Delete "$DESKTOP\MediaBot.lnk"
  DeleteRegKey HKCU "${UNINSTALL}"
  DeleteRegKey HKCU "${KEY}"
  DeleteRegKey /ifempty HKCU "Software\mediabot"
SectionEnd
