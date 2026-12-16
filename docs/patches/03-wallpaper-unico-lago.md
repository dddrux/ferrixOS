# 03 — Wallpaper único (lago) + limpeza
**Data:** 2026-12-16 · **Zip:** patch-03.zip · **Plano:** P03 (removido de PLANO.md)

## Problema
Havia 5 fundos (gradiente, lago, Aurora, Crepúsculo, Ondas) com código para gerar as 3 cenas e miniaturas, `userland/wall.bin` sem uso, e o login (kernel) usava só um gradiente liso, diferente do desktop.

## Solução — como funciona
- **Desktop (rx):** `pkg/openbox/src/wallpaper.c` só tem o decodificador JPEG, `gen_photo` (lago, `userland/wall.jpg` embutido), `hdwp()` (lê `/home/live/wallpaper.ppm` P6 se existir; é o mecanismo de trocar o fundo) e `setwp()`. Se nada decodificar, cai no gradiente (`wp=0`). Cenas, `edge/grad`, `gen_wp` e `wp_thumb` foram removidos.
- **Configurações > Aparência:** a grade de miniaturas virou um quadro com "Lago" e a dica "Outra imagem: /home/live/wallpaper.ppm" (`config.c`, `NWP=1`).
- **Login (kernel):** `tools/mkwall.py` gera também `userland/lago.565` (320×180, RGB565 LE = 115 200 B). O Makefile o passa ao mkimage (`@lago=userland/lago.565`), indo para o pacote FXDT (P02). `uland::load()` guarda o ponteiro (`uland::lago()`, só aceita exatamente 320·180·2 bytes). `dm.rs::background()` chama `kcore::image::cover_row` por linha (modo "cobrir", bilinear, centralizado) e `fb::put_row`; sem o item `lago`, usa o gradiente antigo.
- `userland/wall.bin` (v2 72×40, sem uso) apagado.

## Arquivos
| Arquivo | O que mudou |
|---|---|
| `kcore/src/image.rs`, `lib.rs` | novo `cover_row` + 3 testes |
| `tools/mkwall.py` | gera `wall.jpg` (se passar foto) e `lago.565` |
| `userland/lago.565` | novo (gerado do `wall.jpg` atual) |
| `userland/wall.bin` | **removido** (apague do projeto) |
| `Makefile` | `@lago=userland/lago.565` |
| `kernel/src/uland.rs`, `fb.rs`, `pkg/lightdm/src/dm.rs` | `lago()`, `put_row`, fundo do login |
| `pkg/openbox/src/wallpaper.c`, `pkg/configuracoes/src/config.c` | só lago; sem lista |

## Como testar
`cargo test -q -p kcore` · `make userland && make -s 2>&1 | tail -20` · boot: tela de login com o lago atrás da caixa; desktop com o mesmo lago; Configurações > Aparência sem lista. Para outra imagem: colocar `wallpaper.ppm` em `/home/live` e reabrir a sessão.

## Testado de fato
`kcore` (cor lisa, centralização/corte, entradas inválidas); `rx.c` compila com `gcc -m32` (text 236 511 → 234 034 B, bss −41 KB); `uland.rs` passa em type-check com stubs. Kernel completo e visual NÃO testados.

## Riscos e limites
Fundo do login é 320×180 ampliado (suave, levemente borrado — aceitável atrás do formulário). O pacote FXDT agora tem ~345 KB de 448 KiB: pouco espaço para novos itens. Primeira pintura do login faz ~1 interpolação bilinear por pixel (dezenas de ms no C7).

## Como reverter
Restaurar `wallpaper.c`/`config.c` do patch anterior, tirar `@lago` do Makefile e a ramificação `lago()` do `dm.rs`.
