#requires -Version 7.0
# Compare the same release, with no network or user configuration during measurement.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$old = Join-Path $env:RUNNER_TEMP "yt-standalone-$([guid]::NewGuid()).exe"
$current = (Resolve-Path "$PSScriptRoot/../src-tauri/tools/yt-dlp.exe").Path
try {
    Invoke-WebRequest -Uri 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.06/yt-dlp.exe' -OutFile $old -MaximumRetryCount 2
    if ((Get-FileHash -LiteralPath $old).Hash -ne 'ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5') {
        throw 'Baseline checksum mismatch'
    }
    $samples = @{ '0.6.5' = @(); '0.9.10' = @() }
    foreach ($round in 1..5) {
        $order = if ($round % 2) { '0.6.5','0.9.10' } else { '0.9.10','0.6.5' }
        foreach ($build in $order) {
            $path = if ($build -eq '0.9.10') { $current } else { $old }
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $version = & $path --ignore-config --no-plugin-dirs --version
            $clock.Stop()
            if ($LASTEXITCODE -ne 0 -or $version -ne '2026.12.06') { throw "Invalid version in $build" }
            $samples[$build] += $clock.ElapsedMilliseconds
        }
    }
    foreach ($build in '0.6.5','0.9.10') {
        $median = ($samples[$build] | Sort-Object)[2]
        "Startup $build yt-dlp --version median $median ms, samples (ms) $($samples[$build] -join ', ')"
    }
} finally {
    if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old }
}
