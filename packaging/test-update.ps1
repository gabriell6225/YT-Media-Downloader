# The candidate key is valid only inside this CI run. Never ship its secret.
#requires -Version 7.0
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:YTM_DISPOSABLE_CI -ne '1') {throw 'This test requires a disposable GitHub-hosted runner'}
$key = Join-Path $env:RUNNER_TEMP 'candidate.key'
$setup = Get-Item 'artifacts/YT-Media-Downloader-0.9.8-candidate-windows-x64-setup.exe'
try {
    & ./node_modules/.bin/tauri.cmd signer sign -f $key --app-version 0.9.8 $setup.FullName | Out-Null
    if ($LASTEXITCODE) {throw 'Signing failed'}
} finally { Remove-Item -LiteralPath $key -Force }
$manifest = @{
    version='0.9.8'
    notes='Atualizações do aplicativo e do yt-dlp, verificação de assinaturas e recuperação do extrator.'
    platforms=@{'windows-x86_64'=@{
        url='https://localhost.invalid/update.exe'
        signature=(Get-Content "$($setup.FullName).sig" -Raw).Trim()
    }}
}
$manifest | ConvertTo-Json -Depth 5 | Set-Content artifacts/latest.json -Encoding utf8NoBOM
# Build a lower-version client from the same code so the real Tauri comparator
# and verifier can be exercised without publishing a release or a private key.
$config = 'src-tauri/tauri.conf.json'
$original = Get-Content $config -Raw
try {
    $original.Replace('"version": "0.9.8"','"version": "0.9.8-rc.1"') | Set-Content $config -Encoding utf8NoBOM
    cargo build --release --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol
    if ($LASTEXITCODE) {throw 'RC build failed'}
    Copy-Item src-tauri/target/release/yt-media-downloader.exe artifacts/qa-client.exe
} finally { [IO.File]::WriteAllText((Resolve-Path $config).Path,$original) }
foreach ($file in 'latest.json','qa-client.exe') {
    $hash = (Get-FileHash "artifacts/$file").Hash.ToLowerInvariant()
    "$hash  $file" | Add-Content artifacts/SHA256SUMS.txt -Encoding ascii
}
'Local feed and RC client for signed upgrade ready'
# Exercise the installer in update mode only on this disposable runner.
$dest = Get-Content -LiteralPath "$env:RUNNER_TEMP/ytm-install.txt" -Raw
$dest = $dest.Trim()
if (!(Test-Path -LiteralPath "$dest/yt-media-downloader.exe")) {throw 'Expected test install'}
Copy-Item artifacts/qa-client.exe "$dest/yt-media-downloader.exe" -Force
$data = Join-Path $env:LOCALAPPDATA 'com.ytmedia.downloader'
# Do not rely on how soon WebView2 saves its defaults on first launch.
New-Item -ItemType Directory -Force -Path $data | Out-Null
$seed = Get-Content "$env:RUNNER_TEMP/ytm-prefs.json" -Raw | ConvertFrom-Json
$seed.parallel = 3
$seed.autoUpdates = $false
$seed | ConvertTo-Json -Depth 8 | Set-Content "$data/settings.json" -Encoding utf8NoBOM
'[]' | Set-Content "$data/queue.json" -Encoding utf8NoBOM
$queueHash = (Get-FileHash "$data/queue.json").Hash
$prefs = (Get-FileHash "$data/settings.json").Hash
$upgrade=Start-Process -FilePath $setup.FullName -ArgumentList "/S /UPDATE /D=$dest" -PassThru -Wait
if ($upgrade.ExitCode) {throw "Update failed with exit code $($upgrade.ExitCode)"}
if ((Get-FileHash "$data/queue.json").Hash -ne $queueHash) {throw 'Queue changed during upgrade'}
if ((Get-FileHash "$dest/yt-media-downloader.exe").Hash -ne (Get-Content "$env:RUNNER_TEMP/ytm-final.txt").Trim() -or (Get-FileHash "$data/settings.json").Hash -ne $prefs) {throw 'Update or preference preservation failed'}
'NSIS /UPDATE restored final executable and preserved settings and empty queue'
