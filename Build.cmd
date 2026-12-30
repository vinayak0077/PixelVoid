@echo off
setlocal
cd /d "%~dp0"
cargo build --release --locked || exit /b 1
if not exist dist mkdir dist
if not exist dist\Checks mkdir dist\Checks
copy /y target\release\pixelvoid.exe dist\PixelVoid.exe || exit /b 1
copy /y packaging\PixelVoid-Desktop.ico dist\ || exit /b 1
copy /y runtime-win-x64\* dist\ || exit /b 1
copy /y third_party\tinyaudio\LICENSE dist\TinyAudio-LICENSE.txt || exit /b 1
for %%F in (README.md START-HERE.txt CHANGELOG.md Dependency-Notices.txt Verify-Windows.cmd Check-Windows.cmd) do (
    copy /y "%%F" dist\ || exit /b 1
)
cargo test --release --locked --no-run --message-format=json >target\test-build.json || exit /b 1
powershell.exe -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; $tests=@(Get-Content 'target/test-build.json' | ForEach-Object {ConvertFrom-Json $_} | Where-Object {$_.executable -and $_.profile.test -and $_.target.name -eq 'pixelvoid'}); if ($tests.Count -ne 1) {throw 'Test executable missing'}; Copy-Item -LiteralPath $tests[0].executable -Destination 'dist/Checks/PixelVoidChecks.exe' -Force; Set-Location dist; $files=@('PixelVoid.exe','PixelVoid-Desktop.ico','Checks/PixelVoidChecks.exe','Check-Windows.cmd','Verify-Windows.cmd','README.md','START-HERE.txt','CHANGELOG.md','Dependency-Notices.txt','TinyAudio-LICENSE.txt')+@(Get-ChildItem ../runtime-win-x64 -File | ForEach-Object {$_.Name}); $files | Sort-Object | ForEach-Object {(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant()+'  '+$_} | Set-Content -Encoding ascii SHA256SUMS.txt"
if errorlevel 1 exit /b 1
if exist ffmpeg.exe copy /y ffmpeg.exe dist\ffmpeg.exe
echo Run dist\PixelVoid.exe with ffmpeg.exe beside it or on PATH.
