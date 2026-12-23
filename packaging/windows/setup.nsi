Unicode true
!include "nsDialogs.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RainyPDF"
!define ICON "..\..\apps\desktop\src-tauri\icons\icon.ico"
Name "RAINY PDF"
Caption "RAINY PDF суулгах"
UninstallCaption "RAINY PDF устгах"
!ifdef OFFLINE
OutFile "..\..\dist-windows\RAINY-PDF-1.2.2-Offline-Setup-x64.exe"
!define RUNTIME_INFO "Microsoft WebView2 багтсан тул интернэт шаардлагагүй."
!else
!define RUNTIME_INFO "Шаардлагатай бол Microsoft WebView2-г интернэтээр татаж суулгана."
OutFile "..\..\dist-windows\RAINY-PDF-Setup-x64.exe"
!endif
InstallDir "$LOCALAPPDATA\Programs\RainyPDF"
RequestExecutionLevel user
SetCompressor zlib
VIProductVersion "1.2.2.0"
VIAddVersionKey "ProductName" "RAINY PDF"
VIAddVersionKey "FileDescription" "RAINY PDF • Windows x64"
VIAddVersionKey "FileVersion" "1.2.2"
VIAddVersionKey "LegalCopyright" "© RAINY"
BrandingText "RAINY   /   PDF     •     1.2.2"
ShowInstDetails nevershow
ShowUninstDetails nevershow
!include "MUI2.nsh"
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "..\..\apps\desktop\src-tauri\icons\header.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "..\..\apps\desktop\src-tauri\icons\sidebar.bmp"
!define MUI_TEXTCOLOR "132949"
!define MUI_BGCOLOR "FFFFFF"
!define MUI_WELCOMEPAGE_TITLE "RAINY PDF"
!define MUI_WELCOMEPAGE_TEXT "PDF унших, засах, нэгтгэх хэрэгслүүд.$\r$\nМонгол болон англи хэлээр ажиллана.$\r$\n$\r$\nӨмнөх хувилбарыг хаагаад үргэлжлүүлнэ үү. ${RUNTIME_INFO}$\r$\n$\r$\nСуулгах хавтас$\r$\n$INSTDIR"
!define MUI_WELCOMEPAGE_BUTTON "Суулгах"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW Localize
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_HEADER_TEXT "RAINY PDF суулгаж байна"
!define MUI_PAGE_HEADER_SUBTEXT "Суулгаж дуустал түр хүлээнэ үү."
!define MUI_PAGE_CUSTOMFUNCTION_SHOW Localize
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "Суулгаж дууслаа"
!define MUI_FINISHPAGE_TEXT "RAINY PDF ашиглахад бэлэн боллоо.$\r$\n$\r$\nХэлээ MN / EN цэснээс сонгоорой."
!define MUI_FINISHPAGE_RUN "$INSTDIR\rainypdf.exe"
!define MUI_FINISHPAGE_RUN_TEXT "RAINY PDF нээх"
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Дэлгэц дээр товчлол үүсгэх"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopLink
!define MUI_FINISHPAGE_BUTTON "Дуусгах"
!insertmacro MUI_PAGE_FINISH
!define MUI_PAGE_HEADER_TEXT "RAINY PDF устгах"
!define MUI_PAGE_HEADER_SUBTEXT "Таны PDF баримтууд хэвээр үлдэнэ."
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Програмыг хаагаад устгах товчийг дарна уу."
!define MUI_UNCONFIRMPAGE_TEXT_LOCATION "Устгах хавтас"
!insertmacro MUI_UNPAGE_CONFIRM
!define MUI_PAGE_HEADER_TEXT "RAINY PDF устгаж байна"
!define MUI_PAGE_HEADER_SUBTEXT "Түр хүлээнэ үү."
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Function Localize
  GetDlgItem $0 $HWNDPARENT 2
  SendMessage $0 ${WM_SETTEXT} 0 "STR:Цуцлах"
  GetDlgItem $0 $HWNDPARENT 3
  SendMessage $0 ${WM_SETTEXT} 0 "STR:Буцах"
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:Суулгах"
FunctionEnd
Function DesktopLink
  CreateShortcut "$DESKTOP\RAINY PDF.lnk" "$INSTDIR\rainypdf.exe"
FunctionEnd
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Windows x64 үйлдлийн систем шаардлагатай." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section
  SetShellVarContext current
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    InitPluginsDir
    DetailPrint "Microsoft Edge WebView2 суулгаж байна…"
    SetCompress off
    File /oname=$PLUGINSDIR\WebView2.exe "..\..\target\WebView2.exe"
    SetCompress auto
    ExecWait '"$PLUGINSDIR\WebView2.exe" /silent /install' $1
    ${If} $1 != 0
      MessageBox MB_OK|MB_ICONSTOP "WebView2 суулгаж чадсангүй. Алдааны код $1" /SD IDOK
      SetErrorLevel 1
      Abort
    ${EndIf}
  ${EndIf}
  SetOutPath "$INSTDIR"
  File "..\..\target\release\rainypdf.exe"
  File "..\..\LICENSE"
  File /oname=FONT-LICENSE.txt "..\..\crates\pdf-core\fonts\LICENSE.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\RAINY PDF.lnk" "$INSTDIR\rainypdf.exe"
  IfSilent 0 +2
    Call DesktopLink
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "RAINY PDF"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "RAINY PDF"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "1.2.2"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\rainypdf.exe"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Classes\RainyPDF.Document\shell\open\command" "" '"$INSTDIR\rainypdf.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.pdf\OpenWithProgids" "RainyPDF.Document" ""
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$INSTDIR\rainypdf.exe"
  IfFileExists "$INSTDIR\rainypdf.exe" 0 +3
    MessageBox MB_OK "RAINY PDF-ийг хааж дахин оролдоно уу." /SD IDOK
    Abort
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\FONT-LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  Delete "$SMPROGRAMS\RAINY PDF.lnk"
  Delete "$DESKTOP\RAINY PDF.lnk"
  DeleteRegKey HKCU "${UNKEY}"
  DeleteRegKey HKCU "Software\Classes\RainyPDF.Document"
  DeleteRegValue HKCU "Software\Classes\.pdf\OpenWithProgids" "RainyPDF.Document"
  RMDir "$INSTDIR"
SectionEnd
