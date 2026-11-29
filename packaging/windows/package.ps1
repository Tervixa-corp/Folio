<#
.SYNOPSIS
  Build Folio native Windows binaries (`folio.exe`, `folio-cli.exe`), optionally sign them
  with Authenticode (`signtool.exe`), and package the Windows MSI installer, Inno Setup EXE
  wizard, portable ZIP archive, SHA-256 checksums, and structured release manifest.

.DESCRIPTION
  Produces static-CRT (`+crt-static`) native Windows binaries with embedded
  Folio icon and Tervixa Corp VERSIONINFO, then generates:
    1. Folio-<version>-<arch>.msi           (WiX v5 dual-scope MSI)
    2. Folio-<version>-<arch>-Setup.exe     (Inno Setup 6 wizard, if ISCC is installed)
    3. Folio-<version>-<arch>-portable.zip
    4. SHA256SUMS-<arch>.txt
    5. folio-release-manifest-<arch>.json   (update feed / integrity manifest)

  Authenticode signing activates automatically when `-CertPath` or
  `$env:WINDOWS_CERT_PFX_BASE64` is provided.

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
    [string]$Channel = "stable",
    [string]$CertPath = "",
    [string]$CertPassword = "",
    [string]$TimestampUrl = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
Push-Location $RepoRoot

$TempPfxPath = $null
$SignToolPath = $null
$SigningEnabled = $false

function Find-SignTool {
    $cmd = Get-Command signtool -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $kitsRoot = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
    if (Test-Path $kitsRoot) {
        $found = Get-ChildItem -Path $kitsRoot -Recurse -Filter "signtool.exe" -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\(x64|arm64)\\signtool\.exe$' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($found) { return $found.FullName }
    }
    return $null
}

function Invoke-FolioSign {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [Parameter(Mandatory = $true)][string]$Description
    )
    if (-not $script:SigningEnabled) { return }
    if (-not (Test-Path $FilePath)) { throw "Cannot sign missing file: $FilePath" }

    Write-Host "==> Signing $(Split-Path -Leaf $FilePath)..." -ForegroundColor Cyan
    $signArgs = @(
        "sign",
        "/fd", "SHA256",
        "/td", "SHA256",
        "/tr", $script:ResolvedTimestampUrl,
        "/f", $script:ResolvedCertPath,
        "/d", $Description,
        "/du", "https://tervixa.in"
    )
    if ($script:ResolvedCertPassword) {
        $signArgs += @("/p", $script:ResolvedCertPassword)
    }
    $signArgs += $FilePath

    & $script:SignToolPath @signArgs
    if ($LASTEXITCODE -ne 0) {
        throw "signtool failed for $FilePath with exit code $LASTEXITCODE"
    }

    $sig = Get-AuthenticodeSignature -FilePath $FilePath
    if ($sig.Status -ne "Valid") {
        Write-Warning "Authenticode status for $(Split-Path -Leaf $FilePath): $($sig.Status) ($($sig.StatusMessage))"
    } else {
        Write-Host "    Verified Authenticode signature: $($sig.SignerCertificate.Subject)" -ForegroundColor DarkGreen
    }
}

try {
    if (-not $Version) {
        $CargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
        if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            throw "Could not detect workspace version from Cargo.toml"
        }
    }

    # Resolve optional Authenticode signing configuration
    $script:ResolvedTimestampUrl = if ($TimestampUrl) {
        $TimestampUrl
    } elseif ($env:WINDOWS_TIMESTAMP_URL) {
        $env:WINDOWS_TIMESTAMP_URL
    } else {
        "http://timestamp.digicert.com"
    }
    $script:ResolvedCertPassword = if ($CertPassword) { $CertPassword } else { $env:WINDOWS_CERT_PASSWORD }

    if ($CertPath -and (Test-Path $CertPath)) {
        $script:ResolvedCertPath = (Resolve-Path $CertPath).Path
    } elseif ($env:WINDOWS_CERT_PFX_BASE64) {
        $TempPfxPath = Join-Path ([System.IO.Path]::GetTempPath()) ("folio-sign-" + [System.Guid]::NewGuid().ToString("N") + ".pfx")
        [System.IO.File]::WriteAllBytes($TempPfxPath, [Convert]::FromBase64String($env:WINDOWS_CERT_PFX_BASE64.Trim()))
        $script:ResolvedCertPath = $TempPfxPath
    }

    if ($script:ResolvedCertPath) {
        $script:SignToolPath = Find-SignTool
        if (-not $script:SignToolPath) {
            throw "Code-signing certificate provided, but signtool.exe was not found on PATH or in Windows Kits."
        }
        $script:SigningEnabled = $true
        Write-Host "==> Authenticode signing enabled (signtool: $script:SignToolPath)" -ForegroundColor Green
    } else {
        Write-Host "==> No Authenticode certificate configured; building unsigned local/CI artifacts." -ForegroundColor DarkGray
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

    # Sign binaries before bundling so MSI, Setup.exe, and portable ZIP all ship signed executables
    Invoke-FolioSign -FilePath $FolioExe -Description "Folio Word Processor"
    Invoke-FolioSign -FilePath $FolioCliExe -Description "Folio CLI & MCP Server"

    $ArtifactEntries = @()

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
        Invoke-FolioSign -FilePath $MsiPath -Description "Folio $Version Windows Installer ($Arch)"
        $ArtifactEntries += @{ Path = $MsiPath; Kind = "msi" }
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
        $SetupPath = Join-Path $DistDir "Folio-$Version-$Arch-Setup.exe"
        Write-Host "==> Building Inno Setup EXE installer..." -ForegroundColor Cyan
        & $IsccPath `
            "/Qp" `
            "/DVersion=$Version" `
            "/DBinDir=$BinDir" `
            "/DOutDir=$DistDir" `
            "/DArchLabel=$Arch" `
            (Join-Path $RepoRoot "packaging\windows\folio-setup.iss")
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }
        Invoke-FolioSign -FilePath $SetupPath -Description "Folio $Version Setup ($Arch)"
        $ArtifactEntries += @{ Path = $SetupPath; Kind = "setup-exe" }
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
    $ArtifactEntries += @{ Path = $ZipPath; Kind = "portable-zip" }

    # 4. SHA-256 Checksums + Structured Release Manifest
    $BuildSha = if ($env:FOLIO_BUILD_SHA) { $env:FOLIO_BUILD_SHA } else { "" }
    $ReleaseBaseUrl = "https://github.com/Tervixa-corp/Folio/releases/download/v$Version"
    $ChecksumLines = @()
    $ManifestArtifacts = @()

    foreach ($Entry in $ArtifactEntries) {
        $File = $Entry.Path
        if (Test-Path $File) {
            $Item = Get-Item $File
            $Hash = (Get-FileHash -Algorithm SHA256 $File).Hash.ToLowerInvariant()
            $Leaf = $Item.Name
            $ChecksumLines += "$Hash  $Leaf"
            $ManifestArtifacts += [ordered]@{
                name        = $Leaf
                kind        = $Entry.Kind
                sizeBytes   = [int64]$Item.Length
                sha256      = $Hash
                downloadUrl = "$ReleaseBaseUrl/$Leaf"
            }
        }
    }

    $Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    $SumsPath = Join-Path $DistDir "SHA256SUMS-$Arch.txt"
    [System.IO.File]::WriteAllText($SumsPath, (($ChecksumLines -join "`n") + "`n"), $Utf8NoBom)

    $ManifestObj = [ordered]@{
        schemaVersion = 1
        product       = "Folio"
        publisher     = "Tervixa Corp"
        version       = $Version
        arch          = $Arch
        platform      = "windows"
        channel       = $Channel
        publishedAt   = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        sha           = $BuildSha
        signed        = $script:SigningEnabled
        artifacts     = $ManifestArtifacts
    }
    $ManifestPath = Join-Path $DistDir "folio-release-manifest-$Arch.json"
    $ManifestJson = ($ManifestObj | ConvertTo-Json -Depth 6) + "`n"
    [System.IO.File]::WriteAllText($ManifestPath, $ManifestJson, $Utf8NoBom)

    # 5. Self-verify manifest hashes against files on disk
    $Parsed = Get-Content -Raw $ManifestPath | ConvertFrom-Json
    foreach ($Art in $Parsed.artifacts) {
        $CheckFile = Join-Path $DistDir $Art.name
        $ActualHash = (Get-FileHash -Algorithm SHA256 $CheckFile).Hash.ToLowerInvariant()
        if ($ActualHash -ne $Art.sha256) {
            throw "Manifest self-verification failed for $($Art.name)"
        }
    }

    Write-Host "`n==> Windows packaging complete! Artifacts in ${DistDir}:" -ForegroundColor Green
    $ChecksumLines | ForEach-Object { Write-Host "    $_" }
    Write-Host "    Manifest: $(Split-Path -Leaf $ManifestPath) (signed=$($script:SigningEnabled))" -ForegroundColor DarkCyan
}
finally {
    if ($TempPfxPath -and (Test-Path $TempPfxPath)) {
        Remove-Item -Force $TempPfxPath -ErrorAction SilentlyContinue
    }
    Pop-Location
}
