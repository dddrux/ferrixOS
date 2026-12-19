# Mapa do código — "quero mexer em X → abra só Y"
(Tamanho em KB entre parênteses; ⚠ = grande, leia por trecho com `Grep -n` + `Read offset/limit`.)

## Kernel `kernel/src/` (no_std, i686)
| Assunto | Arquivo | Notas |
|---|---|---|
| Entrada, ordem de init | `main.rs` (4) | `kmain`: console→gdt→idt→pic→mem→paging→task→pit→kbd→bios→fb→grub→pci→selftest→kmod→kelf→tty |
| CPU/portas/CPUID | `arch.rs`, `sync.rs` (IrqLock, CPU única, não reentrante) | |
| GDT/TSS, IDT, PIC, PIT | `gdt.rs`, `idt.rs`+`stubs.S`, `pic.rs`, `pit.rs` | IRQs 32..47, PIT 100 Hz |
| Memória | `mem.rs` (E820→frames+heap), `paging.rs` ⚠(15) | kernel 0..128 MiB 1:1; 0xC0000000.. MMIO sob demanda |
| Processos/agendador | `task.rs` ⚠(11) | tid/tgid, round-robin, fork/clone, exit/wait |
| Syscalls | `syscall.rs` (7.5) | `dispatch()`: `match` por número Linux i386 |
| Arquivos (fd) | `fd.rs` ⚠(16) | tabela por tarefa, open/read/write/ioctl/poll/mmap kinds |
| VFS | `vfs.rs` (8) | tmpfs em RAM + /proc /etc /dev gerados na hora |
| ELF de usuário | `exec.rs` | ELF32 estático/PIE/INTERP, pilha estilo Linux |
| Sockets Unix | `usock.rs` | AF_UNIX stream |
| Entrada | `keyboard.rs`, `input.rs` (evdev event0/1) | scancode decodificado em `kcore::scancode` |
| Vídeo | `vga.rs` (texto 80x25), `fb.rs` (9; VBE 2.0 via thunk BIOS), `console.rs` (`kprint!`), `serial.rs` | |
| TTY/shell/login | `tty.rs` (10), `shell.rs` (12; shell interno) | tty1..6 Alt+F1..F6 |
| Boot menu / diag | `grub.rs` (11; seletor estilo GRUB), `diag.rs` (testes de vídeo/som) | |
| BIOS no modo prot. | `bios.rs` (thunk volta ao modo real p/ INT 13h/VBE) | |
| Log persistente | `klog.rs` → `LOG.TXT` (FAT16 part. 1) | lógica FAT em `kcore/src/fat.rs` |
| Módulos | `kmod.rs` (registro), `drv.rs` (drivers internos `kmodule!`), `kelf.rs` (.ko ELF REL), `hal.rs` | |
| PCI | `pci.rs` | portas 0xCF8/0xCFC |
| USB / pendrive | `usb.rs` (EHCI + Bulk-Only/SCSI, polling), `discos.rs` (volumes em /mnt, leitura e escrita, ejetar) | protocolo em `kcore/src/usbproto.rs`, FAT com escrita em `kcore/src/fatw.rs`, leitor em `kcore/src/fatfs.rs` |
| Rede (estado wlan0) | `net.rs` (9) | falta NIC real |
| Relógio | `rtc.rs` | CMOS, UTC |
| Autoteste/saída QEMU | `selftest.rs`, `testexit.rs` | feature `qemu-exit` → código 33=ok |
| Binários embutidos | `rx.elf` (66 KB), `initdemo.elf` | **não ler**; gerados por `make userland` |
| Linker | `kernel/kernel.ld`, `boot/boot.ld` | kernel em 0x10000 (imagem ≤ 0x99800 (KLIMIT no Makefile)); .bss em 0x100000 (sem limite) |

## `kcore/` — lógica pura (testa no PC: `cargo test -q -p kcore`)
`f3d` (API 3D; `f3d::r2` texturas/Z/fog), `e820`, `frame` (bitmap), `heap` (buracos+fusão), `path`, `ring`, `scancode` (US/ABNT2), `elf`, `evdev`, `fbdev`, `fat` (MBR/FAT16/log), `ext2` (RO), `tar` (.fpk), `acpi` (RSDP/FADT/_S5_), `thermal` (trava + config da ventoinha), `sudoers`, `pkgmgr` (gerenciador `pkg`: versões, dependências, INDEX, install/remove via trait `Fs`; ligação em `kernel/src/fpk.rs`), `desktop` (parser `.desktop`: `parse`, `exec_args`, `is_desktop_path`). **Coloque lógica nova aqui sempre que der.**

## Outros crates
| Crate | Conteúdo |
|---|---|
| `knet/` | `stack.rs` ⚠(17): Eth/ARP/IPv4/ICMP/UDP/DHCP/DNS/TCP(1 conexão cliente). `tests/net.rs` |
| `kwifi/` | `crypto.rs` ⚠(12): SHA1/HMAC/PBKDF2/AES/CCM · `eapol.rs`: 4-way WPA2 · `tests/vectors.rs` |
| `drivers/hda2133` | som HDA: `codec.rs` ⚠(26), `audio.rs`, `corb.rs`, `stream.rs`, `pcm.rs`, `hw.rs`, `regs.rs`, `fake.rs` (teste). README próprio |
| `drivers/viachrome9` | vídeo VIA: `accel.rs` (engine 2D; liga em `kernel/src/accel.rs`), `hw.rs`, `fb.rs`, `mesh/tex/text/math/timing`; `font_data.rs` **não ler**. README próprio |
| `drivers/tg3_eth` | Ethernet Broadcom (só lê MAC/PHY/link) |
| `drivers/tplink_wifi` | `dot11.rs` (quadros 802.11), `scan.rs`, `phy.rs` (trait `Phy`), `ids.rs` |
| `modules/hello` + `modules/sdk.rs` | exemplo de módulo `.ko`; ABI em `abi/kapi.rs` (KApi v1: só adicionar campos no FIM) |
| `boot/` | setor de boot 512 B (`src/main.rs`) |
| `tools/mkimage` | monta imagem (boot+kernel+.ko+partição de log) |
| `tools/*.py,*.sh` | ícones Oxygen/papel de parede (`mkoxygen.py`, `mkwall.py`), `gravar-usb.sh`, `ler-log.sh`, `imgtest/` |
| `userland/rx.c` ⚠(50) | servidor gráfico+WM+painel+terminal+relógio num binário (argv[0] escolhe papel). Freestanding, `int 0x80` |
| `pkg/gba/` | emulador GBA (base, `no_std`+alloc, testa no PC): `cart.rs` cabeçalho · `bus.rs` mapa de memória · `cpu.rs` ARM7TDMI mínimo (B/BL/BX) · `ppu.rs` modo 3 · `lib.rs` `Gba::run_frame`. `FPKINFO` + `rootfs/` (inclui `gba.desktop`); empacota com `tools/mkfpk.py` |
| `pkg/tinygl/` | OpenGL leve (porte). **Ignorar** salvo tarefa específica. Tem README próprio |
| `tests/` | `run.sh` (bateria), `qemu_boot.py` (QEMU 16/128/1024/3800 MiB + teclado) |

## Buscas rápidas (use no lugar de abrir arquivos)
- Onde uma syscall é tratada: `Grep "^\s+NN =>" kernel/src/syscall.rs`
- Onde um driver é registrado: `Grep "kmodule!" kernel/src/drv.rs`
- Função em userland: `Grep -n "nome(" userland/rx.c` e depois `Read` ±40 linhas

- P02: `kcore/src/datapack.rs` (pacote FXDT) + `kernel/src/uland.rs` (`load`/`bins`) + `tools/mkimage` (`@nome=arquivo`) · `kcore/src/clock.rs` (TSC→µs) + `kernel/src/pit.rs` (micros, timer fino RTC) + `task::sleep_us`/`yield_cheap`.
- P03: `kcore/src/image.rs` (`cover_row`) · `fb::put_row` · `dm.rs background()` · `uland::lago()` · `pkg/openbox/src/wallpaper.c` (só foto/ppm) · `tools/mkwall.py` gera `userland/wall.jpg` + `userland/lago.565`.
- P04: `tools/mkfont.py` → `userland/fonte-*.bin` (incbin no `rx.c`: `gal/ab/uadv/txw/gch/text`).
- P16: `pkg/arquivos/src/assoc.h` (tabela ext→app, pura) + `abrircom.c` (E/S, submenu `m_ow`, `ac_go`) · teste `tests/assoc_test.c`.
