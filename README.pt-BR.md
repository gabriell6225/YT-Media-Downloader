<p align="center">
  <img src="public/logo.svg" width="76" alt="">
</p>

<h1 align="center">YT Media Downloader</h1>

<p align="center"><a href="README.md">English</a> · <strong>Português (Brasil)</strong></p>

<p align="center">
  Baixe vídeos, músicas e playlists do YouTube no Windows.<br>
  Escolha as faixas, organize a fila e salve trechos com legendas sincronizadas.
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
  <strong>Windows 10 e 11 x64 · v1.0.0 em homologação</strong><br>
  <a href="#como-instalar">Instalação</a> · <a href="#em-uso">Demonstrações</a> · <a href="#benchmarks">Benchmarks</a> · <a href="GUIA.md">Guia completo</a> · <a href="#desenvolvimento">Desenvolvimento</a>
</p>

![Fila com dois downloads ativos, uma faixa de áudio aguardando e um vídeo pausado](docs/media/fila.png)

**Nos testes da v0.9.10 no Windows**, a interface ficou pronta em **0,76 s** na mediana com cache. Durante os downloads, as medianas dos picos de memória ficaram entre **526 e 535 MiB**. [Veja a comparação com Open Video Downloader e Stacher](#benchmarks).

## Em uso

Cole um link e abra **Novo download**. A prévia mostra a miniatura, a duração e as opções disponíveis. Para uma playlist, marque os itens que quer salvar e aplique a mesma qualidade a todos ou ajuste cada linha. Use **Em lote** para colar vários links ou importar um arquivo `.txt`.

### Escolha o que baixa primeiro

Abra o menu **⋮** de uma faixa e clique em **Priorizar**. Na demonstração, a música *Luzes da cidade* sai da terceira posição e começa a baixar. O vídeo que cedeu a vaga continua na fila com o progresso preservado.

[![Demonstração de como priorizar a música e filtrar a fila em andamento](docs/media/prioridade.gif)](docs/media/prioridade.mp4?raw=true)

[Ver o vídeo da fila em MP4 · 10 s](docs/media/prioridade.mp4?raw=true)

### Do vídeo completo ao trecho legendado

<table>
  <tr>
    <td width="43%" valign="top">
      <a href="docs/media/recorte.mp4?raw=true"><img src="docs/media/recorte.gif" width="100%" alt="Seleção de legenda em português e recorte preciso entre 02:15 e 03:45"></a>
      <p align="center"><a href="docs/media/recorte.mp4?raw=true">Ver recorte em MP4 · 14 s</a></p>
    </td>
    <td width="57%" valign="top">
      <h4>1. Escolha as legendas</h4>
      <p>Abra <strong>Legendas</strong>, selecione um idioma disponível e escolha SRT ou VTT. O exemplo usa português e SRT.</p>
      <h4>2. Marque o intervalo</h4>
      <p>Ative <strong>Recortar mídia</strong>. Arraste as alças ou digite os tempos. De <code>02:15</code> a <code>03:45</code>, o trecho tem 1 minuto e 30 segundos.</p>
      <h4>3. Escolha o método</h4>
      <p><strong>Preciso</strong> recodifica o trecho para aproximar o corte dos tempos escolhidos. <strong>Rápido</strong> copia as faixas e pode incluir imagens do quadro-chave anterior.</p>
      <p>O app ajusta os horários das legendas ao início efetivo do vídeo e salva os arquivos lado a lado. Reserve espaço para a mídia completa durante o recorte.</p>
    </td>
  </tr>
</table>

### Formatos e controle de banda

| Modo avançado | Rede |
| --- | --- |
| [![Faixas de vídeo com resolução, FPS, codec, faixa dinâmica e tamanho](docs/media/formatos.png)](docs/media/formatos.png) | [![Limite global de 10 Mbps dividido entre quatro transferências](docs/media/rede.png)](docs/media/rede.png) |
| Compare resolução, FPS, codec e tamanho. Selecione a faixa de áudio e um contêiner compatível, como MP4, WebM ou MKV. | Com um teto de **10 Mbps** e quatro transferências, cada uma recebe uma cota de **2,5 Mbps**. Ao priorizar uma, as cotas passam a **4 + 2 + 2 + 2 Mbps**. |

_As imagens e os vídeos mostram a interface da v0.9.10 com dados de exemplo. Os tempos de animação e as velocidades exibidas são ilustrativos._

### Mais recursos

- **YouTube Music** · Salve em MP3, AAC, Opus ou OGG Vorbis, ou mantenha o áudio original. Organize álbuns por artista, capa e número de faixa quando a fonte fornecer esses dados.
- **Fila persistente** · Pause, retome e agende downloads. Ao reabrir o app, as tarefas comuns interrompidas voltam pausadas. A retomada parcial depende da fonte e da etapa do download.
- **Modo incógnito** · As novas tarefas ficam fora do histórico persistente e das estatísticas. Os arquivos concluídos ficam no disco. A conexão continua visível ao serviço e ao provedor.
- **Integração com o Windows** · Ative notificações de conclusão, sugestões de links copiados ou o desligamento após o fim da fila.

## Como instalar

Use **Windows 10 ou 11 x64** com o [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). O pacote já inclui yt-dlp, Deno, FFmpeg e FFprobe.

**Para homologar a v1.0.0**, abra o [workflow Windows x64 candidate](https://github.com/gabriell6225/YT-Media-Downloader/actions/workflows/windows.yml) e selecione a execução aprovada para o commit de teste. Em **Artifacts**, baixe o pacote de QA. Extraia o pacote e use apenas o instalador candidato ou o ZIP portátil informado no relatório. O cliente `qa-client.exe` é exclusivo dos testes de atualização. Mantenha o pacote de QA restrito à homologação.

**Para instalar a versão estável**, aguarde a publicação em [GitHub Releases](https://github.com/gabriell6225/YT-Media-Downloader/releases). A versão identificada no código é a 1.0.0. Consulte a [lista de verificações antes da publicação](GUIA.md#antes-de-publicar-a-10).

1. Confira o arquivo escolhido com `Get-FileHash -Algorithm SHA256 -LiteralPath '<arquivo baixado>'` e compare com a linha correspondente no `SHA256SUMS.txt` da mesma distribuição. Se os valores divergirem, descarte o arquivo.
2. Execute o instalador terminado em `-setup.exe` ou extraia todo o ZIP da [edição portátil](PORTATIL.md) e abra `yt-media-downloader.exe`. Mantenha as proteções do Windows ativas.
3. Cole um link, escolha o formato e a qualidade e confirme o download. Use apenas conteúdo que você tem autorização para baixar.

[Ajuda para a primeira execução](GUIA.md#solução-de-problemas) · [Compilar a partir do código](#desenvolvimento)

## Benchmarks

### 27 downloads no mesmo PC

Em 19/12/2026, o [teste da v0.9.10 no Windows x64](https://github.com/gabriell6225/YT-Media-Downloader/issues/23) comparou três aplicativos, com três repetições por vídeo e três vídeos da Blender Foundation. O PC tinha um Ryzen 5 4600G, Radeon Vega 7 integrada e 16 GB de RAM em dois canais. O FFprobe verificou os arquivos finais.

![Picos de memória por vídeo em MiB. YT Media Downloader ficou entre 526 e 535, Open Video entre 1.172 e 1.230 e Stacher entre 1.474 e 1.505.](docs/media/memoria.svg)

A mediana dos picos de memória do YT Media Downloader ficou **55% a 57% abaixo do Open Video Downloader** e **64% a 65% abaixo do Stacher** nos três vídeos. A medição soma o *working set* dos processos de cada app durante a transferência. Páginas compartilhadas podem entrar mais de uma vez na soma.

| Mediana | YT Media Downloader 0.9.10 | Open Video Downloader 3.2.1 | Stacher 7.1.14 |
| --- | ---: | ---: | ---: |
| Abertura da interface com cache | **0,761 s** | 1,799 s | Sem medição equivalente |
| *Caminandes 2* até o arquivo pronto | **4,158 s** | 8,983 s | 15,365 s |
| *Caminandes 3* até o arquivo pronto | **4,272 s** | 8,035 s | 16,111 s |
| *Charge* até o arquivo pronto | **5,483 s** | 9,417 s | 15,850 s |

**Como ler a tabela.** Cada aplicativo usou suas próprias ferramentas e configurações. O YT Media Downloader salvou MP4 AV1/AAC, o Open Video salvou MP4 H.264/AAC com capa e o Stacher salvou WebM AV1/Opus. Nos dois primeiros, o cronômetro começou após a seleção do formato. O tempo do Stacher inclui a análise do link e representa o limite superior observado até o arquivo estabilizar.

### Mesmas faixas de vídeo e áudio

Em uma rodada adicional com *Caminandes 3*, os três arquivos tinham os mesmos pacotes de vídeo H.264 a 144p e áudio AAC em MP4. Com a análise pronta, o YT Media Downloader levou **4,238 s** até o arquivo ficar estável e o Open Video levou **7,969 s**. A diferença de **47%** vale para essa única tentativa por app. O Stacher começa a análise no clique de download, por isso ficou fora dessa comparação de tempo.

[Consultar medianas, intervalos e método](BENCHMARKS.md) · [Comparar recursos das três versões](BENCHMARKS.md#recursos-documentados-nas-versões-comparadas)

### Inicialização e fila no GitHub Actions

Em um teste separado no GitHub Actions, a distribuição descompactada reduziu em **73,4%** o tempo mediano de execução de `yt-dlp --version`. A medição inclui abertura e encerramento do processo. Consultar o YouTube e transferir mídia são etapas separadas.

![Mediana de abertura do yt-dlp em cinco rodadas no Windows, de 1.949 ms para 519 ms](docs/media/benchmark.svg)

| Cenário de teste na v0.9.10 | Resultado | O que foi medido |
| --- | ---: | --- |
| Abertura pelo atalho instalado | **1,61 s** | Até o WebView2 responder, com verificações a cada segundo |
| Fila de 50 tarefas com limite global | **54 ms** | Da prioridade de um item em espera à reserva da vaga |
| Prioridade sem limite global | **3,15 s** | Até o primeiro progresso positivo com mídia local e espera artificial de 350 ms |

Os três cenários são ensaios independentes. Os tempos variam conforme o computador, a rede e a disponibilidade da mídia.

<details>
<summary><strong>Amostras, método e reprodução</strong></summary>

O [script de medição](packaging/measure-startup.ps1) alternou a ordem de execução em cinco rodadas no mesmo ambiente `windows-2025` x64. Os dois pacotes usaram o yt-dlp **2026.12.06** com `--ignore-config --no-plugin-dirs --version`. Os rótulos das versões indicam o empacotamento adotado pelo app.

| Empacotamento | 1 | 2 | 3 | 4 | 5 | Mediana |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Executável único da v0.6.5 | 1.949 | 2.123 | 1.926 | 1.961 | 1.761 | **1.949 ms** |
| Descompactado da v0.9.10 | 613 | 514 | 552 | 519 | 500 | **519 ms** |

Todos os valores estão em milissegundos. A diferença entre as medianas foi de 1.430 ms. Para repetir o teste após preparar as ferramentas, execute `./packaging/measure-startup.ps1` no PowerShell 7 com a variável `RUNNER_TEMP` apontando para uma pasta temporária.

[Execução 50397459816](https://github.com/gabriell6225/YT-Media-Downloader/actions/runs/50397459816) · [Código medido em 08959a8](https://github.com/gabriell6225/YT-Media-Downloader/tree/08959a8dfdd32b7d836217a475d9c44d7eeaf21f) · [Testes da fila](src-tauri/src/engine/tests.rs) · [Como interpretar um diagnóstico](PROMPT-DESEMPENHO.md)

</details>

<details>
<summary><strong>Validação no Windows e recortes com legendas</strong></summary>

O GitHub Actions aprovou **68 testes Rust e 19 testes Node.js**, além da instalação, do atalho, da edição portátil e da atualização. O teste externo no CI ficou inconclusivo porque o YouTube pediu autenticação.

Na homologação em um PC Windows, dois recortes reais em MKV passaram pela decodificação integral com FFmpeg. O FFprobe verificou as faixas e a capa anexada. A comparação com as legendas de origem encontrou **zero diferenças** nos textos e nos tempos dos blocos ajustados.

| Método | Intervalo pedido | Duração obtida | Legendas verificadas |
| --- | --- | ---: | ---: |
| Preciso | 16:15 – 19:49 | 213,954 s | 181 blocos SRT |
| Rápido | 16:15 – 16:45 | 31,473 s | 29 blocos VTT |

O recorte rápido começou no quadro-chave anterior. A conferência usou o início real do arquivo e avaliou a sincronização com as legendas de origem. A qualidade da transcrição automática ficou fora do teste.

</details>

## Desenvolvimento

O **Tauri 2** conecta a interface em **TypeScript** e **Vite** ao backend em **Rust** por IPC. O Rust controla a fila, a banda e os processos. O **yt-dlp** consulta os formatos e baixa a mídia com suporte do **Deno**. O **FFmpeg** combina, converte e recorta as faixas, e o **FFprobe** verifica os arquivos gerados.

No Windows x64, instale os [pré-requisitos do Tauri 2](https://v2.tauri.app/start/prerequisites/), PowerShell 7, Node.js e Rust MSVC. O [fluxo de CI](.github/workflows/windows.yml) usa Node.js 24.22.3 e Rust 1.100.1. Na raiz do projeto, execute em PowerShell 7

```powershell
npm ci
./packaging/prepare-tools.ps1
npm run tauri dev
```

Para gerar o instalador x64, execute `npm run tauri build -- --bundles nsis`. O arquivo fica em `src-tauri/target/release/bundle/nsis`.

[Guia de uso e IPC](GUIA.md) · [Testes](GUIA.md#testes) · [Homologação](HOMOLOGACAO.md) · [Distribuição e atualizações](DISTRIBUICAO.md)

## Licença

O aplicativo usa a licença [GPL-3.0-only](LICENSE). As ferramentas distribuídas com o app mantêm suas [licenças de terceiros](licenses/ThirdParty.txt).
