# YT-Media-Downloader 0.2.0

**Candidata à homologação manual.** Aplicativo para Windows 10/11 x64 com interface TypeScript, Tauri 2 e backend em Rust. O instalador NSIS inclui yt-dlp, Deno, FFmpeg e FFprobe. Precisa do [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), normalmente presente no Windows atualizado. O pacote não tem assinatura de editor.

## Uso

Baixe o artefato de uma execução bem-sucedida do [GitHub Actions](https://github.com/gabriell6225/YT-Media-Downloader/actions/workflows/windows.yml). Extraia o ZIP e compare o resultado de `Get-FileHash ./*.exe -Algorithm SHA256` com `SHA256SUMS.txt`. Execute o instalador e abra o aplicativo pelo menu Iniciar. Cole o link, selecione o formato e a qualidade e inicie o download. Use apenas conteúdo que tenha autorização para baixar.

- Os arquivos são salvos na pasta Downloads do Windows. Remover um item da lista mantém os arquivos já finalizados.
- MP3 usa 128, 192 ou 320 kbps. O FFmpeg converte o áudio. Para MP4 e WebM, a resolução selecionada é um teto, de 480p a 2160p. São escolhidas faixas compatíveis que o FFmpeg combina quando necessário. A seleção pode falhar se a origem não oferecer o formato solicitado.
- Um link de vídeo com o parâmetro list baixa apenas o vídeo. Para baixar toda a lista, use o endereço youtube.com/playlist?list=... . Cada playlist ocupa uma linha e mostra o item em execução. O progresso é por fluxo de mídia e pode recomeçar quando o áudio ou o próximo vídeo começar.
- A fila executa até duas tarefas por vez. Pausar interrompe a árvore de processos. Retomar usa o suporte do yt-dlp a arquivos parciais, que depende do servidor e da fase da transferência. A conversão pode reiniciar.
- As preferências ficam salvas. A fila dura uma sessão. Fechar o aplicativo cancela os downloads em curso e limpa os temporários dessa sessão. Minimize a janela para continuar baixando.
- A aba Falhas permite repetir uma tentativa. Abra Detalhes para consultar a mensagem ou o último arquivo. Não há importação de cookies, autenticação ou suporte a DRM.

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
| list_downloads | nenhuma | lista de Media ordenada da mais nova à mais antiga |
| control_download | id e action (pause, resume ou remove) | sucesso ou erro |

Com id nulo, pause e resume agem em lote. A remoção exige ID. A interface consulta a lista a cada 500 ms enquanto há tarefas ativas. O Rust valida links e opções, cria os argumentos sem shell e acompanha o processo até detectar o arquivo final. O Windows Job Object encerra processos filhos. Nenhuma rota IPC permite enviar caminhos de executáveis ou argumentos arbitrários.

## Testes

```powershell
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo check --locked --manifest-path src-tauri/Cargo.toml --release --all-targets
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --release --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml --release -- --include-ignored
```

O teste de integração usa as ferramentas locais para gerar amostras, controlar a fila, converter para MP3, selecionar MP4/WebM e verificar a preservação de arquivos existentes. O carregamento de mídia local por fixture só existe na compilação de teste. A execução com fixtures não verifica o acesso ao YouTube. Mudanças no serviço podem requerer atualização das ferramentas.


## Distribuição

A aplicação usa GPL-3.0-only. Consulte [LICENSE](LICENSE). Os utilitários independentes mantêm suas licenças em [licenses](licenses/ThirdParty.txt). A distribuição usa yt-dlp 2026.12.06, Deno 2.9.9 e FFmpeg/FFprobe n9.1-34-g0cad0744d7 compartilhados. Antes de redistribuir os binários, confira as obrigações de disponibilização dos fontes correspondentes e das licenças de terceiros.

A automação do Windows verifica os arquivos instalados e o início do processo. A homologação exige que o proprietário confirme o funcionamento da interface, a escolha de conteúdo autorizado, a reprodução dos arquivos e o comportamento da instalação no Windows de destino. O teste externo usa [Big Buck Bunny](https://www.youtube.com/watch?v=aqz-KE-bpKQ) da Blender Foundation (CC BY 3.0) e não publica a mídia.
