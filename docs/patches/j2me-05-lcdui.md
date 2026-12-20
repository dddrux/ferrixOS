# j2me-05 — lcdui: Display, Canvas, Graphics, Font, Image + rasterizador em software
**Data:** 2026-12-19 · **Zip:** patch-j2me5.zip · **Plano:** porte J2ME (serie em `j2me-03-java-util.md`)

## Problema
MIDlet de jogo desenha tudo em `Canvas.paint(Graphics)`. Faltavam as classes lcdui, um rasterizador e um jeito de o host (rdesk) pintar quadros e injetar teclas.
## Solução — como funciona
- `grafico.rs` (logica pura, sem VM): `Img` (ARGB), `Gfx` (estado: cor, translate, clip, fonte, tracejado), `fill_rect draw_rect draw_line fill/draw_arc fill/draw_round_rect fill_triangle draw_texto draw_regiao draw_rgb`. Clip e translate sao aplicados em `put`. `drawRect` desenha (w+1)x(h+1) como no MIDP. `draw_regiao` implementa as 8 transformacoes do Sprite (0..7) e ancoras (HCENTER/VCENTER/LEFT/RIGHT/TOP/BOTTOM/BASELINE), com mistura alfa. sin/cos/atan2 proprios (crate e `no_std`).
- `fonte.rs` (gerado por `pkg/j2me/tools/mkfonte.py` a partir do DejaVu Sans Mono, licenca livre): 3 tamanhos monoespacados (5x12, 7x14, 9x18; SMALL/MEDIUM/LARGE), 1 bpp, ASCII 32..126 (outros viram `?`).
- `lcdui.rs`: natives de `Display` (`getDisplay setCurrent getCurrent callSerially`), `Displayable/Canvas` (`getWidth/Height repaint serviceRepaints getGameAction getKeyCode`, handlers de tecla/ponteiro com implementacao vazia para o host poder sempre chamar), `Command` + `CommandListener`, `Font`, `Image` (mutavel: `createImage(w,h) getGraphics getWidth/Height createRGBImage getRGB`) e `Graphics` (cor, clip, translate, fonte, tracejado, formas, texto, `drawImage drawRegion drawRGB`).
- Estado fica em Rust, nao no objeto Java: `Graphics` = Inst com campo 0 = indice em `vm.gfx`; `Image` = indice em `vm.imagens` (+ cache do Graphics); `Font` = 0/1/2. Tela do host = `vm.tela`. `Display/atual/gfx_tela/comandos` sao raizes do GC.
- Host (`midlet.rs`): `tamanho_tela(w,h)`, `quadro()` (se houve `repaint`/`setCurrent`: reinicia o Graphics da tela e chama `paint`), `tela()` (pixels ARGB), `tecla_pressionada/solta/repetida`, `ponteiro_*`, `comandos()` (softkeys do Displayable atual), `acionar_comando(cmd)` (-> `commandAction`). Mapa de teclas em `lcdui::acao_de_tecla` (2/4/6/8/5 e -1..-5 -> UP/LEFT/RIGHT/DOWN/FIRE).
- Fluxo sugerido do host por quadro: eventos -> `passo(ms, passos)` (fios) -> `quadro()` -> copiar `tela()` para a janela.
## Arquivos
`pkg/j2me/src/{grafico.rs,fonte.rs,lcdui.rs,vm.rs,nativos.rs,midlet.rs,lib.rs,testes_grafico.rs,testes_lcdui.rs,testes_midlet.rs}`, `pkg/j2me/tools/mkfonte.py`, `pkg/j2me/tests/{gerar.py,G.class,C.class,midlet.jar}`.
## Como testar
`make j2me-test` (34 testes). `G`/`C` (MIDlet + Canvas com Command) sao montados por `gerar.py` sem javac.
## Testado de fato
No PC: 34/34 (9 novos: rasterizador 5, lcdui de ponta a ponta 4: paint pelo bytecode do Canvas, teclas+repaint, Command/listener, Image fora da tela + drawImage + translate/clip). **Nao** testado: jogo real, desempenho no C7 do 2133, integracao no rdesk.
## Riscos e limites
- `repaint(x,y,w,h)` pinta tudo; `serviceRepaints` so marca (nao pinta na hora, evitaria reentrar no interpretador com o GC cego ao frame chamador).
- `Image.createImage(String)`/PNG e recursos do jar: **proximo patch** (precisa PNG sobre `inflate.rs`). Imagens nunca sao liberadas (limite 16 Mpixels no total -> `OutOfMemoryError`).
- Fonte unica monoespacada (sem negrito/italico; `stringWidth` = n*largura). `drawArc` e aproximado por segmentos. `Form/List/TextBox/Alert/Ticker/Item`, `GameCanvas`, `Sprite/LayerManager` (Game API) ainda nao existem.
- Graphics so usa clip retangular; sem `copyArea`.
## Como reverter
Remover os arquivos novos, as 3 linhas `mod`/`pub mod` em `lib.rs`, a arm `_ => crate::lcdui::procurar` em `nativos.rs` (voltar a `return None`) e os campos lcdui de `vm.rs`.
