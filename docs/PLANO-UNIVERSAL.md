# PLANO UNIVERSAL — Ferrix para qualquer PC (além do HP 2133)

Regra: **um patch por rodada**, na ordem. Ao concluir: marcar ✅ aqui, doc em `docs/patches/NN-*.md`, linha em `INDEX.md`, e **entregar `patch-NN.zip` + `patch-acumulativo-00.zip`** (ver `docs/SKILL.md` §6).
Princípio: driver **específico** (HP 2133) ganha quando o ID casa; senão cai no **genérico por classe PCI**. Tudo novo: lógica em `kcore/` com testes, flag para desligar, `init` que falha sem travar. Nada daqui foi testado em hardware real até o usuário confirmar.

| # | Patch | Conteúdo | Aceite |
|---|---|---|---|
| ✅ 64 | Base universal | `kcore::hwdb` (perfil, classe→genérico, suporte), módulo `hwprofile` + `lshw [-s]`; instalador `.epe` (`kcore::epe`, `epe`, `tools/mkepe.py`, duplo clique); `docs/SKILL.md`; `tools/patch.py` + `patch-acumulativo-00.zip`; este plano | `cargo test -p kcore` 127 ok; `lshw` mostra perfil e lacunas |
| ✅ 65a | Build + syscalls Rust/musl | ver `docs/patches/65-build-syscalls-rust.md` (pré-requisito do 70) | `make -s` ok; cole erros |
| ✅ 65b | UHCI enumeração + hotplug (`docs/patches/66-uhci-hotplug.md`) | |
| ✅ 65c | Pendrive sobre UHCI (`docs/patches/67-uhci-pendrive.md`) | |
| 65d | USB universal (resto) | separar `usb.rs` em camada `usbcore` + backends **UHCI**, **OHCI** (portas low/full-speed hoje vão para o companheiro sem driver), depois **xHCI**; hubs; hotplug de discos removíveis em qualquer porta; HID teclado/mouse USB (P19b) | pendrive USB 1.1/3.0 aparece em `/mnt`; `lshw -s` sem USB pendente; simulador de registradores no PC |
| 66 | Discos genéricos | AHCI (SATA) e IDE/ATA PIO por PCI (hoje só INT 13h); partições MBR/GPT na leitura; escolha do disco de instalação | disco SATA visível mesmo sem BIOS int13 útil |
| 67 | Rede genérica | RTL8139/RTL8169, mais IDs e1000/e1000e, reuso de `knet`; Wi-Fi: manter TP-Link, listar chipsets sem driver em `lshw` | `ifconfig`+`dhcp` em ao menos 2 NICs não-HP (QEMU: rtl8139/e1000) |
| 68 | Vídeo genérico | enumerar modos VBE, escolher pelo EDID (`kcore::edid`), fallback seguro 1024x768/800x600, tela cheia sem tearing (page flip onde der); aceleração só nos chips conhecidos | boot em resolução nativa em QEMU (std/vmware/cirrus) |
| 69 | DMI/SMBIOS + quirks | ler SMBIOS (`_SM_`), `hwdb::detect` com DMI, tabela de quirks por máquina (ventoinha, tecla Fn, bateria) | `lshw` mostra fabricante/produto |
| 70 | Rustcraft | (syscalls base feitas no 65a) **O que falta**: o rustcraft já tem `ffi::Host`+`rc_run` e backend soft; criar `crates/platform/src/fbdev.rs` (Linux `/dev/fb0` FBIOGET_VSCREENINFO + mmap, `/dev/input/event0/1` input_event 16 B i386, evdev→`keys` VK, REL_X/Y/BTN_*) e cair nele em `native()` quando não há X11 (serve em qualquer Linux console e no Ferrix); `rustup target add i686-unknown-linux-musl`; `RC_GFX=soft`; `mkepe.py rustcraft`. Plano original: alvo `i686-unknown-linux-musl` estático; backend `platform` "ferrix" (`/dev/fb0` + `/dev/input/event*` + `/dev/dsp`); **análise de syscalls faltando** (mmap, clock_gettime, futex, clone/threads, getrandom); empacotar como `.epe` (`mkepe.py rustcraft`) | jogo abre no QEMU a ≥ 20 fps no renderizador soft |
| 71 | 3D melhor | integração F3D (P14 do `PLANO.md`): `/dev/f3d` ou lib estática, backend tinygl sobre F3D, medir com `f3dbench`; usar `rep movsl`, texturas em cache, culling | demo ≥ 30 fps 800x480 no 2133 |
| 72 | Estabilidade (revisão) | auditoria: `grep -n 'unwrap()\|expect(\|panic!\|unreachable!' kernel/src` → trocar por erro tratado; OOM sem pânico; falha de driver não derruba o boot; watchdog/triple-fault log em `klog`; fuzz dos parsers de `kcore` (epe, tar, fat, elf) | `make test` ok; nenhum `unwrap` em caminho de hardware |
| 73 | Velocidade | boot (medir com `pit::micros()` por etapa e imprimir em `dmesg`), cópia de framebuffer, cache do VFS, `fetch_disk` | boot e abertura de apps medidos antes/depois |
| 74 | Qualidade de uso | P16b do `PLANO.md` (tema, menu com busca, snap), instalador com escolha de disco, mensagens de erro claras, `epe` com barra de progresso | capturas antes/depois |

## Notas de design
- **Perfil**: `hwdb::detect` (HP 2133 = VIA 1106:3371 + tg3 14e4:169c). Outro PC = `Generic`: só módulos por classe/ID genérico; nada específico do 2133 é carregado (já é assim: cada `kmodule!` exige seu ID PCI).
- **Hoje genérico de verdade**: framebuffer VBE (BIOS), HD Audio por classe 0403 (som por codec específico só no VIA/ADI), EHCI + Bulk-Only (pendrive USB 2.0), discos por INT 13h, e1000 (QEMU). **Sem driver ainda**: UHCI/OHCI/xHCI, AHCI, NICs Realtek, Wi-Fi fora TP-Link, GPU acelerada fora VIA (`lshw -s` lista).
- **.epe**: instala em `/home/live/apps/<nome>/` (partição HOME → persiste). Não escreve em `/usr` (tmpfs). Execução pelo caminho do atalho; integração com menu Iniciar/ícone fica para P74.
- **Rustcraft**: o repo usa "Rust 100%" e zero dependências no núcleo; Ferrix já tem ABI Linux i386 + `/dev/fb0` + evdev + `/dev/dsp`, então o caminho é um backend de plataforma fino, não portar o jogo.

## Estado em 2026-12-19
Feitos: 64, 65a. Pedidos do usuário e onde estão: hardware genérico → 65b–69 · skill/acumulativo → 64 (`docs/SKILL.md`, `tools/patch.py`) · `.epe` → 64 · USB de discos removíveis → 65b (hoje só EHCI) · Rustcraft → 70 · estabilidade/3D → 71–72 · velocidade/qualidade → 73–74. Próximo: **65d** (HID teclado/mouse USB, OHCI, hubs).
