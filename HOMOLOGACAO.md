# Homologação manual no Windows x64

## Transição 0.9.10 → 1.0.0

- [ ] Use um perfil de teste ou máquina de QA, não a instalação de uso diário. Confira commit, nome, versão e SHA-256 dos pacotes.
- [ ] No instalador real da 0.9.10, prepare uma tarefa concluída, uma tarefa pausada com dados parciais e preferências fáceis de reconhecer. Guarde evidências da fila e dos arquivos.
- [ ] Atualize com o instalador da 1.0.0 e confirme versão, histórico, preferências e mídia concluída. Retome o parcial, confira o arquivo final e valide a reprodução.
- [ ] Teste também a instalação limpa, atalhos, edição portátil e desinstalação sem apagar a mídia de teste.
- [ ] Mantenha separado o smoke test do CI: ele usa um cliente de QA de versão inferior e fila vazia; não substitui a migração de uma instalação real da 0.9.10.

## Revisão da v0.9.10 · #16

- [ ] Conferir commit, Actions e SHA-256. Testar atalho, abertura, encerramento, atualização e desinstalação em ambiente descartável. Registrar tamanho e tempos.
- [ ] Em uma cópia isolada, verificar que só o cliente RC lê o manifesto de teste. Rejeitar troca de versão, chave e bytes alterados. Verificar que o executável final ignora o manifesto local.
- [ ] Priorizar com a fila cheia, pausar, fechar, retomar, validar conversão e conferir os parciais. Verificar que privados não voltam ao reabrir nem aparecem em estatísticas.
- [ ] Conferir pendências em DISTRIBUICAO.md antes de abrir o repositório. Registrar evidências sem segredos.

## Atualizações

- [ ] Abra Configurações → Atualizações. Confira as versões e desative a verificação automática. Reinicie, confira a preferência e consulte manualmente.
- [ ] Instale o yt-dlp oficial com a fila em uso. Confira que a troca espera a liberação. Reinicie, teste a análise e um download, depois restaure a versão incluída.
- [ ] Em uma cópia portátil de teste fechada, danifique um byte do ZIP salvo em Data/Updates. Reabra e confirme a recuperação. Não toque nos arquivos da instalação de uso pessoal.
- [ ] Use uma cópia isolada da pasta portátil com qa-client.exe no lugar do executável e Data/Updates contendo latest.json e o instalador como update.exe. Confira a oferta, notas e adiamento. Verifique o pacote, altere um byte da cópia e confirme a rejeição. A edição portátil não executa o instalador.
- [ ] No Windows descartável execute a atualização NSIS e verifique o executável final, a fila e as preferências preservadas.

## Recursos da v0.9.7

- [ ] Em Novo download teste Simples e Avançado, campos e alças. Rejeite valores inválidos, intervalos invertidos, vazios e fora da duração. Confira a duração e a identificação do trecho na fila.
- [ ] Baixe trechos autorizados de áudio e vídeo com os dois métodos. Compare duração e início das faixas pelo FFprobe. Confira a reprodução, capa, nomes de arquivo e preservação de trechos diferentes.
- [ ] Agende um trecho, reabra, inicie agora, pause e retome. Confira prioridade e teto global. Verifique que o arquivo inteiro não foi publicado.
- [ ] Confira legendas SRT e VTT nos modos Preciso e Rápido. Teste falas nas bordas e trechos sem falas. Verifique capa e sincronização do MKV 144p de 16:15 até 19:49 com metadados. Confira a restrição do modo Original e baixe uma mídia sem marcar recorte.

## Recursos da v0.9.6

- [ ] Agende um item e um lote. Edite um horário, cancele outro, confira Pausados e inicie agora. Faça um agendamento vencer com o app fechado e confirme a entrada na fila ao reabrir. Verifique a ausência de itens incógnitos após reiniciar.
- [ ] Confira as vagas e o teto global com tarefas vencendo juntas. Verifique notificações ao concluir o lote.
- [ ] Para testar sem desligar a máquina, defina YTM_SIMULATE_SHUTDOWN=1 somente no processo de teste antes de abrir o portátil. Verifique “Simulação ativa”. Cancele durante a contagem, adicione uma nova tarefa e teste falha, pausa e conversão. A opção deve iniciar desligada a cada abertura.
- [ ] Aguarde o fim dos 60 segundos em simulação e confira que o app continua aberto. Não execute o desligamento real na máquina de uso diário.

## Recursos da v0.9.5

- [ ] Compare o cartão e Detalhes para links indisponíveis e falhas desconhecidas. Verifique a ocultação de dados e a continuidade do lote.
- [ ] Baixe uma faixa autorizada como Original e Original otimizado. Compare codec e a sequência de SHA-256 com `ffprobe -select_streams a:0 -show_packets -show_data_hash sha256 -show_entries packet=data_hash arquivo`. Repita com os metadados desligados.
- [ ] Em um álbum com pelo menos 12 faixas confira nome, artista, participação, ordem, ano, capa, duração e números de disco conhecidos. Compare as tags do FFprobe com a biblioteca após a indexação e com a reprodução direta. Registre separadamente campos ausentes ou não reconhecidos.
- [ ] Guarde capturas do Media Player, resultados do CI, hashes dos binários e relatórios locais. Não envie músicas ao repositório.

## Regressão da v0.9.0

- [ ] Em Downloads, monte um padrão com posição, artista, título e álbum. Confira o exemplo, uma posição desmarcada, a extensão, uma cópia e a retomada após reiniciar.
- [ ] Compare legendas manuais e automáticas na prévia. Faça um teste em SRT e outro em VTT. Peça um código inexistente em lote e confira o aviso e o vídeo.
- [ ] Ligue as sugestões em Geral. Copie um link, ignore, repita e teste no incógnito. Confirme que a fila só muda depois de revisar e confirmar.
- [ ] Em Aparência, teste as cores com Tab e confira os estados da fila. Descarte, salve, reabra e restaure o visual.
- [ ] Em Estatísticas, confira períodos, falhas, novas tentativas e exclusão de itens incógnitos. Zere os totais e confira que os arquivos e a fila continuam presentes.

## Regressão da v0.8.0

- [ ] Extraia a versão portátil e confira o isolamento da instalação. Pause uma tarefa, feche, mova a pasta inteira e retome. Confira os caminhos em Data e Downloads.
- [ ] Ative notificações em Geral. Verifique sucesso, falha, um resumo por lote, privacidade, opção desligada e permissão negada. Repita com o app instalado. Para os futuros portes, validar permissões e entrega no macOS e com o serviço de notificações do Linux.
- [ ] Teste um item repetido, uma qualidade diferente e um lote misto. Cancele, depois pule repetidos e por fim salve cópias. Confira o arquivo original e o parcial. Repita após limpar concluídos.
- [ ] Em Downloads, compare pasta única, playlist, artista e álbum. Use múltiplas playlists, caracteres especiais e uma faixa sem álbum. Confira Abrir pasta e Enviar à Lixeira com cópias de teste.

Registre a versão do Windows, a escala de tela e o resultado de cada item. Use mídia autorizada. Para falhas, inclua passos, resultado esperado e observado, captura e mensagem de Detalhes. Oculte dados pessoais.

## Preparação durante a seleção e na fila

- [ ] Atualize a v0.7.5 conforme a seção de instalação. Repita o álbum de referência em MP4 144p, sem limite de banda, com quatro simultâneos, usando uma pasta nova. Confira a transição rápida entre faixas e a ordem de início.
- [ ] Em uma playlist de 50 itens, desmarque todos, marque alguns vídeos, altere a qualidade do último e aguarde alguns segundos. Nada deve aparecer na fila ou na pasta antes de confirmar. Teste voltar e cancelar. Repita com links colados e arquivo .txt.
- [ ] Confirme a seleção durante uma consulta. Depois do primeiro progresso, abra Detalhes e confira a origem da análise. Uma consulta já disponível na seleção pode aparecer como “Seleção do lote”.
- [ ] Abra o menu de um vídeo distante e feche sem priorizá-lo. Confira se os quatro downloads atuais continuam. Aguarde o estado “Preparado”, priorize o vídeo e procure “Análise pronta antes da prioridade”. O último da fila não é automaticamente escolhido só por ser o último.
- [ ] Compare a espera da fonte quando presente, o pedido de conexão, a resolução DNS e o TCP. A resposta criptografada pode ser a negociação TLS. Não some intervalos sobrepostos. Copie apenas as medições, sem títulos, URLs ou caminhos.
- [ ] Repita no modo incógnito. Não deve haver preparação automática de itens privados nem diagnóstico disponível.

## Prioridade e tempo de início na v0.9.10

- [ ] Antes de atualizar a v0.7.5, siga a seção de instalação abaixo. Confira se a fila, os destinos e as preferências sobreviveram à atualização.
- [ ] **Primeiro reproduza sem limite global.** Deixe o campo em branco e escolha quatro simultâneos. Adicione 50 vídeos autorizados. Aguarde quatro recebendo dados. Confira que preparar vídeos não aumenta o contador de transferências.
- [ ] **Cenário A.** Priorize um vídeo distante com o estado “Na fila”. Cronometre do clique ao primeiro progresso. Durante “Consultando YouTube”, verifique se os quatro continuam. Quando ficar pronto, confira a troca de uma vaga e a preservação dos parciais.
- [ ] **Cenário B.** Repita com outro vídeo marcado “Preparado”. Compare os tempos. Priorize também um que já está em consulta. Confira se o app continua respondendo ao trocar a prioridade.
- [ ] **Cenários C e D.** Repita A com 1 Mbps. Depois, com a fila livre e sem limite, inicie um download individual. Use destinos sem cópias anteriores.
- [ ] Em cada teste, abra ⋮ → Detalhes depois de começar a receber a mídia e pressione **Copiar diagnóstico sem dados pessoais**. Cole no Bloco de Notas com a letra do cenário. Confira que não há títulos, URLs ou caminhos. Guarde também o tempo do cronômetro. Se possível, faça três repetições de cada cenário. Use o [prompt de análise](PROMPT-DESEMPENHO.md).
- [ ] Com o modo incógnito, confirme que não aparece o botão de cópia. Pause ou remova um item em consulta e verifique que ele não inicia sozinho. Feche e reabra o app durante uma consulta.
- [ ] Com um link indisponível longe do início da fila, verifique que uma análise prioritária com falha não interrompe os downloads saudáveis.

## Regressão da fila

- [ ] Configure 1 Mbps e quatro downloads simultâneos. Adicione 50 vídeos grandes autorizados. Aguarde quatro transferências com progresso e mantenha os demais na fila.
- [ ] Priorize um dos quatro ativos. Confira o marcador e o topo da lista. Verifique que nenhum deles voltou para a análise. Role a lista, abra Detalhes e verifique se a janela continua respondendo.
- [ ] Priorize um vídeo que ainda aguarda. Confira se um ativo comum volta à fila e o escolhido ocupa a vaga. A montagem final é protegida. Não deve haver cinco transferências de mídia simultâneas.
- [ ] Alterne a prioridade várias vezes, remova a prioridade e confira se os parciais ainda podem ser retomados. Pause, feche e reabra. Confira o histórico e as tarefas em espera.
- [ ] Com uma lista grande (até 300 itens), role até o fim, busque um título, troque de filtro e volte a Todos. Confira os menus e as miniaturas.
- [ ] Cole um link individual válido e abra Novo download imediatamente. Repita esperando alguns segundos antes de abrir. Depois do início de cada download, anote em Detalhes o tempo até o primeiro progresso e se houve reutilização da análise. Repita com um item que aguardou na fila e com um privado, que não deve exibir os tempos.
- [ ] Se a janela travar, anote por quantos segundos, se priorizou um ativo ou um item em espera, quantos estavam baixando, quantos aguardavam e a banda configurada.

## Rede, metadados e privacidade

- [ ] Em Configurações → Rede, salve 1 Mbps e quatro simultâneos. Baixe quatro mídias grandes autorizadas. Após estabilizar, confira cerca de 31,25 kB/s por tarefa e 125 kB/s somados, considerando oscilações e tráfego auxiliar.
- [ ] Com a fila cheia, priorize um quinto item. Confira o topo da lista, a liberação de vaga e as cotas de aproximadamente 50 kB/s para o prioritário e 25 kB/s para cada outro. Verifique a retomada do item deslocado.
- [ ] Remova a prioridade, pause dois vídeos, depois altere a banda com downloads em andamento. Deixe o limite em branco e confira se a restrição desaparece.
- [ ] Em Downloads, ative os metadados e baixe uma música com artista, álbum e capa disponíveis. Confira o arquivo no reprodutor. Repita com a opção desligada em outra pasta. Verifique Original e WebM.
- [ ] Ative o modo incógnito, conclua uma mídia e pause outra. Desative o modo, faça um download normal e feche o aplicativo. Confira que a fila restaurada contém somente itens normais e que o arquivo privado concluído continua em disco.
- [ ] Teste Limpar concluídos. Primeiro cancele. Depois confirme e reinicie. Verifique que o histórico de concluídos foi limpo, que os arquivos continuam no disco e que as demais tarefas permanecem na fila.

## Playlists e lotes

- [ ] Cole o link de uma playlist com o parâmetro si. Confira títulos e miniaturas. Cancele e confirme que a fila ficou intacta.
- [ ] Selecione dois vídeos, aplique 720p aos dois e mude apenas o segundo para 480p. Inicie e confira as duas tarefas e as resoluções produzidas, respeitando a disponibilidade da fonte.
- [ ] Teste Todos, navegação com mais de 40 itens, itens indisponíveis e mudança de formato. Pause só um vídeo, feche e retome após reabrir.
- [ ] Cole links em várias linhas na barra principal. Importe um .txt UTF-8 do Bloco de Notas com links de vídeo, YouTube Music, playlist, duplicatas e endereço inválido. Confira os avisos e a restrição de áudio.
- [ ] Confira as pastas por tipo, depois escolha uma pasta única para o lote. Confira o limite global no lote.
- [ ] Tente adicionar um lote com item já ativo. Confira que nenhuma outra tarefa do lote foi adicionada. Desmarque o duplicado e tente novamente.

## Instalação e regressão

- [ ] Na v0.7.5, anote pasta, formato, qualidade e limite. Deixe um item concluído e pause outro com progresso. Feche o app.
- [ ] Confira o SHA-256, instale a candidata por cima da v0.7.5 sem apagar os dados, marque o atalho e abra pelo instalador. Verifique se Concluir responde.
- [ ] Confira as preferências importadas, o histórico e o item pausado. Retome e verifique o arquivo. A retomada parcial depende do servidor.
- [ ] Em Configurações, alterne entre as cinco categorias. Teste Escape, continuar editando, cancelar, restaurar e salvar. Reabra o app para conferir a persistência.
- [ ] Selecione duas pastas e limite global de 1 Mbps. Confira os destinos de áudio e vídeo. Altere a pasta de uma única tarefa e confira se a próxima mantém o padrão.
- [ ] Em Simples, confira a miniatura e as resoluções. Teste uma playlist pequena. Em Avançado, escolha um vídeo individual e compare duas faixas da mesma resolução com FPS ou codecs diferentes, se disponíveis.
- [ ] Compare o idioma, o ID de áudio, o contêiner disponível e o indicador de tamanho. Se houver VP9 e AAC, confira a combinação em MKV. Verifique os codecs e as faixas no reprodutor.
- [ ] Em Só vídeo, confirme a ausência de áudio. No YouTube Music, confirme que não aparece opção de vídeo. Teste Original e uma conversão para MP3.
- [ ] Espere mais de dois minutos antes de iniciar uma seleção avançada e atualize a análise. Troque o link e confira se as faixas antigas sumiram.
- [ ] Feche durante uma transferência avançada, confira o encerramento dos processos, reabra e retome. Teste Remover da lista e Enviar à Lixeira com arquivos de teste distintos.
