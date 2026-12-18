# Build e testes (comandos e custo)

Requisitos: rustc ≥1.75 com `RUSTC_BOOTSTRAP=1` (Makefile já exporta) + `rust-src`, binutils (`objcopy`, `ld`, `nm`), `gcc -m32` (userland), `qemu-system-i386` (run/test), python3.

| Comando | O que faz | Custo |
|---|---|---|
| `cargo test -q -p kcore` | lógica pura (105 testes no P20: FAT leitura/escrita, USB, pkg, f3d, home...) | baixo |
| `cargo test -q -p knet` / `-p kwifi` / `-p tplink_wifi` / `-p hda2133` / `-p tg3_eth` / `-p viachrome9` / `-p libferrix` (`--workspace` NÃO serve: boot/kernel/pkg-f3d são no_std) | testes no PC | baixo |
| `make -s 2>&1 \| tail -20` | build boot+kernel+.ko → `out/ferrix.img` | médio |
| `make userland` | `userland/rx.c` → `rx.elf` → `kernel/src/rx.elf` (rebuilde o kernel depois) | baixo |
| `make run` | QEMU, serial no terminal, 128 MiB | interativo |
| `./teste.sh [LxA] [--ram MB] [--sem-kvm] [--sdl]` | QEMU 1280x720 (padrao), janela redimensionavel: o desktop acompanha o tamanho (EDID); Ajustes > Personalizar > Janela do QEMU liga/desliga | interativo |
| `make test-image` | imagem com `qemu-exit` | médio |
| `make test 2>&1 \| tail -15` | [1] kcore [2] build sem warning [3] QEMU 16/128/1024/3800 MiB + teclado | **alto — só no fim** |
| `sudo tools/gravar-usb.sh /dev/sdX` ou `./install.sh` | grava pendrive (APAGA!) | — |
| `make pkg-gba` | testa o núcleo GBA e gera `out/pkg/gba.fpk` | baixo |
| `cargo test -q -p gba` | testes do emulador GBA (PC) | baixo |
| `make pkg-tinygl` | testes do tinygl | só se mexeu nele |

Regras: **zero warnings** (a bateria falha com warning). Imagem do kernel ≤ 0x99800 (KLIMIT no Makefile) (.bss fica em 1 MiB, sem limite). Layout US: `--features us-layout` (padrão ABNT2). `make clean` apaga `target/` e `out/` (reconstruir é lento; evite).
Teste de QEMU (P20b): `tests/qemu_boot.py` foi realinhado ao live boot atual (boot de teste confere `selftest N/N`, `ram N MiB` e `hello: VGA`, impressos pelo kernel `qemu-exit`; o teclado entra pelo menu GRUB: End+Enter = diagnóstico). Executado no P21 (QEMU 8.2, rustc 1.91): TUDO OK.
