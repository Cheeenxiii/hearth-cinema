; Installs the application for the user, without a question, and opens it.
; It takes `PROGRAM`, the directory of the program, `VERSION` and `FILE`, the
; installer to make.

Target amd64-unicode
SetCompressor /SOLID lzma
Name "Hearth Cinema"
OutFile "${FILE}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Hearth Cinema"
Icon hearth-cinema.ico
UninstallIcon hearth-cinema.ico
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow
BrandingText " "
ManifestDPIAware true
ManifestSupportedOS Win10

Page instfiles
UninstPage instfiles
LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\French.nlf"

!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\hearth-cinema"

!include LogicLib.nsh
!include FileFunc.nsh

; Removes the program, which has five seconds to close.
!macro Remove
  nsExec::Exec 'taskkill /im hearth-cinema.exe'
  Pop $0
  ${ForEach} $1 1 25 + 1
    ClearErrors
    Delete "$INSTDIR\hearth-cinema.exe"
    ${IfNot} ${Errors}
      ${ExitFor}
    ${EndIf}
    Sleep 200
  ${Next}
  ${If} ${Errors}
    nsExec::Exec 'taskkill /f /im hearth-cinema.exe'
    Pop $0
  ${EndIf}
  RMDir /r "$INSTDIR"
!macroend

Section
  !insertmacro Remove
  SetOutPath "$INSTDIR"
  File /r "${PROGRAM}/*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Hearth Cinema.lnk" "$INSTDIR\hearth-cinema.exe"

  WriteRegStr HKCU "${KEY}" DisplayName "Hearth Cinema"
  WriteRegStr HKCU "${KEY}" DisplayVersion "${VERSION}"
  WriteRegStr HKCU "${KEY}" DisplayIcon "$INSTDIR\hearth-cinema.exe"
  WriteRegStr HKCU "${KEY}" UninstallString '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${KEY}" QuietUninstallString '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" NoModify 1
  WriteRegDWORD HKCU "${KEY}" NoRepair 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" EstimatedSize $0

  ${IfNot} ${Silent}
    Exec '"$INSTDIR\hearth-cinema.exe"'
  ${EndIf}
SectionEnd

Section Uninstall
  !insertmacro Remove
  ; The films copied from a server take much of the disk.
  RMDir /r "$LOCALAPPDATA\hearth-cinema"
  Delete "$SMPROGRAMS\Hearth Cinema.lnk"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
