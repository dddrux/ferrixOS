# PLANO — LightDM nítido, sistema mais rápido e mais FPS no GBA

Regras: um patch por rodada, `patch-qNN.zip` só com os arquivos alterados (completos).
Economizar tokens (`grep`/`sed`). No fim de cada patch, repetir o que falta.
GBA continua **em janela** (nada de tela cheia exclusiva).

## Diagnóstico (lido no código; ainda não medido no 2133)
- Borrado: o login amplia `lago.565` de 320x180 para a tela inteira (3,2x em 1024x600).
- Fundo lento: `paging.rs::kernel_fault` mapeia o framebuffer do kernel **sem cache**;
  o write-combining (`fb::wc_for`) só vale para o mmap dos programas. Além disso,
  `pkg/lightdm/src/dm.rs::background` calcula e envia uma linha por vez.
  No código as linhas vão de cima para baixo; o "de baixo para cima" visto no 2133 não
  foi explicado. Montar o quadro na RAM e copiar de uma vez deve eliminar o efeito.
- GBA janela: cada quadro é gravado em `/tmp/gba.fb`, relido pelo `rx` e ampliado.

## q03b — Velocidade: o que sobrou (depois do q05, se ainda incomodar)
- (Feito no q03: `memcpy`/`memset` do `rx` por palavras, `rx` com `-O2`, `kcore` com `opt-level=2`.)
- `dm.rs::Session::front` lê a tela inteira ao ir para um terminal (exige o `rx` redesenhar).
- Revisar `task::relax/idle` e o compositor; medir antes no 2133.

## q04 — GBA em janela: caminho do quadro (FEITO: patch-q04)
- Com jogo aberto, `entrada.c` faz `poll` sem espera + `nanosleep` de 4 ms e disputa CPU com o emulador: acordar só quando houver quadro.
- Memória compartilhada (mmap) no lugar de gravar/ler `/tmp/gba.fb`.
- Ampliação inteira (2x/3x) direto para a região da janela, só linhas que mudaram.
- Aceite: mesma janela, `render=` maior em `/tmp/gba.fps`; f3ddemo continua funcionando.

## q05 — GBA: núcleo e ritmo (FEITO: patch-q05)
- Conferir em `pkg/mgba` a otimização de laço ocioso e o custo do áudio (`som`).
- Testar `-march`/`-mtune` para o C7 (SSE só se o kernel salvar o estado por tarefa).
- Pulo de quadro mais regular.
- Aceite: `emu=` próximo de 60 no 2133; som sem engasgo novo.

## Para medir no HP 2133 (antes do q03, se possível)
Com um jogo aberto na janela: `cat /tmp/gba.fps` (copiar a linha `emu=.. render=..`).
