# YT-Media-Downloader 0.6.5

**Candidata à homologação manual.** Aplicativo para Windows 10/11 x64 com interface TypeScript, Tauri 2 e backend em Rust. O instalador NSIS inclui yt-dlp, Deno, FFmpeg e FFprobe. Precisa do [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), normalmente presente no Windows atualizado. O pacote não tem assinatura de editor.

## Desempenho na v0.6.5

- Ao inserir um link completo de vídeo na barra principal, o aplicativo já consulta o YouTube. Abrir Novo download aproveita a consulta em andamento. O download só começa após confirmação.
- Com a fila ocupada, o aplicativo pode consultar os formatos dos próximos dois vídeos em espera, um por vez. A preparação automática ignora itens em modo incógnito. Assim como a prévia, essas consultas ficam fora do limite de transferência de mídia.
- As análises ficam em memória. A prévia e a preparação da fila reutilizam até seis resultados cada por até dois minutos. Se a preparação falhar ou o resultado expirar, o download faz a consulta normal ao iniciar.
- O controle da fila roda fora da thread da janela. O aplicativo aplica a prioridade e salva a alteração em segundo plano. A lista atualiza só os cartões alterados e, acima de 40 itens, mantém na tela apenas os cartões visíveis e os próximos da área de rolagem.
- Em Detalhes, confira o tempo do início da tarefa até o primeiro progresso informado pelo yt-dlp e se a análise foi reutilizada. Esse tempo exclui a espera na fila e a prévia anterior. A medição não é feita em tarefas privadas.

## Rede, prioridade e privacidade

- Em Configurações → Rede, ajuste o limite global em Mbps e escolha entre uma e quatro transferências simultâneas. O padrão é duas. Em branco, a velocidade fica livre. As alterações atingem a fila em andamento. O valor antigo em KiB/s é convertido para a velocidade global equivalente. Os limites antigos por item deixam de valer.
- Com 1 Mbps e quatro downloads recebendo dados, a cota de cada um é 0,25 Mbps (31,25 kB/s). Priorizar no menu de um item dá peso dois ao escolhido. Com quatro ativos, ele recebe 0,4 Mbps e cada outro recebe 0,2 Mbps. A velocidade efetiva depende da rede, do servidor e do processamento.
- O item prioritário vai para o topo. Se não houver vaga, o aplicativo devolve à fila uma transferência comum com menos progresso e preserva seus arquivos parciais. Não interrompe a montagem final. Só uma prioridade fica ativa. Para desfazer, use Remover prioridade. Sem limite global, o aplicativo prioriza a ordem e não restringe a banda dos demais.
- O backend Rust usa uma conexão local temporária em 127.0.0.1 por processo de download. O yt-dlp usa CONNECT para HTTPS nos domínios permitidos. O Rust controla a entrega de bytes criptografados sem abrir o TLS. Conexões da mesma tarefa compartilham uma cota. O limite se aplica às transferências da fila, não à consulta inicial de links, à interface ou a outros aplicativos. Cabeçalhos, buffers e médias do sistema podem causar diferenças instantâneas.
- Em Configurações → Downloads, ative a inclusão de metadados em novos arquivos. O yt-dlp usa o que a fonte fornecer, inclusive artista, álbum e miniatura quando o formato aceita. Em WebM a opção inclui apenas texto. Original não recebe alterações. Desativar evita adicionar metadados, mas não apaga dados presentes na própria fonte nem em arquivos já baixados.
- O ícone de chapéu e óculos ativa o modo incógnito para novas tarefas, inclusive em lote. Elas aparecem nesta sessão, sem entrar no histórico persistente da fila. Ao fechar normalmente, o app descarta tarefas privadas incompletas e seus temporários. Arquivos concluídos e respectivos metadados permanecem no disco. O modo não oferece anonimato de rede. O sistema, o WebView e interrupções inesperadas ainda podem deixar vestígios.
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

## Uso

Baixe o artefato de uma execução bem-sucedida do [GitHub Actions](https://github.com/gabriell6225/YT-Media-Downloader/actions/workflows/windows.yml). Extraia o ZIP e compare o resultado de `Get-FileHash ./*.exe -Algorithm SHA256` com `SHA256SUMS.txt`. Execute o instalador e abra o aplicativo pelo menu Iniciar. Cole o link, selecione o formato e a qualidade e inicie o download. Use apenas conteúdo que tenha autorização para baixar.

- A pasta padrão começa em Downloads. Altere em Configurações ou escolha outro destino só para a próxima tarefa.
- Após inserir o link em Novo download, confira a miniatura, a duração e as resoluções disponíveis para MP4, WebM e MKV. Em playlists ou se a prévia falhar, a resolução selecionada é o máximo desejado. A análise mais recente de um vídeo pode ser reutilizada por até 120 segundos na memória do processo. A velocidade da consulta depende do YouTube, da rede e das ferramentas locais.
- Links de music.youtube.com ficam restritos a MP3, AAC (.m4a), Opus (.opus), OGG Vorbis (.ogg) ou Original (faixa nativa sem conversão). A taxa é um alvo de conversão. Se a faixa já estiver no codec de destino, o yt-dlp pode reaproveitá-la.
- Remover da lista preserva a mídia concluída. Enviar à Lixeira pede confirmação e abrange os arquivos associados ao item, inclusive uma playlist. Confira os caminhos antes de confirmar.
- Um link de vídeo com o parâmetro list baixa apenas o vídeo. Para baixar toda a lista, use o endereço youtube.com/playlist?list=... . Somente tarefas de playlist antigas mantêm o comportamento de uma linha para toda a lista.
- A fila executa até quatro tarefas por vez. Pausar interrompe a árvore de processos. Retomar usa o suporte do yt-dlp a arquivos parciais, que depende do servidor e da fase da transferência. A conversão pode reiniciar.
- Ao fechar normalmente, o aplicativo interrompe as transferências e guarda fila, histórico e preferências localmente. Os downloads interrompidos voltam pausados. Não exclua as pastas .yt-media-* de trabalhos pendentes. A versão 0.2.0 não registrava o histórico em disco. Arquivos concluídos nela continuam na pasta original, fora da nova lista.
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


## Distribuição

A aplicação usa GPL-3.0-only. Consulte [LICENSE](LICENSE). Os utilitários independentes mantêm suas licenças em [licenses](licenses/ThirdParty.txt). A distribuição usa yt-dlp 2026.12.06, Deno 2.9.9 e FFmpeg/FFprobe n9.1-34-g0cad0744d7 compartilhados. Antes de redistribuir os binários, confira as obrigações de disponibilização dos fontes correspondentes e das licenças de terceiros.

A automação do Windows verifica os arquivos instalados e o início do processo. A homologação exige que o proprietário confirme o funcionamento da interface, a escolha de conteúdo autorizado, a reprodução dos arquivos e o comportamento da instalação no Windows de destino. O teste externo usa [Big Buck Bunny](https://www.youtube.com/watch?v=aqz-KE-bpKQ) da Blender Foundation (CC BY 3.0) e não publica a mídia.
