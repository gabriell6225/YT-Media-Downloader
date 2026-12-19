# Prompt para análise de desempenho da v0.9.10

Copie o texto abaixo para o modelo escolhido. Substitua os campos entre colchetes e cole as medições obtidas em **⋮ → Detalhes → Copiar diagnóstico sem dados pessoais** depois que a transferência começar. Use uma tarefa comum, pois o modo incógnito não registra medições. Se houver falha, informe a etapa e o tipo de erro sem dados pessoais. Não envie o arquivo de histórico.

---

Atue como especialista em desempenho de aplicações Windows, Rust, Tauri 2, yt-dlp, Deno e FFmpeg. Investigue por que um vídeo que aguardava na fila podia permanecer de 30 a 45 segundos em “Analisando link” após receber prioridade na v0.6.5, inclusive com o limite global desligado. Avalie o comportamento medido na v0.9.10. Quero localizar o gargalo antes de propor novas mudanças.

Contexto do teste

- Windows e hardware [versão, CPU, RAM e SSD ou HD]
- Conexão [Wi-Fi ou cabo, velocidade aproximada e se usa VPN]
- Aplicativo [versão, quantidade de itens na fila, ativos e limite configurado]
- Mídia [vídeo ou áudio, formato e qualidade, sem identificar o conteúdo]
- Comportamento [fase em que demorou, tempo de relógio do clique até progresso, se algum download parou, se a janela respondeu]
- Medições [cole blocos separados e identificados como A, B, C ou D]

A é um item distante que estava “Na fila”, com quatro transferências ativas e sem limite. B é um item “Preparado” nas mesmas condições. C repete A com limite global de 1 Mbps. D é um download individual com a fila livre. Se possível, use pelo menos três amostras por cenário, distinga a primeira abertura e repetições, use vídeos autorizados comparáveis e destinos sem arquivos anteriores. Se só houver uma medição, analise-a como indício e identifique as lacunas.

Compare com a amostra histórica da v0.7.0, que levou 9967 ms da prioridade ao primeiro progresso, com 4366 ms de espera pela análise e 4743 ms entre os formatos e o primeiro progresso. É uma referência individual. Compare o cenário A com outro em que abri o menu do item distante e esperei a preparação antes de priorizar. Separe por origem da análise, pelo indicador de preparação anterior à prioridade e por ativação de metadados.

Interpretação das métricas em ms

- A consulta é dividida em abertura do processo, execução até a saída e interpretação do JSON. Não atribua todo o tempo de execução à rede.
- A espera anunciada pela fonte é indicada pelo yt-dlp. Os novos pedidos de túnel de mídia após os formatos incluem a resolução de endereço e o TCP. A primeira resposta criptografada pode pertencer à negociação TLS. Uma conexão reutilizada ou iniciada antes do marco pode não aparecer. Trate os tempos como sobrepostos e separe as novas extrações detectadas.
- Compare os tempos de um álbum em MP4 144p sem limite com as medições de prioridade em blocos separados.

- A prioridade começa quando o backend recebe o comando. Os tempos até análise pronta, vaga e primeiro progresso são acumulados a partir desse instante. Subtraia marcos para calcular intervalos. “Prioridade até agora” indica uma espera em curso.
- A duração da consulta separada inclui o processo de análise. A consulta pode ter começado antes do clique. A idade do cache não é latência. Não some esses valores aos marcos acumulados.
- A partir da vaga, os tempos até abrir o processo, obter os formatos (evento before_dl) e receber o primeiro progresso são cumulativos. before_dl indica que a seleção já ocorreu. O primeiro progresso é um evento do yt-dlp com bytes positivos e pode divergir do primeiro byte na rede, especialmente em uma retomada.
- Se houve renovação após falha, a janela inclui uma nova tentativa. Separe essas amostras. Um campo ausente é desconhecido. O tempo do comando --version no GitHub Actions mede abertura e saída do utilitário em outra máquina.
- As metas experimentais são de 1 a 3 segundos para um item preparado e 3 a 10 segundos para um item sem análise prévia. Compare usando o tempo total da prioridade ao primeiro progresso. A troca de peso de um download já ativo é um caso diferente.

Entregue uma tabela por cenário com número de amostras, mediana, mínimo e máximo. Separe a espera pela análise, a liberação da vaga, a inicialização, a seleção de formatos e o intervalo até o primeiro progresso. Explique divergências com o cronômetro, identifique a etapa dominante, diferencie fatos e hipóteses e indique a confiança. Não atribua a demora ao limitador, ao antivírus, à rede ou ao Deno sem evidência. Não invente dados ou resultados de testes.

Se tiver acesso ao repositório, revise a branch candidate/v0.9.10, especialmente src-tauri/src/engine.rs, engine/prepare.rs, engine/bandwidth.rs dentro de src-tauri/src, preview.rs, media.rs e src/diagnostics.ts. Verifique concorrência, consultas duplicadas, expiração, cancelamento, tentativas, latência de rede e leitura dos eventos. Para cada recomendação, cite evidências, arquivo e função quando verificáveis, impacto esperado, risco e teste de confirmação. Se faltar evidência, proponha a menor medição adicional que diferencie as duas causas mais prováveis.

Faça apenas análise e proponha até três ações em ordem de prioridade. Preserve a interface atual, o teto global, a retomada dos parciais e a privacidade. Não altere arquivos, configurações ou proteções do Windows. Não solicite cookies, credenciais, URLs assinadas nem o histórico da fila.
