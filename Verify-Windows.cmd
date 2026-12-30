@echo off
setlocal
cd /d "%~dp0"
echo Checking the extracted PixelVoid files...
powershell.exe -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $manifest=Get-Content -LiteralPath '.\SHA256SUMS.txt'; if(!$manifest){throw 'Empty manifest'}; $seen=@{}; foreach($row in $manifest){if($row -notmatch '^([0-9a-f]{64})  ((?:Checks/)?[A-Za-z0-9_.-]+)$'){throw 'Invalid manifest line'}; $expected=$Matches[1]; $file=$Matches[2]; if($seen.ContainsKey($file)){throw 'Duplicate entry'}; $seen[$file]=1; if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected){throw ('Mismatch: '+$file)}; Write-Host ('OK  '+$file)}; foreach($required in @('PixelVoid.exe','PixelVoid-Desktop.ico','Checks/PixelVoidChecks.exe','onnxruntime.dll','onnxruntime_providers_shared.dll','README.md','START-HERE.txt','Check-Windows.cmd','Verify-Windows.cmd','CHANGELOG.md','Dependency-Notices.txt','TinyAudio-LICENSE.txt','ONNXRuntime-LICENSE.txt','ONNXRuntime-Privacy.md','ONNXRuntime-ThirdPartyNotices.txt','ort-LICENSE.txt')){if(!$seen.ContainsKey($required)){throw ('Missing entry '+$required)}}"
if errorlevel 1 (
    echo Check failed. Extract a fresh copy and compare again.
    pause
    exit /b 1
)
echo All listed files match. This checks for corruption, not publisher identity.
pause
