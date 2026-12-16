# Ferrix

Sistema operacional Unix-like escrito do zero em **Rust**, para o HP 2133 (VIA C7-M, 32 bits) e PCs i686 em geral.
Sucessor do RamylianOS: reaproveita o que deu certo (boot por BIOS direto do pendrive, log de erros, `testpoint`, bateria de testes,
jogos sem multitarefa), sem assets e sem código em assembly solto: o único assembly fica dentro de `global_asm!` em arquivos Rust.

## Estado: etapa 1 (base) pronta

| Peça | Onde | O que faz |
|---|---|---|
| Boot | `boot/` | Setor de 512 bytes em Rust: mapa E820, leitura do kernel por INT 13h estendido, A20, modo protegido |
| Lógica pura | `kcore/` | E820→regiões, alocador de quadros (bitmap), heap com fusão, caminhos Unix, fila, teclado PS/2 (US e ABNT2). 18 testes no PC |
| Kernel | `kernel/` | GDT+TSS, IDT com stubs, PIC, PIT 100 Hz, teclado, heap global (`alloc`), console VGA+serial, autoteste de boot |
| Imagem | `tools/mkimage` | Junta boot + kernel numa imagem de disco |
| Testes | `tests/` | `make test`: kcore no PC + boot no QEMU com 16/128/1024/3800 MiB + teclado simulado |

## Usar

```
make            # out/ferrix.img (kernel normal: autoteste + eco do teclado)
make run        # QEMU, serial no terminal
make test       # bateria completa (precisa de qemu-system-i386)
sudo tools/gravar-usb.sh /dev/sdX      # grava no pendrive (APAGA o pendrive!)
```
Rust: `rustc` 1.75+ com `RUSTC_BOOTSTRAP=1` (o Makefile já exporta) ou nightly, mais o componente `rust-src`.
Layout de teclado: ABNT2 por padrão; `--features us-layout` troca para US.

## Decisões

- **i686, não x86_64**: o C7-M não tem modo de 64 bits.
- **ABI de syscalls = Linux i386 (`int 0x80`)**: assim binários estáticos de musl/relibc/Rust-std rodam sem recompilar o mundo, e portar software do Linux
  vira "compilar contra musl". Essa é a "libc boa" do projeto: não inventar uma libc nova, e sim ser compatível.
- **Sem assets**: fonte e ícones serão desenhados por código (fonte bitmap embutida em Rust).
- **Jogos sem multitarefa**: processo marcado como jogo roda exclusivo; os demais só recebem CPU se ele bloquear.
- **Log só de erros** + `testpoint` (inventário de hardware) voltam na etapa 2, agora em Rust.

## Roteiro

1. **Base** (feito): boot, memória física, heap, interrupções, console, testes.
2. **Memória virtual e processos**: paginação (PSE), espaços de endereço por processo, ring 3, `int 0x80`, `fork/execve/wait/exit`, agendador (com modo jogo), loader ELF32.
3. **VFS e discos**: tmpfs, devfs, ext2 somente leitura, driver ATA/USB-storage, `/dev/{null,zero,tty,fb0,input}`.
4. **Userland**: init, shell, coreutils mínimos; `libferrix` (Rust) sobre as syscalls Linux; musl como libc C.
5. **Gráficos**: VBE/framebuffer, compositor simples (retângulos e texto), mouse/teclado; sem assets.
6. **Drivers do HP 2133**: HDA (som), webcam UVC (EHCI), bateria/EC, ventoinha.
7. **Emuladores**: portes sobre a libc (NES/SNES/GBA…) rodando no modo jogo.

## Modulos de kernel (etapa 1.5)

- **Internos** (`kernel/src/drv.rs`): um `kmodule!` com tabela PCI + `init` + `test`; o kernel casa o ID PCI e liga sozinho. Ja ha `viachrome9` (video) e `hda2133` (som).
- **Externos (.ko)**: crates em `modules/<nome>/` (veja `modules/hello` e `modules/sdk.rs`); o `make` compila, linka (`ld -r`) e embute na imagem; o kernel carrega no boot (`kernel/src/kelf.rs`, ABI em `abi/kapi.rs`).
- **Live boot apenas**: instalacao no disco esta marcada como *nao implementado* (`kernel/src/installer.rs`, tecla `i`).
- **Menu do live boot**: `v` teste de video, `s` teste de som (HDA, ou alto-falante do PC), `m` lista PCI, `r` reinicia.
- **Log persistente (live boot)**: a imagem agora tem tabela de particoes: a particao 1 (FAT16, rotulo `FERRIXLOG`, 16 MiB) guarda `FERRIX.LOG` (8 MiB, pre-alocado e contiguo).
  Tudo que o kernel imprime (selftest, modulos, dump do codec de audio, erros) entra num buffer (`kernel/src/klog.rs`) e e gravado no pendrive por INT 13h da BIOS
  (`kernel/src/bios.rs`: thunk que volta ao modo real; sem driver USB). Grava no fim do boot, depois de cada tecla do menu, no panico e em `[l]`. Cada boot vira uma sessao
  (`BOOTS`, `NEXT` no cabecalho; ao encher, da a volta). Ler no PC: `tools/ler-log.sh /dev/sdX` ou abrir `FERRIX.LOG` (copie antes de editar).
- **Gravar no pendrive**: `./install.sh` (escolhe o pendrive, builda e grava). `./install.sh --help`.
- `make test` foi adaptado ao novo boot, mas ainda nao foi reexecutado.

## Wi-Fi TP-Link (`drivers/tplink_wifi`)
- Placas TP-Link PCI/PCIe nao tem ID PCI proprio: o kernel casa pelo chip (Atheros 168c, Ralink 1814, Realtek 10ec, classe 0280), le BAR0, subsystem ID e (Atheros) o SREV, e escreve no log (`FERRIX.LOG`).
- Pronto e testado no PC (`cargo test -p tplink_wifi`): quadros 802.11 (Probe Request, leitura de Beacon/Probe Response) e varredura de canais sobre o trait `Phy`.
- **Falta**: o `Phy` do chip (init do radio/baseband, DMA TX/RX, canal) e depois autenticacao/associacao + `kwifi` (WPA2) + implementar `net::Nic`/`Radio`. Sem isso `wlan0` continua "nodev".
- USB (ex.: TL-WN722N) nao e possivel ainda: o kernel nao tem pilha USB.

## Ethernet Broadcom tg3 (`drivers/tg3_eth`) - etapa 1
- HP 2133: `14e4:169c`. O kernel mapeia BAR0, le o MAC (MAC_ADDR_0), o ID do PHY e o link (BMSR) e grava uma linha `eth: ...` no log. Nao envia/recebe pacotes ainda.
- Offsets de registradores vieram de memoria do driver tg3 do Linux: conferir a linha `eth:` no `FERRIX.LOG` (MAC valido e PHY respondendo = ok).
- Etapa 2 (depois do log): reset do chip, aneis TX/RX, DMA, buffers, interrupcao/poll e `net::Nic` -> DHCP/ping.

<!-- screenshots -->
## Capturas (geradas a cada build)

![login](docs/img/login.png)
![neofetch](docs/img/neofetch.png)
![desktop](docs/img/desktop.png)
<!-- /screenshots -->
