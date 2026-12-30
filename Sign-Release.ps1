# Owner-only release step. Build.cmd must have succeeded first.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][ValidatePattern('^[0-9a-fA-F]{40}$')][string]$Thumbprint,
    [Parameter(Mandatory=$true)][ValidatePattern('^https://')][string]$TimestampUrl,
    [Parameter(Mandatory=$true)][string]$SignTool,
    [string]$MakeNSIS
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$SignTool = (Resolve-Path -LiteralPath $SignTool).Path
$cert = Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint"
if (!$cert.HasPrivateKey -or $cert.NotAfter -le (Get-Date)) { throw 'A valid code-signing certificate with a private key is required.' }
$root = Join-Path $PSScriptRoot 'dist'
$version = (Select-String -Path (Join-Path $PSScriptRoot 'Cargo.toml') -Pattern '^version\s*=\s*"([0-9.]+)"').Matches[0].Groups[1].Value
$zip = Join-Path $PSScriptRoot "PixelVoid-$version-Windows-x64-Signed.zip"
if (Test-Path -LiteralPath $zip) {throw 'Signed archive already exists. Move the previous release first.'}
$setup = Join-Path $PSScriptRoot "PixelVoid-$version-Setup-Signed.exe"
if ($MakeNSIS) {
    $MakeNSIS = (Resolve-Path -LiteralPath $MakeNSIS).Path
    if (Test-Path -LiteralPath $setup) {throw 'Signed installer already exists.'}
}
$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$stage = Join-Path $work 'dist' 
$executables = @('PixelVoid.exe','Checks/PixelVoidChecks.exe')
$files = $executables + @('Check-Windows.cmd','Verify-Windows.cmd','README.md','START-HERE.txt','CHANGELOG.md','Dependency-Notices.txt','TinyAudio-LICENSE.txt','ONNXRuntime-LICENSE.txt','ONNXRuntime-Privacy.md','ONNXRuntime-ThirdPartyNotices.txt','ort-LICENSE.txt','onnxruntime.dll','onnxruntime_providers_shared.dll')
function Set-PixelVoidSignature([string]$File, [string]$Name) {
        & $SignTool sign /fd SHA256 /sha1 $Thumbprint /tr $TimestampUrl /td SHA256 $file
        if ($LASTEXITCODE -ne 0) {throw "Signing failed for $name"}
        & $SignTool verify /pa /tw $file
        if ($LASTEXITCODE -ne 0) {throw "Verification failed for $name"}
        $sig = Get-AuthenticodeSignature -LiteralPath $file
        if ($sig.Status -ne 'Valid' -or !$sig.TimeStamperCertificate -or $sig.SignerCertificate.Thumbprint -ne $Thumbprint) {throw "Unexpected signer or timestamp for $name"}
}
try {
    New-Item -Path (Join-Path $stage 'Checks') -ItemType Directory -Force | Out-Null
    $manifest = Get-Content -LiteralPath (Join-Path $root 'SHA256SUMS.txt')
    foreach ($name in $files) {
        $source = Join-Path $root $name
        $target = Join-Path $stage $name
        Copy-Item -LiteralPath $source -Destination $target
        $digest = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
        if ($manifest -notcontains "$digest  $name") { throw "Missing or changed build file $name" }
    }
    foreach ($name in $executables) {
        $file = Join-Path $stage $name
        Set-PixelVoidSignature -File $file -Name $name
    }
    $files | Sort-Object | ForEach-Object {
        (Get-FileHash -LiteralPath (Join-Path $stage $_) -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + $_
    } | Set-Content -Encoding ascii -LiteralPath (Join-Path $stage 'SHA256SUMS.txt')
    if ($MakeNSIS) {
        $pack = Join-Path $work 'packaging'
        New-Item -Path $pack -ItemType Directory | Out-Null
        foreach ($asset in @('setup.nsi','PixelVoid.ico')) {
            Copy-Item -LiteralPath (Join-Path $PSScriptRoot "packaging\$asset") -Destination $pack
        }
        $script = Join-Path $pack 'setup.nsi'
        & $MakeNSIS /V2 $script
        if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed.' }
        $built = Join-Path $pack "PixelVoid-$version-Setup.exe"
        Set-PixelVoidSignature -File $built -Name 'installer'
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($stage,$zip)
    Get-FileHash -LiteralPath $zip -Algorithm SHA256
    if ($MakeNSIS) {
        [IO.File]::Copy($built,$setup,$false)
        Get-FileHash -LiteralPath $setup -Algorithm SHA256
    }
} finally {
    if (Test-Path -LiteralPath $work) {Remove-Item -LiteralPath $work -Recurse -Force}
}
