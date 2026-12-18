# 59 — correcao: pacote de dados estourava (rx.elf maior)
**Zip:** patch-59.zip (aplicar depois do 58)
## Problema
`mkimage: pacote de dados: pacote maior que o espaco reservado`. O pacote FXDT (rx.elf + firmware + .ko) tem no maximo (2048-1152)*512 = 458752 bytes (kcore/datapack.rs). O Rnemo (57/58) levou o rx.elf de 390176 para 398384 e o total passou do limite.
## Solucao
`make userland` compila com `-fno-align-functions/-loops/-jumps/-labels` (sem preenchimento de alinhamento): rx.elf = 390192 bytes, pacote ~452,7 KB (folga ~6 KB). Mesmo codigo, sem mudar comportamento.
## Limites
Folga pequena. Se faltar de novo: trocar `-O2` por `-Os` no Makefile da 349232 bytes (-49 KB), mas pode deixar o desenho mais lento no HP 2133 (medir antes).
## Como reverter
Voltar a linha do Makefile.

## Atualizacao (patch 60)
So o alinhamento nao bastou em outro gcc (pacote continuou > 458752). Makefile agora tambem usa `-fno-inline-functions -fno-unroll-loops` (continua -O2): rx.elf = 361520 bytes, pacote ~424 KB, folga ~34 KB.
