; Fallback for the x86_64-pc-windows-gnu release on Linux. NSIS 3.11+.
Target amd64-unicode
Unicode true
RequestExecutionLevel user
ManifestDPIAware true
Name "DiskShelf"
OutFile "DiskShelf-0.1.0-preview-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\DiskShelf"
SetCompressor /SOLID lzma
VIProductVersion "0.1.0.0"
VIAddVersionKey "ProductName" "DiskShelf"
VIAddVersionKey "ProductVersion" "0.1.0-preview"
VIAddVersionKey "FileVersion" "0.1.0-preview"
VIAddVersionKey "FileDescription" "DiskShelf Setup"
VIAddVersionKey "LegalCopyright" "DiskShelf contributors"
!include "MUI2.nsh"
!include "FileFunc.nsh"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\DiskShelf"
!define WV "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\DiskShelf.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

LangString NeedsWeb ${LANG_ENGLISH} "Microsoft Edge WebView2 Runtime is required. Connect to the internet and retry Setup."
LangString NeedsWeb ${LANG_SIMPCHINESE} "需要 Microsoft Edge WebView2 运行时。请连接网络后重新安装。"
LangString Conflict ${LANG_ENGLISH} "Uninstall the MSI version first."
LangString Conflict ${LANG_SIMPCHINESE} "请先卸载 MSI 版本。"

Function CheckRuntime
  SetRegView 32
  ReadRegStr $0 HKLM "${WV}" "pv"
  StrCmp $0 "" user
  StrCmp $0 "0.0.0.0" user found
user:
  ReadRegStr $0 HKCU "${WV}" "pv"
  StrCmp $0 "0.0.0.0" 0 found
  StrCpy $0 ""
found:
  SetRegView 64
FunctionEnd

Section "DiskShelf"
  SetShellVarContext current
  SetRegView 64
  ReadRegStr $0 HKCU "Software\DiskShelf\Installer" "MsiVersion"
  StrCmp $0 "" check
  MessageBox MB_ICONSTOP "$(Conflict)" /SD IDOK
  SetErrorLevel 1
  Abort
check:
  Call CheckRuntime
  StrCmp $0 "" 0 ready
  ; Administrative staging in an offline profile. Require an explicit switch
  ; and silent mode. Return 2 after staging if the prerequisite is missing.
  IfSilent 0 bootstrap
  ${GetParameters} $1
  ClearErrors
  ${GetOptions} $1 "/STAGEOFFLINE" $2
  IfErrors bootstrap
  SetErrorLevel 2
  Goto ready
bootstrap:
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "MicrosoftEdgeWebview2Setup.exe"
  ExecWait '"$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" /silent /install' $1
  Call CheckRuntime
  StrCmp $0 "" 0 ready
  MessageBox MB_ICONSTOP "$(NeedsWeb)" /SD IDOK
  SetErrorLevel 1
  Abort
ready:
  SetOutPath "$INSTDIR"
  File "DiskShelf.exe"
  File "WebView2Loader.dll"
  File "LICENSE.txt"
  File "THIRD_PARTY_LICENSES.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortCut "$SMPROGRAMS\DiskShelf.lnk" "$INSTDIR\DiskShelf.exe"
  WriteRegStr HKCU "${ARP}" "DisplayName" "DiskShelf"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "0.1.0-preview"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\DiskShelf.exe"
  WriteRegStr HKCU "${ARP}" "Publisher" "DiskShelf contributors"
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  Delete "$SMPROGRAMS\DiskShelf.lnk"
  Delete "$INSTDIR\DiskShelf.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD_PARTY_LICENSES.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${ARP}"
SectionEnd
