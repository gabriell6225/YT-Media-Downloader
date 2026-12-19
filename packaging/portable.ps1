#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:RUNNER_TEMP "portable-$([guid]::NewGuid().ToString('N').Substring(0,8))"
$source = Join-Path $folder 'payload'
New-Item -ItemType Directory -Path $source | Out-Null
Copy-Item src-tauri/target/release/yt-media-downloader.exe $source
Copy-Item src-tauri/tools,licenses -Destination $source -Recurse
Copy-Item LICENSE,PORTATIL.md -Destination $source
New-Item -ItemType File -Path "$source/portable.flag" | Out-Null
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$name = "YT-Media-Downloader-$version-portable-windows-x64.zip"
$zip = Join-Path (Resolve-Path artifacts).Path $name
[IO.Compression.ZipFile]::CreateFromDirectory($source,$zip)
$dest = Join-Path $folder 'Teste portátil'
[IO.Compression.ZipFile]::ExtractToDirectory($zip,$dest)
& "$PSScriptRoot/verify-tools.ps1" -Directory "$dest/tools"
if (!(Test-Path "$dest/licenses/ThirdParty.txt")) {throw 'Missing notices'}
function Test-PortableWindow([string]$Root) {
    $app = Start-Process -FilePath "$Root/yt-media-downloader.exe" -WorkingDirectory $env:RUNNER_TEMP -PassThru
    try {
        for ($i=0; $i -lt 60; $i++) {
            Start-Sleep -Seconds 1
            $app.Refresh()
            if ($app.HasExited) {throw "Exit $($app.ExitCode)"}
            if ($app.MainWindowHandle -and $app.Responding -and (Test-Path "$Root/Data/settings.json")) {break}
        }
        $prefs = Get-Content "$Root/Data/settings.json" -Raw | ConvertFrom-Json
        if (!$app.Responding -or !$app.MainWindowHandle -or $prefs.folder -ne "$Root\Downloads" -or !(Test-Path "$Root/Data/location.json")) {throw 'Portable isolation failed'}
        'Portable window and data root OK'
    } finally {
        if (!$app.HasExited) {
            $null = $app.CloseMainWindow()
            if (!$app.WaitForExit(10000)) {$app.Kill($true); throw 'Portable shutdown timeout'}
        }
    }
}
Test-PortableWindow $dest
$moved = Join-Path $folder 'Moved'
for ($i=0; $i -lt 15; $i++) {
    Start-Sleep -Seconds 1
    try { [IO.Directory]::Move($dest,$moved); break } catch { if ($i -eq 14) {throw} }
}
Test-PortableWindow $moved
if ($env:GITHUB_ACTIONS -eq 'true') {
    node "$PSScriptRoot/test-version-ui.mjs" "$moved/yt-media-downloader.exe" $version portable
    if ($LASTEXITCODE) { throw 'Portable version UI regression' }
}
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $name" | Add-Content artifacts/SHA256SUMS.txt -Encoding ascii
"Portable archive and relocation OK $hash"
# Reuse preferences written by the real portable app as input to the installer smoke test.
Copy-Item "$moved/Data/settings.json" "$env:RUNNER_TEMP/ytm-prefs.json"
