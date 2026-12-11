#requires -Version 7.0
param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = 'Stop'
$entries = Get-Content "$PSScriptRoot/tools.sha256"
if (@(Get-ChildItem -LiteralPath $Directory -Force).Count -ne $entries.Count) { throw 'Unexpected files in tools' }
foreach ($entry in $entries) {
    $hash, $relative = $entry -split '  '
    $name = Split-Path $relative -Leaf
    $path = Join-Path $Directory $name
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $hash) { throw "Bad SHA-256 for $name" }
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($path))
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Invalid DOS signature on $name" }
        $reader.BaseStream.Position = 60
        $offset = $reader.ReadUInt32()
        $reader.BaseStream.Position = $offset
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) { throw "Expected PE AMD64 for $name" }
    } finally { $reader.Dispose() }
    "SHA-256 AMD64 OK $name $hash"
}
foreach ($name in 'yt-dlp','ffmpeg','ffprobe','deno') {
    $option = if ($name -in 'ffmpeg','ffprobe') { '-version' } else { '--version' }
    $version = @(& (Join-Path $Directory "$name.exe") $option)
    if ($LASTEXITCODE -ne 0 -or !$version.Count) { throw "Failed to run $name" }
    "Version $name = $($version[0])"
}
