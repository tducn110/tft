Unicode true
!include "FileFunc.nsh"
Name "TFT Overlay VN Portable"
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\tft-overlay-vn\portable\${PAYLOAD_ID}"
RequestExecutionLevel user
SilentInstall silent
SetCompressor /SOLID lzma

Section
  IfFileExists "$INSTDIR\payload.ready" run
  ClearErrors
  SetOutPath "$INSTDIR"
  IfErrors failed
  File "${PAYLOAD_DIR}\*"
  IfErrors failed
  FileOpen $0 "$INSTDIR\payload.ready" w
  IfErrors failed
  FileClose $0
run:
  ${GetParameters} $0
  ClearErrors
  ExecWait '"$INSTDIR\tft-overlay.exe" $0' $1
  IfErrors failed
  SetErrorLevel $1
  Quit
failed:
  SetErrorLevel 1
SectionEnd
