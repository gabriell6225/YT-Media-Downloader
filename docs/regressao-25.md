# Regressão #25: privacidade e versão no Windows

Use uma cópia de teste vazia, sem misturar a fila pessoal. O modo incógnito não apaga os arquivos que a pessoa concluiu e escolheu salvar.

* Durante a transferência, os parciais privados ficam na área de trabalho do **perfil do app** (`private-work-v1`), no diretório `Data` da cópia portátil ou nos dados locais da instalação. Esse volume precisa de espaço para a transferência. O destino escolhido recebe a mídia final. Parciais comuns continuam junto do destino para permitir a retomada.
* Cada temporário privado recebe nome aleatório, marca fixa de propriedade e trava de processo. Nenhum título, URL ou destino é gravado como instrução de limpeza. A marca só é removida depois de remover os temporários. Não há varredura de Downloads, de arquivos `.part` soltos ou das pastas antigas `.yt-media-*`: resíduos de versões antigas não podem ser apagados automaticamente sem risco para downloads comuns.
* A recuperação ocorre na abertura, inclusive sem histórico. Se um arquivo continuar bloqueado, o aplicativo mostra um aviso sem identificar a mídia e tenta novamente; um processo vivo conserva sua trava. Isso é remoção normal de arquivos, não apagamento forense.

### Como repetir a homologação

1. Na edição portátil, use um vídeo autorizado com limite de 1 Mbps. Após a gravação dos primeiros bytes, teste cada saída com uma tarefa privada nova: fechar normalmente, pausar e fechar com o parcial bloqueado, e encerrar o processo do aplicativo durante a transferência.
2. No segundo caso, reabra uma vez com o bloqueio e solte-o com o app aberto: o aviso deve sumir sem reiniciar. Repita liberando o bloqueio antes da reabertura. Depois de cada cenário, confira a área temporária, a fila, as estatísticas e o fim dos processos filhos. Um arquivo concluído, um parcial comum pausado e um arquivo de terceiros devem permanecer.
3. Nas edições instalada e portátil, compare **Configurações → Sobre**, **Atualizações** e **Detalhes → Copiar diagnóstico** de um download comum com a versão da aplicação Tauri. A versão do yt-dlp é independente. Um download privado não libera diagnóstico.

### Validação automatizada no Actions

O workflow **Windows x64 candidate** usa a interface nativa de acessibilidade do Windows, sem abrir porta de depuração. No instalador e no portátil, abre a interface real, confere as versões de Sobre, Atualizações e Detalhes e lê o texto realmente copiado para a área de transferência. O histórico sintético é restaurado no runner depois do teste.

Para verificar só se a automação enxerga a interface instalada, selecione a branch do PR e marque **Run only the short native UI Automation control (archived installer; no build)**. O controle usa a build anterior do run 50496819312: Atualizações deve mostrar 1.0.0 e Sobre/Detalhes devem revelar o antigo 0.9.10. Isso não aprova a issue #25. Depois, desmarque a opção para validar a build atual com todos os testes, inclusive a área de transferência.
