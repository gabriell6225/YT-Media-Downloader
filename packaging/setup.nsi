Unicode true
RequestExecutionLevel user
SetCompressor zlib
!include "MUI2.nsh"
!include "x64.nsh"
!ifndef BIN
!define BIN "..\src-tauri\target\x86_64-pc-windows-gnu\release"
!endif
Name "YT-Media-Downloader"
OutFile "..\..\YT-Media-Downloader-0.9.10-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\YT-Media-Downloader"
!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"
!define MUI_WELCOMEPAGE_TEXT "O instalador inclui o aplicativo, yt-dlp, FFmpeg, FFprobe e Deno. Requer Windows 10 ou 11 de 64 bits com Microsoft Edge WebView2 Runtime.$\r$\n$\r$\nFeche o YT-Media-Downloader antes de atualizar."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\YT-Media-Downloader.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Este aplicativo requer Windows de 64 bits."
    Abort
  ${EndIf}
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File /oname=YT-Media-Downloader.exe "${BIN}\yt-media-downloader.exe"
  File "${BIN}\WebView2Loader.dll"
  SetOutPath "$INSTDIR\tools"
  File /r "${BIN}\tools\*.*"
  SetOutPath "$INSTDIR\licenses"
  File "..\licenses\*.txt"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\YT-Media-Downloader.lnk" "$INSTDIR\YT-Media-Downloader.exe"
  CreateShortcut "$DESKTOP\YT-Media-Downloader.lnk" "$INSTDIR\YT-Media-Downloader.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\YT-Media-Downloader" "DisplayName" "YT-Media-Downloader"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\YT-Media-Downloader" "DisplayVersion" "0.9.10"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\YT-Media-Downloader" "DisplayIcon" "$INSTDIR\YT-Media-Downloader.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\YT-Media-Downloader" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\YT-Media-Downloader.lnk"
  Delete "$DESKTOP\YT-Media-Downloader.lnk"
  Delete "$INSTDIR\YT-Media-Downloader.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  !include "remove-files.nsh"
  RMDir "$INSTDIR\tools"
  RMDir "$INSTDIR\licenses"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\YT-Media-Downloader"
SectionEnd
