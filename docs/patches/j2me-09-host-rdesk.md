# j2me-09 — Host: comando `j2me JOGO.jar` em tela cheia + duplo clique em .jar
**Data:** 2026-12-19 · **Zip:** patch-j2me9.zip · **Plano:** porte J2ME (serie em `j2me-03-java-util.md`)

## Problema
A VM, o lcdui, o RMS e a Game API so rodavam em `cargo test`. Faltava o programa que mostra os quadros, le o teclado e grava o RMS no Ferrix.
## Solução — como funciona
- Mesmo desenho do GBA (`pkg/gba/frontend`): programa userland **tela cheia**, lancado pelo rdesk via `sys::shell`.
- `pkg/j2me/src/host.rs` (testado no PC): trait `Sis` (ler/gravar arquivo, relogio, sleep, teclas, mostrar quadro, log) + `executar(sis, jar, indice, w, h)`. Loop de 50 ms: teclas -> `passo` (fios, 400 mil instrucoes no maximo) -> `quadro` -> `mostrar`. Sai por Esc, `notifyDestroyed` ou erro (mensagem em stdout, codigo 1).
- Teclas (`tecla_midp`): setas = -1..-4, Enter/Espaco = fire (-5), 0-9 (linha de cima e teclado numerico), `*` (KP* ou `=`), `#` (KP+ ou `-`), F1/F2 = softkeys (-6/-7). Repeticao do teclado vira `keyRepeated`.
- Softkeys: `softkeys()` poe BACK/CANCEL/STOP/EXIT na direita e o resto, por prioridade, na esquerda; F1/F2 chamam `commandAction`. Sem Command correspondente a tecla -6/-7 vai para o jogo (`keyPressed`). Barra preta com os rotulos na base do quadro **so quando ha Commands** (`host::barra`).
- RMS: lido de `JOGO.jar.N.rms` na partida (ilegivel = ignorado, com aviso), gravado a cada 2 s se mudou e ao sair; apos gravar chama a syscall 36 (sync do HOME).
- `.jad` ao lado (`JOGO.jad`) e lido se existir.
- `pkg/j2me/frontend` (crate `j2me-fe`, binario `j2me`): so syscalls (open/read/write/mmap do fb0/evdev/poll), alocador com listas livres por classe de tamanho (a VM aloca e libera sem parar; o bump do gba vazaria). Uso: `j2me [-t LARGxALT] JOGO.jar [indice]`, padrao 240x320, escala inteira e centralizado.
- rdesk/Arquivos: duplo clique numa `.jar` reaproveita `Efeito::AbrirRom`; o rdesk escolhe `gba ` ou `j2me ` pela extensao.
- Makefile: `j2me-bin`, `pkg-j2me` (gera `out/pkg/j2me.fpk`), e `make run` coloca `out/j2me` em /home/live junto do `gba`.
## Arquivos
`pkg/j2me/src/{host.rs,testes_host.rs,lib.rs}`, `pkg/j2me/{frontend/*,FPKINFO,rootfs/*}`, `Cargo.toml`, `Cargo.lock`, `Makefile`, `pkg/app-arquivos/src/lib.rs`, `pkg/rdesk/src/main.rs`.
## Como testar
PC: `make j2me-test` (54 testes; 5 do host com `Sis` simulado: teclas, softkeys, barra, RMS gravado/relido, erros de abertura). No Ferrix: `make j2me-bin && make run`, no terminal `j2me /home/live/JOGO.jar` (ou duplo clique no Arquivos).
## Testado de fato
No PC: 54/54; `cargo check -p j2me-fe` ok (stub de syscall fora do x86); `cargo check` de rdesk e app-arquivos ok com cfg `x86`->`x86_64` temporario. **Nao** compilado em i686 (sem nightly/build-std aqui), nao rodado no QEMU nem no 2133, nenhum jogo real executado.
## Riscos e limites
- Sem som, sem ponteiro (mouse/toque), sem pause ao perder o foco (`pauseApp` nunca e chamado).
- Caminho com espaco nao funciona (o shell separa por espaco), como no GBA.
- Tela fixa 240x320 por padrao: em 1024x600 fica em escala 1; use `-t 176x208` para escala 2 em jogos pequenos. Jogo que le `getWidth()` se adapta.
- Erro de VM no meio do jogo so aparece em stdout depois que o rdesk redesenha (some); ver `j2me JOGO.jar` direto no terminal.
- `passo` com 400 mil instrucoes por quadro e chute; ajustar depois de medir no C7.
## Como reverter
Remover `host.rs`, `testes_host.rs`, `pkg/j2me/{frontend,FPKINFO,rootfs}`, a linha `pub mod host` de `lib.rs`, o membro do workspace e os perfis em `Cargo.toml`, os alvos `j2me-bin/pkg-j2me` do Makefile e voltar o `AbrirRom` de rdesk/Arquivos a so `.gba`.
