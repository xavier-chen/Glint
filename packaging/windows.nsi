Unicode True
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\dev.glint.Glint"
Name "Glint ${VERSION}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Glint"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Glint"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Glint Setup"
VIAddVersionKey "LegalCopyright" "Glint contributors"
!define MUI_ICON "Glint.ico"
!define MUI_UNICON "Glint.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Glint.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Glint requires 64-bit Windows."
    Abort
  ${EndIf}
FunctionEnd

Section "Glint"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${INPUT}/Glint.exe"
  File "${INPUT}/Third-party-notices.txt"
  File "Glint.ico"
  File "Readme.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Glint.lnk" "$INSTDIR\Glint.exe" "--settings" "$INSTDIR\Glint.ico"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "Glint"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\Glint.ico"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "URLInfoAbout" "https://github.com/xavier-chen/Glint"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\Glint.exe"
  Delete "$SMPROGRAMS\Glint.lnk"
  Delete "$INSTDIR\Glint.ico"
  Delete "$INSTDIR\Third-party-notices.txt"
  Delete "$INSTDIR\Readme.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNKEY}"
SectionEnd
