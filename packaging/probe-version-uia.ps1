#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_EVENT_NAME -ne 'workflow_dispatch' -or $env:GITHUB_REPOSITORY -ne 'gabriell6225/YT-Media-Downloader') {
    throw 'The archived UI control only runs on an explicit hosted dispatch in this repository.'
}
$artifactId = 17313358884
$controlSha = '61ea4052b035a23aee1b5e2883f5ad76f6d19433'
$artifactDigest = 'fdf2759aa2cb5d9e014fdb560bccd6af90a8436efcd1b36f7c568cffbfbd9cbb'
$folder = Join-Path $env:RUNNER_TEMP "ytm-legacy-uia-$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $folder
$zip = Join-Path $folder 'control.zip'
try {
    if (!$env:YTMD_ARTIFACT_TOKEN) { throw 'Missing read access to the private control artifact.' }
    $headers = @{ Authorization = "Bearer $env:YTMD_ARTIFACT_TOKEN"; Accept = 'application/vnd.github+json' }
    $url = 'https://api.github.com/repos/gabriell6225/YT-Media-Downloader/actions/artifacts/' + $artifactId
    $artifact = Invoke-RestMethod -Uri $url -Headers $headers -TimeoutSec 30
    if ($artifact.expired -or $artifact.workflow_run.id -ne 50496819312 -or
        $artifact.workflow_run.head_sha -ne $controlSha -or $artifact.digest -ne "sha256:$artifactDigest") {
        throw 'The pinned legacy control artifact is unavailable or differs from the expected run.'
    }
    Invoke-WebRequest -Uri "$url/zip" -Headers $headers -OutFile $zip -TimeoutSec 150
} finally {
    # Do not forward the Actions token to the package being tested.
    Remove-Item Env:YTMD_ARTIFACT_TOKEN -ErrorAction SilentlyContinue
}
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $artifactDigest) {
    throw 'Legacy control archive SHA-256 did not match.'
}
$installerName = 'YT-Media-Downloader-1.0.0-candidate-windows-x64-setup.exe'
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    $entry = $archive.GetEntry($installerName)
    if ($null -eq $entry) { throw 'Pinned NSIS setup not present in control archive.' }
    $installer = Join-Path $folder $installerName
    [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $installer)
} finally { $archive.Dispose() }
$dest = Join-Path $folder 'Installed'
$setup = Start-Process -FilePath $installer -ArgumentList "/S /D=$dest" -PassThru -Wait
if ($setup.ExitCode -ne 0) { throw "Legacy NSIS installation failed: $($setup.ExitCode)" }
& "$PSScriptRoot/test-version-ui.ps1" -Executable (Join-Path $dest 'yt-media-downloader.exe') -Edition installed -Version '1.0.0' -LegacyProbe
