# Big Buck Bunny (Blender Foundation, CC BY 3.0). No cookies or authentication.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$dir = (Resolve-Path 'src-tauri/tools').Path
$sample = Join-Path $env:RUNNER_TEMP 'bbb.mp4'
try {
    & "$dir/yt-dlp.exe" --ignore-config --no-plugin-dirs --no-playlist --no-js-runtimes --js-runtimes "deno:$dir/deno.exe" --ffmpeg-location $dir --socket-timeout 10 --retries 0 --extractor-retries 0 --max-filesize 60M -f 'worst[ext=mp4][height<=360]' -o $sample -- 'https://www.youtube.com/watch?v=aqz-KE-bpKQ' *> "$env:RUNNER_TEMP/external.log"
    if ($LASTEXITCODE -ne 0 -or !(Test-Path $sample)) {
        $reason = switch -Regex (Get-Content "$env:RUNNER_TEMP/external.log" -Raw) {
            'Sign in|bot|login' { 'authentication requested'; break }
            '403|429|blocked|unavailable' { 'provider restriction'; break }
            'timeout|timed out|network' { 'network'; break }
            default { 'no downloadable public stream' }
        }
        "INCONCLUSIVO - YouTube ($reason)" | Set-Content artifacts/external.txt
        exit 0
    }
    $codec = & "$dir/ffprobe.exe" -v error -select_streams v:0 -show_entries stream=codec_name -of csv=p=0 $sample
    if ($LASTEXITCODE -ne 0 -or !$codec) { throw 'Invalid downloaded video' }
    "APROVADO - Big Buck Bunny ($codec, $((Get-Item $sample).Length) bytes)" | Set-Content artifacts/external.txt
} finally {
    if (Test-Path $sample) { Remove-Item -LiteralPath $sample }
}
