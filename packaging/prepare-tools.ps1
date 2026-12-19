#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$dest = Join-Path $PSScriptRoot '../src-tauri/tools'
$tempDir = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
function Get-VerifiedFile($url, $name, $digest) {
    $path = Join-Path $tempDir $name
    Invoke-WebRequest -Uri $url -OutFile $path -MaximumRetryCount 2 -RetryIntervalSec 5
    if ((Get-FileHash $path -Algorithm SHA256).Hash -ne $digest) { throw "SHA-256 inválido em $name" }
    return $path
}
try {
    $yt = Get-VerifiedFile 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.06/yt-dlp_win.zip' 'yt-dlp_win.zip' 'f5b1b60670e58b85079603c2c86e4a55ca71f50247061322ed7eec193dd65ea5'
    $deno = Get-VerifiedFile 'https://github.com/denoland/deno/releases/download/v2.9.9/deno-x86_64-pc-windows-msvc.zip' 'deno.zip' 'efdeb5d780faba02b4af2dddaaae6b360c188f97f0e43774df56e0240b7aeade'
    $ff = Get-VerifiedFile 'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-11-12-45/ffmpeg-n9.1-34-g0cad0744d7-win64-lgpl-shared-9.1.zip' 'ffmpeg.zip' '95f690395357076a306699f5b13fd20fb0323a74bc0ba7a2d453be481a215a98'
    Expand-Archive $yt "$tempDir/yt"
    Expand-Archive $deno "$tempDir/deno"
    Expand-Archive $ff "$tempDir/ffmpeg"
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    foreach ($entry in Get-Content "$PSScriptRoot/tools.sha256") {
        $hash, $relative = $entry -split '  '
        $name = Split-Path $relative -Leaf
        $path = $relative.Substring('src-tauri/tools/'.Length)
        if ($path -eq 'yt-dlp.exe' -or $path.StartsWith('_internal/')) {
            $src = @(Get-Item -LiteralPath (Join-Path "$tempDir/yt" $path))
        } else {
            $src = @(Get-ChildItem -Path "$tempDir/deno","$tempDir/ffmpeg" -Recurse -File -Filter $name)
        }
        if ($src.Count -ne 1 -or (Get-FileHash -LiteralPath $src[0].FullName).Hash -ne $hash) {
            throw "Componente inválido ou ausente: $name"
        }
        $target = Join-Path $dest $path
        New-Item -ItemType Directory -Force -Path (Split-Path $target) | Out-Null
        Copy-Item -LiteralPath $src[0].FullName -Destination $target -Force
    }
    & "$PSScriptRoot/verify-tools.ps1" -Directory $dest
} finally {
    Remove-Item -LiteralPath $tempDir.FullName -Force -Recurse
}
