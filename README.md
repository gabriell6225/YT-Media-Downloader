# YT Media Downloader

Baixe vídeos e áudios do **YouTube e YouTube Music** no Windows. Veja a prévia, organize a fila, recorte trechos e leve as legendas junto, sem sair da interface.

**Versão 1.0.0 no código · Windows 10/11 x64 · Rust + Tauri 2 · [GPL-3.0-only](LICENSE)**

[Como testar](#uso) · [Benchmark no Windows](#benchmark-no-windows-candidata-0910) · [Comparação de recursos](#recursos-documentados-nas-versões-comparadas) · [O que falta para a 1.0](#antes-de-publicar-a-10) · [Desenvolvimento](#desenvolvimento-no-windows-x64)

## O que dá pra fazer

- **Baixar e organizar:** escolha formato e qualidade, revise itens de playlists e lotes, organize a saída e receba notificações de conclusão ou erro.
- **Controlar a fila:** priorize, pause, retome ou agende. Ao fechar normalmente, o app mantém tarefas não privadas, histórico e preferências.
- **Recortar e legendar:** recorte por tempo nos modos **Preciso** e **Rápido** e salve legendas SRT/VTT sincronizadas com o trecho.
- **Usar modo incógnito:** tarefas privadas não entram no histórico persistente nem nas estatísticas. Arquivos concluídos continuam no disco.
- **Testar sem instalar:** a edição portátil traz yt-dlp, Deno, FFmpeg e FFprobe. O app precisa do [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

Use o app apenas para conteúdo que você tem autorização para baixar. A versão 1.0.0 está identificada no código. Isso não significa que a release foi publicada. Os números do benchmark abaixo vêm da 0.9.10.

## Uso

**Build 1.0.0 (homologação):** baixe o artefato da execução bem-sucedida de [Windows x64 candidate](https://github.com/gabriell6225/YT-Media-Downloader/actions/workflows/windows.yml) para o commit testado. Extraia o pacote de QA e use apenas o instalador candidato ou o ZIP portátil indicado no relatório. Confira o SHA-256 do arquivo escolhido no `SHA256SUMS.txt`. Não redistribua o pacote de QA.

**Versão estável (quando publicada):** baixe o instalador Windows x64 ou o ZIP portátil em [GitHub Releases](https://github.com/gabriell6225/YT-Media-Downloader/releases). Compare o resultado de `Get-FileHash -Algorithm SHA256 -LiteralPath '<arquivo baixado>'` com a linha do arquivo em `SHA256SUMS.txt` da mesma release. Se o hash divergir, não execute nem extraia o pacote.

**Primeiro uso:** abra o aplicativo pelo menu Iniciar ou extraia o ZIP portátil inteiro e abra `yt-media-downloader.exe`. Cole um link, selecione formato e qualidade e inicie o download. Use apenas conteúdo que você tem autorização para baixar.

- A pasta padrão começa em Downloads. Altere em Configurações ou escolha outro destino só para a próxima tarefa.
- Após inserir o link em Novo download, confira a miniatura, a duração e as resoluções disponíveis para MP4, WebM e MKV. Em playlists ou se a prévia falhar, a resolução selecionada é o máximo desejado. A análise mais recente de um vídeo pode ser reutilizada por até 120 segundos na memória do processo. A velocidade da consulta depende do YouTube, da rede e das ferramentas locais.
- Links de music.youtube.com ficam restritos a MP3, AAC (.m4a), Opus (.opus), OGG Vorbis (.ogg) ou Original e Original otimizado (sem recodificação). A taxa é um alvo de conversão. Se a faixa já estiver no codec de destino, o yt-dlp pode reaproveitá-la.
- Remover da lista preserva a mídia concluída. Enviar à Lixeira pede confirmação e abrange os arquivos associados ao item, inclusive uma playlist. Confira os caminhos antes de confirmar.
- Um link de vídeo com o parâmetro list baixa apenas o vídeo. Para baixar toda a lista, use o endereço youtube.com/playlist?list=... . Somente tarefas de playlist antigas mantêm o comportamento de uma linha para toda a lista.
- A fila executa até quatro tarefas por vez. Pausar interrompe a árvore de processos. Retomar usa o suporte do yt-dlp a arquivos parciais, que depende do servidor e da fase da transferência. A conversão pode reiniciar.
- Ao fechar normalmente, o aplicativo interrompe as transferências e guarda fila, histórico e preferências localmente. Os downloads interrompidos voltam pausados. Não exclua as pastas .yt-media-* de trabalhos pendentes. A versão 0.2.0 não registrava o histórico em disco. Arquivos concluídos nela continuam na pasta original, fora da nova lista.
- A aba Falhas permite repetir uma tentativa. Abra Detalhes para consultar a mensagem ou o último arquivo. Não há importação de cookies, autenticação ou suporte a DRM.

### Solução de problemas

- Se a janela não abrir, confira se o Windows é x64 e se o Microsoft Edge WebView2 Runtime está instalado. Na edição portátil, extraia o ZIP inteiro antes de abrir.
- Se um download falhar, confira **Detalhes** antes de repetir. Para recortes, reserve espaço para a mídia original e o trecho.
- Enquanto o repositório estiver privado, a atualização pública do aplicativo não está disponível. A atualização do yt-dlp é independente.

## Benchmark no Windows: candidata 0.9.10

Comparativo de 19/12/2026 no mesmo Windows x64, seguindo a [issue #23](https://github.com/gabriell6225/YT-Media-Downloader/issues/23). Foram 27 downloads pela interface: três vídeos autorizados da Blender Foundation, três repetições por vídeo e por aplicativo. Os arquivos finais foram verificados com FFprobe. Cada aplicativo usou suas próprias dependências, sem igualar o motor ou forçar transcodificação só para a tabela.

**Máquina de teste:** AMD Ryzen 5 4600G, gráficos integrados Radeon Vega 7 e 16 GB de RAM em dual channel, no Windows x64. Os números descrevem essa máquina e as configurações testadas.

**Resumo:** em três aberturas com cache, a interface da 0.9.10 ficou pronta em **0,76 s** na mediana, contra **1,80 s** do Open Video Downloader. Nas três mídias do benchmark, o pico de memória medido ficou **55–57% abaixo do Open Video** e **64–65% abaixo do Stacher**. Em uma amostra controlada com as mesmas faixas H.264/AAC, os tempos foram **4,24 s** e **7,97 s**, respectivamente para YT Media Downloader e Open Video. Isso não é um ranking geral: consulte os formatos, o que o cronômetro inclui e as limitações abaixo.

### Pacotes, espaço e abertura

| Aplicativo | Pacote original | Espaço em disco sem as mídias de teste | Abertura com cache |
| --- | ---: | ---: | ---: |
| YT Media Downloader 0.9.10 | 138,71 MiB (ZIP portátil do [CI #25](https://github.com/gabriell6225/YT-Media-Downloader/actions/runs/50397459816)) | 344,64 MiB na cópia de teste pronta | 0,761 s [0,753–0,777] |
| Open Video Downloader 3.2.1 | 5,51 MiB ([ZIP oficial x64](https://github.com/jely2002/youtube-dl-gui/releases/expanded_assets/app-v3.2.1)) | 340,40 MiB após baixar as ferramentas | 1,799 s [1,427–1,897] |
| Stacher 7.1.14 | 180,40 MiB ([instalador oficial](https://www.stacher.io/)) | 1530,11 MiB após baixar as ferramentas, incluindo cache do Squirrel e ZIP de FFmpeg retido | Não medido com o mesmo critério |

A abertura local usa três amostras com cache preservado até a interface poder receber um link, quando houve medição comparável. Não é tempo de inicialização do Windows. O ZIP inicial do Open Video não inclui as ferramentas; o da 0.9.10 as inclui. O espaço em disco indica o tamanho lógico dos arquivos nos caminhos de teste, não os blocos alocados no SSD. O total do Stacher incluiu 205.819.599 bytes do ZIP de FFmpeg que o app reteve após extrair. Os caches podem mudar em outra instalação.

### Tempo até o arquivo pronto

Valores em segundos, **mediana [mínimo–máximo]**, três tentativas por célula. YT Media Downloader e Open Video foram cronometrados após selecionar o formato. No Stacher, o clique também iniciou a análise interna, e o tempo registrado é o limite superior observado para o arquivo ficar estável.

| Vídeo | YT Media Downloader 0.9.10 | Open Video Downloader 3.2.1 | Stacher 7.1.14 |
| --- | ---: | ---: | ---: |
| Caminandes 2 | 4,158 [4,124–5,644] | 8,983 [8,896–9,404] | 15,365 [14,822–15,393] |
| Caminandes 3 | 4,272 [4,161–5,027] | 8,035 [8,032–8,460] | 16,111 [15,833–27,962] |
| Charge | 5,483 [5,065–5,640] | 9,417 [9,360–9,741] | 15,850 [15,829–16,128] |

Os arquivos não são equivalentes: YT Media Downloader gerou **MP4 AV1/AAC**, Open Video gerou **MP4 H.264/AAC com capa**, e Stacher gerou **WebM AV1/Opus**. O yt-dlp também variou: **2026.12.06**, **2026.12.12** e **nightly 2026.12.18.232715**, respectivamente. Os tempos descrevem o fluxo de cada configuração, não uma comparação pura do motor ou um ranking de velocidade na mesma saída. A tentativa mais lenta do Stacher em Caminandes 3 foi mantida na faixa; uma repetição de diagnóstico à parte não alterou as três amostras do benchmark.

### Verificação adicional com faixas idênticas

Em uma rodada controlada separada das 27 amostras acima, os três aplicativos baixaram *Caminandes 3* com as mesmas faixas: vídeo **H.264 256 × 144 a 24 fps** (formato 160) e áudio **AAC-LC estéreo a 44,1 kHz** (formato 140), em MP4 sem capa. Os hashes na ordem dos 3.601 pacotes de vídeo e 6.466 pacotes de áudio coincidiram nos três arquivos. Isso confirma mídia equivalente, não necessariamente contêineres idênticos byte a byte.

| Aplicativo | Do clique com análise pronta ao arquivo estável |
| --- | ---: |
| YT Media Downloader 0.9.10 | 4,238 s |
| Open Video Downloader 3.2.1 | 7,969 s |
| Stacher 7.1.14 | Não comparável: a análise começa no mesmo clique do download. |

Uma amostra cronometrada por aplicativo na comparação YT Media Downloader × Open Video, com cache não zerado e verificação de estabilidade do arquivo a cada 400 ms. A 0.9.10 levou cerca de 47% menos tempo **nessa execução**. Isso não é uma mediana nem uma estimativa geral de velocidade. Os motores de cada aplicativo continuaram nas versões indicadas acima.

### Memória durante as transferências

Mediana dos três picos amostrados por vídeo, em MiB. A métrica soma o working set dos processos atribuídos à execução; páginas compartilhadas podem aparecer mais de uma vez. Não é memória privada nem uso em repouso.

| Vídeo | YT Media Downloader | Open Video Downloader | Stacher |
| --- | ---: | ---: | ---: |
| Caminandes 2 | 526,39 | 1.180,09 | 1.474,11 |
| Caminandes 3 | 526,29 | 1.172,04 | 1.504,48 |
| Charge | 534,96 | 1.229,98 | 1.504,67 |

A 0.9.10 ficou cerca de **55% a 57% abaixo do Open Video** e **64% a 65% abaixo do Stacher** nesta métrica e neste cenário. Como a trilha de ferramentas e os arquivos são diferentes, não extrapole essa diferença para qualquer download.

### Fila e retomada

Na homologação da [issue #16](https://github.com/gabriell6225/YT-Media-Downloader/issues/16), a 0.9.10 recuperou a fila e concluiu o download pausado depois de fechar e reabrir. Nesta sessão, o Open Video preservou os dois arquivos já concluídos, mas a fila visível estava vazia após reabrir; não foi comprovada retomada de um parcial. A retomada no Stacher não foi testada nesta rodada.

### Recursos documentados nas versões comparadas

Os recursos abaixo vêm da documentação oficial. Não são resultados de desempenho nem uma lista de funcionalidades testadas localmente.

| Recurso | Open Video Downloader 3.2.1 | Stacher 7.1.14 | YT Media Downloader 0.9.10 |
| --- | --- | --- | --- |
| Sistemas e fontes | Windows, macOS e Linux; múltiplos sites via yt-dlp. | Windows, macOS e Linux; múltiplos sites via yt-dlp. | Windows x64; YouTube e YouTube Music. |
| Lote e automação | Filtros por data e tamanho, seleção por intervalo na playlist e importação CSV. | Assinaturas recorrentes e configurações por padrão de URL. | Seleção manual, múltiplos links e TXT, sugestões da área de transferência com confirmação, e agendamento de itens/lotes. Não oferece os filtros ou assinaturas acima. |
| Capítulos e legendas | Recorte por capítulo e opção de embutir legendas por vídeo. | Divisão em arquivos por capítulo. | Recorte por tempo (Preciso ou Rápido) e legendas SRT/VTT sincronizadas em arquivos separados. |
| Biblioteca | Não avaliada neste comparativo. | Biblioteca e player integrado no Premium. | Histórico e organização em pastas, sem biblioteca com player integrado. |

Fontes: [Open Video Downloader 3.2.1](https://github.com/jely2002/youtube-dl-gui/releases/tag/app-v3.2.1), [capítulos na 3.2.0](https://github.com/jely2002/youtube-dl-gui/releases/tag/app-v3.2.0), [Stacher](https://www.stacher.io/) e [notas de versão do Stacher](https://changelog.stacher.io/).

## Antes de publicar a 1.0

- Validar a atualização da 0.9.10 para a candidata 1.0 com um download pausado e outro concluído, verificando fila, preferências, arquivos e retomada.
- Revalidar no pacote final a instalação, as verificações de segurança e privacidade e a distribuição de licenças e fontes correspondentes. Acompanhe a [issue #16](https://github.com/gabriell6225/YT-Media-Downloader/issues/16) e o [PR #22](https://github.com/gabriell6225/YT-Media-Downloader/pull/22).
- O [conversor de arquivos locais (#14)](https://github.com/gabriell6225/YT-Media-Downloader/issues/14) fica fora da 1.0. Os recursos dos concorrentes na tabela descrevem diferenças, não promessas de implementação.

A versão testada aqui é Windows x64. Linux não foi homologado nesta candidata.

## Distribuição

A aplicação usa GPL-3.0-only. Consulte [LICENSE](LICENSE). Os utilitários independentes mantêm suas licenças em [licenses](licenses/ThirdParty.txt). A distribuição usa yt-dlp 2026.12.06, Deno 2.9.9 e FFmpeg/FFprobe n9.1-34-g0cad0744d7 compartilhados. Antes de redistribuir os binários, confira as obrigações de disponibilização dos fontes correspondentes e das licenças de terceiros.

A automação do Windows verifica os arquivos instalados e o início do processo. A homologação exige que o proprietário confirme o funcionamento da interface, a escolha de conteúdo autorizado, a reprodução dos arquivos e o comportamento da instalação no Windows de destino. O teste externo usa [Big Buck Bunny](https://www.youtube.com/watch?v=aqz-KE-bpKQ) da Blender Foundation (CC BY 3.0) e não publica a mídia.

## Desenvolvimento no Windows x64

Instale Node.js 22.12 ou superior, Rust stable MSVC e os [pré-requisitos do Tauri 2](https://v2.tauri.app/start/prerequisites/), incluindo as ferramentas C++ do Visual Studio. Use PowerShell 7 e Rust 1.100.1 com o alvo x86_64-pc-windows-msvc. Os executáveis externos não são armazenados no Git. O script de preparação baixa as versões fixadas do GitHub, valida SHA-256 dos pacotes e dos arquivos extraídos e verifica a arquitetura PE e as versões. Se uma distribuição expirar, use somente arquivos que correspondam a `packaging/tools.sha256` ou revise e atualize explicitamente versões, licenças e hashes.

Na raiz do projeto, execute em PowerShell 7

```powershell
npm ci
./packaging/prepare-tools.ps1
npm run tauri dev
```

Para gerar o instalador NSIS x64 em `src-tauri/target/release/bundle/nsis`, execute `npm run tauri build -- --bundles nsis`. O build usa o Tauri CLI com o template nativo. Os arquivos de packaging/setup.nsi e remove-files.nsh foram usados exclusivamente na compilação cruzada anterior.

## IPC

O frontend chama invoke da API Tauri. Não há servidor HTTP de aplicação, serviço Node ou interpretador Python externo no backend.

| Comando | Entrada | Resultado |
| --- | --- | --- |
| start_download | request com url, format e quality | ID numérico da tarefa |
| list_downloads | nenhuma | lista de Media com a prioridade no topo |
| control_download | id e action (pause, resume, remove, prioritize ou clear) | sucesso ou erro |

A prévia usa analyze_link e cancel_analysis. load_settings, save_settings, choose_folder e open_folder cuidam das pastas. recycle_download recebe o ID de uma tarefa concluída e exige confirmação nativa.

Com id nulo, pause e resume agem em lote. clear com id nulo limpa concluídos. remove e prioritize exigem ID. A interface consulta a lista a cada 500 ms enquanto há tarefas ativas. O Rust valida links e opções, cria os argumentos sem shell e acompanha o processo até detectar o arquivo final. O Windows Job Object encerra processos filhos. Nenhuma rota IPC permite enviar caminhos de executáveis ou argumentos arbitrários.

## Testes

```powershell
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo check --locked --manifest-path src-tauri/Cargo.toml --release --all-targets
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --release --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml --release -- --include-ignored
```

O teste de integração usa as ferramentas locais para gerar amostras, controlar a fila, converter para MP3, selecionar MP4/WebM e verificar a preservação de arquivos existentes. O carregamento de mídia local por fixture só existe na compilação de teste. A execução com fixtures não verifica o acesso ao YouTube. Mudanças no serviço podem requerer atualização das ferramentas.


### Checklist de desempenho e instalação da 0.9.10

Os tamanhos e os testes do instalador são da execução [Windows x64 candidate #25](https://github.com/gabriell6225/YT-Media-Downloader/actions/runs/50397459816), no commit `08959a8`. O teste local de abertura foi feito separadamente em uma cópia da 0.9.10 com dados de QA isolados.

| Item | Evidência |
| --- | --- |
| Instalador Windows x64 `.exe` | 107.476.670 bytes (102,50 MiB). |
| Portátil Windows x64 `.zip` | 145.446.974 bytes (138,71 MiB). Abriu e voltou a abrir depois de mover a pasta no CI. |
| Pacote de QA do Actions | 259.124.115 bytes (247,12 MiB). Inclui os dois pacotes, o cliente de QA e os relatórios; não é o ZIP portátil da release. |
| Atalho no Windows local | 5/5 aberturas; mediana de 689 ms (649 a 772 ms), do atalho de QA até a interface utilizável, com cache preservado e verificação a cada 100 ms. Não é medição após reiniciar o Windows. |
| Atalho e instalação no CI | Atalho instalado abriu o WebView2 responsivo em 1.614 ms, com verificação a cada segundo. A instalação silenciosa levou 15.479 ms no runner. Os tempos não são diretamente comparáveis com o teste local. |
| Atualização do aplicativo | No CI, o cliente descartável 0.9.10-rc.1 atualizou para 0.9.10 por um canal de QA assinado e preservou as preferências e a fila **vazia**. Isso é independente da atualização do yt-dlp. |
| Desinstalação | No CI, a desinstalação silenciosa removeu o executável e o yt-dlp instalado, mas preservou o arquivo de mídia de teste fora da instalação. |

A medição de `yt-dlp --version` no CI teve medianas de 519 ms na distribuição usada pela 0.9.10 e 1.949 ms na usada pela 0.6.5. Isso mede a inicialização do extrator, não a abertura do app nem a velocidade do download.

**Ainda falta para a 1.0:** repetir a atualização de 0.9.10 para a candidata 1.0 com uma tarefa pausada e outra concluída. Conferir fila, preferências, histórico, arquivos e retomada. Os números acima são da 0.9.10, não do pacote final da 1.0.

## Histórico e detalhes da implementação

As notas abaixo preservam o comportamento por versão, os detalhes do atualizador, os diagnósticos de desempenho e os controles avançados.

## Novidades da v0.9.10

- Recortes MKV preservam a capa como anexo do contêiner. O app verifica as faixas e a duração antes de salvar o trecho.
- Em **Novo download**, combine **Legendas** e **Recortar mídia**. O aplicativo ajusta os arquivos SRT e VTT ao trecho salvo, inclusive quando o modo Rápido conserva imagens do quadro-chave anterior. O vídeo continua disponível se faltar uma legenda. Confira o aviso em **Detalhes**.

## Atualizações da v0.9.9

- Em **Configurações → Atualizações**, consulte o aplicativo e o yt-dlp em separado. A verificação ao abrir pode ser desativada. A instalação exige confirmação. Mais tarde descarta a oferta atual e permite consultar de novo.
- O extrator consulta a release estável do GitHub sem enviar a fila ou os links. Baixa o ZIP Windows x64, a lista de hashes e sua assinatura. Verifica a chave OpenPGP oficial fixada (AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581), o SHA-256 e a versão informada pelo executável. A troca aguarda até dois minutos pela fila e pelas análises. Se necessário, pause ou tente mais tarde. A versão incluída continua disponível. Uma chave nova do projeto yt-dlp exige revisão e nova versão do aplicativo.
- O atualizador oficial do Tauri valida a assinatura e a versão declarada no instalador. O app instalado salva a fila antes da troca. Itens incógnitos precisam ser removidos antes da reinicialização. A edição portátil verifica o instalador, mas a substituição do ZIP é manual.
- O instalador e a edição portátil usam a chave pública definitiva de [packaging/updater.pub](packaging/updater.pub). Enquanto o repositório estiver privado, a consulta pública do app poderá indicar canal sem versão disponível. A consulta do yt-dlp é independente. A v0.9.8 de homologação usava uma chave temporária e precisa ser substituída manualmente.
- Só o cliente descartável qa-client.exe de testes lê latest.json e update.exe em Data/Updates. Nunca substitua a instalação de uso diário por esse cliente. Veja [distribuição e auditoria](DISTRIBUICAO.md).
- Se o Windows sinalizar editor desconhecido, confira origem e hash antes de prosseguir. A assinatura de atualização do Tauri é independente do Authenticode. Mantenha as proteções do Windows habilitadas. Para falhas ao abrir, confira o WebView2, a arquitetura x64 e a extração completa do ZIP. Para remover a versão instalada use Aplicativos instalados do Windows. Preserve as mídias e os dados da fila antes de reinstalar.

## Recursos da v0.9.7

- Em **Novo download**, aguarde a prévia de um vídeo ou música com duração conhecida. Marque **Recortar mídia** e mova as duas alças ou informe início e fim em MM:SS ou HH:MM:SS. A duração indicada é a solicitada, em segundos inteiros. Escolha legendas SRT ou VTT para acompanhar o trecho. A sincronização considera o quadro inicial efetivo no modo Rápido. Se faltar uma legenda ou não houver falas no trecho, confira o aviso em Detalhes.
- **Preciso** recodifica para cortar próximo dos instantes pedidos. MP4 e MKV usam MPEG-4 Parte 2 e AAC, WebM usa VP9 e Opus. Codec, qualidade e tamanho podem mudar. Pequenas diferenças de duração dependem de quadros e pacotes.
- **Rápido** copia os fluxos na etapa de corte. A conversão do formato selecionado ainda pode ser necessária. Vídeos podem incluir imagens anteriores ao início por causa dos quadros-chave. Para conteúdo sensível use Preciso e confira o resultado. Original e Original otimizado só permitem Rápido.
- O yt-dlp baixa a mídia completa na pasta temporária da tarefa para preservar o limite global, a fila e a retomada. Reserve espaço para a fonte e o trecho. O FFmpeg faz o recorte e o FFprobe verifica a saída antes da publicação. O app tenta remover a pasta temporária após o sucesso. Se a tarefa falhar, remova-a pela interface para solicitar a limpeza. Não apague os temporários de tarefas que ainda pretende retomar. Os nomes distinguem os intervalos e métodos.

## Recursos da v0.9.6

- Em Novo download ou Em lote, marque **Agendar download** e escolha uma data e hora no fuso local. O horário fica registrado como instante absoluto. A tarefa aguarda sem ocupar vaga de transferência. Ao vencer, segue o limite global e a concorrência da fila. O app precisa estar aberto. Agendamentos comuns vencidos entram na fila na próxima abertura. Incógnitos são descartados ao fechar.
- Em **Agendados**, use ▶ para iniciar agora ou o menu para editar e cancelar. Cancelar mantém o item pausado. Também é possível agendar um item pausado.
- **Desligar ao concluir** exige confirmação após montar a fila. Vale só nesta sessão, inclusive para conversões. Pausas, falhas, remoção de itens pendentes ou novas tarefas desativam a opção. Resolva falhas antigas antes de ativar. Salve os documentos e mantenha a janela visível e sem diálogos abertos para completar a contagem de 60 segundos. Se o painel ficar oculto ou perder contato com o app por mais de cinco segundos, a contagem recomeça. O Windows pode impedir o desligamento por haver documentos abertos.

## Recursos da v0.9.5

- **Original otimizado** usa o mesmo seletor de áudio do Original. Para WebM com Opus, o FFmpeg copia os pacotes para Ogg Opus (.opus). O modo Original continua sem modificações. Uma incompatibilidade na etapa de otimização mantém o arquivo recebido e exibe um aviso.
- **Metadados** usa a data de lançamento ou, na ausência dela, a de publicação. Grava apenas o ano. Nos álbuns identificados pelo YouTube Music (OLAK5uy_), a numeração segue a posição original, inclusive quando há faixas desmarcadas. O canal comum pode fornecer o artista do álbum e uma miniatura disponível pode ser reutilizada no lote.
- **Nomes** usa Artista - Título para áudio avulso e 01 - Título para o álbum. Os campos opcionais incluem `{id}`, `{taxa}` e `{resolucao}`. Para prevenir duplicatas mesmo após limpar a fila, audio-index.json guarda localmente o ID, formato, qualidade e caminhos de áudio de downloads comuns. Itens incógnitos ficam de fora.
- **Erros** apresenta uma orientação no cartão. O diagnóstico técnico filtrado fica em Detalhes e é omitido em modo incógnito.

## Recursos da v0.9.0

- **Downloads** permite montar nomes como `{posicao} - {artista} - {titulo}` e incluir `{album}`. Em vídeos, o padrão vazio conserva o nome com ID e qualidade. O nome final é aplicado após a conversão, respeitando a extensão. Cópias recebem um número. Se você limpar a fila, a detecção de vídeos por ID no disco depende do nome padrão.
- **Legendas** oferece até oito idiomas por vídeo em SRT ou VTT, com uma origem por idioma. A prévia lista as faixas disponíveis. Em lote, use códigos exatos como `pt-BR` e `en`. A ausência de legendas gera aviso e preserva a mídia.
- **Geral** permite ativar sugestões para links copiados. O plugin oficial Clipboard Manager do Tauri 2 lê texto apenas quando solicitado ou enquanto a opção está ligada fora do incógnito. A sugestão exige revisão e confirmação. Os últimos 100 links normalizados ficam só na memória durante o monitoramento.
- **Aparência** oferece três temas escuros e quatro destaques, com prévia e restauração.
- **Estatísticas** conta resultados a partir desta versão pelo horário local. O arquivo local `statistics.json` guarda uma chave numérica por tarefa, horário, resultado e volume final em bytes. Não inclui links, títulos, caminhos nem downloads incógnitos. Zerar afeta todos os períodos.

## Organização e notificações

Consulte o [guia de uso e versão portátil](PORTATIL.md) para a organização por playlist, artista ou álbum, opções de duplicatas e notificações opcionais pelo plugin oficial do Tauri 2. No instalador, a pasta de dados da versão anterior é preservada.

## Desempenho na v0.9.10

- Ao revisar uma playlist, links colados ou um arquivo de texto, o aplicativo pode consultar no YouTube os formatos de até seis itens marcados por vez. Preserva os dois primeiros e dá preferência a escolhas individuais de qualidade, formato e itens remarcados. Voltar ou cancelar retira os pedidos da revisão. A consulta que a fila ainda precisar pode continuar. A mídia só começa a ser transferida após confirmação.
- Na fila, abrir Detalhes ou o menu, ou manter o ponteiro sobre um cartão por 1,4 s, pode antecipar a análise de um item distante. A fila usa até dois candidatos extras e preserva os próximos da sequência. Se o tempo restante estimado chegar a 15 segundos, protege a próxima rodada de transferências. Os sinais ficam na memória por até 90 segundos e não alteram a ordem dos downloads. O modo incógnito fica fora dessa preparação.
- Em Detalhes, a origem da análise indica se ela veio da revisão, da sequência, de uma interação, da prioridade ou da prévia. O diagnóstico indica se o resultado já estava pronto ao priorizar. A espera da fonte só aparece quando anunciada pelo yt-dlp. A espera é respeitada.
- As medições de rede cobrem o primeiro novo túnel de mídia do Google Video observado após a seleção de formatos. A primeira resposta criptografada pode ser parte da negociação TLS. O túnel não acessa o conteúdo da conexão. Os tempos podem se sobrepor. Uma métrica ausente não significa tempo zero.

- Ao inserir um link completo de vídeo na barra principal, o aplicativo já consulta o YouTube. Abrir Novo download aproveita a consulta em andamento. O download só começa após confirmação.
- O instalador usa a distribuição oficial descompactada do yt-dlp para Windows. Seus componentes são instalados em tools, sem extrair novamente o pacote a cada consulta. O Actions compara cinco execuções de `--version` para cada distribuição da mesma versão do yt-dlp.
- Com a fila ocupada, o aplicativo prepara até dois, quatro ou seis vídeos comuns em espera, conforme a quantidade de transferências simultâneas configurada. A revisão e a fila compartilham uma consulta por vez, ou até duas a partir de três transferências simultâneas configuradas. A prévia manual é independente. As consultas ficam fora do limite de transferência de mídia.
- Ao priorizar um vídeo comum ainda em espera, a fila reaproveita a consulta em andamento ou dá preferência à nova consulta. Os downloads ativos mantêm as vagas até a análise ficar pronta. Se a consulta prioritária falhar, os outros continuam e o item pode ser tentado novamente. Um erro ou consulta lenta suspende novas consultas especulativas por um minuto. O modo incógnito não participa da preparação automática.
- A prévia guarda até seis análises por dois minutos e a fila até dez por no máximo 15 minutos, com limite de 24 MiB de JSON por cache em memória. A fila usa a expiração mais próxima informada nas URLs, com margem de um minuto. Sem esse dado, mantém dois minutos. Os dois primeiros candidatos podem ser renovados perto do vencimento. Há no máximo duas tentativas automáticas por item em espera. Em falha de URL ou formato antes de receber a mídia, o aplicativo pode refazer uma vez a análise no download.
- Em Detalhes, acompanhe a espera e copie as medições de uma tarefa comum depois do primeiro progresso. A consulta anterior pode se sobrepor à espera. Os tempos até cada marco, contados a partir da prioridade ou da vaga, são cumulativos. O primeiro progresso é o primeiro evento com bytes positivos. A cópia exclui identificação da mídia, URL, pastas, erros brutos e títulos. [Prompt para interpretar os resultados](PROMPT-DESEMPENHO.md).

## Rede, prioridade e privacidade

- Em Configurações → Rede, ajuste o limite global em Mbps e escolha entre uma e quatro transferências simultâneas. O padrão é duas. Em branco, a velocidade fica livre. As alterações atingem a fila em andamento. O valor antigo em KiB/s é convertido para a velocidade global equivalente. Os limites antigos por item deixam de valer.
- Com 1 Mbps e quatro downloads recebendo dados, a cota de cada um é 0,25 Mbps (31,25 kB/s). Priorizar no menu de um item dá peso dois ao escolhido. Com quatro ativos, ele recebe 0,4 Mbps e cada outro recebe 0,2 Mbps. A velocidade efetiva depende da rede, do servidor e do processamento.
- O item prioritário vai para o topo. Se não houver vaga, o aplicativo devolve à fila uma transferência comum com menos progresso e preserva seus arquivos parciais. Não interrompe a montagem final. Só uma prioridade fica ativa. Para desfazer, use Remover prioridade. Sem limite global, o aplicativo prioriza a ordem e não restringe a banda dos demais.
- O backend Rust usa uma conexão local temporária em 127.0.0.1 por processo de download. O yt-dlp usa CONNECT para HTTPS nos domínios permitidos. O Rust controla a entrega de bytes criptografados sem abrir o TLS. Conexões da mesma tarefa compartilham uma cota. O limite se aplica às transferências da fila, não à consulta inicial de links, à interface ou a outros aplicativos. Cabeçalhos, buffers e médias do sistema podem causar diferenças instantâneas.
- Em Configurações → Downloads, ative a inclusão de metadados em novos arquivos. O yt-dlp usa o que a fonte fornecer, inclusive artista, álbum e miniatura quando o formato aceita. Em WebM a opção inclui apenas texto. Original não recebe alterações. Desativar evita adicionar metadados, mas não apaga dados presentes na própria fonte nem em arquivos já baixados.
- O ícone de chapéu e óculos ativa o modo incógnito para novas tarefas, inclusive em lote. Elas aparecem na sessão, mas não entram no histórico persistente nem nas estatísticas. Ao fechar normalmente, o app descarta os itens privados da fila e tenta limpar os temporários após interromper as tarefas. Arquivos bloqueados ou interrupções podem deixar restos. Mídias concluídas e seus metadados permanecem no disco. O modo incógnito não oferece anonimato na rede nem impede rastros do Windows ou do WebView.
- Limpar concluídos pede confirmação e retira todos os itens concluídos do histórico, preservando os arquivos e as demais tarefas.

## Playlists e lotes

- Cole um link youtube.com/playlist?list=... e clique em Novo download. O aplicativo lista os vídeos antes de iniciar as transferências. Links de vídeo com list continuam selecionando somente o vídeo.
- Em lote aceita links separados por espaços ou quebras de linha e arquivos .txt em UTF-8 de até 1 MiB. Também é possível colar várias linhas diretamente na barra principal. Endereços repetidos são consolidados após a normalização. Os arquivos de texto são lidos localmente.
- Confira os itens indisponíveis ou ignorados e marque os vídeos desejados. Todos vale para todas as páginas. Aplicar aos marcados define o formato e a qualidade em conjunto. Depois é possível alterar cada linha. Itens do YouTube Music permanecem em áudio.
- A listagem rápida evita consultar os formatos de cada vídeo. A resolução do lote é um teto por item e a taxa de áudio é um alvo de conversão. Para selecionar faixas exatas, abra o vídeo individual no modo avançado.
- A fila aceita até 300 tarefas, incluindo o histórico. Cada item novo é independente. Se a fila não tiver vagas ou houver uma tarefa igual pendente, o lote é recusado antes de iniciar. Os destinos configurados por tipo continuam valendo, salvo se uma pasta única for escolhida para o lote.

## Configurações e modo avançado

- Abra Configurações para definir o modo inicial em Geral, a pasta principal, a pasta exclusiva de áudio em Downloads, a banda em Rede, ou os padrões em Vídeo e Áudio. Restaurar padrões só tem efeito após salvar.
- Em Novo download, alterne entre Simples e Avançado. Para vídeos individuais, o modo avançado lista as faixas retornadas pelo yt-dlp. Confira a resolução, os FPS, o codec, a faixa dinâmica, a taxa, o tamanho e o ID. Passe o mouse sobre a linha para ver as dimensões e o codec completo. O símbolo ≈ indica estimativa e o traço indica dado ausente. Os tamanhos são dos fluxos de entrada. Conversão e montagem podem alterar o tamanho final.
- Selecione Vídeo + áudio, Só vídeo ou Só áudio conforme a disponibilidade. Se a linha já inclui som, não há uma segunda faixa para escolher. Em vídeo, a saída é limitada aos contêineres compatíveis. MKV permite combinar codecs de famílias diferentes. O idioma aparece quando informado pelo YouTube.
- Após dois minutos, use a seta circular da prévia para renovar a análise antes de iniciar uma seleção exata. Se a análise de um vídeo falhar, use o modo simples. Um ID que deixou de existir pode exigir uma nova seleção.
- Ao atualizar a v0.3.0, mantenha os dados do aplicativo. A pasta anterior e as preferências do WebView são importadas na primeira abertura para settings.json (esquema 2) no diretório de dados locais do aplicativo. A fila permanece em queue.json. As tarefas antigas mantêm a pasta e as opções de origem.
