<#
.SYNOPSIS
  Build Folio native Windows binaries (`folio.exe`, `folio-cli.exe`) and package
  the Windows MSI installer, Inno Setup EXE wizard, and portable ZIP archive.

.DESCRIPTION
  Produces static-CRT (`+crt-static`) native Windows binaries with embedded
  Folio icon and Tervixa Corp VERSIONINFO, then generates:
    1. Folio-<version>-<arch>.msi         (WiX v5 dual-scope MSI)
    2. Folio-<version>-<arch>-Setup.exe   (Inno Setup 6 wizard, if ISCC is installed)
    3. Folio-<version>-<arch>-portable.zip
    4. SHA256SUMS.txt

.EXAMPLE
  .\packaging\windows\package.ps1
  .\packaging\windows\package.ps1 -Arch arm64 -SkipBuild
#>
[CmdletBinding()]
param(
    [ValidateSet("x64", "arm64")]
    [string]$Arch = "x64",
    [string]$Version = "",
    [string]$OutDir = "dist",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Push-Location $RepoRoot

try {
    if (-not $Version) {
        $CargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
        if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            throw "Could not detect workspace version from Cargo.toml"
        }
    }

    $Target = if ($Arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
    $WixArch = if ($Arch -eq "arm64") { "arm64" } else { "x64" }
    $BinDir = Join-Path $RepoRoot "target\$Target\release"
    $DistDir = if ([System.IO.Path]::IsPathRooted($OutDir)) { $OutDir } else { Join-Path $RepoRoot $OutDir }
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

    Write-Host "==> Packaging Folio $Version for Windows ($Target)" -ForegroundColor Cyan

    if (-not $SkipBuild) {
        $env:FOLIO_REQUIRE_WINRES = "1"
        $FlagVar = "CARGO_TARGET_" + ($Target.ToUpper() -replace "-", "_") + "_RUSTFLAGS"
        [Environment]::SetEnvironmentVariable($FlagVar, "-C target-feature=+crt-static")
        & cargo build --release --target $Target -p folio -p folio-cli
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    }

    $FolioExe = Join-Path $BinDir "folio.exe"
    $FolioCliExe = Join-Path $BinDir "folio-cli.exe"
    if (-not (Test-Path $FolioExe)) { throw "Missing binary: $FolioExe" }
    if (-not (Test-Path $FolioCliExe)) { throw "Missing binary: $FolioCliExe" }

    # Verify embedded VERSIONINFO metadata on folio.exe
    $VerInfo = (Get-Item $FolioExe).VersionInfo
    Write-Host "    folio.exe ProductName=$($VerInfo.ProductName) Company=$($VerInfo.CompanyName) Version=$($VerInfo.ProductVersion)" -ForegroundColor DarkGray
    if ($VerInfo.ProductName -notlike "Folio*") {
        throw "folio.exe is missing expected Folio VERSIONINFO (ProductName='$($VerInfo.ProductName)')"
    }

    $Artifacts = @()

    # 1. WiX v5 dual-scope MSI
    $WixCmd = Get-Command wix -ErrorAction SilentlyContinue
    if ($WixCmd) {
        $MsiPath = Join-Path $DistDir "Folio-$Version-$Arch.msi"
        Write-Host "==> Building MSI installer: $MsiPath" -ForegroundColor Cyan
        & wix build (Join-Path $RepoRoot "packaging\windows\folio.wxs") `
            -ext WixToolset.UI.wixext `
            -arch $WixArch `
            -d "Version=$Version" `
            -d "BinDir=$BinDir" `
            -d "RepoRoot=$RepoRoot" `
            -o $MsiPath
        if ($LASTEXITCODE -ne 0) { throw "wix build failed with exit code $LASTEXITCODE" }
        $Artifacts += $MsiPath
    } else {
        Write-Warning "WiX Toolset v5 ('wix') not found on PATH; skipping .msi build."
    }

    # 2. Inno Setup 6 EXE Setup Wizard (x64)
    $IsccPath = $null
    $IsccCmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($IsccCmd) {
        $IsccPath = $IsccCmd.Source
    } else {
        $DefaultIscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
        if (Test-Path $DefaultIscc) { $IsccPath = $DefaultIscc }
    }
    if ($IsccPath -and $Arch -eq "x64") {
        Write-Host "==> Building Inno Setup EXE installer..." -ForegroundColor Cyan
        & $IsccPath `
            "/Qp" `
            "/DVersion=$Version" `
            "/DBinDir=$BinDir" `
            "/DOutDir=$DistDir" `
            "/DArchLabel=$Arch" `
            (Join-Path $RepoRoot "packaging\windows\folio-setup.iss")
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }
        $Artifacts += (Join-Path $DistDir "Folio-$Version-$Arch-Setup.exe")
    } else {
        Write-Warning "Inno Setup 6 ('ISCC.exe') not found or arch != x64; skipping Setup.exe build."
    }

    # 3. Portable ZIP bundle (including dedicated Folio folders)
    $StageDir = Join-Path $DistDir "Folio-$Version-$Arch-portable"
    if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
    New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
    foreach ($Sub in @("Templates", "Dictionaries", "Plugins", "Themes")) {
        New-Item -ItemType Directory -Force -Path (Join-Path $StageDir $Sub) | Out-Null
        Copy-Item (Join-Path $RepoRoot "packaging\windows\README-folders.txt") (Join-Path $StageDir "$Sub\README.txt")
    }
    Copy-Item $FolioExe $StageDir
    Copy-Item $FolioCliExe $StageDir
    foreach ($Doc in @("LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "ATTRIBUTION.md")) {
        Copy-Item (Join-Path $RepoRoot $Doc) $StageDir
    }
    $ZipPath = Join-Path $DistDir "Folio-$Version-$Arch-portable.zip"
    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
    Write-Host "==> Building portable ZIP: $ZipPath" -ForegroundColor Cyan
    Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal
    Remove-Item -Recurse -Force $StageDir
    $Artifacts += $ZipPath

    # 4. SHA-256 Checksums
    $ChecksumLines = foreach ($File in $Artifacts) {
        if (Test-Path $File) {
            $Hash = (Get-FileHash -Algorithm SHA256 $File).Hash.ToLowerInvariant()
            "$Hash  $(Split-Path -Leaf $File)"
        }
    }
    $SumsPath = Join-Path $DistDir "SHA256SUMS-$Arch.txt"
    $ChecksumLines | Set-Content -Encoding UTF8 $SumsPath
    Write-Host "`n==> Windows packaging complete! Artifacts in ${DistDir}:" -ForegroundColor Green
    $ChecksumLines | ForEach-Object { Write-Host "    $_" }
}
finally {
    Pop-Location
}
