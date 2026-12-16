# Arquitetura (resumo para não precisar ler o código)

## Alvo e decisões
i686 (VIA C7-M, 32 bits, sem 64-bit) · BIOS legacy · pendrive live boot · Rust `no_std` · `targets/i686-ferrix.json` + `-Zbuild-std` · `panic=abort`, `opt-level=s`, LTO.
Syscalls = **ABI Linux i386** (`int 0x80`) para rodar binários musl/Rust-std estáticos. Sem assets (fontes/ícones por código/geradores). Jogos = processo exclusivo (modo jogo).

## Boot (em ordem)
1. **BIOS** carrega setor `boot/` (512 B): salva mapa **E820 em 0x500**, lê kernel via INT 13h estendido para **0x10000**, liga A20, modo protegido 32 bits, salta.
2. `_start` (`global_asm!` em `kernel/src/main.rs`): zera .bss, pilha 64 KiB, chama `kmain`.
3. `kmain`: console → CPUID → GDT/TSS → IDT → PIC → `mem::init` (E820→frames+heap) → `paging::init` → `task::init` → PIT → teclado → `sti` → `bios::init` → `input::init` → `fb::init` (VBE) → `grub::run` (menu) → `pci::init` → `klog::attach` → `selftest::run` → `kmod::load_builtin` → `kelf::load_pack` → `tty::run`.
4. Com feature `qemu-exit`: roda `/init-demo`, sai do QEMU (isa-debug-exit 0xF4; **33 = ok**).
Limite: só a imagem do kernel (+32 KiB de módulos) fica abaixo de **0x99800 (KLIMIT no Makefile)** (EBDA/vídeo); o `.bss` fica em 0x100000, sem limite — o Makefile verifica a imagem.

## Memória
- Físico: E820 → regiões 4 KiB → bitmap de frames (`kcore::frame`) + heap global (`kcore::heap`, lista de buracos com fusão). Usa só 1 MiB..3 GiB (ignora RAM > 4 GiB e buraco PCI).
- Virtual (`paging.rs`, i386 sem PAE): kernel **0..128 MiB 1:1** (supervisor) em todo espaço; **0xC0000000..0xFF800000** + MMIO mapeado 1:1 sob demanda; espaço de usuário por processo. Drivers veem físico==virtual (`Hal`).

## Processos e syscalls
- `task.rs`: modelo Linux (tid/tgid), round-robin com preempção por timer só se estava em ring 3; fork/clone/execve/wait4/exit.
- `syscall.rs::dispatch`: `eax`=nº, args `ebx ecx edx esi edi ebp`, retorno em `eax`, erro = `-errno`. Para ponteiros de usuário use `user_str`/`put` (validam espaço de endereço).
- `fd.rs`: tabela de `Arc<OFile>` por tarefa (dup compartilha offset). `vfs.rs`: tmpfs + /proc, /etc, /dev (`null zero tty fb0 input/event0,1`). `usock.rs`: AF_UNIX.
- `exec.rs`: ELF32 (estático/PIE/PT_INTERP), pilha inicial Linux (argc/argv/envp/auxv).

## Módulos / drivers
- **Internos**: `kmodule!(NOME, Module{name, kind, prio, pci:&[PciMatch], init, test})` em `drv.rs`; kernel casa ID PCI e chama `init(Option<PciDev>)`. Atuais: viachrome9, hda2133, tplink_wifi (casa por chip Atheros 168c/Ralink 1814/Realtek 10ec/classe 0280), tg3_eth (14e4:169c).
- **Externos `.ko`**: crate em `modules/<nome>/`, `module!(init)`, usa `sdk.rs`/`kapi.rs` (log, alloc, dma, map_phys, pci_*, in/out, delay, ticks). Makefile compila, `ld -r`, mkimage embute; `kelf.rs` carrega no boot.
- Drivers de hardware ficam em crates próprios com trait `Hal` → testáveis com `fake.rs`.

## Rede (planejado em 4 partes; hoje parte 1)
`knet` (pura) ↔ `net.rs` (estado, /proc/wifi) ↔ NIC (falta: tg3 DMA/anéis; Wi-Fi `Phy` do chip; `kwifi` já tem WPA2). `wlan0` = "nodev" até haver Phy.

## Log
Tudo do console vai a `klog` (buffer) → grava `FERRIX.LOG` (FAT16, 8 MiB contíguo, partição 1 rótulo `FERRIXLOG`) via INT 13h (thunk `bios.rs`) no fim do boot, após cada tecla do menu, no pânico e em `[l]`. Ler no PC: `tools/ler-log.sh /dev/sdX`.

## Userland
`userland/rx.c` (GCC -m32 freestanding) → `rx.elf` → copiado p/ `kernel/src/rx.elf` → embutido (`uland.rs`). Roda GUI sobre `/dev/fb0` + evdev + AF_UNIX.
