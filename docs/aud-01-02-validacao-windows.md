# AUD-01 e AUD-02 • Validação integrada no Windows

Revisão base `2d199ea763f62f6d5246eef3ffbe283d765732f4`, com alterações locais até a fase 9 e homologação na fase 10. Execução em Windows x64 em 22/12/2026. As medições originais estão na [baseline do Windows](aud-02-baseline-windows.md).

## Encerramento com trabalho pendente

O teste usa o motor real com mídia local. Uma barreira mantém o worker parado por 4,8 segundos a partir da primeira gravação de encerramento. Antes da correção, quando o MP4 já existia, a fila gravou `Active` com zero conclusões e voltou como `Paused` depois de 4,029 s de espera. A retomada poderia publicar uma cópia.

O motor agora registra cada saída assim que ela recebe o nome final. Ao fim da espera, o encerramento fecha a publicação de novos arquivos e grava a fila. Uma mídia já publicada fica concluída. Uma legenda pendente pode ser interrompida e gera um aviso. Sem mídia final, a tarefa permanece pausada para retomada. O limite de quatro segundos vale para a espera pelos workers. Operações de disco e o fechamento da janela também consomem tempo.

| Teste | Ponto de bloqueio | Encerramento local | Resultado na reabertura |
|---|---|---:|---|
| PUB-14 | Antes de iniciar a publicação | 4,002 s | Pausado, pasta de trabalho preservada |
| PUB-15 | MP4 publicado, legenda pendente | 4,005 s | Concluído, um MP4, aviso de legenda e nenhuma nova reserva ao retomar |
| PUB-16 | Publicação iniciada, sem arquivo final | 4,004 s | Pausado, retomada gerou um único MP4 |

Os três casos verificam que a liberação tardia do worker não muda a lista de arquivos finais nem os bytes do `queue.json`. PUB-17 e PUB-18 forçam falha do link físico para exercitar a cópia em arquivo temporário, a verificação antes da publicação e o tratamento de colisões. A cópia e a sincronização de dados ocorrem fora do bloqueio da fila. O teste força o caminho de código em disco local, sem exigir um volume FAT/exFAT.

### Saída do processo

Uma sonda temporária iniciou outro processo do binário de testes, reteve o worker após a publicação do MP4 e chamou `shutdown()`. O processo terminou em seguida sem liberar a barreira. O encerramento da fila levou 4,005 s. O processo pai restaurou um item concluído, um MP4 com os mesmos bytes antes e depois do comando de retomada e um aviso sobre as legendas. A retomada não reservou outro worker.

A pasta de trabalho ainda existia nesse cenário, pois o processo terminou antes da limpeza pelo worker. A saída final e a fila foram preservadas. O teste não simula queda de energia ou encerramento forçado antes da gravação. Falhas permanentes de disco ainda podem impedir a persistência. Os testes com barreiras não travam o próprio sistema de arquivos dentro de uma operação nativa.

## Resultados

- Os 111 testes Rust passaram em série com os ignorados incluídos, em 211,41 s. A suíte cobre os 20 casos de persistência e os 18 de publicação. Os 18 passaram também em execução isolada e com duas threads.
- Os 30 testes Node passaram, incluindo PERSIST-14 com IPC e renderização simulados. Passaram também a verificação de tipos, o build Vite, o Rustfmt, o Clippy com avisos como erros e o build Windows de release com `custom-protocol`.
- Os auxiliares locais passaram na verificação do projeto. Foram usados yt-dlp 2026.12.06, Deno 2.9.9 e FFmpeg/FFprobe n9.1-34-g0cad0744d7. Os testes utilizaram mídia local e perfis descartáveis. Não foram feitos downloads reais do YouTube, instalação do NSIS ou atualização da instalação do usuário.

## Comparação com a baseline

Sete execuções do aplicativo portátil. A primeira abertura levou 1.336 ms. As medianas usam as três repetições seguintes de cada configuração em ordem alternada. A medição detecta a janela responsiva e não mede prontidão de todos os controles. Cada fechamento preservou o número, os IDs e os estados dos itens.

| Mediana | Vazia, original | Vazia, fase 7 | 50 pausadas, original | 50 pausadas, fase 7 |
|---|---:|---:|---:|---:|
| Abertura | 126 ms | 109 ms | 109 ms | 109 ms |
| Memória do processo principal | 29,03 MiB | 29,04 MiB | 29,37 MiB | 29,48 MiB |
| Encerramento | 45 ms | 38 ms | 65 ms | 39 ms |

A sonda temporária do motor repetiu o procedimento da baseline. Cada linha é uma amostra local. A carga da máquina variou e as diferenças isoladas não demonstram ganho ou regressão de desempenho.

| Medição | Original | Fase 7 |
|---|---:|---:|
| Primeiro progresso | 1.830 ms | 1.848 ms |
| Pausa até liberar a vaga | 12,26 ms | 15,06 ms |
| Retorno do comando de retomada | 4,62 ms | 3,48 ms |
| Retomada até observar progresso | 1.765 ms | 1.764 ms |
| Encerramento em transferência | 52,29 ms | 52,36 ms |
| Publicação de 128 MiB no mesmo volume | 1,04 ms | 0,93 ms |
| Prioridade até obter vaga em fila de 50 | 50,37 ms | 50,28 ms |

## Reprodução

Na raiz do checkout Windows com as ferramentas e dependências instaladas, executar os comandos abaixo. Os testes de mídia usam o sinalizador `--include-ignored`. As sondas de desempenho e de saída do processo foram executadas apenas na cópia temporária.

```powershell
npm.cmd test
npm.cmd run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
cargo clippy --frozen --manifest-path src-tauri/Cargo.toml --release --all-targets --features custom-protocol -- -D warnings
cargo test --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol -- --include-ignored --nocapture --test-threads=1
cargo test --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol publication_tests -- --include-ignored --nocapture --test-threads=2
cargo build --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol
```

## Recuperação de pastas residuais após a fase 7

O caso acima virou a regressão PUB-19. Antes da correção, um processo de teste saiu após esperar 4,005 s pelo worker e deixou a pasta de trabalho com o vídeo e a legenda temporária. Agora a próxima abertura confere o marcador da publicação antes de limpar a pasta. O prazo de espera pelos workers continua em quatro segundos.

A fila pode incluir o campo opcional `cleanup_marker` durante a finalização. Filas anteriores continuam legíveis. A recuperação só considera tarefas não privadas concluídas com mídia final existente fora da pasta de trabalho e marcador correspondente. Usa o bloqueio do sistema para respeitar workers ativos. No modo portátil, primeiro ajusta os caminhos à localização atual. A recuperação compara nome, tamanho e data de modificação dos arquivos com o inventário e não percorre subpastas. Mantém pastas antigas sem marcador, arquivos desconhecidos e itens retomáveis. Se um arquivo estiver ocupado, a próxima abertura poderá tentar novamente enquanto o registro e o marcador estiverem disponíveis.

PUB-19 e PUB-20 encerram processos de teste reais antes da limpeza, com e sem legenda já publicada. PUB-21 bloqueia um arquivo no Windows durante a limpeza normal. Os seis testes adicionais de persistência cobrem bloqueios, links físicos, alterações de arquivos, itens não reconhecidos, tarefas retomáveis e a mudança de endereço do aplicativo portátil. Os nove testes passaram isoladamente. O executável portátil abriu e fechou sete vezes. Nas três execuções com 50 itens pausados, o teste conferiu os IDs, os estados e o conteúdo dos arquivos parciais.

A execução final passou em 120 de 120 testes Rust, em 212,87 s. Na tentativa anterior, uma falha do FFmpeg na geração da mídia do teste de sincronização interrompeu esse caso antes da publicação. A repetição usou os mesmos limites. Passaram também os 30 testes Node, Rustfmt, Clippy com avisos como erros e os builds do frontend e do executável Windows.

Para executar os nove cenários em uma cópia de desenvolvimento com os auxiliares locais instalados, use o seguinte comando.

```powershell
cargo test --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol -- cleanup pub_19 pub_20 pub_21 --include-ignored --nocapture --test-threads=1
```

## Fase 8 — proteção da publicação e da limpeza no Windows

Antes das correções, os seis cenários iniciais falharam. PUB-22 e PUB-23 perderam arquivos de teste. PUB-24 e PUB-25 deixaram uma cópia temporária no destino. Nos dois primeiros casos de PERSIST-21, o vídeo já existia e a tarefa voltou pausada, com zero ou uma conclusão registrada.

- **REV-01.** A limpeza normal e a recuperação usam o mesmo inventário bloqueado. A comparação considera nome, tamanho e data de modificação. O recorte das legendas ocorre antes do inventário. Arquivos novos, alterados, links simbólicos e subpastas são preservados. Se a criação do marcador falhar em uma tarefa não privada, a publicação pode terminar e a pasta fica para conferência. A limpeza automática não tenta adivinhar o que remover.
- **REV-02.** Quando o link físico falha, o Windows recebe a instrução de excluir o temporário ao fechar o identificador. A proteção cobre a cópia e a sincronização. Sob o bloqueio de publicação, o aplicativo desativa a exclusão antes da renomeação sem sobrescrita e a reativa em caso de colisão. O teste interrompe o processo filho após copiar os primeiros 1.024 bytes, mantendo o trabalhador parado durante os quatro segundos de espera. O cenário privado dispensa registrar o caminho de destino no perfil.
- **REV-03.** Assim que a mídia recebe o nome final, o motor salva uma versão intermediária da fila antes de publicar as legendas. O campo opcional `publication` contém tamanho, data de modificação e instante da publicação. A reabertura verifica o arquivo principal depois de ajustar os caminhos portáteis. Apenas uma tarefa ativa com registro e saída correspondentes passa a concluída. Uma legenda pendente gera aviso. Na ausência de comprovação, a tarefa ativa volta pausada e o trabalho permanece disponível. Tarefas privadas ficam fora do registro.

O Windows aprovou sete ciclos do portátil em perfil isolado, quatro com fila vazia e três com 50 tarefas pausadas. Cada ciclo com fila verificou IDs, estados e o conteúdo de cada arquivo parcial. Na primeira tentativa, o PowerShell não localizou a janela pelo identificador padrão. A janela respondeu ao envio direto de mensagens do Windows. A série completa usou a janela do processo de teste, confirmou resposta e enviou `WM_CLOSE`, sem encerrar o processo à força.

O teste de cópia força a falha do link físico no volume local. Não houve ensaio em mídia FAT32/exFAT física. As gravações da fila e do arquivo final são operações distintas. Se o processo terminar entre elas ou o armazenamento impedir todas as gravações da fila, a reabertura pode não encontrar o registro. A comparação de metadados também não distingue uma substituição que preserve nome, tamanho e data de modificação.

Na cópia isolada, passaram 127 de 127 testes Rust em 307,03 s, incluindo os ignorados por padrão. Durante a execução foram acrescentados dois casos, um para a legenda recortada e outro para a falha exclusiva da segunda gravação do encerramento. A rodada focada seguinte passou nos nove testes da fase 8 em 38,74 s, totalizando 129 testes Rust distintos aprovados. Os três cenários PUB-14 a PUB-16 retornaram entre 4,002 e 4,006 s. Passaram também os 30 testes Node, Rustfmt, Clippy com avisos tratados como erros, a verificação dos 153 componentes locais e os builds do frontend e do executável Windows Release.

Para repetir os casos específicos da fase 8 na mesma configuração de desenvolvimento, execute o comando abaixo.

```powershell
cargo test --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol -- --include-ignored --nocapture --test-threads=1 pub_22 pub_23 pub_24 pub_25 persist_21
```

## Fase 9 — remoção, sincronização da interface e agendamento

Os testes foram escritos antes das correções. No Windows, quatro dos cinco casos PUB-26 reproduziram publicações tardias. O caso de controle já preservava a publicação quando a remoção falhava. Os quatro casos PERSIST-22 e os três casos PERSIST-23 também falharam inicialmente.

- **REV-04 · PUB-26.** A gravação da remoção e cada criação de nome definitivo usam o mesmo bloqueio. Depois de confirmar a remoção, o motor sinaliza o cancelamento mesmo durante a finalização. O trabalhador verifica o sinal antes do link físico e novamente antes da renomeação quando precisa copiar. O vídeo já publicado permanece com os mesmos bytes. Uma legenda ainda pendente deixa de ser publicada. A limpeza continua com o trabalhador e respeita o inventário. O teste força a cópia local tanto no modo comum como no privado.
- **REV-05 · PERSIST-22.** Se a consulta da fila falhar, a interface preserva o último estado e repete somente `list_downloads`. Os intervalos começam em 500 ms e dobram até 8 s. Uma sincronização nova substitui a anterior e uma leitura bem-sucedida restaura a frequência normal. Os testes usam as funções reais da interface com temporizadores controlados e respostas simuladas do Tauri.
- **REV-06 · PERSIST-23.** O agendador primeiro grava a transição das tarefas não privadas vencidas. Até a gravação terminar, outras chamadas ao motor ainda veem o lote agendado. Em caso de falha, o lote conserva o horário para uma nova tentativa no ciclo seguinte. Tarefas privadas não dependem dessa gravação. Os testes bloqueiam `queue.tmp`, verificam a reabertura e conferem a quantidade de trabalhadores antes e depois de liberar a escrita.

A remoção impede a publicação de novas saídas. Uma cópia local em curso ainda pode terminar de escrever o temporário antes de o trabalhador descartá-lo. A fase 9 não altera o tempo de espera do encerramento.

Após as correções, passaram os oito testes Rust e os quatro testes Node específicos da fase 9. Na execução completa, passaram 137 de 137 testes Rust em 301,37 s, incluindo os ignorados por padrão, e 34 de 34 testes Node. Os casos PUB-14 a PUB-16 retornaram entre 4,002 e 4,005 s. Rustfmt, Clippy com avisos tratados como erros, a verificação dos auxiliares locais e os builds do frontend e do executável Windows Release também passaram. A cópia temporária usou as dependências locais com lockfiles iguais aos do checkout. A homologação da fase 10 permanece pendente.

Para repetir os casos específicos na cópia de desenvolvimento com as dependências locais, execute os comandos abaixo.

```powershell
node --experimental-strip-types --test --test-name-pattern=PERSIST-22 tests/persistence.mjs
cargo test --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol -- --include-ignored --nocapture --test-threads=1 pub_26 persist_23
```

## Fase 10 — homologação no Windows x64 em 22/12/2026

**Resultado com ressalva na inicialização do instalável.** As regressões de publicação, cancelamento e persistência passaram. O atalho do instalável no Windows Sandbox exigiu indicar a pasta do WebView2 ao processo. A abertura padrão do instalável em um ambiente com o runtime registrado corretamente permanece pendente.

### Escopo e regressão

A cópia de validação partiu de `2d199ea763f62f6d5246eef3ffbe283d765732f4` e incluiu as alterações locais até a fase 9, inclusive os módulos e testes ainda sem rastreamento. A comparação SHA-256 confirmou os 56 arquivos de `src`, `src-tauri/src`, `tests`, `package.json` e dos dois lockfiles. O Tauri explicitou duas listas de recursos vazias e ajustou espaços no `Cargo.toml` da cópia. O Cargo confirmou dependências e recursos equivalentes.

| Verificação | Resultado |
|---|---|
| Rust Release com `custom-protocol`, uma thread e testes ignorados incluídos | 137 de 137 em 289,98 s na repetição completa |
| Node | 34 de 34, sem testes pulados |
| Rustfmt, Clippy com avisos como erros, TypeScript e Vite | Passaram |
| Ferramentas, ZIP e NSIS x64 | 153 componentes conferidos e pacotes gerados localmente |

Na primeira execução Rust, em paralelo com outras cargas, 136 de 137 passaram em 514,46 s. O controle PUB-26 de falha da remoção excedeu os 15 s de espera por um ponto de sincronização do teste. Sem builds concorrentes e com o Sandbox encerrado, o caso passou na suíte completa e em três repetições isoladas. Nenhum limite foi ampliado.

### Publicação entre volumes e encerramentos prolongados

O Windows Sandbox sem rede usou C em NTFS e um disco virtual com dois volumes separados, V em exFAT e W em FAT32. Um executável de teste compilou diretamente os trechos de `engine/library.rs` que incluem `publish_guarded`, `staging_file` e `delete_on_close`. A primeira compilação da sonda não abriu no Sandbox por falta de uma DLL. A repetição vinculou o runtime C estaticamente só para essa sonda.

| Percursos aprovados | Falha real de link físico |
|---|---|
| C → V, V → C, C → W, W → C, V → W | Erro 17, volumes diferentes |
| V → V e W → W | Erro 1, função não suportada |

Nos sete percursos, a publicação conservou a origem, manteve o arquivo homônimo e gravou os 8 MiB esperados em `sample (2).mp4`. O teste cancelou outra publicação após a cópia e encerrou um processo filho após 4,5 s de espera antes da renomeação. Nenhum temporário ficou no destino. A matriz exercitou as funções de publicação em volumes virtuais. Não cobriu mídia USB física nem arquivos acima do limite do FAT32.

A rodada focada passou nos oito casos em 57,65 s. Em PUB-14, PUB-15 e PUB-16, o trabalhador ficou bloqueado por 4,8 s. O motor retornou em 4,002 s, 4,005 s e 4,004 s, respectivamente. Sem saída final, a tarefa reabriu pausada. Com o MP4 publicado, reabriu concluída uma vez. A liberação tardia não mudou os arquivos finais nem os bytes da fila. PUB-19 e PUB-20 verificaram a limpeza após a saída do processo. PUB-24 e PUB-25 interromperam processos durante a cópia comum e privada, com falha de link induzida. PERSIST-21 confirmou a recuperação quando falhou a segunda gravação do encerramento. Os quatro segundos limitam a espera pelos trabalhadores. O fechamento completo também depende do disco e da janela.

### Portátil

O ZIP extraído no Windows principal passou por oito ciclos com janela responsiva e saída normal após `WM_CLOSE`. Foram quatro com fila vazia, três com 50 itens pausados e mais um com os 50 itens após mover a pasta entre caminhos com espaços e acentos. A janela respondeu em 89 a 167 ms e o processo saiu em 57 a 342 ms na série final. O teste validou os IDs, os estados, o destino, a pasta de trabalho, as preferências de caminho e o conteúdo dos 50 parciais.

Em tentativas preliminares, uma movimentação via PowerShell ficou incompleta e uma verificação de fechamento falhou sob carga. A segunda verificação agrupava envio e espera, sem identificar qual falhou. O processo já havia saído na conferência e os 50 parciais estavam intactos. A série final separou as verificações, manteve os 15 s de espera e usou a renomeação do diretório inteiro após a saída.

### Instalador e migração

- Instalação limpa do NSIS 1.0.0 por usuário, em caminho com espaço no Sandbox. Conferidos arquitetura AMD64, registro de versão, atalho, 153 componentes e nove arquivos de licença. Os executáveis do ZIP e do NSIS coincidiram byte a byte após normalizar em memória os três bytes do identificador de pacote do Tauri.
- Atualização silenciosa com `/S /UPDATE` a partir de um NSIS 0.9.10 recompilado da revisão `565f142baabc90f40cd7386c77880aa20769ee0c`. A instalação preservou os hashes de `queue.json`, `settings.json`, do MP3 concluído e do parcial de 130.048 bytes. A reabertura manteve uma tarefa concluída e outra pausada, com o limite de 128 e o paralelismo em três.
- Os motores das duas versões usaram o perfil instalado, ferramentas do pacote e mídia local. O teste acionou a retomada pelo motor 1.0.0. O FFmpeg decodificou os dois MP3 e a reabertura manteve as duas conclusões. A desinstalação removeu o executável, o auxiliar verificado e a chave de desinstalação. Ambas as mídias permaneceram intactas.
- O atalho no Sandbox abriu uma janela responsiva e iniciou o WebView2 com `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` definido só para os processos de teste. Sem essa indicação, o Windows informou que o runtime não foi encontrado. O Sandbox registrava 158.0.4370.61 e continha 159.0.4402.72. Alinhar temporariamente apenas a versão no registro da máquina descartável não resolveu. A causa permanece em aberto. No Windows principal, o próprio executável extraído pelo NSIS encontrou o WebView2 159.0.4402.72 automaticamente, abriu uma janela responsiva e saiu normalmente. Esse controle usou `portable.flag` para isolar o perfil, portanto ainda falta validar o atalho com o perfil instalado e a detecção automática no mesmo ensaio.

O Sandbox foi encerrado. O perfil principal não recebeu instalação nem alteração do registro. A validação não incluiu atualização assinada pela rede. Para retirar a ressalva, repetir a abertura pelo atalho após instalação limpa e atualização em um Windows com WebView2 funcional, sem variável de ambiente, e confirmar processo filho, fila e fechamento normal.

### Identificação dos pacotes testados

| Pacote | SHA-256 |
|---|---|
| NSIS 1.0.0 x64 | `0D299EC538CDAD43204E1B34321439E30FC025A36E7531AA02AB1DA036D7C7A1` |
| ZIP portátil 1.0.0 x64 | `6936A5A89D329802F77D9F6EBEC94778B2A10F43664C5CDA23C40F9314243707` |

Para repetir as regressões com os auxiliares locais disponíveis, executar na cópia de desenvolvimento.

```powershell
npm.cmd test
cargo test --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol -- --include-ignored --nocapture --test-threads=1
cargo test --frozen --manifest-path src-tauri/Cargo.toml --release --features custom-protocol -- --include-ignored --nocapture --test-threads=1 pub_14 pub_15 pub_16 pub_19 pub_20 pub_24 pub_25 persist_21_shutdown
```
