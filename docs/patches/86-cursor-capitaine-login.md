# 86 — Cursor capitaine-cursors, seta sem "bandeira", novo login, barra de tarefas
**Data:** 2026-12-19 · **Zip:** patch-86.zip

## Problema
- A seta era desenhada por codigo (triangulo + haste de 3 px nas linhas 10..15): parecia uma bandeira.
- Botoes de janelas nao focadas na barra de tarefas ficavam num retangulo chapado, sem o fundo de vidro do focado.
- Tela de login simples (janela azul com titulo).

## Solucao
- `tools/mkcursor.py <capitaine-cursors>` renderiza `default.svg` (24 px, variante dark) e grava `userland/cursor.dat` = `[w,h,hx,hy]` + RGBA (11x17, ponto ativo 1,1). Para a variante clara: `python3 tools/mkcursor.py <pasta> light`.
- `libferrix::tela`: `cursor()` mistura o alfa com o back buffer; `apagar_cursor()` substitui `mostrar(.., CW, CH)` (CW/CH removidos). rdesk usa as duas.
- `pkg/lightdm/src/dm.rs`: mesma seta (alfa sobre o `snapshot`), foto escurecida, relogio grande, cartao de vidro arredondado, avatar redondo, campos com icone, botao Entrar. Mesmas teclas (Tab, Enter, Esc, Ctrl+Alt+F1..F6) e clique.
- Barra de tarefas: nao focado = degrade de vidro fraco; focado continua mais claro; minimizado continua escuro.

## Riscos
NAO compilado em i686/QEMU: `tela.rs` e `dm.rs` foram checados no PC (copia sem cfg / stubs), nao no kernel. Ver o resultado visual no QEMU. Licenca do tema: GPL-3.0 (ver COPYING no repositorio keeferrourke/capitaine-cursors).

## Login v2 (layout estilo Win7, sem copiar a moldura)
O login v1 ficou "quadriculado" (relogio e avatar ampliados em bitmap, cantos serrilhados). Agora: avatar grande centralizado, campos de usuario/senha embaixo, botao redondo ao lado da senha, botao de desligar no canto (`power::acpi_off`), nome e relogio embaixo. Formas suaves vem de `userland/login.dat` (`tools/mklogin.py`: mascaras alfa com supersampling 4x, ~32 KB); sem foto, o fundo e um azul com brilho calculado. A moldura do avatar e propria (quadrado arredondado de vidro).

## Login v3
Relogio grande com glifos suaves (fonte Inter, OFL, rasterizada em `login.dat`), nome "Ferrix" em letras suaves, sombra e brilho no avatar, campos com realce interno. `login.dat` ~75 KB: se o kernel passar de KLIMIT, reduza os blocos de glifos em `tools/mklogin.py`.
