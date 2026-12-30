Unicode true
RequestExecutionLevel user
Name "PixelVoid 0.2.47"
OutFile "PixelVoid-0.2.47-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\PixelVoid"
Icon "PixelVoid.ico"
UninstallIcon "PixelVoid.ico"
SetCompressor /SOLID zlib
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PixelVoid"
Page components
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section "PixelVoid (FFmpeg required separately)" Main
 SectionIn RO
 SetOutPath "$INSTDIR"
 File /x ffmpeg.exe "..\dist\*.*"
 SetOutPath "$INSTDIR\Checks"
 File "..\dist\Checks\PixelVoidChecks.exe"
 SetOutPath "$INSTDIR"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$SMPROGRAMS\PixelVoid.lnk" "$INSTDIR\PixelVoid.exe" "" "$INSTDIR\PixelVoid-Desktop.ico" 0
 WriteRegStr HKCU "${KEY}" "DisplayName" "PixelVoid"
 WriteRegStr HKCU "${KEY}" "DisplayVersion" "0.2.47"
 WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\PixelVoid.exe"
 WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section /o "Desktop shortcut"
 CreateShortcut "$DESKTOP\PixelVoid.lnk" "$INSTDIR\PixelVoid.exe" "" "$INSTDIR\PixelVoid-Desktop.ico" 0
 WriteRegDWORD HKCU "${KEY}" "DesktopLink" 1
SectionEnd
Section "Uninstall"
 ReadRegDWORD $0 HKCU "${KEY}" "DesktopLink"
 StrCmp $0 1 0 +2
 Delete "$DESKTOP\PixelVoid.lnk"
 Delete "$SMPROGRAMS\PixelVoid.lnk"
 DeleteRegKey HKCU "${KEY}"
 Delete "$INSTDIR\CHANGELOG.md"
 Delete "$INSTDIR\Check-Windows.cmd"
 Delete "$INSTDIR\Checks\PixelVoidChecks.exe"
 Delete "$INSTDIR\Dependency-Notices.txt"
 Delete "$INSTDIR\ONNXRuntime-LICENSE.txt"
 Delete "$INSTDIR\ONNXRuntime-Privacy.md"
 Delete "$INSTDIR\ONNXRuntime-ThirdPartyNotices.txt"
 Delete "$INSTDIR\PixelVoid-Sync.mp4"
 Delete "$INSTDIR\PixelVoid-Desktop.ico"
 Delete "$INSTDIR\PixelVoid.exe"
 Delete "$INSTDIR\README.md"
 Delete "$INSTDIR\Release-Review.txt"
 Delete "$INSTDIR\Run-Release-Check.cmd"
 Delete "$INSTDIR\SHA256SUMS.txt"
 Delete "$INSTDIR\START-HERE.txt"
 Delete "$INSTDIR\TinyAudio-LICENSE.txt"
 Delete "$INSTDIR\Verify-Windows.cmd"
 Delete "$INSTDIR\onnxruntime.dll"
 Delete "$INSTDIR\onnxruntime_providers_shared.dll"
 Delete "$INSTDIR\ort-LICENSE.txt"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR\Checks"
 RMDir "$INSTDIR"
SectionEnd
