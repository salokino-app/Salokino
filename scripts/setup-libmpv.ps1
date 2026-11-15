# Downloads the prebuilt libmpv used by the desktop app on Windows (ADR-012).
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1
#
# It writes to apps/desktop/src-tauri/lib/windows/:
#   libmpv-2.dll  loaded at runtime, shipped next to the app by the installer
#   mpv.lib       import library used by the linker (the MinGW libmpv.dll.a, renamed)
#   include/      the libmpv headers

$ErrorActionPreference = "Stop"

# Pinned build of mpv for Windows (GPL, x86_64), compatible with the GPL-3.0 licence (ADR-023).
$Version = "20261115-git-3d73d07e6c"
$Url = "https://github.com/zhongfly/mpv-winbuild/releases/download/2026-11-15-3d73d07e6c/mpv-dev-x86_64-$Version.7z"
$Sha256 = "70eaceeb9164d1faf127a313e67125077ada8682a61b174be12954a5cece4045"

$Root = Split-Path -Parent $PSScriptRoot
$Dest = Join-Path $Root "apps/desktop/src-tauri/lib/windows"
$Stamp = Join-Path $Dest "VERSION"

if ((Test-Path $Stamp) -and ((Get-Content $Stamp) -eq $Version)) {
    Write-Host "libmpv $Version is already set up in $Dest"
    exit 0
}

$Archive = Join-Path ([System.IO.Path]::GetTempPath()) "mpv-dev-$Version.7z"
Write-Host "Downloading libmpv $Version..."
Invoke-WebRequest -Uri $Url -OutFile $Archive -UseBasicParsing

$Actual = (Get-FileHash -Algorithm SHA256 $Archive).Hash.ToLower()
if ($Actual -ne $Sha256) {
    Remove-Item $Archive
    throw "Checksum mismatch for $Url (expected $Sha256, got $Actual)"
}

if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
New-Item -ItemType Directory -Force $Dest | Out-Null

# tar.exe ships with Windows 10 and later and reads 7z archives.
tar -xf $Archive -C $Dest
if ($LASTEXITCODE -ne 0) { throw "Could not extract $Archive" }
Remove-Item $Archive

Move-Item (Join-Path $Dest "libmpv.dll.a") (Join-Path $Dest "mpv.lib")
Set-Content -Path $Stamp -Value $Version
Write-Host "libmpv $Version set up in $Dest"
