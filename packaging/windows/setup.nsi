Unicode true
!include "nsDialogs.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RainyPDF"
!define ICON "..\..\apps\desktop\src-tauri\icons\icon.ico"
Name "RAINY PDF"
Caption "RAINY PDF суулгах"
UninstallCaption "RAINY PDF устгах"
OutFile "..\..\dist-windows\RAINY-PDF-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\RainyPDF"
RequestExecutionLevel user
Icon "${ICON}"
UninstallIcon "${ICON}"
SetCompressor /SOLID lzma
BrandingText "RAINY PDF  1.1.3  ·  Windows x64"
ShowInstDetails nevershow
ShowUninstDetails nevershow
MiscButtonText "Буцах" "Үргэлжлүүлэх" "Цуцлах" "Хаах"
InstallButtonText "Суулгах"
UninstallButtonText "Устгах"
CompletedText "Амжилттай дууслаа"
Font "Segoe UI" 10
Page custom Welcome WelcomeLeave
Page instfiles
Page custom Finish FinishLeave
UninstPage custom un.Confirm
UninstPage instfiles
Var Shortcut
Var Launch
Var IconHandle
Var Logo
Var ChooseShortcut
Function .onInit
  StrCpy $ChooseShortcut 1
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Windows x64 үйлдлийн систем шаардлагатай." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Function Welcome
  nsDialogs::Create 1018
  Pop $0
  InitPluginsDir
  File /oname=$PLUGINSDIR\rain.ico "${ICON}"
  ${NSD_CreateIcon} 0 0 28u 28u ""
  Pop $Logo
  ${NSD_SetIcon} $Logo "$PLUGINSDIR\rain.ico" $IconHandle
  ${NSD_CreateLabel} 36u 3u 80% 28u "RAINY PDF-ийг компьютертээ суулгана уу."
  Pop $0
  ${NSD_CreateLabel} 0 34u 100% 34u "PDF файлыг унших, засах, нэгтгэх, шахах, гарын үсэг зурах боломжтой. Microsoft Edge WebView2 шаардлагатай."
  Pop $0
  ${NSD_CreateLabel} 0 70u 100% 29u "Суулгах хавтас$\r$\n$INSTDIR"
  Pop $0
  ${NSD_CreateCheckbox} 0 104u 100% 20u "Дэлгэц дээр товчлол үүсгэх"
  Pop $Shortcut
  ${NSD_Check} $Shortcut
  nsDialogs::Show
FunctionEnd
Function WelcomeLeave
  ${NSD_GetState} $Shortcut $ChooseShortcut
  ${NSD_FreeIcon} $IconHandle
FunctionEnd

Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "..\..\target\release\rainypdf.exe"
  File "..\..\LICENSE"
  File /oname=FONT-LICENSE.txt "..\..\crates\pdf-core\fonts\LICENSE.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\RAINY PDF.lnk" "$INSTDIR\rainypdf.exe"
  ${If} $ChooseShortcut == 1
    CreateShortcut "$DESKTOP\RAINY PDF.lnk" "$INSTDIR\rainypdf.exe"
  ${EndIf}
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "RAINY PDF"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "RAINY PDF"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "1.1.3"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\rainypdf.exe"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Classes\RainyPDF.Document\shell\open\command" "" '"$INSTDIR\rainypdf.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.pdf\OpenWithProgids" "RainyPDF.Document" ""
SectionEnd

Function Finish
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 20u 100% 36u "RAINY PDF амжилттай суулгагдлаа.$\r$\nҮндсэн хэл нь монгол. Хэлийг MN / EN цэснээс солино."
  Pop $0
  ${NSD_CreateCheckbox} 0 70u 100% 16u "RAINY PDF-ийг одоо нээх"
  Pop $Launch
  ${NSD_Check} $Launch
  nsDialogs::Show
FunctionEnd

Function FinishLeave
  ${If} $Launch != ""
    ${NSD_GetState} $Launch $0
    ${If} $0 == 1
      Exec '"$INSTDIR\rainypdf.exe"'
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.Confirm
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 20u 100% 60u "RAINY PDF-ийг устгах уу?$\r$\n$\r$\nХувийн PDF баримтууд хэвээр үлдэнэ. Програмыг эхлээд хаана уу."
  Pop $0
  nsDialogs::Show
FunctionEnd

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
