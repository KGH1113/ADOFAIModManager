Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "Win\COM.nsh"
!define PRODUCT "ADOFAI Mod Manager"
!define EXE "adofai-mod-manager.exe"
!ifdef TEST_ROOT
  ; Test-only namespace. The harness never writes to AMM's keys, shell
  ; associations, desktop or Start menu, even on an existing install.
  !define KEY "Software\${TEST_ID}\Product"
  !define UNINST "Software\${TEST_ID}\Uninstall"
  !define CLASSES "Software\${TEST_ID}\Classes"
  !define MENU "${TEST_ROOT}\Menu.lnk"
  !define DESKTOP_LINK "${TEST_ROOT}\Desktop.lnk"
  !define DEFAULT_DIR "${TEST_ROOT}\Default"
  !define UPDATE_TEMP "${TEST_ROOT}\updates"
  !define CACHE_BASE "${TEST_ROOT}\LocalAppData"
!else
!define KEY "Software\kgh\${PRODUCT}"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"
!define CLASSES "Software\Classes"
!define MENU "$SMPROGRAMS\${PRODUCT}.lnk"
!define DESKTOP_LINK "$DESKTOP\${PRODUCT}.lnk"
!define DEFAULT_DIR "$LOCALAPPDATA\${PRODUCT}"
!define UPDATE_TEMP "$TEMP"
!define CACHE_BASE "$LOCALAPPDATA"
!endif
!define APP_CACHE "${CACHE_BASE}\com.kgh.ADOFAIModManager"
!define PROGID "UMM Mod Archive"
!define MUI_ICON "${FILES}\AMM.ico"
!define MUI_UNICON "${FILES}\AMM.ico"
!define MUI_LANGDLL_REGISTRY_ROOT HKCU
!define MUI_LANGDLL_REGISTRY_KEY "${KEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"

Name "${PRODUCT}"
OutFile "${OUTPUT}"
InstallDir "${DEFAULT_DIR}"
InstallDirRegKey HKCU "${KEY}" ""
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "FileDescription" "${PRODUCT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "kgh"
Var Passive
Var Relaunch
Var Arguments
Var Stage
Var Recovery
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipPassive
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!ifndef TEST_ROOT
  !insertmacro MUI_UNPAGE_CONFIRM
!endif
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Korean"
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

Function SkipPassive
  StrCmp $Passive 1 0 +2
    Abort
FunctionEnd

Function .onInit
  SetShellVarContext current
  ${GetParameters} $0
  ; Tauri puts /ARGS last. Keep its original quoting and never interpret
  ; switches in forwarded file names as installer flags.
  StrCpy $1 0
  scan:
    StrCpy $2 $0 5 $1
    StrCmp $2 "" flags
    StrCmp $2 "/ARGS" forward
    IntOp $1 $1 + 1
    Goto scan
  forward:
    IntOp $2 $1 + 5
    StrCpy $Arguments $0 "" $2
    StrCpy $0 $0 $1
  flags:
    ClearErrors
    ${GetOptions} $0 "/P" $1
    IfErrors +2
      StrCpy $Passive 1
    ClearErrors
    ${GetOptions} $0 "/UPDATE" $1
    IfErrors +2
      StrCpy $Passive 1
    ClearErrors
    ${GetOptions} $0 "/R" $1
    IfErrors +2
      StrCpy $Relaunch 1
    ClearErrors
    ${If} $Passive == 1
    ${OrIf} ${Silent}
      SetAutoClose true
      ; A silent Tauri installation may have no language value. Never let
      ; the failed optional read poison a subsequent file operation.
      ReadRegStr $1 HKCU "${KEY}" "Installer Language"
      ${If} $1 != "${LANG_KOREAN}"
      ${AndIf} $1 != "${LANG_ENGLISH}"
      ${AndIf} $1 != "${LANG_SIMPCHINESE}"
        System::Call 'kernel32::GetUserDefaultUILanguage() i.r1'
        ${If} $1 != "${LANG_KOREAN}"
        ${AndIf} $1 != "${LANG_SIMPCHINESE}"
          StrCpy $1 "${LANG_ENGLISH}"
        ${EndIf}
      ${EndIf}
      StrCpy $LANGUAGE $1
    ${Else}
      !insertmacro MUI_LANGDLL_DISPLAY
    ${EndIf}
    ClearErrors
FunctionEnd

; The Tauri caller supplies no pid. Test the actual installed image for
; write access, without closing any other user's process. Bound the wait.
!macro waitForExit prefix
Function ${prefix}WaitForExit
  IfFileExists "$INSTDIR\${EXE}" 0 done
  StrCpy $1 240
  retry:
    System::Call 'kernel32::CreateFileW(w "$INSTDIR\${EXE}", i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r0'
    StrCmp $0 -1 locked
    System::Call 'kernel32::CloseHandle(p r0)'
    Goto done
  locked:
    Sleep 250
    IntOp $1 $1 - 1
    IntCmp $1 0 0 retry retry
    SetErrorLevel 32
    Abort
  done:
FunctionEnd
!macroend
!insertmacro waitForExit ""
!insertmacro waitForExit "un."

!macro replace entry
  IfFileExists "$INSTDIR\${entry}" 0 +3
    Rename "$INSTDIR\${entry}" "$Recovery\${entry}"
    IfErrors rollback
  Rename "$Stage\${entry}" "$INSTDIR\${entry}"
  IfErrors rollback
!macroend

!macro restore entry
  IfFileExists "$Stage\${entry}" +2 0
    Rename "$INSTDIR\${entry}" "$Stage\${entry}"
  IfFileExists "$Recovery\${entry}" 0 +2
    Rename "$Recovery\${entry}" "$INSTDIR\${entry}"
!macroend

Section
  ClearErrors
  SetOutPath "$INSTDIR"
  IfErrors failed
  Call WaitForExit
  GetTempFileName $Stage "$INSTDIR"
  IfErrors failed
  Delete "$Stage"
  IfErrors failed
  ; A distinct sibling holds originals. Never recursively remove it on
  ; failure, even if a rollback rename itself fails.
  IfFileExists "$Stage.recovery" failed
  StrCpy $Recovery "$Stage.recovery"
  CreateDirectory "$Recovery"
  IfErrors failed
  SetOutPath "$Stage"
  IfErrors failed
  File /r "${FILES}\*"
  WriteUninstaller "$Stage\uninstall.exe"
  SetOutPath "$INSTDIR"
  IfErrors failed
  ClearErrors
  !insertmacro replace "UMMPayload"
  !insertmacro replace "ThirdPartyNotices"
  !insertmacro replace "UMMInstallerEngine.exe"
  !insertmacro replace "AMM.ico"
  !insertmacro replace "uninstall.exe"
  !insertmacro replace "${EXE}"

  WriteRegStr HKCU "${KEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "Installer Language" "$LANGUAGE"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINST}" "MainBinaryName" "${EXE}"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "kgh"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" '"$INSTDIR"'
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\AMM.ico"
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  CreateShortCut "${MENU}" "$INSTDIR\${EXE}" "" "$INSTDIR\AMM.ico"
  IfErrors failed

  ReadRegStr $0 HKCU "${CLASSES}\.zip" ""
  ${If} $0 == "${PROGID}"
    ; Tauri sometimes saved our own ProgID as its predecessor.
    ReadRegStr $1 HKCU "${CLASSES}\.zip" "${PROGID}_backup"
    ${If} $1 == "${PROGID}"
      DeleteRegValue HKCU "${CLASSES}\.zip" "${PROGID}_backup"
    ${EndIf}
  ${Else}
    WriteRegStr HKCU "${CLASSES}\.zip" "${PROGID}_backup" "$0"
  ${EndIf}
  ClearErrors
  WriteRegStr HKCU "${CLASSES}\.zip" "" "${PROGID}"
  WriteRegStr HKCU "${CLASSES}\${PROGID}" "" "ZIP File"
  WriteRegStr HKCU "${CLASSES}\${PROGID}\DefaultIcon" "" "$INSTDIR\AMM.ico"
  WriteRegStr HKCU "${CLASSES}\${PROGID}\shell" "" "open"
  WriteRegStr HKCU "${CLASSES}\${PROGID}\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  IfErrors failed
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  RMDir /r "$Stage"
  RMDir /r "$Recovery"
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINST}" "EstimatedSize" $0
  Goto done
  rollback:
    !insertmacro restore "${EXE}"
    !insertmacro restore "uninstall.exe"
    !insertmacro restore "AMM.ico"
    !insertmacro restore "UMMInstallerEngine.exe"
    !insertmacro restore "ThirdPartyNotices"
    !insertmacro restore "UMMPayload"
  failed:
    SetErrorLevel 1
    Abort
  done:
SectionEnd

Function .onInstFailed
  SetOutPath "$INSTDIR"
  ${If} $Stage != ""
    RMDir /r "$Stage"
  ${EndIf}
  ${If} $Recovery != ""
    ; Remove only an empty recovery directory after a successful rollback.
    RMDir "$Recovery"
  ${EndIf}
FunctionEnd

Function .onInstSuccess
  ${If} $Relaunch == 1
    Exec '"$INSTDIR\${EXE}" $Arguments'
  ${EndIf}
FunctionEnd

Function un.onInit
  SetShellVarContext current
  !insertmacro MUI_UNGETLANGUAGE
  !ifdef TEST_ROOT
    ; Exercise the non-silent section in CI without waiting for a click.
    SetAutoClose true
  !endif
FunctionEnd

; Tauri also created a desktop link. Inspect the actual target before
; deleting either link, since users may have repurposed its display name.
Function un.DeleteOwnedShortcut
  Pop $5
  IfFileExists "$5" 0 done
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("$5",0).r2'
      ${If} $2 == 0
        ${IShellLink::GetPath} $0 '(.r3,${NSIS_MAX_STRLEN},0,0).r2'
        ${If} $2 == 0
        ${AndIf} $3 == "$INSTDIR\${EXE}"
          Delete "$5"
        ${EndIf}
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
  done:
FunctionEnd

; Updater cleanup never recurses. Refuse junctions at every app-owned
; directory and remove only plain files with names used by the updater.
!macro requireDirectory path
  System::Call 'kernel32::GetFileAttributesW(w "${path}") i.r9'
  IntOp $9 $9 & 0x410
  StrCmp $9 16 0 done
!macroend

!macro deletePlainFile path
  System::Call 'kernel32::GetFileAttributesW(w "${path}") i.r9'
  IntOp $9 $9 & 0x410
  ${If} $9 == 0
    Delete "${path}"
  ${EndIf}
!macroend

; Both downloaded and cached names use the stable X.Y.Z grammar enforced
; by prepare-update-release.mjs. Consume $6 and return a boolean there.
Function un.IsUpdateVersion
  StrCpy $7 3
  component:
    System::Call 'shlwapi::StrSpnW(w r6, w "0123456789") i.r8'
    StrCmp $8 0 invalid
    StrCpy $6 $6 "" $8
    IntOp $7 $7 - 1
    StrCmp $7 0 endVersion
    StrCpy $8 $6 1
    StrCmp $8 "." 0 invalid
    StrCpy $6 $6 "" 1
    Goto component
  endVersion:
    StrCmp $6 "" 0 invalid
    StrCpy $6 1
    Return
  invalid:
    StrCpy $6 0
FunctionEnd

; Mirror cache.rs's per-user Windows x64 NSIS directory. A cache can
; contain several old verified versions as well as an interrupted copy.
Function un.CleanUpdateCache
  Pop $0
  StrCpy $1 "${APP_CACHE}\$0\x86_64\nsis"
  !insertmacro requireDirectory "${APP_CACHE}"
  !insertmacro requireDirectory "${APP_CACHE}\$0"
  !insertmacro requireDirectory "${APP_CACHE}\$0\x86_64"
  !insertmacro requireDirectory "$1"

  ; Rust holds cache.lock open for writing while using the cache. Request
  ; exclusive access, open the reparse point itself, and delete on close.
  System::Call 'kernel32::GetFileAttributesW(w "$1\cache.lock") i.r9'
  ${If} $9 != -1
    IntOp $9 $9 & 0x410
    StrCmp $9 0 0 done
  ${EndIf}
  System::Call 'kernel32::CreateFileW(w "$1\cache.lock", i 0x40010000, i 0, p 0, i 4, i 0x04200000, p 0) p.r2'
  StrCmp $2 -1 done
  !insertmacro deletePlainFile "$1\copying"
  FindFirst $3 $4 "$1\verified-*"
  candidate:
    StrCmp $4 "" finish
    StrCpy $5 $4 9
    StrCmp $5 "verified-" 0 next
    StrCpy $6 $4 "" 9
    Call un.IsUpdateVersion
    StrCmp $6 1 0 next
    !insertmacro deletePlainFile "$1\$4"
  next:
    FindNext $3 $4
    Goto candidate
  finish:
    FindClose $3
    System::Call 'kernel32::CloseHandle(p r2)'
    RMDir "$1"
    RMDir "${APP_CACHE}\$0\x86_64"
    RMDir "${APP_CACHE}\$0"
    RMDir "${APP_CACHE}"
  done:
    ClearErrors
FunctionEnd

Function un.CleanDownloadStages
  FindFirst $0 $1 "${UPDATE_TEMP}\amm-nsis-????????????????"
  stage:
    StrCmp $1 "" done
    StrLen $3 $1
    StrCmp $3 25 0 nextStage
    StrCpy $3 $1 "" 9
    System::Call 'shlwapi::StrSpnW(w r3, w "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ") i.r4'
    StrCmp $4 16 0 nextStage
    StrCpy $2 "${UPDATE_TEMP}\$1"
    System::Call 'kernel32::GetFileAttributesW(w r2) i.r3'
    IntOp $3 $3 & 0x410
    StrCmp $3 16 0 nextStage

    ; Live transfers hold this file without delete sharing. Pre-W6
    ; installers left no marker and can be reclaimed after WaitForExit.
    System::Call 'kernel32::GetFileAttributesW(w "$2\download.lock") i.r3'
    StrCmp $3 -1 inspect
    IntOp $3 $3 & 0x410
    StrCmp $3 0 0 nextStage
    ClearErrors
    Delete "$2\download.lock"
    IfErrors nextStage
  inspect:
    !insertmacro deletePlainFile "$2\verified-setup.exe"
    !insertmacro deletePlainFile "$2\AMM-setup.exe"
    System::Call 'kernel32::GetFileAttributesW(w "$2\download") i.r3'
    IntOp $3 $3 & 0x410
    StrCmp $3 16 0 emptyStage
    FindFirst $4 $5 "$2\download\ADOFAI.Mod.Manager_*_x64-setup.exe"
  file:
    StrCmp $5 "" endFiles
    StrCpy $6 $5 -14
    StrCpy $6 $6 "" 19
    Call un.IsUpdateVersion
    StrCmp $6 1 0 nextFile
    !insertmacro deletePlainFile "$2\download\$5"
  nextFile:
    FindNext $4 $5
    Goto file
  endFiles:
    FindClose $4
    RMDir "$2\download"
  emptyStage:
    RMDir "$2"
  nextStage:
    FindNext $0 $1
    Goto stage
  done:
    FindClose $0
    ClearErrors
FunctionEnd

; NSIS runs the uninstaller out of a temporary copy which Windows keeps
; locked until the process exits. Pass its exact path as data, never as
; PowerShell source. Do not search Temp for other uninstallers.
Function un.onUninstSuccess
  StrCmp $EXEFILE "Un.exe" 0 done
  StrCmp $EXEDIR $INSTDIR done
  ${GetParent} "$EXEDIR" $0
  GetFullPathName $0 "$0"
  GetFullPathName $1 "$TEMP"
  StrCmp $0 $1 0 done
  ${GetFileName} "$EXEDIR" $0
  StrCpy $1 $0 4
  StrCmp $1 "~nsu" 0 done
  StrCpy $1 $0 "" -4
  StrCmp $1 ".tmp" 0 done

  System::Call 'kernel32::SetEnvironmentVariableW(w "AMM_UNINSTALL_COPY", w "$EXEPATH") i.r1'
  StrCmp $1 0 done
  System::Call 'kernel32::GetCurrentProcessId() i.r0'
  SetOutPath "$TEMP"
  Exec '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -WindowStyle Hidden -Command "\
    Wait-Process -Id $0 -Timeout 60 -ErrorAction SilentlyContinue; \
    $$copy = $$env:AMM_UNINSTALL_COPY; \
    for ($$i = 0; $$i -lt 20; $$i++) { \
      try { [IO.File]::Delete($$copy); [IO.Directory]::Delete([IO.Path]::GetDirectoryName($$copy)); break } \
      catch { Start-Sleep -Milliseconds 250 } \
    }"'
  done:
FunctionEnd

Section "Uninstall"
  Call un.WaitForExit
  ; A replacement may invoke the uninstaller before the installer has
  ; finished using its files. Only a final uninstall owns cache cleanup.
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${If} ${Errors}
    Call un.CleanDownloadStages
    Push "updates"
    Call un.CleanUpdateCache
    Push "test-updates"
    Call un.CleanUpdateCache
  ${EndIf}
  ClearErrors
  Push "${MENU}"
  Call un.DeleteOwnedShortcut
  Push "${DESKTOP_LINK}"
  Call un.DeleteOwnedShortcut
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\UMMInstallerEngine.exe"
  Delete "$INSTDIR\AMM.ico"
  RMDir /r "$INSTDIR\UMMPayload"
  RMDir /r "$INSTDIR\ThirdPartyNotices"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ReadRegStr $0 HKCU "${CLASSES}\.zip" ""
  ${If} $0 == "${PROGID}"
    ReadRegStr $1 HKCU "${CLASSES}\.zip" "${PROGID}_backup"
    ${If} $1 == ""
    ${OrIf} $1 == "${PROGID}"
      DeleteRegValue HKCU "${CLASSES}\.zip" ""
    ${Else}
      WriteRegStr HKCU "${CLASSES}\.zip" "" "$1"
    ${EndIf}
  ${EndIf}
  DeleteRegValue HKCU "${CLASSES}\.zip" "${PROGID}_backup"
  DeleteRegKey HKCU "${CLASSES}\${PROGID}"
  DeleteRegKey HKCU "${KEY}"
  DeleteRegKey HKCU "${UNINST}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
