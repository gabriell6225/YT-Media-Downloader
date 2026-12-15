# Homologação manual da v0.6.0 no Windows x64

Registre a versão do Windows, a escala de tela e o resultado de cada item. Use mídia autorizada. Para falhas, inclua passos, resultado esperado e observado, captura e mensagem de Detalhes. Oculte dados pessoais.

## Novidades da candidata

- [ ] Atualize a v0.5.0 sem apagar os dados. Com um limite anterior de 1024 KiB/s, confira em Rede o valor equivalente de 8,388608 Mbps. Verifique a fila e o histórico antigos.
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

- [ ] Na v0.5.0, anote pasta, formato, qualidade e limite. Deixe um item concluído e pause outro com progresso. Feche o app.
- [ ] Confira o SHA-256, instale a candidata por cima da v0.5.0 sem apagar os dados, marque o atalho e abra pelo instalador. Verifique se Concluir responde.
- [ ] Confira as preferências importadas, o histórico e o item pausado. Retome e verifique o arquivo. A retomada parcial depende do servidor.
- [ ] Em Configurações, alterne entre as cinco categorias. Teste Escape, continuar editando, cancelar, restaurar e salvar. Reabra o app para conferir a persistência.
- [ ] Selecione duas pastas e limite global de 1 Mbps. Confira os destinos de áudio e vídeo. Altere a pasta de uma única tarefa e confira se a próxima mantém o padrão.
- [ ] Em Simples, confira a miniatura e as resoluções. Teste uma playlist pequena. Em Avançado, escolha um vídeo individual e compare duas faixas da mesma resolução com FPS ou codecs diferentes, se disponíveis.
- [ ] Compare o idioma, o ID de áudio, o contêiner disponível e o indicador de tamanho. Se houver VP9 e AAC, confira a combinação em MKV. Verifique os codecs e as faixas no reprodutor.
- [ ] Em Só vídeo, confirme a ausência de áudio. No YouTube Music, confirme que não aparece opção de vídeo. Teste Original e uma conversão para MP3.
- [ ] Espere mais de dois minutos antes de iniciar uma seleção avançada e atualize a análise. Troque o link e confira se as faixas antigas sumiram.
- [ ] Feche durante uma transferência avançada, confira o encerramento dos processos, reabra e retome. Teste Remover da lista e Enviar à Lixeira com arquivos de teste distintos.
