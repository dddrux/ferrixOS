# 51 — Fonte Source Serif 4 na UI + tela de desligar sem texto
**Data:** 2026-12-17 · **Zip:** patch-51.zip

## Problema
A UI usava Inter; pedido de trocar pela Source Serif 4. Ao desligar/reiniciar aparecia "Desligando..."/"Reiniciando..." na tela preta.

## Solução
- `tools/mkfont.py`: UI padrão agora é `tools/fontes/SourceSerif4Caption-Regular.otf` 13 px (variante Caption, feita para corpo pequeno; largura média ~3% maior que a Inter). Terminal segue DejaVu Sans Mono (grade 8x16). Formato do atlas inalterado → `rx.c` não muda; `txw()` já mede por glifo.
- `userland/fonte-ui.bin` regenerado (11263 → 11327 bytes; cabe na folga do FXDT).
- `pkg/openbox/src/wallpaper.c` (`render`): com `pwr` ativo só preenche de preto; o texto foi removido.

## Arquivos
`tools/mkfont.py`, `tools/fontes/SourceSerif4Caption-Regular.otf`, `tools/fontes/SourceSerif4-LICENSE.md` (OFL), `userland/fonte-ui.bin`, `pkg/openbox/src/wallpaper.c`, docs.

## Como testar
`make userland && make -s 2>&1 | tail -20`. Visual: menu Iniciar, Configurações, Tarefas, calculadora, rótulos de ícones; botões/abas sem texto cortado. Desligar e reiniciar: tela preta sem texto.

## Testado de fato
`rx.c` passa em `gcc -m32 -fsyntax-only`; atlas conferido em prévia PNG. **Não rodei GUI/QEMU.**

## Riscos e limites
Só ASCII (como no patch 04). Serifa em 13 px é mais fina que a Inter: se ficar fraca no LCD, subir a gama em `mkfont.py` (0,8 → 0,7). Com `pwr` ativo, o aviso de energia some mesmo se o desligamento demorar (espera de GBA/cópia): a tela preta não indica progresso.

## Como reverter
`python3 tools/mkfont.py /usr/share/fonts/opentype/inter/Inter-Regular.otf 13 /usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf 13` e restaurar a linha `if(pwr){...}` do wallpaper.c.
