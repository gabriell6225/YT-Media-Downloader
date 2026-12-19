# Distribuição do YT-Media-Downloader

## Candidata 0.9.9

O repositório continua privado. A candidata de Windows e o portátil usam o canal HTTPS do próprio projeto em [latest.json](https://github.com/gabriell6225/YT-Media-Downloader/releases/latest/download/latest.json). Não há credenciais de GitHub nos clientes. Sem uma release pública, não há atualização do aplicativo por esse canal. O pacote do yt-dlp segue o fluxo OpenPGP independente.

O workflow Windows cria uma chave efêmera por execução, assina o instalador com a versão e verifica essa assinatura. A variável de compilação YTM_QA_PUBKEY é exclusiva da recompilação do cliente de teste com versão inferior. Apenas esse cliente aceita o manifesto local. O instalador e o ZIP originais já estão empacotados nesse ponto. Nunca distribua o artefato inteiro como release.

## Chaves e recuperação

Apenas a chave pública fica em Git. O ambiente production do GitHub guarda TAURI_SIGNING_PRIVATE_KEY e TAURI_SIGNING_PRIVATE_KEY_PASSWORD e deve permitir somente main. Restrinja gravação na branch, revise as mudanças de workflow e use aprovação de lançamento quando disponível. Guarde uma cópia cifrada e testada da chave e da senha em local independente do computador. Uma senha protegida por DPAPI depende do perfil do Windows. Os segredos do Actions não permitem recuperar seus valores.

Antes de trocar de chave, distribua a nova chave pública em uma versão assinada pela anterior. Se perder a chave ou suspeitar de vazamento, interrompa as publicações e avalie a reinstalação manual por um canal confiável. A validação do instalador pelo app não confere reputação do SmartScreen ao primeiro download.

## Revisão antes da abertura

- Histórico Git alcançável até 22726d0 examinado com Gitleaks 8.30.1 e redação dos valores, sem alertas. Repetir com `gitleaks git --redact --log-opts="--all" .` antes de abrir. Revisar endereços de autoria, anexos, issues, logs e artefatos antigos. A varredura não garante ausência de dados sensíveis.
- O npm audit de produção não apontou vulnerabilidades na revisão. Conferir avisos de segurança do Rust e as dependências novamente no lançamento. O inventário [Rust](licenses/Rust.txt) inclui também ferramentas de compilação. Revisar avisos e licenças dos binários efetivamente distribuídos.
- O projeto usa GPL-3.0-only. [Avisos de terceiros](licenses/ThirdParty.txt) registram o yt-dlp 2026.12.06, FFmpeg/FFprobe compartilhados LGPL e Deno 2.9.9. Conferir a oferta de código-fonte correspondente, scripts, patches e licenças das dependências de cada pacote, incluindo componentes GPL da distribuição Windows do yt-dlp. Preparar a disponibilização dos fontes exigidos junto do lançamento. Links e inventários por si só não certificam conformidade.
- Repetir a [homologação](HOMOLOGACAO.md), conferir evidências e registrar pendências. A visibilidade só muda por decisão explícita do responsável no lançamento da 1.0.0.

## Lançamento estável

1. Atualize as versões e nomes de arquivos no projeto, scripts e workflow Windows. Revise as notas, dependências e hashes. Integre em main após aprovação. Confira permissões do ambiente production e mantenha as chaves fora do checkout.
2. Já com o repositório público, execute **Stable Windows release** em main, informando a versão sem v. Ele recusa candidatas, versões anteriores e divergências, executa o workflow Windows e seleciona o instalador e o ZIP pelos hashes da mesma execução.
3. O job de publicação assina apenas o instalador NSIS e valida a chave e a versão assinada com minisign-verify. Envia o instalador, sua assinatura, o ZIP portátil, latest.json e SHA256SUMS.txt a um rascunho antes de promovê-lo. Se falhar durante o envio, revise o rascunho antes de tentar de novo. Nenhum teste ou cliente de QA vai para a release.
4. Confirme a resposta anônima de latest.json e a atualização a partir da candidata instalada. Confira assinatura, fila, preferências e retomada. O ZIP portátil requer substituição manual. Em caso de erro no pacote, publique uma correção de versão superior.

## Registro de revisão da candidata

Gitleaks encontrou uma correspondência em ff854b6 para a chave **pública** de verificação. O formato e o identificador A907B2FC486348D6 foram conferidos. A chave fica embutida nos clientes por projeto. Há endereço pessoal em metadados de autoria a revisar antes da abertura do histórico.

Com cargo-audit 0.23.0 e a base RustSec d1dd20e, a atualização de zip 6.0.0 para 9.10.0 retirou sete avisos. A extração também limita a leitura por arquivo, verifica o pacote antes da extração e rejeita links simbólicos.

Restam três avisos transitivos de pgp 0.22.1, consultados com cargo tree para Windows x64. O cliente usa a chave **pública** RSA 4096 do yt-dlp para verificar uma lista de hashes. Não faz operações com chave privada por essa biblioteca nem utiliza a curva afetada para essa verificação.

- [RUSTSEC-2026-0387](https://rustsec.org/advisories/RUSTSEC-2026-0387.html) em crypto-bigint 0.5.5
- [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) em curve25519-dalek 4.1.3
- [RUSTSEC-2023-0071](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) em rsa 0.9.10

Não foram suprimidos alertas. Acompanhar atualizações do rPGP e reavaliar antes de publicar. Há também quatro avisos de manutenção no lockfile multiplataforma para chrono, zbus_names, zvariant e zvariant_derive. A verificação de dependências não equivale a uma auditoria integral do software.
