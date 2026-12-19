export function failure(error = ""): [string, string] {
  if (/recorte/i.test(error))
    return ["Falha ao recortar", "Confira o intervalo ou tente outro método."];
  if (/private video|video is private/i.test(error))
    return ["Vídeo privado", "Confira se você tem acesso ao vídeo no YouTube."];
  if (
    /sign in|login required|authentication required|solicitou autenticação/i.test(
      error,
    )
  )
    return [
      "Autenticação necessária",
      "O YouTube pediu que você entre na sua conta.",
    ];
  if (/requested format is not available|no video formats found/i.test(error))
    return [
      "Formato indisponível",
      "Atualize a análise e escolha outra qualidade.",
    ];
  if (/video (?:is )?unavailable|video has been removed/i.test(error))
    return [
      "Vídeo indisponível",
      "Confira se o link está correto e se o vídeo abre no YouTube.",
    ];
  if (
    /timed out|connection (?:refused|reset|aborted)|network is unreachable|failed to resolve|name resolution|getaddrinfo failed/i.test(
      error,
    )
  )
    return [
      "Falha de conexão",
      "Confira a conexão com a internet e tente novamente.",
    ];
  return ["Não foi possível concluir o download.", "Consulte os detalhes."];
}
