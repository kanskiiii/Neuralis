; Per-user installer: no administrator rights. Build with:
;   makensis -DVERSION=1.2.3 -DR=<folder with the exe files> installer/neuralis.nsi
; The app's updater starts it with /P (only show progress) or /S (show nothing), /R (open the app again) and /UPDATE.
Unicode true
ManifestDPIAware true
ManifestSupportedOS all
SetCompressor /SOLID lzma
!include LogicLib.nsh
!include nsDialogs.nsh
!include WinMessages.nsh
!include FileFunc.nsh
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Neuralis"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define BG 0x050810
!define INK 0xF2F5FA
!define DIM 0x9AA6B8
Name "Neuralis"
Caption "Neuralis ${VERSION}"
BrandingText " "
OutFile "..\dist-win\Neuralis-Setup.exe"
Icon "..\src-tauri\icons\icon.ico"
UninstallIcon "..\src-tauri\icons\icon.ico"
InstallDir "$LOCALAPPDATA\Programs\Neuralis"
InstallDirRegKey HKCU "${KEY}" "InstallLocation"
RequestExecutionLevel user
XPStyle on
InstProgressFlags smooth
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow
SetOverwrite on
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Neuralis"
VIAddVersionKey "FileDescription" "Neuralis Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

Page custom Start StartLeave
Page instfiles "" Working
Page custom Done DoneLeave
UninstPage custom un.Start
UninstPage instfiles "" un.Working

LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Polish.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Russian.nlf"
!macro T name en pl ru
  LangString ${name} ${LANG_ENGLISH} "${en}"
  LangString ${name} ${LANG_POLISH} "${pl}"
  LangString ${name} ${LANG_RUSSIAN} "${ru}"
!macroend
!insertmacro T T_LEAD "Your notes and files as a living brain. Everything stays on this computer." "Twoje notatki i pliki jako żywy mózg. Wszystko zostaje na tym komputerze." "Ваши заметки и файлы как живой мозг. Всё остаётся на этом компьютере."
!insertmacro T T_FOLDER "Install to" "Folder instalacji" "Папка установки"
!insertmacro T T_CHANGE "Change" "Zmień" "Изменить"
!insertmacro T T_DESK "Put a shortcut on the desktop" "Dodaj skrót na pulpicie" "Создать ярлык на рабочем столе"
!insertmacro T T_BOOT "Start with Windows" "Uruchamiaj razem z Windows" "Запускать вместе с Windows"
!insertmacro T T_INSTALL "Install" "Zainstaluj" "Установить"
!insertmacro T T_WORK "Installing" "Instalowanie" "Установка"
!insertmacro T T_UPDATE "Updating" "Aktualizowanie" "Обновление"
!insertmacro T T_COPY "Copying Neuralis ${VERSION}" "Kopiowanie Neuralis ${VERSION}" "Копирование Neuralis ${VERSION}"
!insertmacro T T_READY "Ready" "Gotowe" "Готово"
!insertmacro T T_AFTER "Neuralis is installed. It will tell you when a new version is out, and one click updates it." "Neuralis jest zainstalowany. Da znać, gdy pojawi się nowa wersja, a zaktualizujesz go jednym kliknięciem." "Neuralis установлен. Он сообщит о новой версии, и обновить его можно одним нажатием."
!insertmacro T T_OPEN "Open Neuralis now" "Otwórz Neuralis teraz" "Открыть Neuralis сейчас"
!insertmacro T T_FINISH "Finish" "Zakończ" "Завершить"
!insertmacro T T_BUSY "Neuralis is still open. Close it, then press Retry." "Neuralis jest nadal otwarty. Zamknij go i naciśnij „Ponów próbę”." "Neuralis ещё открыт. Закройте его и нажмите «Повторить»."
!insertmacro T T_WEB "Neuralis needs Microsoft's free WebView2 Runtime, which is missing on this computer. Open Microsoft's download page now?" "Neuralis potrzebuje bezpłatnego składnika Microsoft WebView2, którego brakuje na tym komputerze. Otworzyć stronę pobierania Microsoft?" "Для Neuralis нужен бесплатный компонент Microsoft WebView2, которого нет на этом компьютере. Открыть страницу загрузки Microsoft?"
!insertmacro T T_BYE "Remove Neuralis?" "Usunąć Neuralis?" "Удалить Neuralis?"
!insertmacro T T_KEEP "Only the app is removed. Your notes, settings and backups stay where they are." "Usuwana jest tylko aplikacja. Notatki, ustawienia i kopie zapasowe zostają na swoim miejscu." "Удаляется только приложение. Заметки, настройки и резервные копии останутся на месте."
!insertmacro T T_REMOVE "Remove" "Usuń" "Удалить"

Var Dpi
Var Quiet ; the updater asked for it: no pages, only progress
Var Update
Var Again
Var Desk
Var Boot
Var Open
Var Title
Var Text
Var Small
Var Path

; Pixels at 100 % to pixels on this screen
!macro PX out v
  IntOp ${out} ${v} * $Dpi
  IntOp ${out} ${out} / 96
!macroend
; One line or button on the page. Its handle is in $0 afterwards.
!macro Put kind x y w h font color text
  !insertmacro PX $R1 ${x}
  !insertmacro PX $R2 ${y}
  !insertmacro PX $R3 ${w}
  !insertmacro PX $R4 ${h}
  ${NSD_Create${kind}} $R1 $R2 $R3 $R4 "${text}"
  Pop $0
  SendMessage $0 ${WM_SETFONT} ${font} 1
  SetCtlColors $0 ${color} ${BG}
!macroend
; The label is separate because Windows draws the text of a dark tick box in black. The box keeps the text for screen readers.
!macro Tick y text var label
  !insertmacro Put CheckBox 36 ${y} 15 20 $Text ${INK} "${text}"
  StrCpy ${var} $0
  System::Call 'uxtheme::SetWindowTheme(p $0, w "DarkMode_Explorer", p 0)'
  !insertmacro Put Label 60 ${y} 266 20 $Text ${INK} "${text}"
  nsDialogs::SetUserData $0 ${var}
  ${NSD_OnClick} $0 ${label}
!macroend

!macro Shared un
Function ${un}Window
  System::Call 'user32::GetDC(p 0) p .r0'
  System::Call 'gdi32::GetDeviceCaps(p r0, i 88) i .s'
  Pop $Dpi
  System::Call 'user32::ReleaseDC(p 0, p r0)'
  System::Call 'uxtheme::#135(i 2)' ; dark buttons
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)' ; dark title bar
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x100805, i 4)' ; in the colour of the page (Windows 11)
  CreateFont $Title "Segoe UI Semibold" 26 600
  CreateFont $Text "Segoe UI" 10 400
  CreateFont $Small "Segoe UI" 9 400
  SetCtlColors $HWNDPARENT "" ${BG}
  ; 800 x 480 inside the frame, in the middle of the screen
  !insertmacro PX $R1 800
  !insertmacro PX $R2 480
  System::Call '*(i 0, i 0, i R1, i R2) p .r1'
  System::Call 'user32::GetWindowLong(p $HWNDPARENT, i -16) i .r2'
  System::Call 'user32::AdjustWindowRect(p r1, i r2, i 0)'
  System::Call '*$1(i .r3, i .r4, i .r5, i .r6)'
  System::Free $1
  IntOp $5 $5 - $3
  IntOp $6 $6 - $4
  System::Call 'user32::GetSystemMetrics(i 0) i .r3'
  System::Call 'user32::GetSystemMetrics(i 1) i .r4'
  IntOp $3 $3 - $5
  IntOp $3 $3 / 2
  IntOp $4 $4 - $6
  IntOp $4 $4 / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r3, i r4, i r5, i r6, i 0x14)'
  ; Of the standard parts only the main button is kept; the pages get the left side.
  !insertmacro Hide 2
  !insertmacro Hide 3
  !insertmacro Hide 1028
  !insertmacro Hide 1256
  !insertmacro Hide 1035
  GetDlgItem $0 $HWNDPARENT 1018
  !insertmacro Move $0 0 0 340 396
  GetDlgItem $0 $HWNDPARENT 1
  !insertmacro Move $0 36 408 150 38
  SendMessage $0 ${WM_SETFONT} $Text 1
  System::Call 'uxtheme::SetWindowTheme(p $0, w "DarkMode_Explorer", p 0)'
  ; The picture on the right, scaled smoothly to this screen
  InitPluginsDir
  File "/oname=$PLUGINSDIR\art.jpg" "art.jpg"
  !insertmacro PX $R1 340
  !insertmacro PX $R2 460
  !insertmacro PX $R3 480
  System::Call '*(i 1, p 0, i 0, i 0) p .r1'
  System::Call 'gdiplus::GdiplusStartup(*p .r2, p r1, p 0)'
  System::Free $1
  System::Call 'gdiplus::GdipLoadImageFromFile(w "$PLUGINSDIR\art.jpg", *p .r3) i .r9'
  System::Call 'user32::GetDC(p 0) p .r4'
  System::Call 'gdi32::CreateCompatibleDC(p r4) p .r5'
  System::Call 'gdi32::CreateCompatibleBitmap(p r4, i R2, i R3) p .r6'
  System::Call 'gdi32::SelectObject(p r5, p r6) p .r7'
  System::Call 'gdiplus::GdipCreateFromHDC(p r5, *p .r8)'
  System::Call 'gdiplus::GdipSetInterpolationMode(p r8, i 7)'
  System::Call 'gdiplus::GdipSetPixelOffsetMode(p r8, i 2)'
  IntOp $R4 $R2 + 4 ; a little larger than its place, or its edges would blend with black
  IntOp $R5 $R3 + 4
  System::Call 'gdiplus::GdipDrawImageRectI(p r8, p r3, i -2, i -2, i R4, i R5)'
  System::Call 'gdiplus::GdipDeleteGraphics(p r8)'
  System::Call 'gdiplus::GdipDisposeImage(p r3)'
  System::Call 'gdi32::SelectObject(p r5, p r7)'
  System::Call 'gdi32::DeleteDC(p r5)'
  System::Call 'user32::ReleaseDC(p 0, p r4)'
  System::Call 'user32::CreateWindowEx(i 0, w "STATIC", w "", i 0x5000000E, i R1, i 0, i R2, i R3, p $HWNDPARENT, p 0, p 0, p 0) p .r0'
  SendMessage $0 0x172 0 $6
FunctionEnd
; The page Windows shows while files are copied
Function ${un}Working
  GetDlgItem $0 $HWNDPARENT 1
  ShowWindow $0 ${SW_HIDE}
  FindWindow $1 "#32770" "" $HWNDPARENT
  !insertmacro Move $1 0 0 340 396
  SetCtlColors $1 ${INK} ${BG}
  ; Everything goes except the line of text and the bar.
  StrCpy $0 0
  ${Do}
    FindWindow $0 "" "" $1 $0
    ShowWindow $0 ${SW_HIDE}
  ${LoopUntil} $0 = 0
  GetDlgItem $0 $1 1006
  ShowWindow $0 ${SW_SHOW}
  !insertmacro Move $0 36 250 280 22
  SendMessage $0 ${WM_SETFONT} $Text 1
  SetCtlColors $0 ${DIM} ${BG}
  GetDlgItem $0 $1 1004
  ShowWindow $0 ${SW_SHOW}
  !insertmacro Move $0 36 282 268 6
  System::Call 'uxtheme::SetWindowTheme(p $0, w " ", w " ")'
  System::Call 'user32::SetWindowLong(p $0, i -20, i 0)'
  SendMessage $0 ${PBM_SETBARCOLOR} 0 0xFF8A4A
  SendMessage $0 ${PBM_SETBKCOLOR} 0 0x2A1C14
  !insertmacro PX $R1 36
  !insertmacro PX $R2 180
  !insertmacro PX $R3 290
  !insertmacro PX $R4 52
  System::Call 'user32::CreateWindowEx(i 0, w "STATIC", w "$9", i 0x50000000, i R1, i R2, i R3, i R4, p r1, p 0, p 0, p 0) p .r0'
  SendMessage $0 ${WM_SETFONT} $Title 1
  SetCtlColors $0 ${INK} ${BG}
FunctionEnd
; Waits until the app is closed, so its file can be replaced.
Function ${un}Closed
  Push $0
  Push $1
  again:
  StrCpy $1 0
  ${DoWhile} $1 < 20
    ${IfNot} ${FileExists} "$INSTDIR\Neuralis.exe"
      Goto free
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\Neuralis.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      Goto free
    ${EndIf}
    Sleep 400
    IntOp $1 $1 + 1
    ${If} $Update <> 1
    ${AndIf} $1 > 3
      ${Break}
    ${EndIf}
  ${Loop}
  MessageBox MB_RETRYCANCEL|MB_ICONINFORMATION "$(T_BUSY)" /SD IDCANCEL IDRETRY again
  SetErrorLevel 2
  Quit
  free:
  Pop $1
  Pop $0
FunctionEnd
Function ${un}Label ; a click on the text ticks the box in front of it
  Pop $0
  nsDialogs::GetUserData $0
  Pop $0
  ${NSD_GetState} $0 $1
  IntOp $1 $1 !
  ${NSD_SetState} $0 $1
FunctionEnd
!macroend
!macro Hide id
  GetDlgItem $0 $HWNDPARENT ${id}
  ShowWindow $0 ${SW_HIDE}
!macroend
!macro Move handle x y w h
  !insertmacro PX $R1 ${x}
  !insertmacro PX $R2 ${y}
  !insertmacro PX $R3 ${w}
  !insertmacro PX $R4 ${h}
  System::Call 'user32::SetWindowPos(p ${handle}, p 0, i R1, i R2, i R3, i R4, i 0x14)'
!macroend
!macro Button text
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:${text}"
  ShowWindow $0 ${SW_SHOW}
  EnableWindow $0 1
  System::Call 'user32::SetFocus(p r0)'
!macroend
!insertmacro Shared ""
!insertmacro Shared "un."

Function .onInit
  ${GetParameters} $1
  ClearErrors
  ${GetOptions} $1 "/P" $0
  ${IfNot} ${Errors}
    StrCpy $Quiet 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $1 "/UPDATE" $0
  ${IfNot} ${Errors}
    StrCpy $Update 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $1 "/R" $0
  ${IfNot} ${Errors}
    StrCpy $Again 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $1 "/LANG=" $0 ; 1033 English, 1045 Polish, 1049 Russian; otherwise the language of Windows
  ${IfNot} ${Errors}
    StrCpy $LANGUAGE $0
  ${EndIf}
FunctionEnd
Function .onGUIInit
  Call Window
FunctionEnd
Function un.onGUIInit
  Call un.Window
FunctionEnd

Function Start
  ${If} $Quiet = 1
    StrCpy $9 "$(T_UPDATE)"
    Abort
  ${EndIf}
  nsDialogs::Create 1018
  Pop $0
  SetCtlColors $0 ${INK} ${BG}
  !insertmacro Put Label 34 52 290 52 $Title ${INK} "Neuralis"
  !insertmacro Put Label 36 112 280 64 $Text ${DIM} "$(T_LEAD)"
  !insertmacro Put Label 36 204 180 18 $Small ${DIM} "$(T_FOLDER)"
  !insertmacro Put Label 36 226 190 40 $Text ${INK} ""
  StrCpy $Path $0
  Call ShowPath
  !insertmacro Put Button 234 222 82 28 $Small ${INK} "$(T_CHANGE)"
  System::Call 'uxtheme::SetWindowTheme(p $0, w "DarkMode_Explorer", p 0)'
  ${NSD_OnClick} $0 Choose
  !insertmacro Tick 300 "$(T_DESK)" $Desk Label
  ${NSD_Check} $Desk
  !insertmacro Tick 330 "$(T_BOOT)" $Boot Label
  ReadRegStr $1 HKCU "${RUN}" "Neuralis"
  ${If} $1 != ""
    ${NSD_Check} $Boot
  ${EndIf}
  !insertmacro Button "$(T_INSTALL)"
  nsDialogs::Show
FunctionEnd
; A long folder is shortened in the middle, like Windows does it.
Function ShowPath
  System::Call 'user32::GetDC(p $Path) p .r1'
  System::Call 'gdi32::SelectObject(p r1, p $Text) p .r2'
  !insertmacro PX $R1 188
  StrCpy $3 $INSTDIR
  System::Call 'shlwapi::PathCompactPath(p r1, w r3 r3, i R1)'
  System::Call 'gdi32::SelectObject(p r1, p r2)'
  System::Call 'user32::ReleaseDC(p $Path, p r1)'
  ${NSD_SetText} $Path $3
FunctionEnd
Function Choose
  Pop $0
  nsDialogs::SelectFolderDialog "$(T_FOLDER)" "$INSTDIR"
  Pop $0
  ${If} $0 != error
    ; Always a folder of its own, so removing the app can never touch other files.
    StrCpy $1 $0 "" -9
    ${If} $1 != "\Neuralis"
      StrCpy $1 $0 1 -1
      ${If} $1 == "\"
        StrCpy $0 $0 -1
      ${EndIf}
      StrCpy $0 "$0\Neuralis"
    ${EndIf}
    StrCpy $INSTDIR $0
    Call ShowPath
  ${EndIf}
FunctionEnd
Function StartLeave
  ${NSD_GetState} $Desk $Desk
  ${NSD_GetState} $Boot $Boot
  StrCpy $9 "$(T_WORK)"
FunctionEnd

Section
  Call Closed
  SetDetailsPrint textonly
  DetailPrint "$(T_COPY)"
  SetDetailsPrint none
  SetOutPath "$INSTDIR"
  ; An assistant may be using it right now. A running program cannot be replaced, but it can be renamed.
  Delete "$INSTDIR\neuralis-cli.old.exe"
  Rename "$INSTDIR\neuralis-cli.exe" "$INSTDIR\neuralis-cli.old.exe"
  File "${R}\neuralis-cli.exe"
  Delete "$INSTDIR\neuralis-cli.old.exe"
  File "/oname=Neuralis.exe" "${R}\neuralis.exe"
  File /nonfatal "${R}\WebView2Loader.dll" ; only the Linux cross-build has it
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Neuralis.lnk" "$INSTDIR\Neuralis.exe"
  ${If} $Update <> 1 ; an update leaves these as they are
    ${If} $Desk = 1
    ${OrIf} ${Silent}
      CreateShortcut "$DESKTOP\Neuralis.lnk" "$INSTDIR\Neuralis.exe"
    ${EndIf}
    ${If} $Boot = 1
      WriteRegStr HKCU "${RUN}" "Neuralis" '"$INSTDIR\Neuralis.exe"'
    ${ElseIfNot} ${Silent}
      DeleteRegValue HKCU "${RUN}" "Neuralis"
    ${EndIf}
  ${EndIf}
  WriteRegStr HKCU "${KEY}" "DisplayName" "Neuralis"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "kanskiiii"
  WriteRegStr HKCU "${KEY}" "URLInfoAbout" "https://github.com/kanskiiii/Neuralis"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Neuralis.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ; Windows 11 and updated Windows 10 already have Microsoft's WebView2, which draws the interface.
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" 0 done
  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" 0 done
  MessageBox MB_YESNO|MB_ICONINFORMATION "$(T_WEB)" /SD IDNO IDNO done
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/#download"
  done:
SectionEnd
Function .onInstSuccess
  ${If} $Again = 1
    Exec '"$INSTDIR\Neuralis.exe"'
  ${EndIf}
FunctionEnd

Function Done
  ${If} $Quiet = 1
    Abort
  ${EndIf}
  nsDialogs::Create 1018
  Pop $0
  SetCtlColors $0 ${INK} ${BG}
  !insertmacro Put Label 34 132 290 52 $Title ${INK} "$(T_READY)"
  !insertmacro Put Label 36 192 270 90 $Text ${DIM} "$(T_AFTER)"
  !insertmacro Tick 330 "$(T_OPEN)" $Open Label
  ${NSD_Check} $Open
  !insertmacro Button "$(T_FINISH)"
  nsDialogs::Show
FunctionEnd
Function DoneLeave
  ${NSD_GetState} $Open $Again
FunctionEnd

Function un.Start
  nsDialogs::Create 1018
  Pop $0
  SetCtlColors $0 ${INK} ${BG}
  !insertmacro Put Label 34 112 290 96 $Title ${INK} "$(T_BYE)"
  !insertmacro Put Label 36 222 270 90 $Text ${DIM} "$(T_KEEP)"
  StrCpy $9 "Neuralis"
  !insertmacro Button "$(T_REMOVE)"
  nsDialogs::Show
FunctionEnd
Section "Uninstall"
  SetAutoClose true
  Call un.Closed
  SetDetailsPrint none
  ; The vault, database, settings and backups are the user's and stay where they are.
  Delete "$INSTDIR\Neuralis.exe"
  Delete "$INSTDIR\neuralis-cli.exe"
  Delete "$INSTDIR\neuralis-cli.old.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Neuralis.lnk"
  Delete "$DESKTOP\Neuralis.lnk"
  DeleteRegValue HKCU "${RUN}" "Neuralis"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
