; Instalador de teste do protótipo, só para medir o tamanho (etapa 1 do plano).
; Mesma ferramenta e mesma compressão que o Tauri usa por padrão no Windows.
; Antes: cargo build --release. Depois: makensis /INPUTCHARSET UTF8 installer.nsi

Unicode true
SetCompressor /SOLID lzma

!define NAME "Wave Tech (protótipo Slint)"
!define PROGRAM "prototype-slint.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\WaveTechPrototypeSlint"

Name "${NAME}"
OutFile "target\release\prototype-slint-setup.exe"
; Instala só para quem está usando, sem pedir senha de administrador.
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\WaveTechPrototypeSlint"

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

LoadLanguageFile "${NSISDIR}\Contrib\Language files\PortugueseBR.nlf"

Section
    SetOutPath "$INSTDIR"
    File "target\release\${PROGRAM}"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${PROGRAM}"

    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\${PROGRAM}"
    Delete "$INSTDIR\uninstall.exe"
    ; Só apaga a pasta se ela ficou vazia.
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\${NAME}.lnk"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
