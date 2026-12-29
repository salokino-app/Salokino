# Downloads the prebuilt libmpv used by the desktop app on Windows (ADR-012).
# Run from the repository root:  powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1
#
# It writes to apps/desktop/src-tauri/lib/windows/:
#   libmpv-2.dll  loaded at runtime, shipped next to the app by the installer
#   mpv.lib       import library used by the linker (the MinGW libmpv.dll.a, renamed)
#   include/      the libmpv headers

$ErrorActionPreference = 'Stop'

# Keep in sync with scripts/setup-libmpv.sh.
# Pinned build of mpv for Windows (GPL, x86_64), compatible with the GPL-3.0 licence (ADR-023).
$Version = "20261227-git-5338090dfa"
$File = "mpv-dev-x86_64-$Version.7z"
# zhongfly/mpv-winbuild only keeps about a month of builds, so the archive is
# mirrored in a release of our (private) repository, read through the gh CLI.
$MirrorRepo = "salokino-app/Salokino"
$MirrorTag = "deps-libmpv-20261227"
$UpstreamUrl = "https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-27-5338090dfa/$File"
$Sha256 = "c08577024fb8e4ab89136b33492489ec344af22a433e3542c1ac0c69f1707089"

$Root = Split-Path -Parent $PSScriptRoot
$Dest = Join-Path $Root "apps/desktop/src-tauri/lib/windows"
$Stamp = Join-Path $Dest "VERSION"

if ((Test-Path $Stamp) -and ((Get-Content $Stamp) -eq $Version)) {
    Write-Host "libmpv $Version is already set up in $Dest"
    exit 0
}

$TempDir = [System.IO.Path]::GetTempPath()
$Archive = Join-Path $TempDir $File
if (Test-Path $Archive) { Remove-Item $Archive }

Write-Host "Downloading libmpv $Version..."
$Gh = Get-Command gh -ErrorAction SilentlyContinue
if ($null -ne $Gh) {
    $OldErrorActionPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $Gh.Source release download $MirrorTag --repo $MirrorRepo --pattern $File --dir $TempDir --clobber
    } finally {
        $ErrorActionPreference = $OldErrorActionPreference
    }
}
if (-not (Test-Path $Archive)) {
    Write-Host "Mirror unavailable (is gh installed and logged in?), trying $UpstreamUrl"
    $Curl = Get-Command curl.exe -ErrorAction SilentlyContinue
    if ($null -eq $Curl) {
        throw "curl.exe is required to download $File"
    }
    $OldErrorActionPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $Curl.Source --fail --location --silent --show-error --retry 3 --output $Archive $UpstreamUrl
        $CurlExit = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $OldErrorActionPreference
    }
    if ($CurlExit -ne 0) {
        throw "Could not download $File (curl exit $CurlExit)"
    }
}

$Actual = (Get-FileHash -Algorithm SHA256 $Archive).Hash.ToLower()
if ($Actual -ne $Sha256) {
    Remove-Item $Archive
    throw "Checksum mismatch for $File (expected $Sha256, got $Actual)"
}

if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
New-Item -ItemType Directory -Force $Dest | Out-Null

# tar.exe ships with Windows 10 and later and reads 7z archives.
$tarCommand = Get-Command tar.exe -ErrorAction SilentlyContinue
if ($null -eq $tarCommand) {
    throw "tar.exe is required to extract $Archive"
}
$oldErrorActionPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    & $tarCommand.Source -xf $Archive -C $Dest
    $tarExit = $LASTEXITCODE
} finally {
    $ErrorActionPreference = $oldErrorActionPreference
}
if ($tarExit -ne 0) { throw "Could not extract $Archive (tar exit $tarExit)" }
Remove-Item $Archive

Move-Item (Join-Path $Dest "libmpv.dll.a") (Join-Path $Dest "mpv.lib")
Set-Content -Path $Stamp -Value $Version
Write-Host "libmpv $Version set up in $Dest"
