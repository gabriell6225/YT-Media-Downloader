<p align="center">
  <img src="public/logo.svg" width="76" alt="">
</p>

<h1 align="center">YT Media Downloader</h1>

<p align="center"><strong>English</strong> · <a href="README.pt-BR.md">Português (Brasil)</a></p>

<p align="center">
  Download videos, music, and playlists from YouTube on Windows.<br>
  Pick your tracks, manage your queue, and save clips with synchronized subtitles.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Tauri_2-20232B?style=for-the-badge&amp;logo=tauri&amp;logoColor=24C8DB" alt="Tauri 2">
  <img src="https://img.shields.io/badge/Rust-20232B?style=for-the-badge&amp;logo=rust&amp;logoColor=FF9866" alt="Rust">
  <img src="https://img.shields.io/badge/TypeScript-20232B?style=for-the-badge&amp;logo=typescript&amp;logoColor=60ABFF" alt="TypeScript">
  <img src="https://img.shields.io/badge/Vite-20232B?style=for-the-badge&amp;logo=vite&amp;logoColor=C79AFF" alt="Vite">
  <img src="https://img.shields.io/badge/yt--dlp-20232B?style=for-the-badge&amp;logo=youtube&amp;logoColor=FF5555" alt="yt-dlp">
  <img src="https://img.shields.io/badge/FFmpeg-20232B?style=for-the-badge&amp;logo=ffmpeg&amp;logoColor=55D98E" alt="FFmpeg">
  <img src="https://img.shields.io/badge/Deno-20232B?style=for-the-badge&amp;logo=deno&amp;logoColor=FFFFFF" alt="Deno">
  <img src="https://img.shields.io/badge/GitHub_Actions-20232B?style=for-the-badge&amp;logo=githubactions&amp;logoColor=77A8FF" alt="GitHub Actions">
</p>

<p align="center">
  <strong>Windows 10 and 11 x64 · v1.0.0 under validation</strong><br>
  <a href="#installation">Installation</a> · <a href="#in-use">Demos</a> · <a href="#benchmarks">Benchmarks</a> · <a href="GUIA.md">Full guide (PT-BR)</a> · <a href="#development">Development</a>
</p>

![Queue with two active downloads, one audio track waiting, and one paused video](docs/media/fila.png)

**In Windows tests of v0.9.10**, the interface was ready in a median of **0.76 s** with a warm cache. During downloads, median peak memory use ranged from **526 to 535 MiB**. [See the comparison with Open Video Downloader and Stacher](#benchmarks).

## In use

Paste a link and open **Novo download** (New download). The preview shows a thumbnail, the duration, and the available options. For a playlist, select the items you want and apply one quality setting to all of them or adjust each row individually. Use **Em lote** (Batch) to paste multiple links or import a `.txt` file.

### Choose what downloads first

Open the **⋮** menu for a track and choose **Priorizar** (Prioritize). In the demo, the song *Luzes da cidade* moves up from third in the queue and starts downloading. The video it replaces stays in the queue with its progress intact.

[![Demo of prioritizing a song and filtering the active queue](docs/media/prioridade.gif)](docs/media/prioridade.mp4?raw=true)

[Watch the queue demo in MP4 · 10 s](docs/media/prioridade.mp4?raw=true)

### From a full video to a subtitled clip

<table>
  <tr>
    <td width="43%" valign="top">
      <a href="docs/media/recorte.mp4?raw=true"><img src="docs/media/recorte.gif" width="100%" alt="Selecting Portuguese subtitles and precisely trimming from 02:15 to 03:45"></a>
      <p align="center"><a href="docs/media/recorte.mp4?raw=true">Watch the trimming demo in MP4 · 14 s</a></p>
    </td>
    <td width="57%" valign="top">
      <h4>1. Choose subtitles</h4>
      <p>Open <strong>Legendas</strong> (Subtitles), pick an available language, and choose SRT or VTT. The example uses Portuguese and SRT.</p>
      <h4>2. Set the range</h4>
      <p>Enable <strong>Recortar mídia</strong> (Trim media). Drag the handles or enter the times. From <code>02:15</code> to <code>03:45</code>, the clip is 1 minute and 30 seconds long.</p>
      <h4>3. Choose a method</h4>
      <p><strong>Preciso</strong> (Precise) re-encodes the clip to cut closer to the selected times. <strong>Rápido</strong> (Fast) copies the tracks and may include footage from the preceding keyframe.</p>
      <p>The app offsets subtitle timings to match the actual start of the clip and saves the files side by side. Allow enough disk space for the full media file while trimming.</p>
    </td>
  </tr>
</table>

### Formats and bandwidth control

| Advanced mode | Network |
| --- | --- |
| [![Video tracks with resolution, FPS, codec, dynamic range, and size](docs/media/formatos.png)](docs/media/formatos.png) | [![A global limit of 10 Mbps split across four transfers](docs/media/rede.png)](docs/media/rede.png) |
| Compare resolution, FPS, codec, and size. Choose the audio track and a compatible container, such as MP4, WebM, or MKV. | With a **10 Mbps** limit and four transfers, each gets **2.5 Mbps**. Prioritizing one changes the allocations to **4 + 2 + 2 + 2 Mbps**. |

_Images and videos show the v0.9.10 interface with sample data. Animation timings and the speeds shown are illustrative._

### More features

- **YouTube Music** · Save as MP3, AAC, Opus, or OGG Vorbis, or keep the original audio. Organize albums using artist, cover art, and track number when those are available from the source.
- **Persistent queue** · Pause, resume, and schedule downloads. When the app reopens, interrupted non-incognito tasks come back paused. Resuming a partial download depends on the source and download stage.
- **Incognito mode** · New tasks stay out of persistent history and statistics. Finished files remain on disk. The connection is still visible to the service and your internet provider.
- **Windows integration** · Enable completion notifications, suggestions from copied links, or automatic shutdown when the queue finishes.

## Installation

Use **Windows 10 or 11 x64** with the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). The package includes yt-dlp, Deno, FFmpeg, and FFprobe.

**To validate v1.0.0**, open the [Windows x64 candidate workflow](https://github.com/gabriell6225/YT-Media-Downloader/actions/workflows/windows.yml) and choose the successful run for the commit being tested. Download the QA package under **Artifacts**. Extract it and use only the candidate installer or the portable ZIP identified in the report. The `qa-client.exe` client is only for update testing. Keep the QA package for validation only.

**To install the stable version**, wait for it to appear under [GitHub Releases](https://github.com/gabriell6225/YT-Media-Downloader/releases). The version set in the source code is 1.0.0. See the [pre-release checklist (PT-BR)](GUIA.md#antes-de-publicar-a-10).

1. Check the selected file with `Get-FileHash -Algorithm SHA256 -LiteralPath '<downloaded file>'` and compare it with the matching line in `SHA256SUMS.txt` from the same distribution. Discard the file if the hashes do not match.
2. Run the installer ending in `-setup.exe`, or extract the full ZIP for the [portable edition (PT-BR)](PORTATIL.md) and open `yt-media-downloader.exe`. Keep Windows protections enabled.
3. Paste a link, choose the format and quality, and confirm the download. Only download content you are authorized to download.

[First-run help (PT-BR)](GUIA.md#solução-de-problemas) · [Build from source](#development)

## Benchmarks

### 27 downloads on the same PC

On December 19, 2026, the [v0.9.10 test on Windows x64](https://github.com/gabriell6225/YT-Media-Downloader/issues/23) compared three apps using three Blender Foundation videos, with three runs per video per app. The PC had a Ryzen 5 4600G, integrated Radeon Vega 7 graphics, and 16 GB of dual-channel RAM. FFprobe verified the resulting files.

![Peak memory by video in MiB: 526–535 for YT Media Downloader, 1,172–1,230 for Open Video, and 1,474–1,505 for Stacher.](docs/media/memoria.svg)

Across the three videos, YT Media Downloader's median peak memory was **55% to 57% lower than Open Video Downloader** and **64% to 65% lower than Stacher**. The measurement sums the *working sets* of each app's processes during the transfer. Shared pages can be counted more than once.

| Median | YT Media Downloader 0.9.10 | Open Video Downloader 3.2.1 | Stacher 7.1.14 |
| --- | ---: | ---: | ---: |
| Interface startup with a warm cache | **0.761 s** | 1.799 s | No equivalent measurement |
| *Caminandes 2* until the file was ready | **4.158 s** | 8.983 s | 15.365 s |
| *Caminandes 3* until the file was ready | **4.272 s** | 8.035 s | 16.111 s |
| *Charge* until the file was ready | **5.483 s** | 9.417 s | 15.850 s |

**How to read the table.** Each app used its own tools and settings. YT Media Downloader saved MP4 with AV1/AAC, Open Video saved MP4 with H.264/AAC and cover art, and Stacher saved WebM with AV1/Opus. For the first two apps, timing began after format selection. Stacher's time includes link analysis and is the observed upper bound on time until the file stabilized.

### Identical video and audio tracks

In an additional run with *Caminandes 3*, all three MP4 outputs had identical 144p H.264 video and AAC audio packets. With link analysis complete, YT Media Downloader took **4.238 s** until the file stabilized, versus **7.969 s** for Open Video. The **47%** difference applies only to this single attempt per app. Stacher starts link analysis when you click Download, so its timing is not included in this comparison.

[See medians, ranges, and methodology (PT-BR)](BENCHMARKS.md) · [Compare features in the three tested versions (PT-BR)](BENCHMARKS.md#recursos-documentados-nas-versões-comparadas)

### Startup and queue tests in GitHub Actions

In a separate GitHub Actions test, the unpacked distribution reduced the median runtime of `yt-dlp --version` by **73.4%**. The measurement covers process startup and exit. Contacting YouTube and transferring media are separate steps.

![Median yt-dlp startup across five Windows runs, from 1,949 ms to 519 ms](docs/media/benchmark.svg)

| v0.9.10 test scenario | Result | What was measured |
| --- | ---: | --- |
| Launch from the installed shortcut | **1.61 s** | Until WebView2 responded, checked once per second |
| Queue of 50 tasks with a global bandwidth limit | **54 ms** | From prioritizing a waiting item to reserving its slot |
| Prioritization without a global bandwidth limit | **3.15 s** | Until the first positive progress reading, using local media and an artificial delay of 350 ms |

The three scenarios are independent tests. Timing varies with the computer, network, and availability of the media.

<details>
<summary><strong>Samples, method, and reproduction</strong></summary>

The [measurement script](packaging/measure-startup.ps1) alternated the execution order across five runs in the same `windows-2025` x64 environment. Both packages used yt-dlp **2026.12.06** with `--ignore-config --no-plugin-dirs --version`. The version labels refer to the packaging used by the app.

| Packaging | 1 | 2 | 3 | 4 | 5 | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| v0.6.5 single executable | 1,949 | 2,123 | 1,926 | 1,961 | 1,761 | **1,949 ms** |
| v0.9.10 unpacked distribution | 613 | 514 | 552 | 519 | 500 | **519 ms** |

All values are in milliseconds. The difference between the medians was 1,430 ms. To repeat the test after preparing the tools, run `./packaging/measure-startup.ps1` in PowerShell 7 with `RUNNER_TEMP` pointing to a temporary folder.

[Run 50397459816](https://github.com/gabriell6225/YT-Media-Downloader/actions/runs/50397459816) · [Code tested at 08959a8](https://github.com/gabriell6225/YT-Media-Downloader/tree/08959a8dfdd32b7d836217a475d9c44d7eeaf21f) · [Queue tests](src-tauri/src/engine/tests.rs) · [How to interpret a diagnostic report (PT-BR)](PROMPT-DESEMPENHO.md)

</details>

<details>
<summary><strong>Windows validation and subtitled clips</strong></summary>

GitHub Actions passed **68 Rust tests and 19 Node.js tests**, as well as installation, shortcut launch, the portable edition, and the update test. The external CI test was inconclusive because YouTube requested authentication.

In validation on a Windows PC, two MKV clips decoded in full with FFmpeg. FFprobe verified the tracks and attached cover art. Comparing with the source subtitles found **zero differences** in the text and timing of the adjusted cues.

| Method | Requested range | Resulting duration | Subtitles checked |
| --- | --- | ---: | ---: |
| Precise | 16:15 – 19:49 | 213.954 s | 181 SRT cues |
| Fast | 16:15 – 16:45 | 31.473 s | 29 VTT cues |

The fast trim started at the preceding keyframe. Validation used the video's actual start time and checked synchronization against the source subtitles. The quality of automatic transcription was outside the scope of this test.

</details>

## Development

**Tauri 2** connects the **TypeScript** and **Vite** interface to the **Rust** backend over IPC. Rust manages the queue, bandwidth, and processes. **yt-dlp** queries formats and downloads media with support from **Deno**. **FFmpeg** merges, converts, and trims tracks, and **FFprobe** checks the resulting files.

On Windows x64, install the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/), PowerShell 7, Node.js, and Rust MSVC. The [CI workflow](.github/workflows/windows.yml) uses Node.js 24.22.3 and Rust 1.100.1. From the project root, run these commands in PowerShell 7:

```powershell
npm ci
./packaging/prepare-tools.ps1
npm run tauri dev
```

To build the x64 installer, run `npm run tauri build -- --bundles nsis`. The installer is written to `src-tauri/target/release/bundle/nsis`.

[User guide and IPC (PT-BR)](GUIA.md) · [Tests (PT-BR)](GUIA.md#testes) · [Validation (PT-BR)](HOMOLOGACAO.md) · [Distribution and updates (PT-BR)](DISTRIBUICAO.md)

## License

The app is licensed under [GPL-3.0-only](LICENSE). Tools distributed with the app retain their own [third-party licenses](licenses/ThirdParty.txt).
