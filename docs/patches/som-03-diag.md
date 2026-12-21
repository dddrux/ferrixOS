# som-03 — diagnostico de som nos frontends
GBA grava `/tmp/som-gba.dbg` (~1x/s) e J2ME `/tmp/som-j2me.dbg` (so existe se o jogo tocar algo): `fd tentativas ultimo_write amostras_geradas pendentes`. fd<0 = /dev/dsp nao abriu (-16 ocupado, -19 sem HDA); ultimo_write<=0 com fd>=0 = anel cheio/parado; amostras=0 = emulador nao gera som.
Ler com `cat /tmp/som-gba.dbg` no terminal enquanto o jogo roda.
