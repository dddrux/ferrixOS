# 52 — Som de abertura do desktop
**Data:** 2026-12-17 · **Zip:** patch-52.zip

## Problema
O desktop subia mudo.

## Solução — como funciona
- `tools/semente/abertura.raw`: o .ogg enviado, convertido (ffmpeg) para PCM s16le estéreo 48 kHz, cortado em 6,5 s com fade-out de 0,8 s (1 248 000 B). `tools/home.py semear` (Makefile) o copia para `/home/live/abertura.raw` só se ainda não existir.
- `pkg/openbox/src/abertura.c` (incluído no `rx.c` após wallpaper.c): `abertura()` faz fork; o filho abre o arquivo e `/dev/dsp`, lê 8 KiB e escreve; se o anel aceita menos que o pedido, dorme 10 ms e continua; no fim espera 1 s (o anel esvazia) e fecha. O GUI não bloqueia. `abertura_reap()` colhe o filho (wait4 WNOHANG).
- `entrada.c`: `abertura();` logo após o primeiro `render()` do desktop; `abertura_reap();` no laço principal.
- Volume/mudo continuam valendo (`/proc/volume`, escala no kernel).

## Arquivos
`pkg/openbox/src/abertura.c` (novo), `pkg/openbox/src/entrada.c`, `userland/rx.c` (1 include), `tools/semente/abertura.raw` (novo), docs.

## Como testar
`make userland && make -s 2>&1 | tail -20`, gravar a imagem (o `semear` coloca o arquivo) e ligar: o som toca ao aparecer o desktop. Mudo: `echo mute > /proc/volume`. Sem som: apagar `/home/live/abertura.raw`.

## Testado de fato
`rx.c` passa em `gcc -m32 -fsyntax-only`. **Não rodei QEMU nem o HP 2133.**

## Riscos e limites
- O kernel faz rampa de 1 s a cada abertura de `/dev/dsp` (`som.rs`, FADE): o início do som entra suave.
- Um dono por vez: se o GBA abrir `/dev/dsp` durante os 6,5 s, um dos dois fica mudo (o do abertura sai calado se perder a corrida).
- Instalações já existentes: `semear` só copia se o arquivo não existir; rodar `sudo tools/home.py /dev/sdX semear tools/semente`.
- O arquivo (1,2 MB) fica no HOME, fora do FXDT, que está quase cheio.

## Como reverter
Remover `abertura();`, `abertura_reap();` e o include; apagar `abertura.c` e `abertura.raw`.
