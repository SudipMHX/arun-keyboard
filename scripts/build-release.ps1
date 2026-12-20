<#
.SYNOPSIS
    Builds the Windows NSIS installer, Portable ZIP archive, and SHA-256 checksums for অরুণ : ARUN.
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
$DesktopDir = Join-Path $RepoRoot "apps\arun-desktop"
$TauriConfPath = Join-Path $DesktopDir "src-tauri\tauri.conf.json"
$TauriConf = Get-Content -Raw -Path $TauriConfPath | ConvertFrom-Json
$Version = [string]$TauriConf.version

$ReleaseOutDir = Join-Path $RepoRoot "dist-release"
$PortableStageName = "ARUN-$Version-windows-x64-portable"
$PortableStageDir = Join-Path $ReleaseOutDir $PortableStageName
$PortableZipPath = Join-Path $ReleaseOutDir "$PortableStageName.zip"

Write-Host "=== অরুণ : ARUN Release Packager (v$Version) ===" -ForegroundColor Cyan

Push-Location $DesktopDir
try {
    if (-not $SkipInstallerBuild) {
        Write-Host "[1/4] Building NSIS installer with Tauri 2..." -ForegroundColor Yellow
        & pnpm exec tauri build --bundles nsis
        if ($LASTEXITCODE -ne 0) {
            throw "pnpm tauri build --bundles nsis failed with exit code $LASTEXITCODE"
        }
    } else {
        Write-Host "[1/4] Skipping Tauri build (-SkipInstallerBuild)." -ForegroundColor DarkGray
    }
}
finally {
    Pop-Location
}

$ReleaseExe = Join-Path $RepoRoot "target\release\arun-desktop.exe"
if (-not (Test-Path $ReleaseExe)) {
    throw "Release executable not found at $ReleaseExe"
}

$NsisDir = Join-Path $RepoRoot "target\release\bundle\nsis"
$SetupExe = Get-ChildItem -Path $NsisDir -Filter "*-setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $SetupExe) {
    throw "NSIS installer executable not found in $NsisDir"
}

if (Test-Path $ReleaseOutDir) {
    Remove-Item -Recurse -Force $ReleaseOutDir
}
New-Item -ItemType Directory -Path $ReleaseOutDir | Out-Null

Write-Host "[2/4] Copying NSIS installer..." -ForegroundColor Yellow
$OutSetupPath = Join-Path $ReleaseOutDir $SetupExe.Name
Copy-Item -Path $SetupExe.FullName -Destination $OutSetupPath -Force

Write-Host "[3/4] Staging Portable ZIP..." -ForegroundColor Yellow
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
