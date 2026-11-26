Unicode true
RequestExecutionLevel user
ManifestDPIAware true

!define APP_NAME "MyCleaner"
!define APP_PUBLISHER "Matías Figueroa"
!define APP_URL "https://github.com/matfigueroac/MyCleaner"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MyCleaner"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\MyCleaner"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
Icon "..\assets\mycleaner.ico"
UninstallIcon "..\assets\mycleaner.ico"
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Instalador de MyCleaner para Windows x64"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Matías Figueroa (MIT)"

!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Instalar ${APP_NAME} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Instala o actualiza ${APP_NAME} para tu cuenta de Windows. Tus ajustes, exclusiones e historial se conservarán.$\r$\n$\r$\nNo requiere permisos de administrador."
!define MUI_FINISHPAGE_RUN "$INSTDIR\mycleaner.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir ${APP_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SpanishInternational"
!insertmacro MUI_LANGUAGE "English"

Function WaitForAppExit
    ; Wait up to 10 seconds if mycleaner.exe is currently shutting down (e.g. in-app auto-update)
    StrCpy $R0 0
    ${DoWhile} $R0 < 40
        IfFileExists "$INSTDIR\mycleaner.exe" 0 done_wait
        ClearErrors
        FileOpen $R1 "$INSTDIR\mycleaner.exe" a
        ${IfNot} ${Errors}
            FileClose $R1
            Goto done_wait
        ${EndIf}
        Sleep 250
        IntOp $R0 $R0 + 1
    ${Loop}

    IfSilent silent_busy
    MessageBox MB_ICONSTOP|MB_OK "MyCleaner sigue en ejecución. Cierra la aplicación y vuelve a ejecutar el instalador." /SD IDOK
    silent_busy:
    SetErrorLevel 2
    Abort

    done_wait:
FunctionEnd

Section "MyCleaner" SecMain
    ${IfNot} ${RunningX64}
        IfSilent +2
        MessageBox MB_ICONSTOP "MyCleaner necesita Windows de 64 bits (x64)." /SD IDOK
        SetErrorLevel 1
        Abort
    ${EndIf}

    Call WaitForAppExit

    SetOutPath "$INSTDIR"
    File "${RELEASE}\mycleaner.exe"
    File "${RELEASE}\mycleaner-cli.exe"
!ifdef INCLUDE_WEBVIEW2_LOADER
    File "${RELEASE}\WebView2Loader.dll"
!endif
!ifdef INCLUDE_LIBUNWIND
    File "${RELEASE}\libunwind.dll"
!endif
    File "..\assets\mycleaner.ico"

    ; Remove legacy PowerShell uninstall script if upgrading from v0.2.x
    Delete "$INSTDIR\uninstall.ps1"

    WriteUninstaller "$INSTDIR\Uninstall.exe"

    ; Shortcuts (Start Menu & Desktop)
    CreateShortcut "$SMPROGRAMS\MyCleaner.lnk" "$INSTDIR\mycleaner.exe" "" "$INSTDIR\mycleaner.exe" 0 "" "" "MyCleaner para Windows"
    CreateShortcut "$DESKTOP\MyCleaner.lnk" "$INSTDIR\mycleaner.exe" "" "$INSTDIR\mycleaner.exe" 0 "" "" "MyCleaner para Windows"

    ; Add/Remove Programs metadata
    ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
    IntFmt $0 "0x%08X" $0

    WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
    WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
    WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "${APP_URL}"
    WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\mycleaner.exe,0"
    WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
    WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"

    ; Relaunch automatically when invoked by in-app updater with /LAUNCH
    ${GetParameters} $R2
    ClearErrors
    ${GetOptions} $R2 "/LAUNCH" $R3
    ${IfNot} ${Errors}
        Exec '"$INSTDIR\mycleaner.exe"'
    ${EndIf}
SectionEnd

Section "Uninstall"
    ; Ensure MyCleaner is not locked before uninstalling
    IfFileExists "$INSTDIR\mycleaner.exe" 0 proceed_uninst
    ClearErrors
    FileOpen $R1 "$INSTDIR\mycleaner.exe" a
    ${If} ${Errors}
        IfSilent +2
        MessageBox MB_ICONSTOP|MB_OK "Cierra MyCleaner antes de desinstalar." /SD IDOK
        SetErrorLevel 2
        Abort
    ${EndIf}
    FileClose $R1

    proceed_uninst:
    Delete "$SMPROGRAMS\MyCleaner.lnk"
    Delete "$DESKTOP\MyCleaner.lnk"

    Delete "$INSTDIR\mycleaner.exe"
    Delete "$INSTDIR\mycleaner-cli.exe"
    Delete "$INSTDIR\WebView2Loader.dll"
    Delete "$INSTDIR\libunwind.dll"
    Delete "$INSTDIR\mycleaner.ico"
    Delete "$INSTDIR\uninstall.ps1"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"

    DeleteRegKey HKCU "${UNINST_KEY}"
SectionEnd
