#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][ValidateSet('installed','portable')][string]$Edition,
    [switch]$LegacyProbe
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'The version UI test may only seed an isolated GitHub-hosted Windows profile.'
}
if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') { throw 'Invalid test version' }
if ($LegacyProbe -and ($Version -ne '1.0.0' -or $Edition -ne 'installed')) {
    throw 'The legacy control is only for the archived 1.0.0 installer.'
}
$temp = (Get-Item -LiteralPath $env:RUNNER_TEMP).FullName.TrimEnd('\') + '\'
$exe = Get-Item -LiteralPath $Executable
if ($exe.PSIsContainer -or $exe.Name -ne 'yt-media-downloader.exe' -or
    !$exe.FullName.StartsWith($temp, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Packaged executable must be under RUNNER_TEMP.'
}
$homeDir = $exe.DirectoryName
$isPortable = Test-Path -LiteralPath (Join-Path $homeDir 'portable.flag') -PathType Leaf
if ($isPortable -ne ($Edition -eq 'portable')) { throw 'Unexpected package edition' }
if (Get-Process -Name 'yt-media-downloader' -ErrorAction SilentlyContinue) {
    throw 'Will not seed a profile while an app instance is open.'
}
if ($isPortable) { $profile = Join-Path $homeDir 'Data' }
else { $profile = Join-Path $env:LOCALAPPDATA 'com.ytmedia.downloader' }
$queue = Join-Path $profile 'queue.json'
$settings = Join-Path $profile 'settings.json'
$backup = @{}
foreach ($file in $queue,$settings) {
    if (Test-Path -LiteralPath $file) { $backup[$file] = [IO.File]::ReadAllBytes($file) }
}
if ($backup.ContainsKey($queue)) {
    $previous = ConvertFrom-Json -InputObject ([IO.File]::ReadAllText($queue)) -NoEnumerate
    if ($previous -isnot [array] -or $previous.Count -ne 0) { throw 'Will not replace a populated queue.' }
}

# This completed row needs neither network nor media files. An empty timing
# object renders a one-line diagnostic so UIA can read the entire displayed value.
$fixtureId = 703125
$destination = Join-Path $homeDir 'Downloads'
$media = @{
    id = $fixtureId; url = 'https://www.youtube.com/watch?v=abcdefghijk'
    format = 'MP4'; quality = '144p'; private = $false; state = 'done'
    title = 'QA version fixture'; channel = 'QA'; phase = 'Done'
    percent = 100; mb = 0; received = 0; speed = 0; file = $null; completed = 1
    destination = $destination; files = @(); timing = @{}
}
$origin = @(@{ work = (Join-Path $destination ".yt-media-1-$fixtureId"); media = $media })
if ($backup.ContainsKey($settings)) {
    $preferences = Get-Content -LiteralPath $settings -Raw | ConvertFrom-Json -AsHashtable
} else {
    $preferences = @{
        version = 2; advanced = $false; sound = $false; video = 'MP4'; quality = '1080p'
        audio = 'MP3'; bitrate = '192 kbps'; bandwidth = 0; folder = $destination
    }
}
$preferences.autoUpdates = $false
$preferences.watchClipboard = $false
$preferences.notifications = $false
$logDir = Join-Path $temp "ytm-uia-$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $profile,$logDir -Force
$app = $null
try {
    ConvertTo-Json -InputObject $origin -Depth 8 -Compress | Set-Content -LiteralPath $queue -Encoding utf8NoBOM
    ConvertTo-Json -InputObject $preferences -Depth 8 -Compress | Set-Content -LiteralPath $settings -Encoding utf8NoBOM
    $app = Start-Process -FilePath $exe.FullName -WorkingDirectory $homeDir -PassThru
    $outLog = Join-Path $logDir 'stdout.log'
    $errLog = Join-Path $logDir 'stderr.log'
    $helper = Join-Path $PSScriptRoot 'assert-version-uia.ps1'
    $arguments = @('-NoProfile','-NonInteractive','-STA','-File',('"' + $helper + '"'),
        '-AppId',"$($app.Id)",'-Version',$Version,'-Edition',$Edition)
    if ($LegacyProbe) { $arguments += '-LegacyProbe' }
    # Bound the side process so a stalled provider cannot hang packaging.
    $runner = @{
        FilePath = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
        ArgumentList = $arguments; WindowStyle = 'Hidden'; PassThru = $true
        RedirectStandardOutput = $outLog; RedirectStandardError = $errLog
    }
    $tester = Start-Process @runner
    $finished = $tester.WaitForExit(75000)
    if (!$finished) { $tester.Kill($true); [void]$tester.WaitForExit(5000) }
    Get-Content -LiteralPath $outLog
    if (!$finished -or $tester.ExitCode -ne 0) {
        Get-Content -LiteralPath $errLog
        throw "Native Windows UI check failed (edition=$Edition, timed out=$(!$finished))."
    }
} finally {
    try {
        if ($app -and !$app.HasExited) {
            $null = $app.CloseMainWindow()
            if (!$app.WaitForExit(10000)) {
                $app.Kill($true)
                if (!$app.WaitForExit(5000)) { throw 'Test app did not exit; fixture not restored.' }
                throw 'Test app did not shut down normally.'
            }
        }
    } finally {
        if (!$app -or $app.HasExited) {
            foreach ($file in $queue,$settings) {
                if ($backup.ContainsKey($file)) { [IO.File]::WriteAllBytes($file, $backup[$file]) }
                elseif (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file }
            }
        }
    }
}
