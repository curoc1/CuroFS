Unicode true
!include "x64.nsh"
!include "LogicLib.nsh"
Name "CuroFS"
OutFile "..\artifacts\CuroFS-Setup-v2.0.0-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\CuroFS"
RequestExecutionLevel user
Icon "CuroFS.ico"
UninstallIcon "CuroFS.ico"
VIProductVersion "2.0.0.0"
VIAddVersionKey "ProductName" "CuroFS"
VIAddVersionKey "FileDescription" "CuroFS Kurulum"
VIAddVersionKey "LegalCopyright" "CurocX"
VIAddVersionKey "FileVersion" "2.0.0"
SetCompressor /SOLID zlib

AutoCloseWindow true
ShowInstDetails nevershow
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Turkish.nlf"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\CuroFS"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"

!macro checkApp
    System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\CuroFS.Desktop") p.r0'
    StrCmp $0 0 +4
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_ICONSTOP "Önce sistem tepsisinden CuroFS uygulamasını kapat." /SD IDOK
    Abort
!macroend

Section
    ${IfNot} ${RunningX64}
        MessageBox MB_ICONSTOP "64 bit Windows gerekiyor." /SD IDOK
        Abort
    ${EndIf}
    !insertmacro checkApp
    IfFileExists "$PROGRAMFILES32\WinFsp\bin\winfsp-x64.dll" installed
    MessageBox MB_YESNO|MB_ICONQUESTION "Windows diski için WinFsp gerekiyor. Resmi GitHub sürümü indirilip kurulacak. Windows yönetici onayı isteyebilir. Devam edilsin mi?" /SD IDNO IDYES getdriver
    Abort
getdriver:
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File "..\artifacts\publish-v2\CuroFS.exe"
    DetailPrint "WinFsp indiriliyor ve doğrulanıyor..."
    ExecWait '"$PLUGINSDIR\CuroFS.exe" --install-winfsp' $0
    StrCmp $0 3010 reboot
    StrCmp $0 0 0 failed
    IfFileExists "$PROGRAMFILES32\WinFsp\bin\winfsp-x64.dll" installed failed
reboot:
    MessageBox MB_ICONINFORMATION "WinFsp yeniden başlatma gerektiriyor. Bilgisayarı uygun zamanda yeniden başlatıp kurulumu tekrar aç." /SD IDOK
    Abort
failed:
    MessageBox MB_ICONSTOP "WinFsp kurulamadı. Ağ bağlantısını ve yönetici onayını kontrol et." /SD IDOK
    Abort
installed:
    SetOutPath "$INSTDIR"
    File "..\artifacts\publish-v2\CuroFS.exe"
    File "..\artifacts\publish-v2\curofs-cli.exe"
    File "..\artifacts\publish-v2\rclone.exe"
    File "..\artifacts\publish-v2\THIRD-PARTY.txt"
    CreateShortcut "$SMPROGRAMS\CuroFS.lnk" "$INSTDIR\CuroFS.exe"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    ReadRegStr $0 HKCU "${ARP}" "DisplayName"
    StrCmp $0 "CuroFS" 0 writeRun
    ReadRegStr $1 HKCU "${RUN}" "CuroFS"
    StrCmp $1 "" afterRun
writeRun:
    WriteRegStr HKCU "${RUN}" "CuroFS" '"$INSTDIR\CuroFS.exe" --startup'
afterRun:
    WriteRegStr HKCU "${ARP}" "DisplayName" "CuroFS"
    WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\CuroFS.exe"
    WriteRegStr HKCU "${ARP}" "DisplayVersion" "2.0.0"
    WriteRegStr HKCU "${ARP}" "Publisher" "CurocX"
    WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    IfSilent +2
    Exec '"$INSTDIR\CuroFS.exe"'
SectionEnd

Section "Uninstall"
    !insertmacro checkApp
    Delete "$SMPROGRAMS\CuroFS.lnk"
    DeleteRegValue HKCU "${RUN}" "CuroFS"
    DeleteRegKey HKCU "${ARP}"
    Delete "$INSTDIR\CuroFS.exe"
    Delete "$INSTDIR\curofs-cli.exe"
    Delete "$INSTDIR\rclone.exe"
    Delete "$INSTDIR\THIRD-PARTY.txt"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
