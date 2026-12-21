# Ferrix (SO Unix-like em Rust, i686, HP 2133) — LEIA ISTO PRIMEIRO

Responda em português. **Leia `docs/SKILL.md` primeiro** (mega skill: tokens, mapa, entrega). Regras completas em `docs/00-TOKENS.md`. **Toda entrega = `patch-NN.zip` + `patch-acumulativo-00.zip`** (`tools/patch.py`). Plano atual: `docs/PLANO-UNIVERSAL.md`.

## Regras de ouro (obrigatórias)
1. **Nunca leia** `target/`, `out/`, `*.elf`, `*.bin`, `*.img`, `*.ko`, `Cargo.lock`, `pkg/tinygl/`, `userland/img.h`, `userland/icons*.h`, `drivers/viachrome9/src/font_data.rs`. (Bloqueado em `.claude/settings.json`.)
2. **Não explore o repo.** Consulte `docs/01-MAPA.md` (qual arquivo faz o quê) e vá direto no arquivo. Sem `ls -R`, sem `find .`, sem ler pasta inteira.
3. **Leia por trecho**: `Grep -n` para achar a linha, depois `Read` com `offset`/`limit` (~60 linhas). Arquivos grandes: `rx.c` (49 KB), `codec.rs` (25 KB), `stack.rs`, `paging.rs`, `fd.rs`. As linhas do código são **longas e densas**: poucas linhas ≠ pouco texto.
4. **Edite com `Edit`** (trecho mínimo). Não reescreva arquivo inteiro com `Write`.
5. **Build/teste**: só o escopo mínimo (tabela abaixo). `make test` só no fim e com saída filtrada (`2>&1 | tail -15`).
6. **Respostas curtas**: sem recapitular o que foi feito, sem repetir código editado. Diga só: o que mudou + como verificar.
7. Tarefa grande? Quebre em etapas e termine uma antes da outra. Contexto cheio → `/compact` ou nova conversa com `docs/05-ESTADO.md`.

## Comandos mínimos
| Quero | Rode |
|---|---|
| lógica pura (kcore/knet/kwifi/drivers) | `cargo test -q -p kcore` (ou `-p knet`, `-p kwifi`, `-p tplink_wifi`) |
| compilar kernel (checar erro) | `make -s 2>&1 \| tail -20` |
| rodar | `make run` (QEMU) |
| userland rx.c | `make userland` |
| bateria completa | `make test 2>&1 \| tail -15` |

## Mapa em 10 linhas
- **Um codigo so para todas as plataformas**: nada de copia por maquina. `asm!`/`core::arch` novo vai em `kernel/src/arch/` (`tools/arqcheck.py` cobra); funcao nova entra em `kcore/src/plataforma.rs`.
- `boot/` setor de boot 512 B · `kernel/src/` kernel (no_std) · `kcore/` lógica pura testável no PC
- `knet/` pilha de rede · `kwifi/` WPA2 · `drivers/*` HDA, VIA video, tg3, TP-Link wifi
- `modules/` módulos `.ko` externos · `abi/kapi.rs` ABI kernel↔.ko · `userland/rx.c` GUI/terminal
- `tools/mkimage` monta imagem · `tests/` QEMU · ABI de syscall = Linux i386 (`int 0x80`)
- Assembly só dentro de `global_asm!` em `.rs` (+ `stubs.S`). Sem assets: tudo desenhado por código.
- Preferir colocar lógica nova em `kcore/` (testa no PC, barato) e só ligar ao hardware no `kernel/`.

## Docs (leia só o que precisar)
`docs/00-TOKENS.md` hábitos · `01-MAPA.md` arquivo→função · `02-ARQUITETURA.md` boot/memória/syscalls · `03-RECEITAS.md` passo a passo (nova syscall, driver, .ko, teste) · `04-BUILD-TESTE.md` · `05-ESTADO.md` feito/falta/armadilhas
