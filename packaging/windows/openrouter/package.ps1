# Rakit ZIP portable fork OpenRouter dari build release yang sudah ada:
#
#   packaging\windows\openrouter\package.ps1 -TargetDir C:\path\to\target -OutDir dist
#
# TargetDir adalah CARGO_TARGET_DIR (berisi x86_64-pc-windows-msvc\release\hex.exe
# dan hex-console.exe dari `cargo build --release -p hex -p hex-console`,
# dibangun dengan TRANSCRIBE_CMAKE_ARGS=-DGGML_NATIVE=OFF).
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$TargetDir,
    [Parameter(Mandatory)] [string]$OutDir
)
$ErrorActionPreference = 'Stop'

$here = $PSScriptRoot
$root = Resolve-Path (Join-Path $here '..\..\..')
$release = Join-Path $TargetDir 'x86_64-pc-windows-msvc\release'
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$commit = (git -C $root rev-parse --short=8 HEAD).Trim()
$name = "hex-openrouter-$version-$commit-windows-x64"

$exe = Join-Path $release 'hex.exe'
$console = Join-Path $release 'hex-console.exe'
foreach ($file in $exe, $console) {
    if (-not (Test-Path -LiteralPath $file)) { throw "Build dulu: $file gak ada." }
}
foreach ($file in $exe, $console) {
    $bytes = [IO.File]::ReadAllBytes($file)
    if ($bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) { throw "$file bukan executable Windows." }
}

New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$stage = Join-Path $OutDir $name
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory $stage | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $stage 'hex.exe')
Copy-Item -LiteralPath $console -Destination (Join-Path $stage 'hex.com')
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $stage
Copy-Item -LiteralPath (Join-Path $root 'THIRD_PARTY_NOTICES.md') -Destination $stage
foreach ($file in 'Pasang-Hex.cmd', 'Pasang-Hex.ps1', 'BACA-DULU.txt') {
    Copy-Item -LiteralPath (Join-Path $here $file) -Destination $stage
}

$zip = Join-Path $OutDir "$name.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath "$zip.sha256" -Value "$hash  $name.zip" -Encoding ASCII
Write-Host "Paket: $zip"
Write-Host "SHA256: $hash"
