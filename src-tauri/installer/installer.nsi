; Kumo's installer and uninstaller. Tauri fills in its own values and runs makensis on it.
;
; Copied from `installer.nsi` and `includes\` of tauri-bundler 2.11.1 (tauri-cli 2.13.1), with
; its pages replaced by Kumo's own screens (`ui\`, ADR-0032) and what Kumo does not use left
; out: all-users installs, other architectures, WiX, licence page, start menu folder, file
; associations, deep links, extra binaries. docs\RELEASE.md says how to compare again when
; Tauri is updated.

Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2
; Windows' own controls, version 6, which the plugin draws over.
XPStyle on
SetCompressor /SOLID "{{compression}}"
; A text read but written in no language.
!pragma warning error 6000
!pragma warning error 6010
!pragma warning error 6040

{{#if signed_plugins_path}}
!addplugindir "{{signed_plugins_path}}"
{{else}}
{{#each additional_plugins_paths}}
!addplugindir "{{this}}"
{{/each}}
{{/if}}

{{#if deep_link_protocols}}
!error "Deep links are not in this template: take them from Tauri's"
{{/if}}
{{#if file_associations}}
!error "File associations are not in this template: take them from Tauri's"
{{/if}}
{{#if binaries}}
!error "Extra binaries are not in this template: take them from Tauri's"
{{/if}}

!include LogicLib.nsh
!include FileFunc.nsh
!include WinMessages.nsh
!include x64.nsh
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
!include "Win\RestartManager.nsh"

!define TAURIDIR "{{tauri_dir}}"
!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define HOMEPAGE "{{homepage}}"
!define INSTALLMODE "{{install_mode}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"
!define ESTIMATEDSIZE "{{estimated_size}}"

!if "${INSTALLMODE}" != "currentUser"
  !error "This template installs for the current user only"
!endif
!if "${ARCH}" != "x64"
  !error "This template is for x64 only"
!endif

; Built by tools\build.ps1.
!ifndef KUMOUI
  !define KUMOUI "${TAURIDIR}\installer\ui\target\i686-pc-windows-msvc\release"
!endif
!addplugindir "${KUMOUI}"

; Where the app keeps its things, wherever it is installed. It is also where it installs
; unless told otherwise.
!define DATA "$LOCALAPPDATA\Kumo"

Name "${PRODUCTNAME}"
Caption "$(setupCaption)"
UninstallCaption "$(uninstallCaption)"
; Not ": Completed" after it, which NSIS adds in front of an error too.
SubCaption 3 " "
SubCaption 4 " "
UninstallSubCaption 1 " "
UninstallSubCaption 2 " "
BrandingText " "
OutFile "${OUTFILE}"
Icon "${TAURIDIR}\icons\icon.ico"
UninstallIcon "${TAURIDIR}\icons\icon.ico"
RequestExecutionLevel user
ShowInstDetails nevershow
ShowUninstDetails nevershow
AutoCloseWindow true

; Not used as such: it differs from $INSTDIR once `/D=` gave another.
!define PLACEHOLDER_INSTALL_DIR "placeholder\${PRODUCTNAME}"
InstallDir "${PLACEHOLDER_INSTALL_DIR}"

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!if "${UNINSTALLERSIGNCOMMAND}" != ""
  !uninstfinalize '${UNINSTALLERSIGNCOMMAND}'
!endif

Var InstallerArgs
Var PassiveMode      ; /P: no questions, only the progress
Var UpdateMode       ; /UPDATE: run by the app to update itself
Var NoShortcutMode   ; /NS
Var DeleteData       ; the box ticked in the uninstaller, or /DELETEAPPDATA
Var LaunchArgs       ; /ARGS, handed to the app by /R
Var ExistingVersion  ; empty when Kumo is not installed yet
Var Compared         ; 1 when this one is newer than that, 0 when the same, -1 when older
Var Answer
Var Running          ; "" when Kumo is closed, "yes", or "denied" when we may not close it
Var Session
Var ShortcutMatches

; ---- Texts ----
; English comes first: it is what Windows in any other language gets.

LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Vietnamese.nlf"

; Takes both languages at once, so that neither can be forgotten.
!macro Text name english vietnamese
  LangString ${name} ${LANG_ENGLISH} "${english}"
  LangString ${name} ${LANG_VIETNAMESE} "${vietnamese}"
!macroend
!define Text "!insertmacro Text"

${Text} setupCaption "Kumo Setup" "Cài đặt Kumo"
${Text} uninstallCaption "Uninstall Kumo" "Gỡ cài đặt Kumo"
${Text} minimise "Minimize" "Thu nhỏ"
${Text} close "Close" "Đóng"
${Text} cancel "Cancel" "Huỷ"
${Text} back "Back" "Quay lại"
${Text} retry "Try again" "Thử lại"

${Text} startTitle "Install Kumo" "Cài Kumo"
${Text} startText "Version ${VERSION}. It installs for your Windows account only." "Phiên bản ${VERSION}. Kumo chỉ cài cho tài khoản Windows này."
${Text} updateTitle "Update Kumo" "Cập nhật Kumo"
${Text} updateText "From version $ExistingVersion to ${VERSION}. Your Library and settings stay as they are." "Từ phiên bản $ExistingVersion lên ${VERSION}. Library và cài đặt của bạn được giữ nguyên."
${Text} folder "Folder" "Thư mục"
${Text} change "Change" "Đổi"
${Text} chooseFolder "Choose where to install Kumo" "Chọn nơi cài Kumo"
${Text} install "Install" "Cài"
${Text} update "Update" "Cập nhật"

${Text} sameTitle "Kumo is already installed" "Kumo đã được cài"
${Text} sameText "This computer already has version ${VERSION}. Installing it again keeps your Library and settings." "Máy này đã có phiên bản ${VERSION}. Cài lại vẫn giữ nguyên Library và cài đặt của bạn."
${Text} again "Install again" "Cài lại"
${Text} remove "Uninstall" "Gỡ cài đặt"
${Text} olderTitle "This version is older" "Bản này cũ hơn"
${Text} olderText "This computer has version $ExistingVersion, and this installer has ${VERSION}. An older version may not be able to read what the newer one saved." "Máy này đang có phiên bản $ExistingVersion, còn bộ cài này là ${VERSION}. Bản cũ có thể không đọc được dữ liệu bản mới đã lưu."
${Text} installAnyway "Install anyway" "Vẫn cài"

${Text} runningTitle "Kumo is open" "Kumo đang mở"
${Text} runningText "Kumo has to close before this can go on. The music will stop." "Cần đóng Kumo để tiếp tục. Nhạc đang phát sẽ dừng."
${Text} closeKumo "Close Kumo and go on" "Đóng Kumo và tiếp tục"
${Text} deniedText "Kumo runs as administrator, so it cannot be closed from here. Close it yourself, then try again." "Kumo đang chạy bằng quyền quản trị nên không đóng được từ đây. Bạn hãy tự đóng Kumo rồi thử lại."

${Text} installingTitle "Installing Kumo" "Đang cài Kumo"
${Text} installingText "Copying files" "Đang chép tệp vào máy"
${Text} webviewDownload "Downloading WebView2 from Microsoft, which Kumo needs" "Đang tải WebView2 của Microsoft, thành phần Kumo cần để chạy"
${Text} webviewInstall "Installing WebView2" "Đang cài WebView2"

${Text} doneTitle "Kumo is ready" "Đã cài xong Kumo"
${Text} doneText "Version ${VERSION} is installed." "Phiên bản ${VERSION} đã sẵn sàng."
${Text} openKumo "Open Kumo now" "Mở Kumo ngay"
${Text} desktopShortcut "Put a shortcut on the desktop" "Tạo lối tắt trên màn hình nền"
${Text} finish "Finish" "Xong"

${Text} failedTitle "Kumo was not installed" "Chưa cài được Kumo"
${Text} failedText "Something went wrong." "Có lỗi xảy ra."
${Text} failedClose "Kumo is open and could not be closed. Close it, then try again." "Kumo đang mở và không đóng được. Bạn hãy đóng Kumo rồi thử lại."
${Text} failedFiles "Could not write to $INSTDIR. Another program may be using these files, the disk may be full, or the folder may not allow it." "Không ghi được vào $INSTDIR. Có thể chương trình khác đang dùng các tệp này, ổ đĩa đã đầy hoặc thư mục không cho phép ghi."
${Text} failedDownload "WebView2 could not be downloaded, and Kumo cannot run without it. Check your internet connection, then try again." "Không tải được WebView2, mà Kumo không chạy được nếu thiếu nó. Bạn hãy kiểm tra kết nối mạng rồi thử lại."
${Text} failedWebview "WebView2 could not be installed (error $0), and Kumo cannot run without it." "Không cài được WebView2 (lỗi $0), mà Kumo không chạy được nếu thiếu nó."

${Text} removeTitle "Uninstall Kumo?" "Gỡ cài đặt Kumo?"
${Text} removeText "Your own music files are never touched." "Tệp nhạc riêng của bạn không bao giờ bị đụng tới."
${Text} deleteData "Delete Kumo's data too" "Xoá cả dữ liệu của Kumo"
${Text} deleteDataAbout "Your Library, Listening history, settings and Downloads will be lost and cannot be brought back." "Library, Listening history, cài đặt và các bản Download sẽ mất và không lấy lại được."
${Text} removingTitle "Uninstalling Kumo" "Đang gỡ cài đặt Kumo"
${Text} removingText "Deleting files" "Đang xoá tệp"
${Text} removedTitle "Kumo is uninstalled" "Đã gỡ cài đặt Kumo"
${Text} removedKept "Your Library and settings are still on this computer, for when you install Kumo again." "Library và cài đặt vẫn còn trên máy, để dùng khi bạn cài lại Kumo."
${Text} removedAll "Kumo's data was deleted." "Dữ liệu của Kumo đã được xoá."
${Text} removedPartly "Some of Kumo's data could not be deleted. It is in ${DATA}." "Một phần dữ liệu của Kumo chưa xoá được. Phần đó nằm ở ${DATA}."
${Text} removeFailedTitle "Kumo was not uninstalled" "Chưa gỡ được Kumo"

; ---- Kumo's screens, see installer\ui\src\plugin.rs ----

Page custom PageStart
Page instfiles "" PageInstalling
Page custom PageDone
UninstPage custom un.PageStart
UninstPage instfiles "" un.PageRemoving
UninstPage custom un.PageDone

; What the installer and the uninstaller both do; the functions of the latter begin with `un.`.
!macro Shared un start
  Function ${start}
    kumo_ui::start "${DATA}\installer-theme.ini" "$(minimise)" "$(close)"
  FunctionEnd

  ; Sets $Running, through Windows' Restart Manager.
  Function ${un}LookForKumo
    StrCpy $Running ""
    !insertmacro RestartManager_StartSession $Session
    ${If} $Session != ""
      !insertmacro RestartManager_RegisterFile $Session "$INSTDIR\${MAINBINARYNAME}.exe"
      ${If} $0 = 0
        System::Call 'RSTRTMGR::RmGetList(i $Session, *i .r1, *i 0 .r2, p 0, *i .r3) i .r0'
        ${If} $0 = 234 ; ERROR_MORE_DATA: there are some
          StrCpy $Running "yes"
          IntOp $0 $3 & ${RmRebootReasonPermissionDenied}
          ${If} $0 <> 0
            StrCpy $Running "denied"
          ${EndIf}
        ${EndIf}
      ${EndIf}
      !insertmacro RestartManager_EndSession $Session
    ${EndIf}
  FunctionEnd

  ; Asks until Kumo may be closed. $Answer is `go`, `back` or `close`.
  Function ${un}AskAboutKumo
    ask:
    Call ${un}LookForKumo
    StrCpy $Answer "go"
    ${If} $Running == "yes"
      kumo_ui::screen "$(runningTitle)" "$(runningText)"
      kumo_ui::button "go" "$(closeKumo)"
      kumo_ui::button "back" "$(back)"
      kumo_ui::ask
      Pop $Answer
    ${ElseIf} $Running == "denied"
      kumo_ui::screen "$(runningTitle)" "$(deniedText)"
      kumo_ui::button "go" "$(retry)"
      kumo_ui::button "back" "$(back)"
      kumo_ui::ask
      Pop $Answer
      ${If} $Answer == "go"
        Goto ask
      ${EndIf}
    ${EndIf}
  FunctionEnd

  ; Closes Kumo, from a section: whoever is there to ask has been asked by then.
  Function ${un}CloseKumo
    Call ${un}LookForKumo
    ${If} $Running == ""
      Return
    ${EndIf}
    StrCpy $0 1
    ${If} $Running == "yes"
      !insertmacro RestartManager_StartSession $Session
      !insertmacro RestartManager_RegisterFile $Session "$INSTDIR\${MAINBINARYNAME}.exe"
      System::Call 'RSTRTMGR::RmShutdown(i $Session, i ${RmForceShutdown}, p 0) i .r0'
      !insertmacro RestartManager_EndSession $Session
    ${EndIf}
    ${If} $0 <> 0
      Push "$(failedClose)"
      Call ${un}Fail
    ${EndIf}
  FunctionEnd

  ; Gives up with the text on the stack: on the screen, or in the console without one.
  Function ${un}Fail
    Pop $1
    ${If} ${Silent}
      System::Call 'kernel32::AttachConsole(i -1) i .r0'
      ${If} $0 <> 0
        System::Call 'kernel32::GetStdHandle(i -11) p .r0'
        FileWrite $0 "$1$\r$\n"
      ${EndIf}
    ${Else}
      kumo_ui::fail "$1"
    ${EndIf}
    SetErrorLevel 2
    Abort
  FunctionEnd
!macroend
!insertmacro Shared "" ".onGUIInit"
!insertmacro Shared "un." "un.onGUIInit"

; ---- Installing ----

Function .onInit
  ${GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}
  ${GetOptions} $InstallerArgs "/NS" $NoShortcutMode
  ${IfNot} ${Errors}
    StrCpy $NoShortcutMode 1
  ${EndIf}
  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  SetShellVarContext current
  SetRegView 64

  ; Into the folder of the one that is there, unless `/D=` says where.
  ReadRegStr $ExistingVersion HKCU "${UNINSTKEY}" "DisplayVersion"
  ReadRegStr $0 HKCU "${UNINSTKEY}" "UninstallString"
  StrCpy $0 $0 -1 1 ; without its quotes
  ${GetParent} $0 $0
  ${If} $INSTDIR == "${PLACEHOLDER_INSTALL_DIR}"
    ${If} $0 != ""
      StrCpy $INSTDIR $0
    ${Else}
      StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"
    ${EndIf}
  ${EndIf}
  nsis_tauri_utils::SemverCompare "${VERSION}" "$ExistingVersion"
  Pop $Compared
FunctionEnd

Function PageStart
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}

  start:
  ${If} $ExistingVersion == ""
    kumo_ui::screen "$(startTitle)" "$(startText)"
    kumo_ui::folder "$INSTDIR" "$(folder)" "$(change)"
    kumo_ui::button "install" "$(install)"
  ${ElseIf} $Compared = 0
    kumo_ui::screen "$(sameTitle)" "$(sameText)"
    kumo_ui::button "install" "$(again)"
    kumo_ui::button "remove" "$(remove)"
  ${ElseIf} $Compared = -1
    kumo_ui::screen "$(olderTitle)" "$(olderText)"
    kumo_ui::button "install" "$(installAnyway)"
    kumo_ui::button "close" "$(cancel)"
  ${Else}
    kumo_ui::screen "$(updateTitle)" "$(updateText)"
    kumo_ui::button "install" "$(update)"
  ${EndIf}
  kumo_ui::ask
  Pop $Answer

  ${If} $Answer == "folder"
    nsDialogs::SelectFolderDialog "$(chooseFolder)" "$INSTDIR"
    Pop $0
    ${If} $0 != "error"
      ; In a folder of its own, not among the files of another program.
      ${GetFileName} "$0" $1
      ${If} $1 != "${PRODUCTNAME}"
        StrCpy $1 $0 1 -1
        ${If} $1 == "\" ; the root of a drive
          StrCpy $0 $0 -1
        ${EndIf}
        StrCpy $0 "$0\${PRODUCTNAME}"
      ${EndIf}
      StrCpy $INSTDIR $0
    ${EndIf}
    Goto start
  ${ElseIf} $Answer == "remove"
    ReadRegStr $0 HKCU "${UNINSTKEY}" "UninstallString"
    ClearErrors
    Exec '$0'
    ${If} ${Errors}
      Goto start
    ${EndIf}
    Quit
  ${ElseIf} $Answer == "install"
    Call AskAboutKumo
    ${If} $Answer == "back"
      Goto start
    ${ElseIf} $Answer == "go"
      Return
    ${EndIf}
  ${EndIf}
  SetErrorLevel 1
  Quit
FunctionEnd

Function PageInstalling
  kumo_ui::progress "$(installingTitle)" "$(installingText)" "$(failedTitle)" "$(failedText)" "$(retry)" "$(close)"
FunctionEnd

Function PageDone
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  kumo_ui::screen "$(doneTitle)" "$(doneText)"
  kumo_ui::check "open" "$(openKumo)" "" "1"
  ; Someone who updates and has none may have deleted it on purpose.
  StrCpy $0 1
  ${If} $ExistingVersion != ""
  ${AndIfNot} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
    StrCpy $0 0
  ${EndIf}
  kumo_ui::check "desktop" "$(desktopShortcut)" "" "$0"
  kumo_ui::button "finish" "$(finish)"
  kumo_ui::ask
  Pop $Answer
  ${If} $Answer != "finish"
    Return
  ${EndIf}
  kumo_ui::ticked "desktop"
  Pop $0
  ${If} $0 = 1
    Call DesktopShortcut
  ${EndIf}
  kumo_ui::ticked "open"
  Pop $0
  ${If} $0 = 1
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  ${EndIf}
FunctionEnd

; Groups the windows of the app with its shortcut on the taskbar, and names its notifications.
!macro SetLnkAppUserModelId shortcut
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      Push "${shortcut}"
      ${IPersistFile::Load} $1 '(s, ${STGM_READWRITE})'
      ${IUnknown::QueryInterface} $0 '("${IID_IPropertyStore}",.r2)'
      ${If} $2 P<> 0
        System::Call 'Oleaut32::SysAllocString(w "${BUNDLEID}") p.r3'
        System::Call '*${SYSSTRUCT_PROPERTYKEY}(${PKEY_AppUserModel_ID})p.r4'
        System::Call '*${SYSSTRUCT_PROPVARIANT}(${VT_BSTR},,&i${NSIS_PTR_SIZE} $3)p.r5'
        ${IPropertyStore::SetValue} $2 '($4,$5)'

        System::Call 'Oleaut32::SysFreeString(p r3)'
        System::Free $4
        System::Free $5
        ${IPropertyStore::Commit} $2 ""
        ${IUnknown::Release} $2 ""
        Push "${shortcut}"
        ${IPersistFile::Save} $1 '(s,1)'
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

Function StartMenuShortcut
  ${If} $UpdateMode = 1
  ${OrIf} $NoShortcutMode = 1
    Return
  ${EndIf}
  CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
FunctionEnd

Function DesktopShortcut
  ${If} $UpdateMode = 1
  ${OrIf} $NoShortcutMode = 1
    Return
  ${EndIf}
  CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
FunctionEnd

!define WEBVIEW2 "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Section WebView2
  ; Kumo cannot have been running without it.
  ${If} $UpdateMode = 1
    Return
  ${EndIf}
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WEBVIEW2}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "SOFTWARE\${WEBVIEW2}" "pv"
  ${EndIf}
  ${If} $0 != ""
    Return
  ${EndIf}

  ${IfNot} ${Silent}
    kumo_ui::say "$(webviewDownload)"
  ${EndIf}
  Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
  NSISdl::download "https://go.microsoft.com/fwlink/p/?LinkId=2124703" "$TEMP\MicrosoftEdgeWebview2Setup.exe"
  Pop $0
  ${If} $0 != "success"
    Push "$(failedDownload)"
    Call Fail
  ${EndIf}
  ${IfNot} ${Silent}
    kumo_ui::say "$(webviewInstall)"
  ${EndIf}
  ClearErrors
  ExecWait '"$TEMP\MicrosoftEdgeWebview2Setup.exe" ${WEBVIEW2INSTALLERARGS} /install' $0
  ${If} ${Errors}
    StrCpy $0 "?"
  ${EndIf}
  ${If} $0 != 0
    Push "$(failedWebview)"
    Call Fail
  ${EndIf}
  ${IfNot} ${Silent}
    kumo_ui::say "$(installingText)"
  ${EndIf}
SectionEnd

Section Install
  Call CloseKumo

  ; A file that cannot be written is told on Kumo's own screen, not in a box of NSIS's.
  SetOverwrite try
  ClearErrors
  SetOutPath $INSTDIR
  File "${MAINBINARYSRCPATH}"
  {{#each resources_dirs}}
  CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
  File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
  {{/each}}
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ${If} ${Errors}
    Push "$(failedFiles)"
    Call Fail
  ${EndIf}

  WriteRegStr HKCU "${MANUPRODUCTKEY}" "" $INSTDIR

  ; What Windows shows in its list of apps.
  WriteRegStr HKCU "${UNINSTKEY}" "MainBinaryName" "${MAINBINARYNAME}.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" "1"
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" "1"
  ; Kumo's own files only: the Library is often in the same folder.
  IntFmt $0 "0x%08X" ${ESTIMATEDSIZE}
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"
  !if "${HOMEPAGE}" != ""
    WriteRegStr HKCU "${UNINSTKEY}" "URLInfoAbout" "${HOMEPAGE}"
    WriteRegStr HKCU "${UNINSTKEY}" "URLUpdateInfo" "${HOMEPAGE}"
    WriteRegStr HKCU "${UNINSTKEY}" "HelpLink" "${HOMEPAGE}"
  !endif

  Call StartMenuShortcut
  ; The last screen, which asks, is not shown then.
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    Call DesktopShortcut
  ${EndIf}
SectionEnd

Function .onInstSuccess
  ; The last screen starts the app otherwise.
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${GetOptions} $InstallerArgs "/R" $LaunchArgs
    ${IfNot} ${Errors}
      ${GetOptions} $InstallerArgs "/ARGS" $LaunchArgs
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" "$LaunchArgs"
    ${EndIf}
  ${EndIf}
FunctionEnd

; ---- Uninstalling ----

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  ${GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}
  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}
  ${GetOptions} $InstallerArgs "/DELETEAPPDATA" $DeleteData
  ${IfNot} ${Errors}
    StrCpy $DeleteData 1
  ${EndIf}
FunctionEnd

Function un.PageStart
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}

  start:
  kumo_ui::screen "$(removeTitle)" "$(removeText)"
  kumo_ui::check "data" "$(deleteData)" "$(deleteDataAbout)" "$DeleteData"
  kumo_ui::button "remove" "$(remove)"
  kumo_ui::button "close" "$(cancel)"
  kumo_ui::ask
  Pop $Answer
  ${If} $Answer == "remove"
    kumo_ui::ticked "data"
    Pop $DeleteData
    Call un.AskAboutKumo
    ${If} $Answer == "back"
      Goto start
    ${ElseIf} $Answer == "go"
      Return
    ${EndIf}
  ${EndIf}
  SetErrorLevel 1
  Quit
FunctionEnd

Function un.PageRemoving
  kumo_ui::progress "$(removingTitle)" "$(removingText)" "$(removeFailedTitle)" "$(failedText)" "$(retry)" "$(close)"
FunctionEnd

Function un.PageDone
  ${If} $PassiveMode = 1
    Abort
  ${EndIf}
  ${If} $DeleteData <> 1
    kumo_ui::screen "$(removedTitle)" "$(removedKept)"
  ${ElseIf} ${FileExists} "${DATA}\kumo.db"
  ${OrIf} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\*.*"
    kumo_ui::screen "$(removedTitle)" "$(removedPartly)"
  ${Else}
    kumo_ui::screen "$(removedTitle)" "$(removedAll)"
  ${EndIf}
  kumo_ui::button "close" "$(close)"
  kumo_ui::ask
  Pop $Answer
FunctionEnd

; Pushes 1 when the shortcut opens `target`: another one of that name is not ours.
!macro IsShortcutTarget shortcut target
  StrCpy $3 0
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}", .r1)'
    ${If} $1 P<> 0
      Push "${shortcut}"
      ${IPersistFile::Load} $1 '(s, ${STGM_READ})'
      System::Alloc 520 ; MAX_PATH characters
      Pop $2
      ${IShellLink::GetPath} $0 '(.r2, 260, 0, 0x4)' ; SLGP_RAWPATH
      ${If} $2 == "${target}"
        StrCpy $3 1
      ${EndIf}
      System::Free $2
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
  Push $3
!macroend

!macro UnpinShortcut shortcut
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_StartMenuPin} ${IID_IStartMenuPinnedList} r0 ""
  ${If} $0 P<> 0
    System::Call 'SHELL32::SHCreateItemFromParsingName(ws, p0, g "${IID_IShellItem}", *p0r1)' "${shortcut}"
    ${If} $1 P<> 0
      ${IStartMenuPinnedList::RemoveFromList} $0 '(r1)'
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

!macro RemoveShortcut shortcut
  !insertmacro IsShortcutTarget "${shortcut}" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $ShortcutMatches
  ${If} $ShortcutMatches = 1
    !insertmacro UnpinShortcut "${shortcut}"
    Delete "${shortcut}"
  ${EndIf}
!macroend

; Its recent items on the taskbar.
!macro DeleteAppUserModelId
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_DestinationList} ${IID_ICustomDestinationList} r1 ""
  ${If} $1 P<> 0
    ${ICustomDestinationList::DeleteList} $1 '("${BUNDLEID}")'
    ${IUnknown::Release} $1 ""
  ${EndIf}
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ApplicationDestinations} ${IID_IApplicationDestinations} r1 ""
  ${If} $1 P<> 0
    ${IApplicationDestinations::SetAppID} $1 '("${BUNDLEID}")i.r0'
    ${If} $0 >= 0
      ${IApplicationDestinations::RemoveAllDestinations} $1 ''
    ${EndIf}
    ${IUnknown::Release} $1 ""
  ${EndIf}
!macroend

; Only what Kumo itself made, by name: people may keep files of their own in that folder, and
; Downloads in a folder they chose are left where they are.
Function un.DeleteData
  Delete "${DATA}\settings.json"
  Delete "${DATA}\settings.json.tmp"
  Delete "${DATA}\installer-theme.ini"
  Delete "${DATA}\installer-theme.ini.tmp"
  Delete "${DATA}\kumo.db"
  Delete "${DATA}\kumo.db-wal"
  Delete "${DATA}\kumo.db-shm"
  Delete "${DATA}\kumo.db-journal"
  Delete "${DATA}\restore.db"
  Delete "${DATA}\remote.json"
  Delete "${DATA}\remote.json.tmp"
  !macro DeleteSecret name
    Delete "${DATA}\${name}.bin"
    Delete "${DATA}\${name}.bin.tmp"
    Delete "${DATA}\${name}.tmp"
  !macroend
  !insertmacro DeleteSecret "youtube-session"
  !insertmacro DeleteSecret "spotify-session"
  !insertmacro DeleteSecret "listenbrainz"
  !insertmacro DeleteSecret "lastfm"
  RMDir /r "${DATA}\cache"
  RMDir /r "${DATA}\crashes"
  RMDir /r "${DATA}\signin-webview"
  RMDir /r "${DATA}\spotify-signin-webview"
  ; `Artist - Title [id].webm`, as src\downloads.rs names them.
  !macro DeleteDownloads type
    Delete "${DATA}\downloads\* [*].${type}"
    Delete "${DATA}\downloads\* [*].${type}.part"
  !macroend
  !insertmacro DeleteDownloads "webm"
  !insertmacro DeleteDownloads "m4a"
  !insertmacro DeleteDownloads "mp3"
  !insertmacro DeleteDownloads "ogg"
  RMDir "${DATA}\downloads"
  RMDir "${DATA}"
  RMDir /r "$APPDATA\${BUNDLEID}"
  RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
FunctionEnd

Section Uninstall
  ; AutoCloseWindow is for the installer alone. Without this the last screen never comes.
  SetAutoClose true
  Call un.CloseKumo

  SetOutPath $TEMP
  Delete "$INSTDIR\${MAINBINARYNAME}.exe"
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    Push "$(failedClose)"
    Call un.Fail
  ${EndIf}
  {{#each resources}}
  Delete "$INSTDIR\\{{this.[1]}}"
  {{/each}}
  Delete "$INSTDIR\uninstall.exe"
  {{#each resources_ancestors}}
  RMDir "$INSTDIR\\{{this}}"
  {{/each}}

  ${If} $UpdateMode <> 1
    !insertmacro DeleteAppUserModelId
    !insertmacro RemoveShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    !insertmacro RemoveShortcut "$DESKTOP\${PRODUCTNAME}.lnk"
    ; Starting with Windows, when the app was set to.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
    ; The links that open Kumo (`invites.rs`): its own, and Join on Discord.
    DeleteRegKey HKCU "Software\Classes\kumo"
    DeleteRegKey HKCU "Software\Classes\discord-1585935676224839692"
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTKEY}"

  ${If} $DeleteData = 1
  ${AndIf} $UpdateMode <> 1
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
    ; WebView2 lets go of its files a little after Kumo is gone.
    StrCpy $R0 0
    ${Do}
      Call un.DeleteData
      IntOp $R0 $R0 + 1
      ${IfNot} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\*.*"
      ${AndIfNot} ${FileExists} "${DATA}\kumo.db"
        ${ExitDo}
      ${EndIf}
      Sleep 500
    ${LoopUntil} $R0 >= 10
  ${EndIf}
  RMDir "$INSTDIR"
SectionEnd
