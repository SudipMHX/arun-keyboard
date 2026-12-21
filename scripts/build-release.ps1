<#
.SYNOPSIS
    Builds the native GPUI Windows NSIS installer, Portable ZIP archive, and SHA-256 checksums for অরুণ : ARUN.
.DESCRIPTION
    Must be run from Windows PowerShell inside D:\Projects\arun\arun-app (or any subdirectory).
    Outputs release artifacts to <repo_root>\dist-release\.
#>
[CmdletBinding()]
param(
    [switch]$SkipInstallerBuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$WorkspaceCargo = Get-Content -Raw -Path (Join-Path $RepoRoot "Cargo.toml")
if ($WorkspaceCargo -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    $Version = "0.1.0"
}

$ReleaseOutDir = Join-Path $RepoRoot "dist-release"
$PortableStageName = "ARUN-$Version-windows-x64-portable"
$PortableStageDir = Join-Path $ReleaseOutDir $PortableStageName
$PortableZipPath = Join-Path $ReleaseOutDir "$PortableStageName.zip"
$ReleaseExe = Join-Path $RepoRoot "target\release\arun-desktop.exe"
$NsisScript = Join-Path $RepoRoot "packaging\nsis\installer.nsi"
$SetupExeName = "ARUN_${Version}_x64-setup.exe"
$OutSetupPath = Join-Path $ReleaseOutDir $SetupExeName

function Find-MakeNsis {
    $cmd = Get-Command makensis -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $localCandidates = @(
        (Join-Path $env:LOCALAPPDATA "tauri\NSIS-3.13\makensis.exe"),
        (Join-Path $env:LOCALAPPDATA "tauri\NSIS-3.13\Bin\makensis.exe"),
        "C:\Program Files (x86)\NSIS\makensis.exe",
        "C:\Program Files\NSIS\makensis.exe"
    )
    foreach ($candidate in $localCandidates) {
        if (Test-Path $candidate) { return $candidate }
    }
    throw "makensis.exe not found in PATH or standard NSIS installation folders."
}

Write-Host "=== অরুণ : ARUN Release Packager (GPUI Native v$Version) ===" -ForegroundColor Cyan

Push-Location $RepoRoot
try {
    if (-not $SkipInstallerBuild) {
        Write-Host "[1/4] Building native GPUI release binary (arun-desktop.exe)..." -ForegroundColor Yellow
        & cargo build --release -p arun-gpui --bin arun-desktop
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release -p arun-gpui --bin arun-desktop failed with exit code $LASTEXITCODE"
        }
    } else {
        Write-Host "[1/4] Skipping cargo/NSIS rebuild (-SkipInstallerBuild)." -ForegroundColor DarkGray
    }
}
finally {
    Pop-Location
}

if (-not (Test-Path $ReleaseExe)) {
    throw "Release executable not found at $ReleaseExe"
}

if (-not $SkipInstallerBuild -or -not (Test-Path $OutSetupPath)) {
    if (Test-Path $ReleaseOutDir) {
        Remove-Item -Recurse -Force $ReleaseOutDir
    }
    New-Item -ItemType Directory -Path $ReleaseOutDir | Out-Null

    Write-Host "[2/4] Building NSIS installer with makensis..." -ForegroundColor Yellow
    $MakeNsis = Find-MakeNsis
    & $MakeNsis "/DVERSION=$Version" "/DRELEASE_EXE=$ReleaseExe" "/DOUT_FILE=$OutSetupPath" $NsisScript
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $OutSetupPath)) {
        throw "makensis failed with exit code $LASTEXITCODE"
    }
} else {
    Write-Host "[2/4] Reusing existing NSIS installer at $OutSetupPath." -ForegroundColor DarkGray
}

Write-Host "[3/4] Staging Portable ZIP..." -ForegroundColor Yellow
if (Test-Path $PortableStageDir) {
    Remove-Item -Recurse -Force $PortableStageDir
}
New-Item -ItemType Directory -Path $PortableStageDir | Out-Null
New-Item -ItemType Directory -Path (Join-Path $PortableStageDir "assets\dictionaries") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $PortableStageDir "assets\layouts") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $PortableStageDir "docs") -Force | Out-Null

Copy-Item -Path $ReleaseExe -Destination (Join-Path $PortableStageDir "arun-desktop.exe") -Force
Set-Content -Path (Join-Path $PortableStageDir "arun.portable") -Value "ARUN Portable Mode Marker`n" -Encoding UTF8

Copy-Item -Path (Join-Path $RepoRoot "assets\dictionaries\Database.db3") -Destination (Join-Path $PortableStageDir "assets\dictionaries\Database.db3") -Force
Copy-Item -Path (Join-Path $RepoRoot "assets\dictionaries\autodict.dct") -Destination (Join-Path $PortableStageDir "assets\dictionaries\autodict.dct") -Force
Copy-Item -Path (Join-Path $RepoRoot "assets\dictionaries\LICENSE.txt") -Destination (Join-Path $PortableStageDir "assets\dictionaries\LICENSE.txt") -Force
Copy-Item -Path (Join-Path $RepoRoot "assets\layouts\LICENSE.txt") -Destination (Join-Path $PortableStageDir "assets\layouts\LICENSE.txt") -Force

Copy-Item -Path (Join-Path $RepoRoot "LICENSE.txt") -Destination (Join-Path $PortableStageDir "LICENSE.txt") -Force
Copy-Item -Path (Join-Path $RepoRoot "README.md") -Destination (Join-Path $PortableStageDir "README.md") -Force
Copy-Item -Path (Join-Path $RepoRoot "docs\SHORTCUTS.md") -Destination (Join-Path $PortableStageDir "docs\SHORTCUTS.md") -Force
Copy-Item -Path (Join-Path $RepoRoot "docs\TROUBLESHOOTING.md") -Destination (Join-Path $PortableStageDir "docs\TROUBLESHOOTING.md") -Force

Compress-Archive -Path (Join-Path $PortableStageDir "*") -DestinationPath $PortableZipPath -CompressionLevel Optimal -Force
Remove-Item -Recurse -Force $PortableStageDir

Write-Host "[4/4] Generating SHA256SUMS.txt..." -ForegroundColor Yellow
$Checksums = @(
    Get-FileHash -Path $OutSetupPath -Algorithm SHA256
    Get-FileHash -Path $PortableZipPath -Algorithm SHA256
) | ForEach-Object {
    "$($_.Hash.ToLowerInvariant())  $([System.IO.Path]::GetFileName($_.Path))"
}
Set-Content -Path (Join-Path $ReleaseOutDir "SHA256SUMS.txt") -Value $Checksums -Encoding UTF8

Write-Host "Release artifacts created in $ReleaseOutDir :" -ForegroundColor Green
Get-ChildItem -Path $ReleaseOutDir | Format-Table Name, Length, LastWriteTime -AutoSize
