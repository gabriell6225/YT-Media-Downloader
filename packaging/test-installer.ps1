#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$setup = @(Get-ChildItem src-tauri/target/release/bundle/nsis -Filter '*.exe')
if ($setup.Count -ne 1) { throw 'Expected one NSIS installer' }
$dest = Join-Path $env:RUNNER_TEMP "ytmedia-$([guid]::NewGuid())"
$clock = [Diagnostics.Stopwatch]::StartNew()
$install = Start-Process -FilePath $setup[0].FullName -ArgumentList "/S /D=$dest" -PassThru -Wait
if ($install.ExitCode -ne 0) { throw "NSIS exit code $($install.ExitCode)" }
"Silent installation took $($clock.ElapsedMilliseconds) ms"
$exe = Join-Path $dest 'yt-media-downloader.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Installed app not found' }
$bytes = [IO.File]::ReadAllBytes($exe)
if ([BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes,60)+4) -ne 0x8664) { throw 'Expected AMD64 application' }
"NSIS silent install OK; AMD64 application"
& "$PSScriptRoot/verify-tools.ps1" -Directory (Join-Path $dest 'tools')
foreach ($license in Get-ChildItem licenses/*.txt) {
    $path = Join-Path $dest "licenses/$($license.Name)"
    if ((Get-FileHash $path).Hash -ne (Get-FileHash $license.FullName).Hash) { throw "License mismatch: $license" }
}
'Installed notices OK'
# Silent mode may omit desktop shortcuts. Prefer a real installed shortcut.
$shell = New-Object -ComObject WScript.Shell
$link = @([Environment]::GetFolderPath('DesktopDirectory'),[Environment]::GetFolderPath('Programs')) |
    ForEach-Object { Get-ChildItem -LiteralPath $_ -Filter '*YT-Media-Downloader*.lnk' -Recurse -ErrorAction SilentlyContinue } |
    Where-Object { $shell.CreateShortcut($_.FullName).TargetPath -eq $exe } | Select-Object -First 1
if ($link) {
    $shortcut = $link.FullName
    'Using NSIS shortcut'
} else {
    $shortcut = Join-Path $env:RUNNER_TEMP 'Test YT-Media-Downloader.lnk'
    $lnk = $shell.CreateShortcut($shortcut)
    $lnk.TargetPath = $exe
    $lnk.WorkingDirectory = $dest
    $lnk.Save()
    'Using test shortcut for silent installation'
}
$clock.Restart()
Start-Process -FilePath $shortcut
for ($i=0; $i -lt 100; $i++) {
    Start-Sleep -Milliseconds 150
    $app = Get-Process -Name yt-media-downloader -ErrorAction SilentlyContinue | Where-Object Path -eq $exe | Select-Object -First 1
    if ($app) {break}
}
if (!$app) {throw 'Shortcut did not launch installed binary'}
try {
    for ($i=0; $i -lt 60; $i++) {
        Start-Sleep -Seconds 1
        $app.Refresh()
        if ($app.HasExited) { throw "Early exit: $($app.ExitCode)" }
        if ($app.MainWindowHandle -ne 0 -and $app.Responding -and $app.MainWindowTitle -eq 'YT-Media-Downloader') {
            $web = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($app.Id) and Name='msedgewebview2.exe'"
            if ($web) { "Shortcut to responsive WebView2 in $($clock.ElapsedMilliseconds) ms (1 s polling)"; break }
        }
    }
    if (!$web) { throw 'No responsive window with WebView2' }
    Start-Sleep -Seconds 3
    $app.Refresh()
    if ($app.HasExited -or !$app.Responding) { throw 'App stopped responding' }
    'Window and WebView2 startup OK'
} finally {
    if (!$app.HasExited) {
        $null = $app.CloseMainWindow()
        if (!$app.WaitForExit(10000)) { $app.Kill($true); throw 'App did not close' }
    }
}
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
if ($env:GITHUB_ACTIONS -eq 'true') {
    node "$PSScriptRoot/test-version-ui.mjs" $exe $version installed
    if ($LASTEXITCODE) { throw 'Installed version UI regression' }
}
$name = "YT-Media-Downloader-$version-candidate-windows-x64-setup.exe"
Copy-Item $setup[0].FullName "artifacts/$name"
$hash = (Get-FileHash "artifacts/$name" -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $name" | Set-Content artifacts/SHA256SUMS.txt -Encoding ascii
"Installer $($setup[0].Length) bytes SHA256 $hash"
$dest | Set-Content "$env:RUNNER_TEMP/ytm-install.txt"
(Get-FileHash -LiteralPath $exe).Hash | Set-Content "$env:RUNNER_TEMP/ytm-final.txt"
