# Variante pt-PT (regras de categorização): o que faltar cai para pt-BR. Revisão: rascunho por IA.

## Aplicar regras

regras-aplicar-descricao = Primeiro veja o que mudaria; nada é gravado até confirmar. Tudo fica num só item do histórico.
regras-ver-previa = Pré-visualizar
regras-resultado-aplicado = Aplicado: { $casaram } correspondem · { $mudam } mudam
regras-resultado-previa = Pré-visualização: { $casaram } correspondem · { $mudam } mudam

## Lista de regras

regras-busca = regra,automático,automática
regras-apagar-item = Eliminar { $nome }
regras-apagar = Eliminar regra
regras-apagar-descricao = A regra “{ $nome }” deixa de valer nas próximas importações. Os lançamentos já categorizados não mudam.
regras-apagada = Regra eliminada

## Diálogo da regra

regras-tirar-condicao = Remover a condição { $n }
regras-salva-descricao = Aplica-se às próximas importações; aplique-a para categorizar o que já existe.
regras-salvar = Guardar regra
regras-nome-exemplo = Viagens em TVDE
regras-prioridade-dica = A menor vence.
regras-teste-nenhum = Nenhum lançamento existente corresponde a esta regra
regras-teste-n =
    { $n ->
        [one] { $n } lançamento corresponde a esta regra
       *[other] { $n } lançamentos correspondem a esta regra
    }
regras-teste-50 = 50 ou mais lançamento(s) correspondem a esta regra

regras-oferta-titulo = Usar { $categoria } sempre para “{ $trecho }”?
regras-oferta-valor-titulo = { $meio } de { $valor } nesta conta = { $categoria }?
    .simples = Todo o { $meio } de { $valor } desta conta é { $categoria }?
regras-oferta-resolve = { $n ->
    [one] Resolve mais 1 sem categoria
   *[other] Resolve mais { $n } sem categoria
}
