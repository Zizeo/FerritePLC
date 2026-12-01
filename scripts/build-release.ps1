# Build the Windows release artifacts in the order the installer needs.
#
# `FerritePLC-Installer` embeds `FerritePLC.exe` at compile time (`include_bytes!`),
# so the application has to exist before the installer crate is linked. Cargo does
# not order two independent binaries of the same workspace, which is why this script
# builds them one at a time instead of relying on a bare `cargo build --release`
# (that still works: the installer then falls back to the `FerritePLC.exe` sitting
# next to it).
#
# Usage: pwsh -File scripts/build-release.ps1 [-Zip] [-SkipStrip]
param(
    [switch]$Zip,
    [switch]$SkipStrip
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# --- 1. application ---------------------------------------------------------
Write-Host '==> building FerritePLC.exe'
& cargo build --release -p ferrite-gui
if ($LASTEXITCODE -ne 0) { throw "cargo build (ferrite-gui) failed with exit code $LASTEXITCODE" }

$app = Join-Path $root 'target\release\FerritePLC.exe'
if (-not (Test-Path $app)) { throw "expected $app to exist after the build" }

# --- 2. installer (embeds the file from step 1) -----------------------------
Write-Host '==> building FerritePLC-Installer.exe'
& cargo build --release -p ferrite-installer
if ($LASTEXITCODE -ne 0) { throw "cargo build (ferrite-installer) failed with exit code $LASTEXITCODE" }

# --- 3. optional strip ------------------------------------------------------
if (-not $SkipStrip) {
    $tool = Get-ChildItem "$(rustc --print sysroot)\lib\rustlib" -Recurse -Filter 'llvm-strip*.exe' `
        -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($tool) {
        & $tool.FullName -s $app (Join-Path $root 'target\release\FerritePLC-Installer.exe')
        if ($LASTEXITCODE -ne 0) { throw "llvm-strip failed with exit code $LASTEXITCODE" }
    } else {
        Write-Warning 'llvm-strip not found (rustup component add llvm-tools-preview); shipping unstripped binaries'
    }
}

# --- 4. report --------------------------------------------------------------
$artifacts = @(
    $app
    Join-Path $root 'target\release\FerritePLC-Installer.exe'
    Join-Path $root 'target\release\ferrite.exe'
)

if ($Zip) {
    $zipPath = Join-Path $root 'target\release\FerritePLC-windows-x64.zip'
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    Compress-Archive -Path $app, (Join-Path $root 'target\release\FerritePLC-Installer.exe') `
        -DestinationPath $zipPath
    $artifacts += $zipPath
}

Get-Item $artifacts |
    Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } } |
    Format-Table -AutoSize
