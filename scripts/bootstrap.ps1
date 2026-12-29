#Requires -Version 5.1
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:Failures = 0
$SkipAndroid = $false
$SkipNode = $false
$SkipPnpm = $false
$SkipRust = $false
$SkipPackages = $false
$SkipLibmpv = $false
$AssumeYes = $false
$CheckOnly = $false

function Show-Usage {
    Write-Host @'
Usage: .\scripts\bootstrap.ps1 [-Skip<Part>...] [-Yes] [-Check] [-Help]

Install the Salokino Windows development prerequisites and locked dependencies.

By default the script checks and installs every documented prerequisite that is
missing: Visual Studio C++ Build Tools, WebView2, libmpv, Node.js through fnm,
pnpm, Rust through rustup, and the Android JDKs and SDK tools. It then installs
locked dependencies.

Options:
  -SkipAndroid, --skip-android    Skip Android JDK/SDK checks and installation.
  -SkipNode, --skip-node          Skip Node.js (and pnpm) checks and installation.
  -SkipPnpm, --skip-pnpm          Skip pnpm checks and installation.
  -SkipRust, --skip-rust          Skip Rust checks and installation.
  -SkipPackages, --skip-packages  Skip Windows package checks and installation.
  -SkipLibmpv, --skip-libmpv      Skip libmpv checks and installation.
  -Check, --check                 Check only; install nothing.
  -Yes, --yes                     Accept step and installer prompts (non-interactive).
  -Help, --help                   Show this help.

Run once from the repository root. The script installs missing prerequisites
with winget and official installers (use -Skip* to leave a part untouched),
installs locked JavaScript and Rust dependencies, and is safe to re-run.
'@
}

function Write-Ok {
    param([string]$Message)
    Write-Host "OK    $Message"
}

function Write-Warn {
    param([string]$Message)
    Write-Host "WARN  $Message"
}

function Write-Fail {
    param([string]$Message)
    Write-Host "FAIL  $Message"
    $script:Failures++
}

function Write-Repair {
    param([string]$Message)
    Write-Host "      Repair: $Message"
}

function Write-RepairBlock {
    param([string[]]$Lines)
    $first = $true
    foreach ($line in $Lines) {
        if ($first) { Write-Host "      Repair: $line"; $first = $false } else { Write-Host "        $line" }
    }
}

function Write-FailRepair {
    param([string]$Message, [string[]]$Repair)
    Write-Fail $Message
    if ($Repair.Count -eq 1) { Write-Repair $Repair[0] } else { Write-RepairBlock -Lines $Repair }
}

function Confirm-Step {
    param([string]$Prompt)
    if ($AssumeYes) { return $true }
    $answer = Read-Host "  $Prompt [y/N]"
    if ($null -eq $answer) { return $false }
    return ($answer.Trim() -match '^(y|yes)$')
}

function Invoke-ConfirmedStep {
    param([string]$Title, [string]$Question, [scriptblock]$Action)
    Write-Host ''
    Write-Host $Title
    if (Confirm-Step $Question) { & $Action } else { Write-Host '  Skipped.' }
}

function Write-PnpmRepair {
    param([string]$Version, [bool]$NodeAvailable)
    $intro = if ($NodeAvailable) { 'install pnpm:' } else { 'install Node.js 24.x with fnm first, then install pnpm:' }
    Write-RepairBlock -Lines @($intro, "npm install -g pnpm@$Version")
}

function Write-NodeRepair {
    Write-RepairBlock -Lines @(
        'install Node.js 24.x (>=24.3 <25) with fnm:',
        'winget install --id Schniz.fnm -e',
        'fnm env --use-on-cd --shell powershell | Out-String | Invoke-Expression',
        'fnm install --use 24',
        '# fallback: https://nodejs.org/dist/latest-v24.x/'
    )
}

function Write-AndroidSdkRepair {
    param([string]$Sdk)
    Write-RepairBlock -Lines @(
        'install the Android command-line tools:',
        ('$env:ANDROID_HOME = "{0}"' -f $Sdk),
        'New-Item -ItemType Directory -Force "$env:ANDROID_HOME\cmdline-tools" | Out-Null',
        '$zip = "$env:TEMP\commandlinetools-win.zip"',
        'curl.exe -fL --retry 3 -o "$zip" "https://dl.google.com/android/repository/commandlinetools-win_latest.zip"',
        'tar.exe -xf "$zip" -C "$env:ANDROID_HOME\cmdline-tools"',
        'Move-Item "$env:ANDROID_HOME\cmdline-tools\cmdline-tools" "$env:ANDROID_HOME\cmdline-tools\latest"',
        '$env:Path = "$env:ANDROID_HOME\cmdline-tools\latest\bin;$env:ANDROID_HOME\platform-tools;$env:Path"',
        '& "$env:ANDROID_HOME\cmdline-tools\latest\bin\android.exe" --no-metrics --sdk="$env:ANDROID_HOME" sdk install "platform-tools" "platforms/android-37.0" "build-tools/37.0.0"'
    )
}

function Write-AndroidJdkRepair {
    Write-RepairBlock -Lines @(
        'install JDK 25 and JDK 17, then point JAVA_HOME at JDK 25:',
        'winget install --id EclipseAdoptium.Temurin.25.JDK -e',
        'winget install --id EclipseAdoptium.Temurin.17.JDK -e',
        '$env:JAVA_HOME = (Get-ChildItem "C:\Program Files\Eclipse Adoptium\jdk-25*" -Directory | Sort-Object Name | Select-Object -Last 1).FullName',
        '$env:Path = "$env:JAVA_HOME\bin;$env:Path"'
    )
}

function Test-IgnoredPath {
    param([string]$Path)
    $null = & git -c "safe.directory=$RepoRoot" -C $RepoRoot check-ignore -q --no-index -- $Path
    $status = $LASTEXITCODE
    if ($status -eq 0) {
        Write-Ok "$Path is ignored by Git"
    } elseif ($status -eq 1) {
        Write-Fail "$Path is not ignored by Git"
        Write-Repair 'restore the matching rule in .gitignore or apps/mobile/.gitignore'
    } else {
        Write-Fail "Git could not check whether $Path is ignored (exit $status)"
        Write-Repair 'fix Git access to the repository, then rerun .\scripts\bootstrap.ps1'
    }
}

function Test-VersionAtLeast {
    param([string]$Version, [string]$Minimum)
    try {
        return ([version]$Version -ge [version]$Minimum)
    } catch {
        return $false
    }
}

function Format-Elapsed {
    param([System.Diagnostics.Stopwatch]$Watch)
    return ([string]::Format([System.Globalization.CultureInfo]::InvariantCulture, '{0:F3}s', $Watch.Elapsed.TotalSeconds))
}

function Update-ProcessPath {
    $machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $parts = @()
    if (-not [string]::IsNullOrWhiteSpace($machinePath)) { $parts += $machinePath }
    if (-not [string]::IsNullOrWhiteSpace($userPath)) { $parts += $userPath }
    if (-not [string]::IsNullOrWhiteSpace($env:Path)) { $parts += $env:Path }
    $unique = @()
    foreach ($part in (($parts -join ';') -split ';')) {
        $entry = $part.Trim()
        if (-not [string]::IsNullOrWhiteSpace($entry) -and ($unique -notcontains $entry)) {
            $unique += $entry
        }
    }
    $env:Path = $unique -join ';'
}

function Add-PathEntry {
    param([string]$Directory)
    if ([string]::IsNullOrWhiteSpace($Directory)) { return }
    if (Test-Path -LiteralPath $Directory) {
        $env:Path = "$Directory;$env:Path"
    }
}

function Add-UserPathEntry {
    param([string]$Directory)
    if ([string]::IsNullOrWhiteSpace($Directory)) { return }
    if (-not (Test-Path -LiteralPath $Directory)) { return }
    $current = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @()
    if (-not [string]::IsNullOrWhiteSpace($current)) {
        $entries = @($current -split ';' | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    }
    $normalized = $Directory.Trim().TrimEnd('\')
    foreach ($entry in $entries) {
        if ($entry.Trim().TrimEnd('\') -ieq $normalized) { return }
    }
    $updated = if ([string]::IsNullOrWhiteSpace($current)) {
        $Directory
    } else {
        $current.TrimEnd(';') + ';' + $Directory
    }
    [Environment]::SetEnvironmentVariable('Path', $updated, 'User')
}

function Set-UserEnvironmentVariable {
    param([string]$Name, [string]$Value)
    if ([string]::IsNullOrWhiteSpace($Value)) { return }
    if ([Environment]::GetEnvironmentVariable($Name, 'User') -ne $Value) {
        [Environment]::SetEnvironmentVariable($Name, $Value, 'User')
    }
}

function Add-EnvironmentPath {
    param([string]$Directory, [switch]$Persist)
    if ([string]::IsNullOrWhiteSpace($Directory)) { return }
    Add-PathEntry $Directory
    if ($Persist) { Add-UserPathEntry $Directory }
}

function Get-FnmNodeInstallDirectory {
    $roots = @()
    if (-not [string]::IsNullOrWhiteSpace($env:FNM_DIR)) { $roots += $env:FNM_DIR }
    if (-not [string]::IsNullOrWhiteSpace($env:APPDATA)) { $roots += (Join-Path $env:APPDATA 'fnm') }
    if (-not [string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) { $roots += (Join-Path $env:LOCALAPPDATA 'fnm') }
    foreach ($root in ($roots | Select-Object -Unique)) {
        $nodeVersions = Join-Path $root 'node-versions'
        if (-not (Test-Path -LiteralPath $nodeVersions)) { continue }
        $versionDirs = @(Get-ChildItem -LiteralPath $nodeVersions -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending)
        foreach ($versionDir in $versionDirs) {
            $installation = Join-Path $versionDir.FullName 'installation'
            if (Test-Path -LiteralPath (Join-Path $installation 'node.exe')) {
                return $installation
            }
            $binDir = Join-Path $installation 'bin'
            if (Test-Path -LiteralPath (Join-Path $binDir 'node.exe')) {
                return $binDir
            }
        }
    }
    return $null
}

function Get-NpmGlobalDirectory {
    $npmCommand = Get-Command npm.cmd -ErrorAction SilentlyContinue
    if ($null -eq $npmCommand) {
        $npmCommand = Get-Command npm -ErrorAction SilentlyContinue
    }
    if ($null -ne $npmCommand -and -not [string]::IsNullOrWhiteSpace($npmCommand.Source)) {
        $capture = Invoke-ExternalCapture -FilePath $npmCommand.Source -Arguments @('config', 'get', 'prefix')
        if ($capture.ExitCode -eq 0) {
            $lines = @($capture.Output | ForEach-Object { ([string]$_).Trim() } | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
            if ($lines.Count -gt 0) {
                return $lines[$lines.Count - 1]
            }
        }
    }
    if (-not [string]::IsNullOrWhiteSpace($env:APPDATA)) {
        return (Join-Path $env:APPDATA 'npm')
    }
    return $null
}

function Invoke-ExternalCommand {
    param([string]$FilePath, [string[]]$Arguments = @())
    $oldErrorActionPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $exitCode = 1
    try {
        & $FilePath @Arguments | Out-Host
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $oldErrorActionPreference
    }
    return $exitCode
}

function Invoke-ExternalCapture {
    param([string]$FilePath, [string[]]$Arguments = @(), [string]$WorkingDirectory = '')
    $oldErrorActionPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $output = @()
    $exitCode = 1
    $pushed = $false
    try {
        if (-not [string]::IsNullOrWhiteSpace($WorkingDirectory)) {
            Push-Location -LiteralPath $WorkingDirectory
            $pushed = $true
        }
        $output = @(& $FilePath @Arguments 2>&1)
        $exitCode = $LASTEXITCODE
    } finally {
        if ($pushed) { Pop-Location }
        $ErrorActionPreference = $oldErrorActionPreference
    }
    return [pscustomobject]@{ Output = $output; ExitCode = $exitCode }
}

function Install-WithWinget {
    param([string]$Id, [string[]]$ExtraArguments = @())
    $wingetCommand = Get-Command winget -ErrorAction SilentlyContinue
    if ($null -eq $wingetCommand) {
        Write-Host "  winget is unavailable; cannot install $Id automatically."
        return
    }
    $wingetArgs = @('install', '--id', $Id, '-e', '--accept-source-agreements', '--accept-package-agreements')
    if ($ExtraArguments.Count -gt 0) {
        $wingetArgs += $ExtraArguments
    }
    Write-Host "  winget install --id $Id -e"
    $exitCode = Invoke-ExternalCommand -FilePath $wingetCommand.Source -Arguments $wingetArgs
    Update-ProcessPath
    if ($exitCode -ne 0) {
        Write-Host "  winget installation failed for $Id (exit $exitCode); the checks below report what is still missing."
    }
}

function Get-VsBuildToolsPath {
    $programFilesX86 = ${env:ProgramFiles(x86)}
    if ([string]::IsNullOrWhiteSpace($programFilesX86)) {
        $programFilesX86 = $env:ProgramFiles
    }
    $vsWhere = Join-Path $programFilesX86 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vsWhere)) {
        return $null
    }
    $capture = Invoke-ExternalCapture -FilePath $vsWhere -Arguments @('-latest', '-products', '*', '-requires', 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath')
    if ($capture.ExitCode -ne 0) {
        return $null
    }
    $vsPath = (($capture.Output | ForEach-Object { [string]$_ }) -join '').Trim()
    if ([string]::IsNullOrWhiteSpace($vsPath)) {
        return $null
    }
    return $vsPath
}

function Get-WebView2Version {
    $webViewLocations = @(
        @{ Path = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'; Property = 'pv' },
        @{ Path = 'HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'; Property = 'pv' },
        @{ Path = 'HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'; Property = 'pv' },
        @{ Path = 'HKCU:\Software\Microsoft\EdgeWebView\BLBeacon'; Property = 'version' },
        @{ Path = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeWebView\BLBeacon'; Property = 'version' },
        @{ Path = 'HKLM:\SOFTWARE\Microsoft\EdgeWebView\BLBeacon'; Property = 'version' }
    )
    foreach ($location in $webViewLocations) {
        if (Test-Path -LiteralPath $location.Path) {
            $item = Get-ItemProperty -LiteralPath $location.Path -ErrorAction SilentlyContinue
            if ($null -ne $item -and $null -ne $item.PSObject.Properties[$location.Property]) {
                $value = [string]$item.PSObject.Properties[$location.Property].Value
                if (-not [string]::IsNullOrWhiteSpace($value)) {
                    return $value
                }
            }
        }
    }
    return $null
}

function Get-ExpectedPnpmVersion {
    try {
        $packageJson = Get-Content -LiteralPath (Join-Path $RepoRoot 'package.json') -Raw | ConvertFrom-Json
        if ($null -ne $packageJson.PSObject.Properties['packageManager'] -and ([string]$packageJson.packageManager) -match '^pnpm@(.+)$') {
            return $Matches[1]
        }
    } catch {
        return $null
    }
    return $null
}

function Get-NodeVersionText {
    $nodeCommand = Get-Command node -ErrorAction SilentlyContinue
    if ($null -eq $nodeCommand) { return $null }
    $capture = Invoke-ExternalCapture -FilePath $nodeCommand.Source -Arguments @('--version')
    if ($capture.ExitCode -ne 0) { return $null }
    $text = (($capture.Output | ForEach-Object { [string]$_ }) -join '').Trim().TrimStart('v')
    if ([string]::IsNullOrWhiteSpace($text)) { return $null }
    return $text
}

function Test-NodeReady {
    $text = Get-NodeVersionText
    if ($null -eq $text) { return $false }
    try {
        $version = [version]$text
        return ($version -ge [version]'24.3.0' -and $version -lt [version]'25.0.0')
    } catch {
        return $false
    }
}

function Get-PnpmVersionText {
    $pnpmCommand = Get-Command pnpm -ErrorAction SilentlyContinue
    if ($null -eq $pnpmCommand) { return $null }
    $capture = Invoke-ExternalCapture -FilePath $pnpmCommand.Source -Arguments @('--version')
    if ($capture.ExitCode -ne 0) { return $null }
    $firstLine = $capture.Output | Select-Object -First 1
    $text = ([string]$firstLine).Trim()
    if ([string]::IsNullOrWhiteSpace($text)) { return $null }
    return $text
}

function Test-PnpmReady {
    param([string]$Version)
    if ([string]::IsNullOrWhiteSpace($Version)) { return $false }
    return ((Get-PnpmVersionText) -eq $Version)
}

function Get-RustVersionText {
    $rustcCommand = Get-Command rustc -ErrorAction SilentlyContinue
    if ($null -eq $rustcCommand) { return $null }
    $capture = Invoke-ExternalCapture -FilePath $rustcCommand.Source -Arguments @('--version')
    if ($capture.ExitCode -ne 0) { return $null }
    $text = (($capture.Output | ForEach-Object { [string]$_ }) -join ' ').Trim()
    if ($text -notmatch 'rustc\s+(\S+)') { return $null }
    return $Matches[1]
}

function Test-RustReady {
    if ($null -eq (Get-Command rustup -ErrorAction SilentlyContinue)) { return $false }
    return (Test-VersionAtLeast (Get-RustVersionText) '1.94.0')
}

# The tests build the extensions as WebAssembly.
function Test-WasmTargetReady {
    if ($null -eq (Get-Command rustup -ErrorAction SilentlyContinue)) { return $false }
    return @(& rustup target list --installed 2>$null) -contains 'wasm32-unknown-unknown'
}

function Get-JdkDirectory {
    param([string]$Major)
    if ([string]::IsNullOrWhiteSpace($env:ProgramFiles)) { return $null }
    $root = Join-Path $env:ProgramFiles 'Eclipse Adoptium'
    if (-not (Test-Path -LiteralPath $root)) { return $null }
    $candidates = @(Get-ChildItem -LiteralPath $root -Directory -Filter "jdk-$Major*" -ErrorAction SilentlyContinue | Sort-Object Name)
    if ($candidates.Count -eq 0) { return $null }
    return ($candidates | Select-Object -Last 1).FullName
}

function Get-JavaHomeVersion {
    param([string]$JavaHome)
    if ([string]::IsNullOrWhiteSpace($JavaHome)) { return $null }
    $javaExe = Join-Path $JavaHome 'bin\java.exe'
    if (-not (Test-Path -LiteralPath $javaExe)) { return $null }
    $releaseFile = Join-Path $JavaHome 'release'
    if (Test-Path -LiteralPath $releaseFile) {
        foreach ($line in Get-Content -LiteralPath $releaseFile) {
            if ($line -match '^JAVA_VERSION="(.+)"') { return $Matches[1] }
        }
    }
    $capture = Invoke-ExternalCapture -FilePath $javaExe -Arguments @('-version')
    if ($capture.ExitCode -ne 0) { return $null }
    $text = (($capture.Output | ForEach-Object { [string]$_ }) -join "`n")
    if ($text -match 'version "([^"]+)"') { return $Matches[1] }
    return $null
}

function Get-JavaMajorVersion {
    param([string]$Version)
    if ([string]::IsNullOrWhiteSpace($Version)) { return $null }
    $parts = $Version -split '\.'
    if ($parts[0] -eq '1' -and $parts.Count -gt 1) { return $parts[1] }
    return $parts[0]
}

function Test-Java25Home {
    param([string]$JavaHome)
    return ((Get-JavaMajorVersion (Get-JavaHomeVersion $JavaHome)) -eq '25')
}

function Get-AndroidCliPath {
    param([string]$Sdk)
    $candidate = Join-Path $Sdk 'cmdline-tools\latest\bin\android.exe'
    if (Test-Path -LiteralPath $candidate) { return $candidate }
    $onPath = Get-Command android.exe -ErrorAction SilentlyContinue
    if ($null -ne $onPath) { return $onPath.Source }
    return $null
}

function Test-AndroidSystemImage {
    param([string]$Sdk)
    $root = Join-Path $Sdk 'system-images\android-37.0'
    if (-not (Test-Path -LiteralPath $root)) { return $false }
    return $null -ne (Get-ChildItem -LiteralPath $root -Filter system.img -File -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1)
}

function Get-AndroidMissingPackages {
    param([string]$Sdk, [switch]$IncludeOptional)
    $packages = @(
        @{ Id = 'platform-tools'; Path = 'platform-tools\adb.exe'; File = $true },
        @{ Id = 'platforms;android-37.0'; Path = 'platforms\android-37.0' },
        @{ Id = 'build-tools;37.0.0'; Path = 'build-tools\37.0.0' }
    )
    if ($IncludeOptional) {
        $packages += @(
            @{ Id = 'ndk;27.1.12297006'; Path = 'ndk\27.1.12297006' },
            @{ Id = 'cmake;3.22.1'; Path = 'cmake\3.22.1' },
            @{ Id = 'emulator'; Path = 'emulator\emulator.exe'; File = $true }
        )
    }
    $missing = @()
    foreach ($package in $packages) {
        $fullPath = Join-Path $Sdk $package.Path
        $present = if ($package.ContainsKey('File') -and $package.File) {
            Test-Path -LiteralPath $fullPath -PathType Leaf
        } else {
            Test-Path -LiteralPath $fullPath
        }
        if ($package.Id -eq 'emulator' -and $null -ne (Get-Command emulator -ErrorAction SilentlyContinue)) {
            $present = $true
        }
        if (-not $present) { $missing += $package.Id }
    }
    if ($IncludeOptional -and -not (Test-AndroidSystemImage -Sdk $Sdk)) {
        $missing += 'system-images;android-37.0;google_apis;x86_64'
    }
    return $missing
}

function Write-AndroidOptionalCheck {
    param([bool]$Present, [string]$Label, [string]$Missing, [string]$Repair)
    if ($Present) {
        Write-Ok $Label
    } else {
        Write-Warn $Missing
        Write-Repair $Repair
    }
}

function Write-StageDurations {
    param([string]$Prerequisite, [string]$JavaScript, [string]$Rust)
    Write-Host ''
    Write-Host 'Stage durations:'
    Write-Host ("  Prerequisites:           {0}" -f $Prerequisite)
    Write-Host ("  JavaScript dependencies: {0}" -f $JavaScript)
    Write-Host ("  Rust dependencies:       {0}" -f $Rust)
    Write-Host ("  Total:                   {0}" -f (Format-Elapsed $totalWatch))
}

function Initialize-ToolEnvironment {
    param([switch]$Persist)
    Update-ProcessPath

    $baseDirectories = @(
        (Join-Path $env:USERPROFILE '.cargo\bin'),
        (Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links'),
        (Get-FnmNodeInstallDirectory),
        (Join-Path $env:APPDATA 'npm'),
        (Get-NpmGlobalDirectory)
    )
    foreach ($directory in $baseDirectories) {
        Add-EnvironmentPath -Directory $directory -Persist:$Persist
    }

    $javaHome = [Environment]::GetEnvironmentVariable('JAVA_HOME')
    if ([string]::IsNullOrWhiteSpace($javaHome)) {
        $jdk25 = Get-JdkDirectory '25'
        if ($null -ne $jdk25) {
            $javaHome = $jdk25
            $env:JAVA_HOME = $jdk25
        }
    }
    if (-not [string]::IsNullOrWhiteSpace($javaHome)) {
        Add-EnvironmentPath -Directory (Join-Path $javaHome 'bin') -Persist:$Persist
        if ($Persist) { Set-UserEnvironmentVariable 'JAVA_HOME' $javaHome }
    }

    $androidSdk = [Environment]::GetEnvironmentVariable('ANDROID_HOME')
    if ([string]::IsNullOrWhiteSpace($androidSdk)) {
        $androidSdk = [Environment]::GetEnvironmentVariable('ANDROID_SDK_ROOT')
    }
    if ([string]::IsNullOrWhiteSpace($androidSdk)) {
        $defaultSdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
        if (Test-Path -LiteralPath $defaultSdk) {
            $androidSdk = $defaultSdk
            $env:ANDROID_HOME = $defaultSdk
        }
    }
    if (-not [string]::IsNullOrWhiteSpace($androidSdk)) {
        Add-EnvironmentPath -Directory (Join-Path $androidSdk 'platform-tools') -Persist:$Persist
        Add-EnvironmentPath -Directory (Join-Path $androidSdk 'cmdline-tools\latest\bin') -Persist:$Persist
        if ($Persist) { Set-UserEnvironmentVariable 'ANDROID_HOME' $androidSdk }
    }
}

function Install-AndroidCmdlineTools {
    param([string]$Sdk)
    $tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ('salokino-android-' + [guid]::NewGuid().ToString('N'))
    $zip = Join-Path $tempDir 'commandlinetools-win.zip'
    try {
        $curlCommand = Get-Command curl.exe -ErrorAction SilentlyContinue
        if ($null -eq $curlCommand) {
            throw 'curl.exe is required to download the Android command-line tools'
        }
        $tarCommand = Get-Command tar.exe -ErrorAction SilentlyContinue
        if ($null -eq $tarCommand) {
            throw 'tar.exe is required to extract the Android command-line tools'
        }
        New-Item -ItemType Directory -Path $tempDir -Force | Out-Null
        $downloadUrl = 'https://dl.google.com/android/repository/commandlinetools-win_latest.zip'
        $curlExit = Invoke-ExternalCommand -FilePath $curlCommand.Source -Arguments @('--fail', '--location', '--silent', '--show-error', '--retry', '3', '--output', $zip, $downloadUrl)
        if ($curlExit -ne 0) {
            throw "curl download failed (exit $curlExit)"
        }
        $tarExit = Invoke-ExternalCommand -FilePath $tarCommand.Source -Arguments @('-xf', $zip, '-C', $tempDir)
        if ($tarExit -ne 0) {
            throw "tar extraction failed (exit $tarExit)"
        }
        $extracted = Join-Path $tempDir 'cmdline-tools'
        if (-not (Test-Path -LiteralPath $extracted)) {
            throw 'cmdline-tools folder missing from archive'
        }
        $toolsRoot = Join-Path $Sdk 'cmdline-tools'
        New-Item -ItemType Directory -Path $toolsRoot -Force | Out-Null
        $latest = Join-Path $toolsRoot 'latest'
        if (Test-Path -LiteralPath $latest) {
            Remove-Item -LiteralPath $latest -Recurse -Force
        }
        Move-Item -LiteralPath $extracted -Destination $latest | Out-Null
    } catch {
        Write-Host "  Android command-line tools installation failed: $($_.Exception.Message)"
    } finally {
        if (Test-Path -LiteralPath $tempDir) {
            Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

function Invoke-AndroidCliInstall {
    param([string]$AndroidCli, [string[]]$Arguments)
    $oldErrorActionPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $exitCode = 1
    try {
        $yesLines = @()
        for ($index = 0; $index -lt 100; $index++) {
            $yesLines += 'y'
        }
        $yesLines | & $AndroidCli @Arguments | Out-Host
        $exitCode = $LASTEXITCODE
    } catch {
        Write-Host "  Android SDK package installation failed: $($_.Exception.Message)"
        $exitCode = 1
    } finally {
        $ErrorActionPreference = $oldErrorActionPreference
    }
    return $exitCode
}

function Install-Prerequisites {
    Update-ProcessPath
    if (-not $SkipPackages -and $null -eq (Get-Command git -ErrorAction SilentlyContinue)) {
        Invoke-ConfirmedStep 'Installing Git' 'Install Git?' {
            Install-WithWinget -Id 'Git.Git'
        }
    }
    if (-not $SkipPackages) {
        if ($null -eq (Get-VsBuildToolsPath)) {
            Invoke-ConfirmedStep 'Installing Visual Studio C++ Build Tools' 'Install Visual Studio C++ Build Tools?' {
                $vsOverride = '--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
                Install-WithWinget -Id 'Microsoft.VisualStudio.2022.BuildTools' -ExtraArguments @('--override', $vsOverride)
            }
        }
        if ($null -eq (Get-WebView2Version)) {
            Invoke-ConfirmedStep 'Installing WebView2 runtime' 'Install WebView2 runtime?' {
                Install-WithWinget -Id 'Microsoft.EdgeWebView2Runtime'
            }
        }
    }
    if (-not $SkipLibmpv) {
        $libmpvDir = Join-Path $RepoRoot 'apps\desktop\src-tauri\lib\windows'
        $missingFile = @('libmpv-2.dll', 'mpv.lib') | Where-Object { -not (Test-Path -LiteralPath (Join-Path $libmpvDir $_)) } | Select-Object -First 1
        if ($null -ne $missingFile) {
            Invoke-ConfirmedStep 'Installing Windows libmpv' 'Download Windows libmpv?' {
                $setupScript = Join-Path $RepoRoot 'scripts\setup-libmpv.ps1'
                if (Test-Path -LiteralPath $setupScript) {
                    try { & $setupScript } catch { Write-Host "  libmpv download failed: $($_.Exception.Message)" }
                } else {
                    Write-Host "  setup script not found: $setupScript"
                }
            }
        }
    }
    if (-not $SkipNode -and -not (Test-NodeReady)) {
        Invoke-ConfirmedStep 'Installing Node.js 24.x with fnm' 'Install Node.js 24.x with fnm?' {
            $fnmCommand = Get-Command fnm -ErrorAction SilentlyContinue
            if ($null -eq $fnmCommand) {
                Install-WithWinget -Id 'Schniz.fnm'
                Add-PathEntry (Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links')
                $fnmCommand = Get-Command fnm -ErrorAction SilentlyContinue
            }
            if ($null -eq $fnmCommand) {
                Write-Host '  Could not install fnm; the checks below report the missing Node.js prerequisite.'
                return
            }
            $fnmEnv = Invoke-ExternalCapture -FilePath $fnmCommand.Source -Arguments @('env', '--use-on-cd', '--shell', 'powershell')
            if ($fnmEnv.ExitCode -eq 0) {
                $envScript = ($fnmEnv.Output | ForEach-Object { [string]$_ }) -join "`n"
                if (-not [string]::IsNullOrWhiteSpace($envScript)) { Invoke-Expression $envScript }
            }
            $fnmExit = Invoke-ExternalCommand -FilePath $fnmCommand.Source -Arguments @('install', '--use', '24')
            if ($fnmExit -ne 0) {
                Write-Host "  fnm installation failed (exit $fnmExit); the checks below report what is still missing."
                return
            }
            $fnmEnv = Invoke-ExternalCapture -FilePath $fnmCommand.Source -Arguments @('env', '--use-on-cd', '--shell', 'powershell')
            if ($fnmEnv.ExitCode -eq 0) {
                $envScript = ($fnmEnv.Output | ForEach-Object { [string]$_ }) -join "`n"
                if (-not [string]::IsNullOrWhiteSpace($envScript)) { Invoke-Expression $envScript }
            }
        }
    }
    $expectedPnpm = Get-ExpectedPnpmVersion
    if (-not $SkipPnpm -and $null -ne $expectedPnpm -and -not (Test-PnpmReady $expectedPnpm)) {
        Invoke-ConfirmedStep "Installing pnpm $expectedPnpm" "Install pnpm ${expectedPnpm}?" {
            $npmCommand = Get-Command npm.cmd -ErrorAction SilentlyContinue
            if ($null -eq $npmCommand) { $npmCommand = Get-Command npm -ErrorAction SilentlyContinue }
            if ($null -eq $npmCommand) {
                Write-Host '  npm is unavailable; the checks below report the missing pnpm prerequisite.'
                return
            }
            $pnpmExit = Invoke-ExternalCommand -FilePath $npmCommand.Source -Arguments @('install', '-g', "pnpm@$expectedPnpm")
            Update-ProcessPath
            Add-PathEntry (Join-Path $env:APPDATA 'npm')
            if ($pnpmExit -ne 0) {
                Write-Host "  pnpm installation failed (exit $pnpmExit); the checks below report what is still missing."
            }
        }
    }
    if (-not $SkipRust -and -not (Test-RustReady)) {
        Invoke-ConfirmedStep 'Installing Rust through rustup' 'Install Rust through rustup?' {
            $rustupCommand = Get-Command rustup -ErrorAction SilentlyContinue
            if ($null -eq $rustupCommand) {
                Install-WithWinget -Id 'Rustlang.Rustup'
                Add-PathEntry (Join-Path $env:USERPROFILE '.cargo\bin')
                $rustupCommand = Get-Command rustup -ErrorAction SilentlyContinue
            }
            if ($null -eq $rustupCommand) {
                Write-Host '  Could not install rustup; the checks below report the missing Rust prerequisite.'
                return
            }
            $rustExit = Invoke-ExternalCommand -FilePath $rustupCommand.Source -Arguments @('toolchain', 'install', 'stable')
            if ($rustExit -eq 0) {
                $rustExit = Invoke-ExternalCommand -FilePath $rustupCommand.Source -Arguments @('default', 'stable')
            }
            if ($rustExit -ne 0) {
                Write-Host "  Rust installation failed (exit $rustExit); the checks below report what is still missing."
            }
            Add-PathEntry (Join-Path $env:USERPROFILE '.cargo\bin')
        }
    }
    if (-not $SkipRust -and (Test-RustReady) -and -not (Test-WasmTargetReady)) {
        Invoke-ConfirmedStep 'Rust WebAssembly target' 'Add the wasm32-unknown-unknown target?' {
            $targetExit = Invoke-ExternalCommand -FilePath (Get-Command rustup).Source -Arguments @('target', 'add', 'wasm32-unknown-unknown')
            if ($targetExit -ne 0) {
                Write-Host "  Adding the target failed (exit $targetExit); the checks below report it."
            }
        }
    }
    if (-not $SkipAndroid) {
        $javaHome = [Environment]::GetEnvironmentVariable('JAVA_HOME')
        $jdk25 = if (Test-Java25Home $javaHome) { $javaHome } else { Get-JdkDirectory '25' }
        if ($null -eq $jdk25 -and -not $SkipPackages) {
            Invoke-ConfirmedStep 'Installing JDK 25' 'Install JDK 25?' {
                Install-WithWinget -Id 'EclipseAdoptium.Temurin.25.JDK'
            }
            $jdk25 = Get-JdkDirectory '25'
        }
        if ($null -ne $jdk25) {
            $env:JAVA_HOME = $jdk25
            Add-PathEntry (Join-Path $jdk25 'bin')
        }
        if ($null -eq (Get-JdkDirectory '17') -and -not $SkipPackages) {
            Invoke-ConfirmedStep 'Installing JDK 17' 'Install JDK 17?' {
                Install-WithWinget -Id 'EclipseAdoptium.Temurin.17.JDK'
            }
        }

        $androidSdk = [Environment]::GetEnvironmentVariable('ANDROID_HOME')
        if ([string]::IsNullOrWhiteSpace($androidSdk)) { $androidSdk = [Environment]::GetEnvironmentVariable('ANDROID_SDK_ROOT') }
        if ([string]::IsNullOrWhiteSpace($androidSdk)) { $androidSdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
        if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable('ANDROID_HOME'))) { $env:ANDROID_HOME = $androidSdk }

        $androidCli = Get-AndroidCliPath -Sdk $androidSdk
        if ($null -eq $androidCli) {
            Invoke-ConfirmedStep 'Installing Android command-line tools' 'Install Android command-line tools?' {
                Install-AndroidCmdlineTools -Sdk $androidSdk
            }
            $androidCli = Get-AndroidCliPath -Sdk $androidSdk
        }
        Add-PathEntry (Join-Path $androidSdk 'platform-tools')
        Add-PathEntry (Join-Path $androidSdk 'cmdline-tools\latest\bin')

        if ($null -eq $androidCli) {
            Write-Host '  Android CLI is unavailable; the checks below report the missing Android prerequisites.'
            return
        }
        $sdkPackages = @(Get-AndroidMissingPackages -Sdk $androidSdk -IncludeOptional)
        if ($sdkPackages.Count -eq 0) { return }
        Invoke-ConfirmedStep 'Installing Android SDK packages' 'Install missing Android SDK packages?' {
            Write-Host ('  ' + ($sdkPackages -join ' '))
            $androidPackages = @($sdkPackages | ForEach-Object { $_ -replace ';', '/' })
            $cliArguments = @('--no-metrics', "--sdk=$androidSdk", 'sdk', 'install') + $androidPackages
            $sdkExit = Invoke-AndroidCliInstall -AndroidCli $androidCli -Arguments $cliArguments
            if ($sdkExit -ne 0) {
                Write-Host "  Android SDK package installation failed (exit $sdkExit); the checks below report what is still missing."
            }
        }
    }
}
function Test-AndroidPrerequisites {
    $sdk = [Environment]::GetEnvironmentVariable('ANDROID_HOME')
    if ([string]::IsNullOrWhiteSpace($sdk)) {
        $sdk = [Environment]::GetEnvironmentVariable('ANDROID_SDK_ROOT')
    }

    $sdkReady = $false
    $androidCli = $null
    $defaultSdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
    Write-Host ''
    Write-Host 'Android prerequisites'

    if ([string]::IsNullOrWhiteSpace($sdk)) {
        Write-Fail 'ANDROID_HOME (or ANDROID_SDK_ROOT) is not set'
        Write-AndroidSdkRepair -Sdk $defaultSdk
    } elseif (-not (Test-Path -LiteralPath $sdk)) {
        Write-Fail "Android SDK directory does not exist: $sdk"
        Write-AndroidSdkRepair -Sdk $sdk
    } else {
        Write-Ok "Android SDK: $sdk"
        $sdkReady = $true
    }

    if ($sdkReady) {
        $androidCli = Get-AndroidCliPath -Sdk $sdk
        if ($null -ne $androidCli) {
            Write-Ok "Android CLI: $androidCli"
        } else {
            Write-Fail "Android CLI not found under $sdk\cmdline-tools\latest\bin or on PATH"
            Write-AndroidSdkRepair -Sdk $sdk
        }
    }

    $androidCliCommand = if ($null -ne $androidCli) { $androidCli } else { 'android.exe' }

    if ($null -ne $androidCli) {
        $missingPackages = @(Get-AndroidMissingPackages -Sdk $sdk)
        if ($missingPackages.Count -eq 0) {
            Write-Ok 'Android SDK packages: platforms;android-37.0, build-tools;37.0.0, platform-tools'
        } else {
            Write-Fail ('missing Android SDK packages: ' + ($missingPackages -join ', '))
            $quotedPackages = ($missingPackages | ForEach-Object { '"' + ($_ -replace ';', '/') + '"' }) -join ' '
            Write-Repair ('& "{0}" --no-metrics --sdk="{1}" sdk install {2}' -f $androidCliCommand, $sdk, $quotedPackages)
        }

        $licenseFile = Join-Path $sdk 'licenses\android-sdk-license'
        if ((Test-Path -LiteralPath $licenseFile) -and ((Get-Item -LiteralPath $licenseFile).Length -gt 0)) {
            Write-Ok 'Android SDK licenses accepted'
        } else {
            Write-Fail 'Android SDK licenses are not accepted'
            Write-Repair 'accept the Android SDK licences when prompted, then rerun .\scripts\bootstrap.ps1'
        }

        $installPrefix = '& "{0}" --no-metrics --sdk="{1}" sdk install' -f $androidCliCommand, $sdk
        $missingOptional = @(Get-AndroidMissingPackages -Sdk $sdk -IncludeOptional)
        $optionalChecks = @(
            @{ Id = 'ndk;27.1.12297006'; Label = 'NDK 27.1.12297006'; Missing = 'NDK 27.1.12297006 is not installed (needed to build the Android app)' },
            @{ Id = 'cmake;3.22.1'; Label = 'CMake 3.22.1'; Missing = 'CMake 3.22.1 is not installed (needed to build the Android app)' },
            @{ Id = 'emulator'; Label = 'Android emulator'; Missing = 'Android emulator is not installed' },
            @{ Id = 'system-images;android-37.0;google_apis;x86_64'; Label = 'API 37 emulator system image'; Missing = 'API 37 emulator system image is not installed' }
        )
        foreach ($check in $optionalChecks) {
            Write-AndroidOptionalCheck -Present ($missingOptional -notcontains $check.Id) -Label $check.Label -Missing $check.Missing -Repair ('{0} "{1}"' -f $installPrefix, ($check.Id -replace ';', '/'))
        }
    }

    if ($sdkReady) {
        $adbCommand = Get-Command adb -ErrorAction SilentlyContinue
        if ($null -eq $adbCommand) {
            Write-Fail 'adb is not on PATH'
            Write-Repair ('$env:Path = "{0}\platform-tools;$env:Path"' -f $sdk)
        } else {
            Write-Ok "adb on PATH: $($adbCommand.Source)"
        }
    }

    $javaHome = [Environment]::GetEnvironmentVariable('JAVA_HOME')
    $javaReady = $false
    if ([string]::IsNullOrWhiteSpace($javaHome)) {
        Write-Fail 'JAVA_HOME is not set; point it at JDK 25'
        Write-AndroidJdkRepair
    } elseif (-not (Test-Path -LiteralPath (Join-Path $javaHome 'bin\java.exe'))) {
        Write-Fail "JAVA_HOME does not contain bin\java.exe: $javaHome"
        Write-AndroidJdkRepair
    } else {
        $javaVersion = Get-JavaHomeVersion -JavaHome $javaHome
        if ((Get-JavaMajorVersion -Version $javaVersion) -eq '25') {
            Write-Ok "JAVA_HOME is JDK $javaVersion"
            $javaReady = $true
        } else {
            $javaVersionText = if ([string]::IsNullOrWhiteSpace($javaVersion)) { 'unknown' } else { $javaVersion }
            Write-Fail "JAVA_HOME is JDK $javaVersionText; the Gradle daemon needs JDK 25"
            Write-AndroidJdkRepair
        }
    }

    if ($javaReady) {
        $gradlew = Join-Path $RepoRoot 'apps\mobile\android\gradlew.bat'
        if (-not (Test-Path -LiteralPath $gradlew)) {
            Write-Fail "Gradle wrapper not found: $gradlew"
        } else {
            $tempProject = Join-Path ([System.IO.Path]::GetTempPath()) ('salokino-toolchain-' + [guid]::NewGuid().ToString('N'))
            New-Item -ItemType Directory -Path $tempProject | Out-Null
            Set-Content -LiteralPath (Join-Path $tempProject 'settings.gradle') -Value "rootProject.name = 'salokino-toolchain-check'" -Encoding ASCII
            $capture = Invoke-ExternalCapture -FilePath $gradlew -Arguments @('--no-daemon', '-q', 'javaToolchains') -WorkingDirectory $tempProject
            Remove-Item -LiteralPath $tempProject -Recurse -Force -ErrorAction SilentlyContinue
            if ($capture.ExitCode -ne 0) {
                Write-Fail "Gradle javaToolchains failed (exit $($capture.ExitCode))"
                $capture.Output | Select-Object -Last 20 | ForEach-Object { Write-Host "      $_" }
                Write-RepairBlock -Lines @(
                    'install JDK 17 and rerun:',
                    'winget install --id EclipseAdoptium.Temurin.17.JDK -e',
                    '.\scripts\bootstrap.ps1'
                )
            } elseif (($capture.Output -join "`n") -match 'Language Version:\s*17(\D|$)') {
                Write-Ok 'Gradle detects JDK 17 (checked with a minimal project)'
            } else {
                Write-Fail 'Gradle does not list a JDK 17 toolchain'
                $capture.Output | Select-Object -Last 20 | ForEach-Object { Write-Host "      $_" }
                Write-RepairBlock -Lines @(
                    'install JDK 17 or point Gradle at it:',
                    'winget install --id EclipseAdoptium.Temurin.17.JDK -e',
                    '# or add the JDK 17 path to org.gradle.java.installations.paths'
                )
            }
        }
    }
}
foreach ($arg in $args) {
    switch ($arg) {
        '-SkipAndroid' { $SkipAndroid = $true }
        '--skip-android' { $SkipAndroid = $true }
        '-SkipNode' { $SkipNode = $true }
        '--skip-node' { $SkipNode = $true }
        '-SkipPnpm' { $SkipPnpm = $true }
        '--skip-pnpm' { $SkipPnpm = $true }
        '-SkipRust' { $SkipRust = $true }
        '--skip-rust' { $SkipRust = $true }
        '-SkipPackages' { $SkipPackages = $true }
        '--skip-packages' { $SkipPackages = $true }
        '-SkipLibmpv' { $SkipLibmpv = $true }
        '--skip-libmpv' { $SkipLibmpv = $true }
        '-Yes' { $AssumeYes = $true }
        '--yes' { $AssumeYes = $true }
        '-Check' { $CheckOnly = $true }
        '--check' { $CheckOnly = $true }
        '-Help' { Show-Usage; exit 0 }
        '--help' { Show-Usage; exit 0 }
        default {
            [Console]::Error.WriteLine("Unknown option: $arg")
            Show-Usage
            exit 2
        }
    }
}
if ($SkipNode) {
    $SkipPnpm = $true
}

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = [System.IO.Path]::GetDirectoryName([System.IO.Path]::GetFullPath($ScriptDir))
Set-Location -LiteralPath $RepoRoot

if ($RepoRoot -match '^\\\\wsl(\.localhost|\$)') {
    Write-Host 'Salokino contributor bootstrap'
    Write-Host "Repository: $RepoRoot"
    Write-Host ''
    Write-Fail 'The Windows bootstrap requires a native Windows checkout; this repository is on a WSL path.'
    Write-RepairBlock -Lines @(
        'use one of:',
        'from WSL: ./scripts/bootstrap.sh',
        'from a native Windows checkout: .\scripts\bootstrap.ps1'
    )
    exit 1
}

$totalWatch = [System.Diagnostics.Stopwatch]::StartNew()
$prerequisiteWatch = [System.Diagnostics.Stopwatch]::StartNew()

Write-Host 'Salokino contributor bootstrap'
Write-Host "Repository: $RepoRoot"
if ($RepoRoot -match '\\(My Drive|OneDrive[^\\]*|Dropbox|Google Drive|iCloud Drive)\\') {
    Write-Warn 'This checkout is on a cloud-synced path. pnpm install can fail or hang; use a local disk.'
}
if (-not $SkipAndroid) {
    Write-Host 'Android checks: enabled'
} else {
    Write-Host 'Android checks: skipped (-SkipAndroid)'
}
$skippedParts = @()
if ($SkipPackages) { $skippedParts += 'packages' }
if ($SkipLibmpv) { $skippedParts += 'libmpv' }
if ($SkipNode) {
    $skippedParts += 'node pnpm'
} elseif ($SkipPnpm) {
    $skippedParts += 'pnpm'
}
if ($SkipRust) { $skippedParts += 'rust' }
if ($skippedParts.Count -gt 0) {
    Write-Host ('Skipping: ' + ($skippedParts -join ' '))
}
if ($CheckOnly) {
    Write-Host 'Mode: check only'
}
Write-Host ''
Write-Host 'Prerequisites'

if ($PSVersionTable.PSVersion -ge [version]'5.1') {
    Write-Ok "PowerShell $($PSVersionTable.PSVersion)"
} else {
    Write-Fail "PowerShell 5.1 or later required; found $($PSVersionTable.PSVersion)"
    Write-Repair 'install PowerShell 5.1 or later from https://learn.microsoft.com/powershell/scripting/install/installing-powershell-on-windows'
}

$os = Get-CimInstance -ClassName Win32_OperatingSystem
$isServer = $os.ProductType -ne 1
$windowsBuild = [Environment]::OSVersion.Version.Build
$osSupported = $true
if ($isServer) {
    Write-Warn "Windows Server detected (build $windowsBuild); Windows 11 is the documented desktop target. CI may use a Server runner."
} elseif ($windowsBuild -lt 22000) {
    Write-Fail "Windows 11 required (build 22000 or later); found build $windowsBuild"
    Write-Repair 'install Windows 11 from https://www.microsoft.com/software-download/windows11'
    $osSupported = $false
} else {
    Write-Ok "Windows 11 (build $windowsBuild)"
}

Initialize-ToolEnvironment
if (-not $CheckOnly -and $osSupported) {
    if (Confirm-Step 'Install missing prerequisites now?') {
        Install-Prerequisites
        Initialize-ToolEnvironment -Persist
    } else {
        Write-Host '  Skipped prerequisite installation.'
    }
}

$gitCommand = Get-Command git -ErrorAction SilentlyContinue
if ($null -eq $gitCommand) {
    Write-FailRepair 'git is not installed' 'winget install --id Git.Git -e'
} else {
    $gitVersion = (& git --version)
    if ($LASTEXITCODE -ne 0) { Write-FailRepair 'git --version failed' 'repair or reinstall Git: winget install --id Git.Git -e' }
    else { Write-Ok ([string]$gitVersion) }
}

if (-not $SkipPackages) {
    $programFilesX86 = if ([string]::IsNullOrWhiteSpace(${env:ProgramFiles(x86)})) { $env:ProgramFiles } else { ${env:ProgramFiles(x86)} }
    $vsWhere = Join-Path $programFilesX86 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vsOverride = 'winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"'
    if (-not (Test-Path -LiteralPath $vsWhere)) {
        Write-FailRepair 'Visual Studio Build Tools (vswhere) not found' @('install Visual Studio C++ Build Tools:', $vsOverride, '# or https://visualstudio.microsoft.com/visual-cpp-build-tools/')
    } else {
        $vsPath = (& $vsWhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
        if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace(($vsPath -join ''))) {
            Write-FailRepair 'Visual Studio C++ Build Tools with Microsoft.VisualStudio.Component.VC.Tools.x86.x64 not found' $vsOverride
        } else { Write-Ok "Visual Studio C++ Build Tools: $($vsPath -join '')" }
    }
    $webViewVersion = Get-WebView2Version
    if ($null -eq $webViewVersion) {
        Write-FailRepair 'WebView2 runtime not found' @('install the WebView2 runtime:', 'winget install --id Microsoft.EdgeWebView2Runtime -e', '# or https://developer.microsoft.com/microsoft-edge/webview2/')
    } else { Write-Ok "WebView2 runtime $webViewVersion" }
}

if (-not $SkipLibmpv) {
    $libmpvDir = Join-Path $RepoRoot 'apps\desktop\src-tauri\lib\windows'
    $missingLibmpv = @(@('libmpv-2.dll', 'mpv.lib') | Where-Object { -not (Test-Path -LiteralPath (Join-Path $libmpvDir $_)) })
    if ($missingLibmpv.Count -gt 0) {
        Write-FailRepair ('missing Windows libmpv files: ' + ($missingLibmpv -join ', ')) @('download the pinned prebuilt libmpv:', 'powershell -ExecutionPolicy Bypass -File scripts\setup-libmpv.ps1', 'then rerun .\scripts\bootstrap.ps1')
    } else { Write-Ok 'Windows libmpv: libmpv-2.dll, mpv.lib' }
}

$nodeCommand = Get-Command node -ErrorAction SilentlyContinue
if (-not $SkipNode) {
    $nodeVersionText = Get-NodeVersionText
    if ($null -eq $nodeCommand) {
        Write-Fail 'Node.js is not installed; need >=24.3 <25'; Write-NodeRepair
    } elseif ($null -eq $nodeVersionText) {
        Write-Fail 'cannot read the Node.js version'; Write-NodeRepair
    } else {
        try {
            $nodeVersion = [version]$nodeVersionText
            if ($nodeVersion -ge [version]'24.3.0' -and $nodeVersion -lt [version]'25.0.0') { Write-Ok "Node.js $nodeVersionText (>=24.3 <25)" }
            else { Write-Fail "Node.js $nodeVersionText found; need >=24.3 <25"; Write-NodeRepair }
        } catch { Write-Fail "cannot parse the Node.js version: $nodeVersionText"; Write-NodeRepair }
    }
}

if (-not $SkipPnpm) {
    $expectedPnpm = Get-ExpectedPnpmVersion
    if ($null -eq $expectedPnpm) {
        Write-Fail 'cannot read the pnpm version from package.json'
        Write-Repair 'restore the packageManager field, for example "pnpm@10.28.1"'
    }
    $pnpmCommand = Get-Command pnpm -ErrorAction SilentlyContinue
    $pnpmVersion = Get-PnpmVersionText
    $nodeAvailable = $null -ne $nodeCommand
    if ($null -eq $pnpmCommand) {
        Write-Fail "pnpm is not installed; need exactly $expectedPnpm"
        if ($null -ne $expectedPnpm) { Write-PnpmRepair -Version $expectedPnpm -NodeAvailable $nodeAvailable }
    } elseif ($null -eq $pnpmVersion) {
        Write-Fail 'cannot read the pnpm version'
        if ($null -ne $expectedPnpm) { Write-PnpmRepair -Version $expectedPnpm -NodeAvailable $nodeAvailable }
    } elseif ($pnpmVersion -eq [string]$expectedPnpm) {
        Write-Ok "pnpm $pnpmVersion"
    } else {
        Write-Fail "pnpm $pnpmVersion found; need exactly $expectedPnpm"
        if ($null -ne $expectedPnpm) { Write-PnpmRepair -Version $expectedPnpm -NodeAvailable $nodeAvailable }
    }
}

if (-not $SkipRust) {
    $rustcCommand = Get-Command rustc -ErrorAction SilentlyContinue
    $rustupCommand = Get-Command rustup -ErrorAction SilentlyContinue
    if ($null -eq $rustcCommand -or $null -eq $rustupCommand) {
        $rustMessage = if ($null -ne $rustcCommand) { 'rustc is installed but rustup is missing; Rust must come through rustup' } else { 'Rust/rustup is not installed; need Rust >=1.94 through rustup' }
        Write-FailRepair $rustMessage @('install Rust through rustup:', 'winget install --id Rustlang.Rustup -e', 'rustup default stable')
    } else {
        $rustVersionText = Get-RustVersionText
        if ($null -eq $rustVersionText) { Write-FailRepair 'cannot read the rustc version' 'rustup update stable' }
        elseif (Test-VersionAtLeast $rustVersionText '1.94.0') {
            Write-Ok "Rust $rustVersionText through rustup (>=1.94)"
            if (Test-WasmTargetReady) { Write-Ok 'Rust target wasm32-unknown-unknown' }
            else { Write-FailRepair 'Rust target wasm32-unknown-unknown is missing' 'rustup target add wasm32-unknown-unknown' }
        }
        else { Write-FailRepair "Rust $rustVersionText found through rustup; need >=1.94" 'rustup update stable' }
    }
}

if ($null -ne $gitCommand) {
    foreach ($ignoredPath in @('.env', 'apps/mobile/android/local.properties', 'demo-library/')) { Test-IgnoredPath -Path $ignoredPath }
}
if (-not $SkipAndroid) { Test-AndroidPrerequisites }

$prerequisiteWatch.Stop()
$prerequisiteDuration = Format-Elapsed $prerequisiteWatch

if ($script:Failures -gt 0) {
    Write-Host ''
    Write-Host "$($script:Failures) prerequisite check(s) failed. Fix the failures above and rerun."
    Write-StageDurations -Prerequisite $prerequisiteDuration -JavaScript 'skipped (prerequisite failures)' -Rust 'skipped (prerequisite failures)'
    exit 1
}

$javascriptDuration = 'skipped'
$rustDuration = 'skipped'
if ($CheckOnly) {
    $javascriptDuration = 'skipped (-Check)'
    $rustDuration = 'skipped (-Check)'
} else {
    if ($SkipNode) { $javascriptDuration = 'skipped (-SkipNode)' }
    elseif ($SkipPnpm) { $javascriptDuration = 'skipped (-SkipPnpm)' }
    if ($SkipRust) { $rustDuration = 'skipped (-SkipRust)' }
}

if (-not $CheckOnly -and -not $SkipPnpm) {
    Write-Host ''
    Write-Host 'JavaScript dependencies'
    if (Confirm-Step 'Run pnpm install --frozen-lockfile?') {
        $javascriptWatch = [System.Diagnostics.Stopwatch]::StartNew()
        $javascriptInstallExit = 1
        if (Test-Path -LiteralPath (Join-Path $RepoRoot 'node_modules')) {
            $oldErrorActionPreference = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            try {
                & pnpm install --frozen-lockfile --offline *> $null
                $javascriptInstallExit = $LASTEXITCODE
            } finally { $ErrorActionPreference = $oldErrorActionPreference }
            if ($javascriptInstallExit -ne 0) {
                Write-Host '  Some packages are missing from the pnpm store; retrying online.'
                & pnpm install --frozen-lockfile
                $javascriptInstallExit = $LASTEXITCODE
            }
        } else {
            & pnpm install --frozen-lockfile
            $javascriptInstallExit = $LASTEXITCODE
        }
        $javascriptWatch.Stop()
        $javascriptDuration = Format-Elapsed $javascriptWatch
        if ($javascriptInstallExit -ne 0) {
            Write-Fail 'pnpm install --frozen-lockfile failed'
            Write-RepairBlock -Lines @('remove incomplete pnpm temp directories, then rerun:', 'Get-ChildItem node_modules -Directory -Filter "*_tmp_*" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force', '.\scripts\bootstrap.ps1')
            Write-Repair 'if the checkout is on a cloud-synced drive, move it to a local disk'
            Write-StageDurations -Prerequisite $prerequisiteDuration -JavaScript $javascriptDuration -Rust 'skipped (JavaScript install failed)'
            exit 1
        }
        Write-Ok 'pnpm install --frozen-lockfile'
    } else {
        $javascriptDuration = 'skipped (declined)'
        Write-Host '  Skipped.'
    }
}

if (-not $CheckOnly -and -not $SkipRust) {
    Write-Host ''
    Write-Host 'Rust dependencies'
    if (Confirm-Step 'Run cargo fetch --locked?') {
        $rustWatch = [System.Diagnostics.Stopwatch]::StartNew()
        & cargo fetch --locked
        $rustExit = $LASTEXITCODE
        $rustWatch.Stop()
        $rustDuration = Format-Elapsed $rustWatch
        if ($rustExit -ne 0) {
            Write-Fail 'cargo fetch --locked failed'
            Write-Repair 'fix the error above, then rerun .\scripts\bootstrap.ps1'
            Write-StageDurations -Prerequisite $prerequisiteDuration -JavaScript $javascriptDuration -Rust $rustDuration
            exit 1
        }
        Write-Ok 'cargo fetch --locked'
    } else {
        $rustDuration = 'skipped (declined)'
        Write-Host '  Skipped.'
    }
}

Write-StageDurations -Prerequisite $prerequisiteDuration -JavaScript $javascriptDuration -Rust $rustDuration
Write-Host @'

Next commands (from the repository root):
  Desktop development:    pnpm desktop:dev
  All tests:              pnpm test
  Mobile Metro server:    pnpm --filter mobile-app start
  Android build/install:  pnpm --filter mobile-app android --no-packager
'@
if (-not $CheckOnly) {
    Write-Host ''
    Write-Host 'Shell setup: open a new PowerShell window to apply updated PATH entries.'
}
