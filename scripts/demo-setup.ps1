# Installs the demo library (scripts/demo-library/manifest.json) into a folder
# that Salokino can scan: films, series, music, lyrics and podcasts.
# demo-setup.sh is the Bash version: keep both in step. Its header describes what
# is installed, verified and kept.
#
# Usage: powershell -ExecutionPolicy Bypass -File scripts/demo-setup.ps1
#            [-Offline] [-Verify] [-NoTests] [-Manifest FILE] [target-dir]
#
#   target-dir   default: salokino-demo in your Videos folder
#   -Offline     no download: generate small synthetic media with ffmpeg
#   -Verify      change nothing: check the installed files and the media counts
#   -Manifest    use another manifest
#   -NoTests     do not generate the test files in tests/
param(
    [switch]$Offline,
    [switch]$Verify,
    [switch]$NoTests,
    [string]$Manifest,
    [Parameter(Position = 0)][string]$Target
)
$ErrorActionPreference = 'Stop'

if (-not $Manifest) { $Manifest = Join-Path $PSScriptRoot 'demo-library/manifest.json' }
if (-not $Target) {
    $videos = [Environment]::GetFolderPath('MyVideos')
    if (-not $videos) { $videos = Join-Path $HOME 'Videos' }
    $Target = Join-Path $videos 'salokino-demo'
}
$Manifest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Manifest)
$Target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Target)

$curl = Get-Command curl.exe, curl -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $curl) { Write-Host 'curl is required.'; exit 2 }
$haveFfmpeg = [bool](Get-Command ffmpeg -CommandType Application -ErrorAction SilentlyContinue)
if ($Offline -and -not $haveFfmpeg) { Write-Host '-Offline needs ffmpeg.'; exit 2 }
if (-not (Test-Path -LiteralPath $Manifest -PathType Leaf)) { Write-Host "Manifest not found: $Manifest"; exit 2 }
try {
    $items = @((Get-Content -LiteralPath $Manifest -Raw -Encoding UTF8 | ConvertFrom-Json).items)
} catch {
    Write-Host "Cannot read the manifest: $Manifest"
    exit 2
}
$manifestDir = Split-Path -Parent $Manifest

if ($Verify) {
    if (-not [IO.Directory]::Exists($Target)) { Write-Host "Folder not found: $Target"; exit 1 }
} else {
    [void][IO.Directory]::CreateDirectory($Target)
}

# One line per installed file: hash of the file, identity of its source, path.
$statePath = Join-Path $Target '.salokino-demo-state'
$state = @{}
if ([IO.File]::Exists($statePath)) {
    foreach ($line in [IO.File]::ReadAllLines($statePath)) {
        $hash, $source, $rel = $line -split "`t", 3
        if ($rel) { $state[$rel] = @{ Hash = $hash; Source = $source } }
    }
}

function Get-Sha([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-Full([string]$Rel) { Join-Path $Target $Rel }

# The file has the manifest content (when known) or is unchanged since this
# script made it from the same source.
function Test-Installed([string]$Rel, [string]$Expected, [string]$Source) {
    $path = Get-Full $Rel
    if (-not [IO.File]::Exists($path)) { return $false }
    $have = Get-Sha $path
    if ($have -eq $Expected) { return $true }
    $own = $state[$Rel]
    return [bool]($own -and $own.Hash -eq $have -and $own.Source -eq $Source)
}

# Nothing is there, or what is there is this script's own file.
function Test-Writable([string]$Rel) {
    $item = Get-Item -LiteralPath (Get-Full $Rel) -Force -ErrorAction SilentlyContinue
    if (-not $item) { return $true }
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $false }
    $own = $state[$Rel]
    return [bool]($own -and $own.Hash -eq (Get-Sha $item.FullName))
}

function Assert-Writable([string]$Rel) {
    if (-not (Test-Writable $Rel)) {
        throw "$Rel already exists and was not written by this script; move it away and run again"
    }
}

function Set-DemoFile([string]$Source, [string]$Rel, [string]$Identity) {
    Assert-Writable $Rel
    $hash = Get-Sha $Source
    $path = Get-Full $Rel
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $path))
    Move-Item -LiteralPath $Source -Destination $path -Force
    $state[$Rel] = @{ Hash = $hash; Source = $Identity }
    $lines = [string[]]@($state.Keys | ForEach-Object { "$($state[$_].Hash)`t$($state[$_].Source)`t$_" })
    [IO.File]::WriteAllLines("$statePath.tmp", $lines)
    Move-Item -LiteralPath "$statePath.tmp" -Destination $statePath -Force
}

# Verified copy of a download.
function Save-Download($File, [string]$Destination) {
    Remove-Item -LiteralPath $Destination -ErrorAction SilentlyContinue
    & $curl.Source -fsSL --retry 2 --connect-timeout 20 --speed-limit 1 --speed-time 60 -o $Destination $File.url
    $status = $LASTEXITCODE
    $got = 0
    if ([IO.File]::Exists($Destination)) { $got = (Get-Item -LiteralPath $Destination).Length }
    if ($status -ne 0 -and $got -ne 0) {
        throw "partial download, got $got of $($File.bytes) bytes (curl status $status): $($File.url)"
    }
    if ($status -ne 0) { throw "download failed (curl status $status): $($File.url)" }
    if ($got -ne $File.bytes) { throw "wrong size, got $got of $($File.bytes) bytes: $($File.url)" }
    if ((Get-Sha $Destination) -ne $File.sha256) { throw "wrong SHA-256: $($File.url)" }
}

function Expand-Member([string]$Archive, [string]$Member, [string]$Destination) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($Archive)
    try {
        $entry = $zip.GetEntry($Member)
        if (-not $entry) { throw "$Member is not in the archive" }
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $Destination, $true)
    } finally {
        $zip.Dispose()
    }
}

function Install-Download($File, [string]$Rel) {
    $download = Join-Path $work 'download'
    $out = Join-Path $work 'media'
    try {
        Save-Download $File $download
        if ($File.archiveMember) { Expand-Member $download $File.archiveMember $out }
        else { Move-Item -LiteralPath $download -Destination $out -Force }
    } catch {
        if (-not $File.alternate) { throw }
        Write-Host "  $($_.Exception.Message)"
        Write-Host '  trying the alternate download'
        Save-Download $File.alternate $download
        Expand-Member $download $File.alternate.archiveMember $out
        # The extracted file is the primary one: check it against its record.
        if ((Get-Item -LiteralPath $out).Length -ne $File.bytes -or (Get-Sha $out) -ne $File.sha256) {
            throw 'the extracted file does not match the primary record'
        }
    }
    Set-DemoFile $out $Rel $File.sha256
}

function Invoke-Ffmpeg([string[]]$Arguments) {
    & ffmpeg -nostdin -y -loglevel error @Arguments
    if ($LASTEXITCODE -ne 0) { throw 'ffmpeg failed' }
}

# The documented ffmpeg recipe (demo-library/README.md).
function Install-Deadline($Item) {
    $dir = Join-Path $work 'deadline'
    [void][IO.Directory]::CreateDirectory($dir)
    $inputs = @{}
    foreach ($role in 'original-picture-and-audio', 'described-audio', 'english-subtitles', 'spanish-subtitles', 'italian-subtitles') {
        $file = $Item.files | Where-Object { $_.role -eq $role } | Select-Object -First 1
        if (-not $file) { throw "missing $role in the manifest" }
        $inputs[$role] = Join-Path $dir ($file.url -split '/')[-1]
        Save-Download $file $inputs[$role]
    }
    $mkv = Join-Path $dir 'video-final-v2.mkv'
    $srt = Join-Path $dir 'video-final-v2.srt'
    Invoke-Ffmpeg @(
        '-i', $inputs['original-picture-and-audio'], '-i', $inputs['described-audio'],
        '-i', $inputs['english-subtitles'], '-i', $inputs['spanish-subtitles'],
        '-map', '0:v:0', '-map', '0:a:0', '-map', '1:a:0', '-map', '2:s:0', '-map', '3:s:0', '-map_metadata', '-1',
        '-c:v', 'copy', '-c:a', 'copy', '-c:s', 'srt',
        '-metadata:s:a:0', 'language=eng', '-metadata:s:a:0', 'title=English', '-disposition:a:0', 'default',
        '-metadata:s:a:1', 'language=eng', '-metadata:s:a:1', 'title=English audio description',
        '-disposition:a:1', 'visual_impaired',
        '-metadata:s:s:0', 'language=eng', '-metadata:s:s:1', 'language=spa', '-disposition:s', '0', $mkv)
    Invoke-Ffmpeg @('-i', $inputs['italian-subtitles'], $srt)
    Set-DemoFile $mkv $Item.installPath 'recipe'
    Set-DemoFile $srt $Item.setup.subtitlePath 'recipe'
}

# A short synthetic test video or track with a tone.
function Install-Synthetic([string]$Rel, [int]$Seconds, [int]$Frequency) {
    $video = @('-f', 'lavfi', '-i', "testsrc2=size=640x360:rate=24:duration=$Seconds")
    $codecs = @('-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac')
    switch ([IO.Path]::GetExtension($Rel)) {
        # WebM only holds VP8/VP9/AV1 video and Vorbis/Opus audio.
        '.webm' { $codecs = @('-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-cpu-used', '8', '-b:v', '500k', '-c:a', 'libopus') }
        '.mp3' { $video = @(); $codecs = @('-c:a', 'libmp3lame') }
        '.ogg' { $video = @(); $codecs = @('-c:a', 'libvorbis') }
    }
    $out = Join-Path $work ('synthetic' + [IO.Path]::GetExtension($Rel))
    Invoke-Ffmpeg ($video + @('-f', 'lavfi', '-i', "sine=frequency=${Frequency}:duration=$Seconds") + $codecs + @('-shortest', $out))
    Set-DemoFile $out $Rel 'synthetic'
}

function Install-SyntheticDeadline($Item) {
    $dir = Join-Path $work 'syn-deadline'
    [void][IO.Directory]::CreateDirectory($dir)
    $subtitles = @{ en = 'English subtitle'; es = 'Subtitulo en espanol'; it = 'Sottotitolo italiano' }
    foreach ($language in $subtitles.Keys) {
        [IO.File]::WriteAllText((Join-Path $dir "$language.srt"), "1`n00:00:01,000 --> 00:00:05,000`n$($subtitles[$language])`n`n")
    }
    $mkv = Join-Path $dir 'video-final-v2.mkv'
    Invoke-Ffmpeg @(
        '-f', 'lavfi', '-i', 'testsrc2=size=640x360:rate=24:duration=30',
        '-f', 'lavfi', '-i', 'sine=frequency=440:duration=30', '-f', 'lavfi', '-i', 'sine=frequency=880:duration=30',
        '-i', (Join-Path $dir 'en.srt'), '-i', (Join-Path $dir 'es.srt'),
        '-map', '0:v', '-map', '1:a', '-map', '2:a', '-map', '3:s', '-map', '4:s',
        '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-c:s', 'srt',
        '-metadata:s:a:0', 'language=eng', '-metadata:s:a:0', 'title=English', '-disposition:a:0', 'default',
        '-metadata:s:a:1', 'language=eng', '-metadata:s:a:1', 'title=English audio description',
        '-disposition:a:1', 'visual_impaired',
        '-metadata:s:s:0', 'language=eng', '-metadata:s:s:1', 'language=spa', '-disposition:s', '0', $mkv)
    Set-DemoFile $mkv $Item.installPath 'synthetic'
    Set-DemoFile (Join-Path $dir 'it.srt') $Item.setup.subtitlePath 'synthetic'
}

# A file that ships with the manifest (lyrics).
function Copy-Local($File) {
    $from = Join-Path $manifestDir $File.repoPath
    if (-not [IO.File]::Exists($from)) { throw "missing in the repository: $($File.repoPath)" }
    $hash = Get-Sha $from
    if (Test-Installed $File.installPath $hash $hash) { return }
    if ($Verify) { throw "missing or changed: $($File.installPath)" }
    $copy = Join-Path $work 'copy'
    Copy-Item -LiteralPath $from -Destination $copy
    Set-DemoFile $copy $File.installPath $hash
}

# Installs (or with -Verify, checks) one item. Returns 'kept' or 'installed'.
function Install-Item($Item) {
    $rel = $Item.installPath
    $recipe = $Item.setup.recipe
    $sub = $Item.setup.subtitlePath
    $file = $Item.files | Where-Object { $_.url } | Select-Object -First 1
    # Without an archive the manifest hash is the one of the installed file.
    $expected = $file.sha256
    $source = $file.sha256
    if ($file.archiveMember) { $expected = '' }
    if ($recipe) { $expected = ''; $source = 'recipe' }
    # Offline keeps real media that are already there.
    $real = (Test-Installed $rel $expected $source) -and (-not $recipe -or (Test-Installed $sub '' $source))
    if ($Offline -and $real) { return 'kept' }
    if ($Offline -or ($Verify -and $state[$rel].Source -eq 'synthetic')) {
        $expected = ''
        $source = 'synthetic'
    }
    if ((Test-Installed $rel $expected $source) -and (-not $recipe -or (Test-Installed $sub '' $source))) {
        return 'kept'
    }
    if ($Verify) {
        if ([IO.File]::Exists((Get-Full $rel))) { throw "changed or incomplete: $rel" }
        throw "missing: $rel"
    }
    Assert-Writable $rel
    if ($recipe) { Assert-Writable $sub }

    if ($Offline) {
        Write-Host "Generating $rel (synthetic)"
        if ($recipe) { Install-SyntheticDeadline $Item }
        else {
            $seconds = 30
            if ($rel -like 'series/*') { $seconds = 20 }
            if ($rel -like 'music/*' -or $rel -like 'podcasts/*') { $seconds = 5 }
            Install-Synthetic $rel $seconds (300 + 40 * ($installed % 20))
        }
    } elseif ($recipe) {
        if ($recipe -ne 'deadline-mkv') { throw "unknown recipe $recipe" }
        if (-not $haveFfmpeg) { throw 'needs ffmpeg (install ffmpeg and run again)' }
        Write-Host "Building $rel with ffmpeg"
        Install-Deadline $Item
    } else {
        Write-Host "Downloading $rel"
        Install-Download $file $rel
    }
    return 'installed'
}

# A synthetic test file, kept if present.
function New-TestFile([string]$Name, [int]$Seconds, [string[]]$Options) {
    $rel = "tests/$Name"
    if (Test-Path -LiteralPath (Get-Full $rel)) { $script:kept++; return }
    Write-Host "Generating $rel"
    try {
        $out = Join-Path $work ('test' + [IO.Path]::GetExtension($rel))
        Invoke-Ffmpeg (@('-f', 'lavfi', '-i', "testsrc2=size=640x360:rate=24:duration=$Seconds",
                '-f', 'lavfi', '-i', "sine=frequency=330:duration=$Seconds") + $Options + @('-shortest', $out))
        Set-DemoFile $out $rel 'synthetic'
        $script:installed++
    } catch {
        $failures.Add("${rel}: $($_.Exception.Message)")
    }
}

function New-TestFiles {
    $env:SVT_LOG = '1' # SVT-AV1 prints its banner whatever the ffmpeg log level
    $h264 = @('-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p')
    $aac = $h264 + @('-c:a', 'aac')
    New-TestFile 'films/Night of the Living Dead (1968).mp4' 20 $aac
    New-TestFile 'formats/Format test - MP4 H.264 AAC.mp4' 10 $aac
    New-TestFile 'formats/Format test - MKV H.265 Opus.mkv' 10 @('-c:v', 'libx265', '-preset', 'ultrafast', '-x265-params', 'log-level=error', '-pix_fmt', 'yuv420p', '-c:a', 'libopus')
    New-TestFile 'formats/Format test - MKV AV1 Opus.mkv' 10 @('-c:v', 'libsvtav1', '-preset', '12', '-pix_fmt', 'yuv420p', '-c:a', 'libopus')
    New-TestFile 'formats/Format test - WebM VP9 Opus.webm' 10 @('-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-cpu-used', '8', '-b:v', '500k', '-c:a', 'libopus')
    New-TestFile 'formats/Format test - MOV H.264 AAC.mov' 10 $aac
    New-TestFile 'formats/Format test - AVI MPEG-4 MP3.avi' 10 @('-c:v', 'mpeg4', '-q:v', '5', '-c:a', 'libmp3lame')
    New-TestFile 'formats/Format test - TS MPEG-2 MP2.ts' 10 @('-c:v', 'mpeg2video', '-q:v', '5', '-c:a', 'mp2')
    New-TestFile 'formats/Format test - OGV Theora Vorbis.ogv' 10 @('-c:v', 'libtheora', '-q:v', '6', '-c:a', 'libvorbis')
    New-TestFile 'formats/Format test - WMV WMV2 WMA.wmv' 10 @('-c:v', 'wmv2', '-q:v', '5', '-c:a', 'wmav2')
    New-TestFile 'formats/Format test - FLV H.264 AAC.flv' 10 $aac

    # Cut a valid MP4 in half: its index (moov) is written at the end, so the
    # file cannot be played.
    $broken = 'tests/formats/Corrupted - truncated.mp4'
    if (Test-Path -LiteralPath (Get-Full $broken)) {
        $script:kept++
    } else {
        Write-Host "Generating $broken"
        try {
            $whole = Join-Path $work 'broken.mp4'
            $half = Join-Path $work 'half.mp4'
            Invoke-Ffmpeg (@('-f', 'lavfi', '-i', 'testsrc2=size=640x360:rate=24:duration=10',
                    '-f', 'lavfi', '-i', 'sine=frequency=330:duration=10') + $aac + @('-shortest', $whole))
            $bytes = [IO.File]::ReadAllBytes($whole)
            $stream = [IO.File]::Create($half)
            try { $stream.Write($bytes, 0, [int][Math]::Floor($bytes.Length / 2)) } finally { $stream.Dispose() }
            Set-DemoFile $half $broken 'synthetic'
            $script:installed++
        } catch {
            $failures.Add("${broken}: $($_.Exception.Message)")
        }
    }
    foreach ($line in Get-Content -LiteralPath (Join-Path $PSScriptRoot 'demo-library/odd-names.tsv') -Encoding UTF8) {
        if (-not $line -or $line.StartsWith('#')) { continue }
        New-TestFile "names/$(($line -split "`t")[0])" 2 $aac
    }
}

function Write-Credits([string]$Path, $Present) {
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.AddRange([string[]]@('# Attribution', '', 'Media installed by the demo setup script. Keep the end credits of the films.', ''))
    foreach ($item in $Present) {
        $licence = $item.licence
        $lines.AddRange([string[]]@("## $($item.title)", '', "- File: ``$($item.installPath)``",
                "- Creator: $($item.creator)", "- Source: $($item.sourceUrl)",
                "- Licence: [$($licence.id)]($($licence.url)), evidence: $($licence.evidenceUrl)",
                "- Credit: $($item.attribution)"))
        foreach ($file in $item.files) {
            if ($file.attribution -and $file.role) {
                $lines.Add("- Component ($($file.role)): $($file.attribution) Source: $($file.sourceUrl). Licence: $($file.licence.id).")
            }
        }
        $lines.Add('')
    }
    [IO.File]::WriteAllLines($Path, $lines)
}

$installed = 0
$kept = 0
$failures = New-Object System.Collections.Generic.List[string]
$present = New-Object System.Collections.Generic.List[object]
$work = $null
try {
    if ($Verify) {
        Write-Host "Checking the demo library in $Target"
    } else {
        Write-Host "Installing the demo library into $Target"
        # Inside the target, so that moving a finished file into place is atomic.
        $work = Join-Path $Target ".salokino-demo-tmp.$([Guid]::NewGuid().ToString('N'))"
        [void][IO.Directory]::CreateDirectory($work)
    }

    foreach ($item in $items) {
        $ok = $true
        try {
            if ((Install-Item $item) -eq 'installed') { $installed++ } else { $kept++ }
        } catch {
            Write-Host "  $($_.Exception.Message)"
            $failures.Add("$($item.title): $($_.Exception.Message)")
            $ok = $false
        }
        foreach ($file in $item.files) {
            if (-not $file.repoPath) { continue }
            try { Copy-Local $file } catch {
                $failures.Add("$($item.title): $($_.Exception.Message)")
                $ok = $false
            }
        }
        if ($ok) { $present.Add($item) }
    }

    if (-not $NoTests -and -not $Verify) {
        if ($haveFfmpeg) { New-TestFiles }
        else { Write-Host 'Test files in tests/ not generated: they need ffmpeg.' }
    }

    Write-Host ''
    if (-not $Verify) { Write-Host "Installed: $installed, already there: $kept" }
    Write-Host 'Media present:'
    foreach ($kind in 'film', 'series-episode', 'music-track', 'podcast-episode') {
        $have = @($present | Where-Object { $_.kind -eq $kind }).Count
        $total = @($items | Where-Object { $_.kind -eq $kind }).Count
        Write-Host "  ${kind}: $have/$total"
    }

    if (-not $Verify -and $present.Count -gt 0) {
        $credits = Join-Path $work 'credits'
        if ($Offline) {
            [IO.File]::WriteAllLines($credits, [string[]]@('# Attribution', '',
                    'The media here are synthetic test signals generated by the demo setup script.',
                    'Run it without the offline option to install the real media with their credits.'))
            # Real media already installed keep their credits.
            if (-not (Test-Path -LiteralPath (Get-Full 'ATTRIBUTION.md'))) {
                Set-DemoFile $credits 'ATTRIBUTION.md' 'credits'
            }
        } else {
            Write-Credits $credits $present
            try {
                Set-DemoFile $credits 'ATTRIBUTION.md' 'credits'
                Write-Host "Credits written to $(Get-Full 'ATTRIBUTION.md')"
            } catch {
                $failures.Add("credits: $($_.Exception.Message)")
            }
        }
    }
} finally {
    if ($work) { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
}

if ($failures.Count -gt 0) {
    Write-Host "Failed ($($failures.Count)):"
    foreach ($failure in $failures) { Write-Host "  - $failure" }
    exit 1
}
exit 0
