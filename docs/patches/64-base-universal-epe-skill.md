# 64 — Base universal (hwdb/lshw), instalador .epe, SKILL e patch acumulativo
**Data:** 2026-12-19 · **Zip:** patch-64.zip (+ patch-acumulativo-00.zip) · **Plano:** `docs/PLANO-UNIVERSAL.md` item 64

## Problema
O sistema só tinha caminho "bom" para o HP 2133; em outro PC não havia como saber o que estava sem driver. Apps só entravam pela imagem (`.fpk` em tmpfs, some ao reiniciar). Cada conversa nova gastava tokens redescobrindo o projeto e um patch perdido (tokens acabando) não se recuperava.
## Causa
Sem perfil de máquina nem tabela classe→driver genérico; sem formato de instalador autocontido; sem skill única nem acumulado de patches.
## Solução — como funciona
- **`kcore::hwdb`** (puro): `detect(pci_ids, dmi?)` → `Hp2133` (VIA 1106:3371 + tg3 14e4:169c, ou DMI HP/2133) ou `Generic`; `generic_for(class24)` → `Generic::{VideoFb,Audio,Net,Usb*,Ahci,Ide,Bridge}`; `support()` → Specific/Generic/Planned/Unneeded; `implemented()` diz o que já existe. **`kernel/src/hwprofile.rs`**: módulo prio 1 grava o perfil; comando **`lshw [-s]`** lista PCI com a situação (`-s` = só sem driver). "Específico" = módulo interno com mesmo vendor:device em estado Ok.
- **`.epe`** (`kcore/src/epe.rs`): cabeçalho 128 B (`EPE1`, versão, flags, count, body_len, SHA-256 do corpo, nome[24], versão[16], exec[32]) + entradas `[path_len u16][mode u16][data_len u32][path][dados]`. `parse` valida magic/versão/limites (≤512 arquivos, ≤64 MiB)/SHA-256/caminhos (sem `/` inicial, `..`, `//`, `\`, não-ASCII)/exec presente. `install` (via trait `pkgmgr::Fs`) grava em `/home/live/apps/<nome>/`, `EPEINFO` e atalho `/home/live/apps/bin/<nome>`; falha no meio **desfaz** o que gravou; reinstalar atualiza. `uninstall`, `list`. **`kernel/src/epe.rs`**: comando `epe install <arq>|list|remove <nome>` (lê ≤24 MiB, `home::save_bg()` ao final). **`tools/mkepe.py`** monta o arquivo (teste cruzado: `kcore/testdata/exemplo.epe` feito pelo Python é lido pelo Rust). **Duplo clique**: `assoc.h` ganhou o app `epe` (ext `.epe`, padrão), `abrircom.c::ac_epe` roda `epe install <caminho>` pela syscall 503 e mostra o resultado na barra de status (≤39 chars).
- **`docs/SKILL.md`**: mega skill (protocolo de continuação, orçamento de tokens, mapa, armadilhas, receitas, entrega). **`tools/patch.py`**: gera `patch-NN.zip` (só alterados vs. o zip-base) e acumula em `patch-acumulativo-00.zip` (última versão de cada arquivo + `docs/ACUMULATIVO.md`). **`docs/PLANO-UNIVERSAL.md`**: plano P64–P74.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| `kcore/src/{hwdb,epe}.rs`, `lib.rs`, `testdata/exemplo.epe` | novos módulos puros + testes (127 no total) |
| `kernel/src/{epe,hwprofile}.rs`, `main.rs`, `shell.rs`, `fpk.rs` | comandos `epe`/`lshw`; `VfsFs` virou `pub(crate)` |
| `pkg/arquivos/src/{assoc.h,abrircom.c}` | app `.epe` no "Abrir com" |
| `tools/{mkepe,patch}.py` | ferramentas |
| `docs/{SKILL,PLANO-UNIVERSAL,patches/64-*}.md`, `INDEX.md`, `05-ESTADO.md`, `CLAUDE.md`, `prompt.md`, `PLANO.md` | documentação |
## Como testar
PC: `cargo test -q --offline -p kcore --lib 2>&1 | tail -4`; `gcc -o /tmp/t tests/assoc_test.c && /tmp/t`. Sistema: `make userland && make -s 2>&1 | tail -20`; no QEMU/2133: `lshw`, `lshw -s`; `python3 tools/mkepe.py demo 0.1.0 PASTA -o demo.epe`, copiar para o pendrive, abrir em Arquivos e dar duplo clique; `epe list`; `epe remove demo`.
## Testado de fato
PC: 127 testes de `kcore` ok (inclui hwdb, epe, rollback, caminhos maliciosos, SHA corrompido, arquivo do Python); `assoc_test` ok; `rx.c` compila (gcc -m32). **Não verificado:** `kernel/` NÃO foi compilado aqui (sem nightly/rust-src) — revisado à mão; duplo clique e `epe`/`lshw` no QEMU/2133.
## Riscos e limites
Kernel não compilado aqui: se `make -s` acusar erro em `epe.rs`/`hwprofile.rs`/`shell.rs`, cole a saída. `.epe` com nome de arquivo com espaço no pendrive pode falhar (o shell separa por espaço). A UI trava alguns segundos durante a instalação (syscall 503 síncrona). Apps `.epe` precisam ser ELF32 i386 estáticos. Sem ícone/menu Iniciar ainda (P74). "Genérico" por ora = o que já existia (VBE, HDA, EHCI, int13); UHCI/OHCI/xHCI, AHCI, Realtek ficam nos P65–P67.
## Como reverter
Apagar `kcore/src/{hwdb,epe}.rs` e as 2 linhas em `lib.rs`; `kernel/src/{epe,hwprofile}.rs` e as linhas em `main.rs`/`shell.rs`; desfazer `pub(crate)` em `fpk.rs`; restaurar `assoc.h`/`abrircom.c` (tirar `AP_EPE`).
