# Construction des installeurs Windows de FORT_CORE (NSIS .exe + MSI).
#
#   powershell -ExecutionPolicy Bypass -File scripts\build.ps1
#
# Compilation et packaging séquentiels : un seul processus lourd à la fois.

$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

Write-Host "[1/4] verification de cargo-packager"
if (-not (Get-Command cargo-packager -ErrorAction SilentlyContinue)) {
    cargo install cargo-packager --locked
}

Write-Host "[2/4] compilation release (LTO fat, opt-level z)"
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "cargo build a echoue" }

Write-Host "[3/4] installeur NSIS (.exe)"
cargo packager --release --formats nsis
if ($LASTEXITCODE -ne 0) { throw "packaging NSIS a echoue" }

Write-Host "[4/4] installeur MSI"
cargo packager --release --formats wix
if ($LASTEXITCODE -ne 0) { throw "packaging MSI a echoue" }

Write-Host "Artefacts dans dist\"
Get-ChildItem dist -ErrorAction SilentlyContinue
