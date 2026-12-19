# 89 — Login no estilo do rdesk (sem avatar, sem relogio grande)
**Data:** 2026-12-19

## Problema
O login (v3) tinha avatar grande, relogio gigante e campos claros: nada a ver com o rdesk.

## Solucao (`pkg/lightdm/src/dm.rs`)
- Papel de parede (foto) sem escurecer, igual ao rdesk.
- Janela "Ferrix - Entrar" no padrao das janelas do rdesk: moldura de vidro (tema Azul 0x4A6FA5), corpo escuro 0x1C2530, sombra; campos escuros com borda do tema (mais clara com foco); botao "Entrar" de vidro.
- Barra inferior de 40 px igual a barra de tarefas: botao de desligar (vidro vermelho + icone) a esquerda, dica de teclas, hora e data a direita.
- Tudo desenhado por codigo: `login.dat`/`login.z` (avatar, digitos, mascaras) e as ferramentas `mklogin.py`/`zlogin.py` foram removidos (~75 KB a menos no kernel; o patch 87 deixa de ser necessario, mas pode continuar aplicado).
- Mesmas teclas (Tab, Enter, Esc, Ctrl+Alt+F1..F6) e cliques (campos, Entrar, desligar).

## Verificacao
`dm.rs` compilado e executado no PC com stubs de fb/rtc/input (sem panico, texto dentro da tela, janela acima da barra) e renderizado para PNG. Kernel completo NAO compilado aqui: rode `./teste.sh`.
## Apagar na sua arvore
userland/login.dat, userland/login.z, tools/mklogin.py, tools/zlogin.py
