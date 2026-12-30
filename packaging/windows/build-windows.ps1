# Package the Flutter Windows release bundle into:
#   - Uchat_<version>_windows-x64-setup.exe    (Inno Setup installer)
#   - Uchat_<version>_windows-x64-portable.zip (green/portable folder archive)
#   - Uchat_<version>_windows-x64-portable.exe (single-file 7-Zip SFX)
#
# Usage:
#   flutter --no-version-check build windows --release
#   pwsh ./packaging/windows/build-windows.ps1
[CmdletBinding()]
param(
    [string]$Version = "",
    [string]$BundleDir = "",
    [string]$DistDir = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not $Version) {
    $Version = (Get-Content -LiteralPath (Join-Path $Root "VERSION") -Raw).Trim()
}
if (-not $BundleDir) { $BundleDir = Join-Path $Root "flutter\uchat_app\build\windows\x64\runner\Release" }
if (-not $DistDir) { $DistDir = Join-Path $Root "dist" }

$BundleDir = (Resolve-Path $BundleDir).Path
$exe = Join-Path $BundleDir "uchat_app.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    throw "Missing Flutter Windows bundle executable: $exe"
}
$nativeDll = Join-Path $BundleDir "uchat_app_native.dll"
if (-not (Test-Path -LiteralPath $nativeDll)) {
    $fallback = Join-Path $Root "target\release\uchat_app_native.dll"
    if (Test-Path -LiteralPath $fallback) {
        Copy-Item -LiteralPath $fallback -Destination $nativeDll -Force
    } else {
        throw "Missing Rust bridge DLL uchat_app_native.dll (build with cargokit/cargo first)"
    }
}

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$DistDir = (Resolve-Path $DistDir).Path

$tempRoot = [IO.Path]::GetTempPath()
if ($env:RUNNER_TEMP) { $tempRoot = $env:RUNNER_TEMP }
$stageRoot = Join-Path $tempRoot "Uchat-windows-package"
if (Test-Path -LiteralPath $stageRoot) { Remove-Item -LiteralPath $stageRoot -Recurse -Force }
$appDir = Join-Path $stageRoot "Uchat"
New-Item -ItemType Directory -Force -Path $appDir | Out-Null

Copy-Item -Path (Join-Path $BundleDir "*") -Destination $appDir -Recurse -Force
Copy-Item -LiteralPath (Join-Path $Root "LICENSE") -Destination (Join-Path $appDir "LICENSE") -Force
Copy-Item -LiteralPath (Join-Path $Root "SECURITY.md") -Destination (Join-Path $appDir "SECURITY.md") -Force

# Bundle MSVC runtime DLLs so portable/installer builds work on clean Windows hosts.
$vsWhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path -LiteralPath $vsWhere) {
    $vsPath = & $vsWhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
    if ($vsPath) {
        $redistRoot = Join-Path $vsPath "VC\Redist\MSVC"
        if (Test-Path -LiteralPath $redistRoot) {
            $crtDirs = Get-ChildItem -LiteralPath $redistRoot -Directory |
                Sort-Object Name -Descending |
                ForEach-Object { Get-ChildItem -LiteralPath (Join-Path $_.FullName "x64") -Directory -Filter "Microsoft.VC*.CRT" -ErrorAction SilentlyContinue }
            $crtDir = $crtDirs | Select-Object -First 1
            if ($crtDir) {
                Copy-Item -Path (Join-Path $crtDir.FullName "*.dll") -Destination $appDir -Force
                Write-Host "Bundled MSVC runtime from $($crtDir.FullName)"
            }
        }
    }
}
if (-not (Test-Path -LiteralPath (Join-Path $appDir "vcruntime140.dll"))) {
    Write-Warning "vcruntime140.dll not found in bundle; target machines may need the Visual C++ Redistributable"
}

$zipPath = Join-Path $DistDir "Uchat_${Version}_windows-x64-portable.zip"
if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
Compress-Archive -Path $appDir -DestinationPath $zipPath -CompressionLevel Optimal
Write-Host "Created $zipPath"

$sevenZipCandidates = @(
    (Join-Path $env:ProgramFiles "7-Zip\7z.exe"),
    (Join-Path ${env:ProgramFiles(x86)} "7-Zip\7z.exe")
)
$sevenZip = $sevenZipCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $sevenZip) {
    $cmd = Get-Command 7z.exe -ErrorAction SilentlyContinue
    if ($cmd) { $sevenZip = $cmd.Source }
}
if (-not $sevenZip) { throw "7-Zip (7z.exe) is required to create the portable SFX" }
$sfxModule = Join-Path $Root "third_party\7zip-sfx\7zS.sfx"
if (-not (Test-Path -LiteralPath $sfxModule)) { throw "Missing 7-Zip SFX module: $sfxModule" }
$sfxConfig = @"
;!@Install@!UTF-8!
Title="Uchat Portable"
RunProgram="uchat_app.exe"
;!@InstallEnd@!
"@
$configPath = Join-Path $stageRoot "portable.sfx.txt"
[IO.File]::WriteAllText($configPath, $sfxConfig, (New-Object System.Text.UTF8Encoding($false)))
$payloadPath = Join-Path $stageRoot "payload.7z"
Push-Location $appDir
try {
    & $sevenZip a -t7z -mx=7 $payloadPath "*" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Failed to create 7-Zip payload" }
} finally { Pop-Location }
$portableExe = Join-Path $DistDir "Uchat_${Version}_windows-x64-portable.exe"
if (Test-Path -LiteralPath $portableExe) { Remove-Item -LiteralPath $portableExe -Force }
$outStream = [IO.File]::Create($portableExe)
try {
    foreach ($part in @($sfxModule, $configPath, $payloadPath)) {
        $bytes = [IO.File]::ReadAllBytes($part)
        $outStream.Write($bytes, 0, $bytes.Length)
    }
} finally { $outStream.Dispose() }
Write-Host "Created $portableExe"

$isccCandidates = @(
    (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
    (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe")
)
$iscc = $isccCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $iscc) {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}
if (-not $iscc) { throw "Inno Setup 6 (ISCC.exe) not found" }
$issPath = Join-Path $PSScriptRoot "Uchat.iss"
$iconPath = Join-Path $Root "flutter\uchat_app\windows\runner\resources\app_icon.ico"
& $iscc "/DAppVersion=$Version" "/DSourceDir=$appDir" "/DOutputDir=$DistDir" "/DIconFile=$iconPath" $issPath
if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed" }
$setupExe = Join-Path $DistDir "Uchat_${Version}_windows-x64-setup.exe"
if (-not (Test-Path -LiteralPath $setupExe)) { throw "Installer was not created: $setupExe" }
Write-Host "Created $setupExe"
Write-Host "Windows packaging complete for version $Version"
