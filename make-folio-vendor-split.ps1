<#
.SYNOPSIS
  Bundle Folio's Cargo dependencies for offline use (e.g. in a sandbox that
  cannot reach crates.io), compress, and split into <100 MB parts for upload.

.DESCRIPTION
  Run this on YOUR Windows machine (which has internet), from PowerShell:

      Set-ExecutionPolicy -Scope Process Bypass -Force
      .\make-folio-vendor-split.ps1 -Repo "C:\path\to\Folio"

  If -Repo is omitted, the script looks for Folio in $HOME\Folio, then in the
  current folder.

  Output (default: $HOME\Downloads\folio-vendor-split):
      folio-cargo-vendor.tar.xz.part1
      folio-cargo-vendor.tar.xz.part2
      ... (70 MB each)
      folio-cargo-vendor.tar.xz.sha256

  Upload ALL .partN files + the .sha256 file to a Google Drive folder
  (suggested name: folio-vendor-split), then tell the agent it is done.

.NOTES
  - There is no single "direct download link" for the dependencies:
    Cargo.lock pins 883 packages, so they are bundled with `cargo vendor`,
    which is the official Cargo offline-vendoring command.
  - Prerequisite on Windows: Rust installed.
    Direct link (rustup): https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe
    Or: winget install Rustlang.Rustup
#>
param(
    [string]$Repo   = "",
    [int]   $ChunkMB = 70,
    [string]$OutDir = "$HOME\Downloads\folio-vendor-split"
)

$ErrorActionPreference = "Stop"
if ($PSVersionTable.PSVersion.Major -ge 7) { $PSNativeCommandUseErrorActionPreference = $false }

# --- 1. Locate the Folio repo -------------------------------------------------
if (-not $Repo) {
    if     (Test-Path "$HOME\Folio\Cargo.lock") { $Repo = "$HOME\Folio" }
    elseif (Test-Path ".\Cargo.lock")           { $Repo = (Get-Location).Path }
    else { throw "Folio repo not found. Pass it explicitly: .\make-folio-vendor-split.ps1 -Repo 'C:\path\to\Folio'" }
}
if (-not (Test-Path "$Repo\Cargo.lock")) { throw "No Cargo.lock in '$Repo' - point -Repo at your Folio checkout." }
Write-Host "==> Repo: $Repo" -ForegroundColor Cyan

# --- 2. Check tools ------------------------------------------------------------
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo not found. Install Rust first: https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe"
}
cargo --version
rustc --version
if (-not (Get-Command tar.exe -ErrorAction SilentlyContinue)) {
    throw "tar.exe not found (built into Windows 10 1803+ / Windows 11). Update Windows or install 7-Zip."
}

# --- 3. Prepare output folders --------------------------------------------------
$StageDir  = Join-Path $OutDir "_stage"
$VendorDir = Join-Path $StageDir "vendor"
if (Test-Path $OutDir) { Remove-Item $OutDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $VendorDir | Out-Null

# --- 4. Vendor all dependencies from Cargo.lock ---------------------------------
Write-Host "==> Running cargo vendor (downloads all 883 locked packages, may take a while)..." -ForegroundColor Cyan
Set-Location $Repo
$VendorConfig = & cargo vendor --locked $VendorDir
if ($LASTEXITCODE -ne 0) { throw "cargo vendor failed (exit $LASTEXITCODE)." }
# cargo vendor prints the [source] replacement config on stdout - keep it, the
# sandbox needs it to use the vendored crates offline.
$VendorConfig | Set-Content -Encoding UTF8 (Join-Path $StageDir "vendor-config.txt")
Write-Host "==> Vendored to $VendorDir" -ForegroundColor Green

# --- 5. Compress (tar.xz preferred, zip fallback) -------------------------------
$Archive = Join-Path $OutDir "folio-cargo-vendor.tar.xz"
Write-Host "==> Compressing to $Archive ..." -ForegroundColor Cyan
& tar.exe --xz -cf $Archive -C $StageDir "vendor" "vendor-config.txt"
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $Archive)) {
    Write-Warning "tar --xz failed, falling back to .zip"
    $Archive = Join-Path $OutDir "folio-cargo-vendor.zip"
    & tar.exe -a -cf $Archive -C $StageDir "vendor" "vendor-config.txt"
    if ($LASTEXITCODE -ne 0) { throw "Compression failed (exit $LASTEXITCODE)." }
}
$ArchiveName = Split-Path $Archive -Leaf
$ArchiveSize = (Get-Item $Archive).Length
Write-Host ("==> Archive: {0} ({1:N1} MB)" -f $ArchiveName, ($ArchiveSize / 1MB)) -ForegroundColor Green

# --- 6. SHA-256 of the WHOLE archive (before splitting) --------------------------
$Hash = (Get-FileHash $Archive -Algorithm SHA256).Hash.ToLower()
"$Hash  $ArchiveName" | Set-Content -Encoding Ascii (Join-Path $OutDir "$ArchiveName.sha256")
Write-Host "==> SHA-256: $Hash" -ForegroundColor Green

# --- 7. Split into <100 MB parts --------------------------------------------------
Write-Host "==> Splitting into $ChunkMB MB parts..." -ForegroundColor Cyan
$ChunkSize = [long]$ChunkMB * 1MB
$Buffer = New-Object byte[] (1MB)
$InputStream = [IO.File]::OpenRead($Archive)
try {
    $Part = 1
    while ($InputStream.Position -lt $InputStream.Length) {
        $PartPath = Join-Path $OutDir ("{0}.part{1}" -f $ArchiveName, $Part)
        $OutputStream = [IO.File]::Create($PartPath)
        try {
            $Remaining = $ChunkSize
            while ($Remaining -gt 0) {
                $ToRead = [int][Math]::Min([long]$Buffer.Length, $Remaining)
                $Read = $InputStream.Read($Buffer, 0, $ToRead)
                if ($Read -le 0) { break }
                $OutputStream.Write($Buffer, 0, $Read)
                $Remaining -= $Read
            }
        } finally { $OutputStream.Dispose() }
        Write-Host ("    {0}  ({1:N1} MB)" -f (Split-Path $PartPath -Leaf), ((Get-Item $PartPath).Length / 1MB))
        $Part++
    }
} finally { $InputStream.Dispose() }

# --- 8. Clean stage + summary ------------------------------------------------------
Remove-Item $StageDir -Recurse -Force
Write-Host ""
Write-Host "DONE. Upload ONLY these files (NOT the full .tar.xz archive) to a Google Drive folder named 'folio-vendor-split':" -ForegroundColor Green
Get-ChildItem $OutDir -Filter "*.part*" | ForEach-Object { Write-Host "   $($_.Name)" }
Get-ChildItem $OutDir -Filter "*.sha256" | ForEach-Object { Write-Host "   $($_.Name)" }
Write-Host "Folder: $OutDir"
Write-Host "Then tell the agent: 'folio-vendor-split uploaded'."
