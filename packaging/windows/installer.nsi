Target amd64-unicode
Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
SetCompressorDictSize 32

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "WinVer.nsh"
!include "FileFunc.nsh"

Name "Glisse"
BrandingText "Glisse ${VERSION}"
OutFile "${WORK}\${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Glisse"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Glisse"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define MUI_ICON "glisse.ico"
!define MUI_UNICON "glisse.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "sidebar.bmp"
!define MUI_WELCOMEPAGE_TITLE "$(Welcome)"
!define MUI_WELCOMEPAGE_TEXT "$(Description)"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\bin\glisse.exe"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Glisse"
VIAddVersionKey "FileDescription" "Glisse Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Glisse contributors"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "Spanish"

LangString Welcome ${LANG_ENGLISH} "Welcome to Glisse"
LangString Welcome ${LANG_FRENCH} "Bienvenue dans Glisse"
LangString Welcome ${LANG_SPANISH} "Te damos la bienvenida a Glisse"
LangString Description ${LANG_ENGLISH} "Adjust DPI, assign buttons and check your ATK mouse’s battery.$\r$\n$\r$\nGlisse installs for your account only. It uses the Windows HID driver.$\r$\n$\r$\nAfter installation, connect your mouse by cable or plug in the 2.4 GHz receiver."
LangString Description ${LANG_FRENCH} "Réglez les DPI, personnalisez les boutons et suivez la batterie de votre souris ATK.$\r$\n$\r$\nGlisse s’installe uniquement pour votre compte et utilise le pilote HID de Windows.$\r$\n$\r$\nAprès l’installation, branchez votre souris par câble ou connectez le récepteur 2,4 GHz."
LangString Description ${LANG_SPANISH} "Ajusta los DPI, asigna botones y consulta la batería de tu ratón ATK.$\r$\n$\r$\nGlisse se instala solo para tu cuenta y usa el controlador HID de Windows.$\r$\n$\r$\nTras la instalación, conecta el ratón por cable o enchufa el receptor de 2,4 GHz."

LangString Running ${LANG_ENGLISH} "Quit Glisse from the notification area and try again."
LangString Running ${LANG_FRENCH} "Quittez Glisse depuis la zone de notification, puis réessayez."
LangString Running ${LANG_SPANISH} "Cierra Glisse desde el área de notificación e inténtalo de nuevo."
LangString Unsupported ${LANG_ENGLISH} "Glisse requires Windows 10 or later."
LangString Unsupported ${LANG_FRENCH} "Glisse nécessite Windows 10 ou une version plus récente."
LangString Unsupported ${LANG_SPANISH} "Glisse requiere Windows 10 o posterior."

!macro CheckRunning
    System::Call 'kernel32::OpenEventW(i 0x100000, i 0, w "Local\io.github.glisseapp.Glisse.Activate") p.r0'
    ${If} $0 != 0
        System::Call 'kernel32::CloseHandle(p r0)'
        MessageBox MB_OK|MB_ICONEXCLAMATION "$(Running)" /SD IDOK
        SetErrorLevel 1
        Abort
    ${EndIf}
!macroend

Function .onInit
    ${IfNot} ${AtLeastWin10}
        MessageBox MB_OK|MB_ICONSTOP "$(Unsupported)" /SD IDOK
        SetErrorLevel 1
        Abort
    ${EndIf}
    !insertmacro CheckRunning
FunctionEnd

Function un.onInit
    !insertmacro CheckRunning
FunctionEnd

Section "Glisse"
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    File /r "${WORK}\app\*"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    SetOutPath "$INSTDIR\bin"
    CreateShortcut "$SMPROGRAMS\Glisse.lnk" "$INSTDIR\bin\glisse.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Glisse"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\bin\glisse.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
    WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '$\"$INSTDIR\Uninstall.exe$\" /S'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    ReadRegStr $0 HKCU "${RUN_KEY}" "Glisse"
    ${If} $0 == '$\"$INSTDIR\bin\glisse.exe$\" --background'
        DeleteRegValue HKCU "${RUN_KEY}" "Glisse"
    ${EndIf}
    ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
    ${If} $0 == $INSTDIR
        DeleteRegKey HKCU "${UNINSTALL_KEY}"
        Delete "$SMPROGRAMS\Glisse.lnk"
    ${EndIf}
    !include "${WORK}\remove.nsh"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
