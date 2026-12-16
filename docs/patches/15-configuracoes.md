# 15 — Configurações ampliadas
**Data:** 2026-12-16 · **Plano:** P15

## Problema
Ajustes tinha 7 páginas e nada era salvo: tema, destaque e layout do teclado voltavam ao padrão a cada boot.
## Solução
- Páginas novas: Som, Energia, Mouse, Data e hora, Apps padrão. Teclado ganhou repetição (atraso/velocidade). Barra lateral em ordem nova (`ord[]` em `pkg/configuracoes/src/config.c`; `w->ti` segue sendo o id da página).
- Opções genéricas (`opts[]`): clicar no botão do valor troca para a próxima opção.
- Persistência: `/home/live/.config/ferrix.conf` (`chave=valor`), gravado a cada mudança (só se mudou) e lido por `cfg_boot()` no início do `cmain` do rx. Guarda tema, destaque, teclado, resolução (só aplica se o kernel lista o modo) e todas as opções.
- Efeito real: repetição de tecla, velocidade/aceleração/botão do ponteiro, apagar a tela por ociosidade (reusa a suspensão do rx; qualquer tecla/mouse acorda), ajuste de fuso no relógio.
- Só salvo, sem efeito ainda: volume/sons (nenhum programa toca som), ventoinha (precisa de /etc/ventoinha.conf como root), apps padrão (usados no P16).
## Arquivos
pkg/configuracoes/src/config.c · pkg/openbox/src/{janelas,entrada}.c
## Como testar
`make userland && make run`; Menu > Ajustes, mude algo, reinicie e confira. Arquivo: `cat /home/live/.config/ferrix.conf`.
## Verificado
QEMU: com um `ferrix.conf` semeado, o boot aplica tema claro, destaque e fuso (-3 h no relógio); um `res=` que o kernel não lista é ignorado sem travar. **Não verificado:** o clique nas páginas novas e a gravação pela interface (a automação de mouse do QEMU não abriu o Ajustes); nada testado no 2133.
