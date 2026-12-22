# AUD-02 • Baseline do Windows e regressões de persistência

Medições locais de 22/12/2026 sobre a revisão `2d199ea763f62f6d5246eef3ffbe283d765732f4` da versão 1.0.0 de [YT-Media-Downloader](https://github.com/gabriell6225/YT-Media-Downloader/tree/2d199ea763f62f6d5246eef3ffbe283d765732f4).

## Ambiente e isolamento

- Windows x64 build 26300, Rust 1.100.1 MSVC, Node 26.13.1, npm 11.20.0, Vite 7.3.8. O workflow usa Node 24.22.3.
- Cópia temporária dos arquivos rastreados a partir do checkout limpo. Os lockfiles de npm e Cargo coincidiam com os da cópia local que forneceu as dependências. Cargo operou com `--frozen`.
- O verificador do projeto aceitou os 153 componentes do manifesto. yt-dlp 2026.12.06, Deno 2.9.9 e FFmpeg/FFprobe n9.1-34-g0cad0744d7.
- Build de produção do frontend e do executável Windows com `custom-protocol`. Perfis portáteis descartáveis, sem monitorar a área de transferência, notificações, atualizações automáticas ou desligamento real.
- A [CI anterior desse commit](https://github.com/gabriell6225/YT-Media-Downloader/actions/runs/50522291064/job/155890171348) cobre NSIS e ZIP. A medição local usou o executável com `portable.flag`. Não executei o instalador no perfil de uso diário nem medi tráfego real do YouTube.

## Abertura e memória do executável original

A primeira abertura com perfil novo levou 1.792 ms. A tabela mostra três repetições posteriores com cache aquecido, alternando fila vazia e 50 tarefas pausadas. Os tempos medem a detecção da janela principal responsiva a cada 50 ms. A prontidão de cada controle da interface não foi cronometrada.

| Medição | Vazia | 50 pausadas |
|---|---:|---:|
| Abertura em ms, amostras | 190 / 108 / 126 | 109 / 119 / 107 |
| Abertura mediana | 126 ms | 109 ms |
| Memória mediana do processo principal | 29,03 MiB | 29,37 MiB |
| Soma mediana do processo e WebView2 | 391,56 MiB | 396,03 MiB |
| Encerramento mediano | 45 ms | 65 ms |

A memória representa o conjunto de trabalho três segundos depois da detecção da janela. A soma dos sete processos pode contar páginas compartilhadas mais de uma vez. A fila manteve a quantidade esperada após cada fechamento. A suíte Rust rodava em paralelo. As medições são referências locais, sem inferência de vantagem de uma configuração sobre a outra.

## Baseline do motor

O código original passou em 73 testes Rust com os ignorados incluídos e em 20 testes Node. Rustfmt, Cargo check, Clippy com avisos como erros, verificação de tipos e builds de frontend e aplicativo passaram. A suíte Rust levou 283,17 segundos após compilar.

| Medição local | Resultado |
|---|---:|
| Tempo até primeiro progresso | 1.830 ms |
| Pausa até o worker deixar a vaga | 12,26 ms |
| Retorno do comando de retomada | 4,62 ms |
| Retomada até observar progresso novamente | 1.765 ms |
| Encerramento da fila em atividade | 52,29 ms |
| Publicação local de arquivo de 128 MiB | 1,04 ms |
| Prioridade até conseguir vaga, fila de 50 | 50,37 ms |

A última medida vem de `priority_under_global_limit_with_50_tasks`. As demais são amostras únicas de uma sonda temporária em uma cópia da suíte original. A sonda usou a mídia gerada por `fixture(true)` com limitação local, pausou após ao menos 262.144 bytes e observou progresso a cada 50 ms. A publicação mediu somente `library::publish` entre pastas no mesmo volume, após gravar e sincronizar o arquivo. Não mede uma cópia entre volumes. O tempo de encerramento da fila exclui o fechamento da janela. A sonda não integra o repositório.

## Testes novos e diagnóstico

A suíte usa perfis descartáveis e o agendador real com transferência simulada. O bloqueio de criação de `queue.tmp` provoca erro de E/S real. Dois testes Windows exercitam também o bloqueio de escrita no temporário e de substituição de `queue.json`. As barreiras pertencem à instância da fila e desaparecem do build de produção. O caso PERSIST-15 simula a conclusão concorrente de outro worker depois da captura do estado.

| Caso | Comportamento verificado | Resultado anterior à correção |
|---|---|---|
| 01 / 02 / 03 | Retomada, retomada geral e nova tentativa rejeitadas | Falharam. O agendador reservou 1, 2 e 1 vagas, respectivamente |
| 04 / 05 | Preservação de parcial após remoção rejeitada, pausada ou ativa | Falharam. O parcial desapareceu |
| 06 / 07 | Pausa individual e geral com falha de escrita | Passaram |
| 08 / 09 | Encerramento e nova persistência depois da recuperação | Passaram |
| 10 | Preservação do JSON com dois bloqueios nativos do Windows | Ambos passaram |
| 11 | Retomar e pausar concorrentemente | Passou |
| 12 | Reabertura depois de remoção rejeitada | Falhou. O registro foi restaurado sem o parcial |
| 13 | Privacidade e limpeza após falha | Passou |
| 14 | Consultar a fila depois do comando de pausa | Controle passou. O caminho com erro omitiu `list_downloads` |
| 15 | Conclusão concorrente durante gravação de outro controle | Passou |

PERSIST-14 executa as funções reais `control`, `sync` e `refresh` extraídas pelo compilador TypeScript. O IPC e a renderização são simulados. Este teste não abre uma WebView. Se essas funções forem movidas ou passarem a depender de novas variáveis externas, atualizar a montagem do teste.

Dez repetições dos 15 testes Rust com quatro threads reproduziram os mesmos seis casos vermelhos. O controle positivo e a regressão da interface elevam a suíte Node a 22 testes, com 21 aprovações e uma falha. Nenhum teste novo foi ignorado ou marcado para esperar uma falha.

## Verificação após incluir os testes

- Rustfmt e Clippy com `-D warnings` passaram.
- A execução completa do Rust registrou 81 aprovações e 7 falhas em 88 testes. As seis regressões da tabela são esperadas no código original.
- O sétimo caso, `engine::tests::clip_with_subtitles_and_empty_language`, excedeu o limite em `engine/tests.rs:108` durante a execução completa. Houve outras execuções de teste na máquina em paralelo, sem causa demonstrada para o timeout. O mesmo teste passou em três repetições isoladas com os limites originais, em 6,58 s, 6,95 s e 6,62 s. Ao validar a correção, repetir a suíte sem carga concorrente.
- Não houve alteração das regras de produção. Os pontos de sincronização e a transferência simulada só são compilados em `cfg(test)`. A falha de sincronização física de um arquivo não foi injetada, pois o fluxo atual de gravação da fila usa `fs::write` e `fs::rename` sem uma chamada de sincronização separada.

## Reprodução

Executar na raiz do checkout preparado para desenvolvimento, com as dependências locais do frontend e do Rust. A suíte completa requer também os auxiliares do projeto. A fase de testes de regressão deixa o comando de testes com saída diferente de zero até a implementação das correções.

```powershell
npm.cmd test
cargo test --release --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol persistence_tests -- --test-threads=1
cargo test --release --locked --manifest-path src-tauri/Cargo.toml --features custom-protocol -- --include-ignored --nocapture --test-threads=1
```
