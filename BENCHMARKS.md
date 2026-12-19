# Benchmarks no Windows · YT Media Downloader 0.9.10

[Visão geral](README.md) · [Resultados do CI](README.md#inicialização-e-fila-no-github-actions) · [Instalação e abertura](GUIA.md#checklist-de-desempenho-e-instalação-da-0910)

Comparativo de 19/12/2026 no mesmo Windows x64, seguindo a [issue #23](https://github.com/gabriell6225/YT-Media-Downloader/issues/23). Os 27 downloads pela interface cobriram três vídeos autorizados da Blender Foundation, com três repetições por vídeo e por aplicativo. Os arquivos finais foram verificados com FFprobe. Cada aplicativo usou suas próprias dependências, sem igualar o motor ou forçar transcodificação só para a tabela.

O **PC de teste** usava um AMD Ryzen 5 4600G, gráficos integrados Radeon Vega 7 e 16 GB de RAM em dual channel, no Windows x64. Os números descrevem essa máquina e as configurações testadas.

Em três aberturas com cache, a interface da 0.9.10 ficou pronta em **0,76 s** na mediana, contra **1,80 s** do Open Video Downloader. Nas três mídias do benchmark, o pico de memória medido ficou **55–57% abaixo do Open Video** e **64–65% abaixo do Stacher**. Em uma amostra controlada com as mesmas faixas H.264/AAC, os tempos foram **4,24 s** e **7,97 s**, respectivamente para YT Media Downloader e Open Video. Os resultados valem para as configurações e os critérios descritos abaixo.

## Pacotes, espaço e abertura

| Aplicativo | Pacote original | Espaço em disco sem as mídias de teste | Abertura com cache |
| --- | ---: | ---: | ---: |
| YT Media Downloader 0.9.10 | 138,71 MiB (ZIP portátil do [CI #25](https://github.com/gabriell6225/YT-Media-Downloader/actions/runs/50397459816)) | 344,64 MiB na cópia de teste pronta | 0,761 s [0,753–0,777] |
| Open Video Downloader 3.2.1 | 5,51 MiB ([ZIP oficial x64](https://github.com/jely2002/youtube-dl-gui/releases/expanded_assets/app-v3.2.1)) | 340,40 MiB após baixar as ferramentas | 1,799 s [1,427–1,897] |
| Stacher 7.1.14 | 180,40 MiB ([instalador oficial](https://www.stacher.io/)) | 1530,11 MiB após baixar as ferramentas, incluindo cache do Squirrel e ZIP de FFmpeg retido | Não medido com o mesmo critério |

A abertura local usa três amostras com cache preservado até a interface poder receber um link, quando houve medição comparável. Não é tempo de inicialização do Windows. O ZIP inicial do Open Video não inclui as ferramentas. O da 0.9.10 as inclui. O espaço em disco indica o tamanho lógico dos arquivos nos caminhos de teste, não os blocos alocados no SSD. O total do Stacher incluiu 205.819.599 bytes do ZIP de FFmpeg que o app reteve após extrair. Os caches podem mudar em outra instalação.

## Tempo até o arquivo pronto

Valores em segundos, **mediana [mínimo–máximo]**, três tentativas por célula. YT Media Downloader e Open Video foram cronometrados após selecionar o formato. No Stacher, o clique também iniciou a análise interna, e o tempo registrado é o limite superior observado para o arquivo ficar estável.

| Vídeo | YT Media Downloader 0.9.10 | Open Video Downloader 3.2.1 | Stacher 7.1.14 |
| --- | ---: | ---: | ---: |
| Caminandes 2 | 4,158 [4,124–5,644] | 8,983 [8,896–9,404] | 15,365 [14,822–15,393] |
| Caminandes 3 | 4,272 [4,161–5,027] | 8,035 [8,032–8,460] | 16,111 [15,833–27,962] |
| Charge | 5,483 [5,065–5,640] | 9,417 [9,360–9,741] | 15,850 [15,829–16,128] |

O YT Media Downloader gerou **MP4 AV1/AAC**, Open Video gerou **MP4 H.264/AAC com capa**, e Stacher gerou **WebM AV1/Opus**. As versões do yt-dlp foram **2026.12.06**, **2026.12.12** e **nightly 2026.12.18.232715**, respectivamente. Essas diferenças impedem isolar o desempenho do motor de download. A tentativa mais lenta do Stacher em Caminandes 3 foi mantida na faixa. Uma repetição de diagnóstico à parte não alterou as três amostras do benchmark.

## Verificação adicional com faixas idênticas

Em uma rodada controlada separada das 27 amostras acima, os três aplicativos baixaram *Caminandes 3* com as mesmas faixas de vídeo e áudio. A seleção incluiu vídeo **H.264 256 × 144 a 24 fps** (formato 160) e áudio **AAC-LC estéreo a 44,1 kHz** (formato 140), em MP4 sem capa. Os hashes na ordem dos 3.601 pacotes de vídeo e 6.466 pacotes de áudio coincidiram nos três arquivos. A conferência abrange os pacotes de mídia. Os contêineres podem diferir em outros bytes.

| Aplicativo | Do clique com análise pronta ao arquivo estável |
| --- | ---: |
| YT Media Downloader 0.9.10 | 4,238 s |
| Open Video Downloader 3.2.1 | 7,969 s |
| Stacher 7.1.14 | Sem medição equivalente. A análise começa no mesmo clique do download. |

Uma amostra cronometrada por aplicativo na comparação YT Media Downloader × Open Video, com cache não zerado e verificação de estabilidade do arquivo a cada 400 ms. A 0.9.10 levou cerca de 47% menos tempo **nessa execução**. Uma única amostra por aplicativo limita a comparação a essa rodada. Os motores de cada aplicativo continuaram nas versões indicadas acima.

## Memória durante as transferências

Mediana dos três picos amostrados por vídeo, em MiB. A métrica soma o working set dos processos atribuídos à execução. Páginas compartilhadas podem aparecer mais de uma vez. Não é memória privada nem uso em repouso.

| Vídeo | YT Media Downloader | Open Video Downloader | Stacher |
| --- | ---: | ---: | ---: |
| Caminandes 2 | 526,39 | 1.180,09 | 1.474,11 |
| Caminandes 3 | 526,29 | 1.172,04 | 1.504,48 |
| Charge | 534,96 | 1.229,98 | 1.504,67 |

A 0.9.10 ficou cerca de **55% a 57% abaixo do Open Video** e **64% a 65% abaixo do Stacher** nesta métrica e neste cenário. Como a trilha de ferramentas e os arquivos são diferentes, não extrapole essa diferença para qualquer download.

## Fila e retomada

Na homologação da [issue #16](https://github.com/gabriell6225/YT-Media-Downloader/issues/16), a 0.9.10 recuperou a fila e concluiu o download pausado depois de fechar e reabrir. Nesta sessão, o Open Video preservou os dois arquivos já concluídos, mas a fila visível estava vazia após reabrir. Não foi comprovada retomada de um parcial. A retomada no Stacher não foi testada nesta rodada.

## Recursos documentados nas versões comparadas

Os recursos abaixo vêm da documentação oficial. Não são resultados de desempenho nem uma lista de funcionalidades testadas localmente.

| Recurso | Open Video Downloader 3.2.1 | Stacher 7.1.14 | YT Media Downloader 0.9.10 |
| --- | --- | --- | --- |
| Sistemas e fontes | Windows, macOS e Linux. Múltiplos sites via yt-dlp. | Windows, macOS e Linux. Múltiplos sites via yt-dlp. | Windows x64. YouTube e YouTube Music. |
| Lote e automação | Filtros por data e tamanho, seleção por intervalo na playlist e importação CSV. | Assinaturas recorrentes e configurações por padrão de URL. | Seleção manual, múltiplos links e TXT, sugestões da área de transferência com confirmação, e agendamento de itens/lotes. Não oferece os filtros ou assinaturas acima. |
| Capítulos e legendas | Recorte por capítulo e opção de embutir legendas por vídeo. | Divisão em arquivos por capítulo. | Recorte por tempo (Preciso ou Rápido) e legendas SRT/VTT sincronizadas em arquivos separados. |
| Biblioteca | Não avaliada neste comparativo. | Biblioteca e player integrado no Premium. | Histórico e organização em pastas, sem biblioteca com player integrado. |

Consulte as páginas oficiais do [Open Video Downloader 3.2.1](https://github.com/jely2002/youtube-dl-gui/releases/tag/app-v3.2.1), [capítulos na 3.2.0](https://github.com/jely2002/youtube-dl-gui/releases/tag/app-v3.2.0), [Stacher](https://www.stacher.io/) e [notas de versão do Stacher](https://changelog.stacher.io/).
