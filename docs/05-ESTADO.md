# Estado do projeto (atualize ao fim de cada tarefa, máx. 5 linhas por item)

## Feito (versão do sistema: 0.3.1, em `kernel/Cargo.toml` — subir a cada patch)
Boot BIOS + E820 + kernel · GDT/IDT/PIC/PIT · frames+heap · paginação · processos/fork/exec/wait · syscalls Linux i386 · tmpfs/proc/dev · AF_UNIX · evdev · VBE fb · TTY/login/shell · seletor tipo GRUB · log persistente em FAT16 · módulos internos e `.ko` · userland `rx` (GUI/WM/terminal) · knet (ARP/IP/ICMP/UDP/DHCP/DNS/TCP 1 conexão) · kwifi (WPA2) · ext2 RO e tar/.fpk em `kcore` · tinygl portado · parser `.desktop` (`kcore::desktop`) · `pkg/gba` (base do emulador GBA + `gba.desktop`, `tools/mkfpk.py`).

- 0.3.2: `/home` e `/root` persistem na partição HOME (MBR 0xDA, `kcore::home`, tar A/B de 32 MiB); copiar/recortar/colar no app Arquivos (Ctrl+C/X/V e botão direito). (VIS)

- 0.3.3: renomear (F2) e excluir pastas no app Arquivos; `tools/home.py` lista/coloca/extrai o HOME pelo PC. (VIS)
- 0.3.4: HOME acima de 32 MiB: slots A/B = metade da partição 0xDA (`kcore::home::slot_sectors`), `tools/esticar-home.py` estica a partição até o fim do pendrive (chamado por `gravar-usb.sh` e `make run`); leitura/gravação em fluxo (`kernel/src/home.rs`, pico de RAM ~1x o home); heap até 96 MiB, limitado ao mapeamento direto de 128 MiB (`mem.rs`). Limite real = RAM (home vive no tmpfs) e cada save regrava o home inteiro. NAO testado no QEMU (sem rust-src no ambiente): rode `make test`.
- 0.3.5: HOME em disco (`kcore::homefs`: índice A/B + extents COW; só o índice fica na RAM, cache ≤8 MiB/arquivo; migra o tar antigo no 1º save). `tools/home.py` entende o formato novo (`semear` copia `tools/semente/` p/ /home/live sem sobrescrever; `gravar-usb.sh` e `make run` já semeiam). Papel de parede padrão = imagem 1 do `wall.bin` v2 (72x40, 5 imagens, `rx.c` chama `setwp(1)`). NAO compilado/testado no QEMU: `make test`; se estourar o limite de .bss, limite do .bss = 0x9E000; wall.bin foi reduzido p/ caber.
- 0.3.9: comando `neofetch` no shell (logo Ferrix + CPU/RAM/uptime). (VIS)
- 0.3.10: segurança do login: senhas com SHA-256 salgado (`kcore::sha256`, teste no PC), comparação em tempo constante, espera crescente a cada falha (2–10 s). Recovery (`single`) segue sem senha, de propósito. (VIS)
- 0.3.11: console entende ANSI SGR (`ESC[..m`: 0,1,22,30-37,39,90-97) em `console::vga_str`; `neofetch` colorido em amarelo (logo radioativo, rótulos, paleta). (VIS)
- 0.3.12: limite do kernel unificado (`KLIMIT` no Makefile → `FERRIX_KLIMIT` no mkimage; antes o Makefile aceitava 0x9E000 e o mkimage só 0x99800); `make` mostra o espaço livre; CI gera `docs/img/*.png` (`tools/screenshots.py`) para o README. (VIS)
- 0.3.13: app Configuracoes (rx.c, layout GNOME: barra lateral + grupos) unifica Aparencia/Teclado/Sobre numa janela so (`T_APPEAR`, paginas em `w->ti`); item Aparencia saiu do menu Iniciar; `about` abre a pagina Sobre (lê /proc/cpuinfo, /proc/meminfo, uname). (VIS)

## Falta / não implementado (atualizado no P20; detalhes e critérios em `PLANO.md`)
- Hardware real ainda sem confirmação no HP 2133: Chrome9 `accel on`, cabo (tg3), USB/EHCI, GBA em tela cheia, F3D 30 fps.
- Wi-Fi: estação WPA2 pronta (`kwifi::sta`), falta o rádio Broadcom (PHY/MAC/firmware). Cabo tg3: TX/RX escritos, não testados.
- Internet: sem TLS/HTTPS; `browse`/`get` só HTTP (limite 8 KiB); NTP pronto.
- USB: EHCI + pendrive (leitura/escrita) prontos; faltam UHCI/OHCI, HID (teclado/mouse USB), hub.
- Interface: tema coeso, Iniciar com busca, janelas redimensionáveis/snap, visualizador de imagens.
- F3D: backend TinyGL e `/dev/f3d`. Instalação em disco (`installer.rs`) é básica.
- Webcam UVC, bateria/EC (parcial via ACPI), emuladores extras.
- KAPI v1: `dma_alloc` assume físico==virtual.

## Armadilhas
- README.md está **defasado** (fala "etapa 1"); a verdade são `docs/` e o código.
- Código denso: linhas longas, vários comandos por linha — use `Edit` com trecho único.
- Assembly **só** em `global_asm!` (e `stubs.S`). Sem assets.
- `abi/kapi.rs`: só adicionar no fim.
- Hardware real: HP 2133 (VIA C7-M, Chrome9 `1106:3371`, HDA `1106:3288`, tg3 `14e4:169c`).

## Retomar em nova conversa (cole isto)
> Projeto Ferrix. Leia só `CLAUDE.md`. Tarefa: <…>. Arquivo: <…>. Última coisa feita: <1 linha>.
- 0.3.15: PS/2 com `input::service` (IRQ1/12 + timer). Mudanca da 0.3.14 no rx.c revertida (page fault no startx). NAO testado. (VIS)
- 0.3.16: /bin/gba embutido, menu "GBA (demo)" no rx.c, ROM tools/semente/demo.gba (modo 3). NAO testado no QEMU. (VIS)
- 0.3.17: GBA etapa 1 (IRQ, timers, DMA, IntrWait, LZ77/RLE/afins em hw.rs e bios.rs). NAO compilado: `make pkg-gba`. Falta: video modo 0/1 e sprites, save, som. (VIS)
- 0.3.18: GBA etapa 2 (ppu.rs: modos 0-5, sprites, fade). NAO compilado: `make pkg-gba`. Falta: janelas, alpha, save, som, modo janela. (VIS)
- 0.3.19: GBA mais rapido (opt-level 3, leitura direta de ROM/RAM, desenha 1 de 3 quadros). Sonic abre no QEMU. NAO compilado: `make pkg-gba`. (VIS)
- 0.3.20: GBA abre em janela no rx (T_GBA; /tmp/gba.fb e gba.keys; `gba -w`). NAO testado: `make pkg-gba`. (VIS)
- 0.3.21: submenu GBA com Sonic Advance (sonic1.gba) e Sonic Advance 2 (sonic.gba). NAO testado. (VIS)
- 0.3.21: corrigido "gba: nao abriu a ROM" (binario velho sem `-w`). gba nao e mais embutido no kernel: `make run` compila e poe em /home/live/gba. ROMs ficam em `./rons`.
- 0.3.22: greeter estilo LightDM (`dm.rs`, tty7), boot grafico por padrao (`text`/`3`/`single` = texto), Ctrl+Alt+F1..F7. Falta: trocar de VT com o desktop aberto, init estilo Linux (PID 1/inittab), mouse no greeter. (VIS)
- 0.3.23: fontes separados em pkg/<nome>/src (openbox, lightdm, terminal, notas, calculadora, arquivos, instalador, configuracoes, tarefas); rx.c so inclui. Ainda um binario so. rx.elf identico ao anterior. Falta: processos separados e instalador .fpk. (VIS)
- 0.3.24: Ctrl+Alt+F1..F6 com o desktop aberto (congela a sessao, guarda a tela; F7 volta), mouse no greeter, KLIMIT 0x9D000. Falta: init estilo Linux, apps como binarios separados, lightdm fora do kernel, instalador .fpk. (VIS)
- 0.3.25: runlevels estilo SysV (`init 0|3|5|6`, `runlevel`; sem PID 1 em userland) e `fpk list|install|remove` (`fpk.rs`, so /usr, some ao reiniciar). Falta: PID 1 real, lightdm fora do kernel, apps como binarios separados. (VIS)
- patch1 (VIS): GBA na janela do rx mais liso: `gba_draw` (desenho.c) com mapa de colunas 1x por chamada e linhas repetidas por `rep movsl` (antes 2 divisoes/pixel), `rfill` com `rep stosl`, so a area cliente do GBA e marcada suja, poll 16 ms com o GBA aberto. Rode `make userland`.
- patch2 (VIS): driver viachrome9: `Surface::fill/blit` por linha, `blit_scaled` (vizinho mais proximo exato, testado), `Blitter::scale`, linha horizontal rapida; kernel/fb.rs: `fill_rect` com `rep stosd`, snapshot/restore por linha, `wait_vsync` cede a CPU (yield) em vez de ficar parado ~15 ms/quadro. kernel/fb.rs NAO compilado nem testado no HP 2133.
- patch3 (VIS): pendrives em /mnt/<rotulo> (somente leitura) via BIOS INT 13h: `kernel/src/discos.rs` (drives 0x80..0x87, MBR ou superfloppy, arvore lida na 1a abertura), `kcore::fatfs` agora le FAT32 (testado no PC), flag `UFLAG` (bit 30 de `Ext::start`) em `home::read_ext`, /mnt e /roms somente leitura no vfs, "Pendrives" na barra lateral do app Arquivos. Sem pilha USB: so o que a BIOS lista (plugar antes de ligar). NAO compilado no kernel/QEMU.
- patch4 (VIS): lixeira no app Arquivos: Excluir em /home/live (ou /root) move para `<home>/.lixeira` (persiste no HOME; origem em `.lixeira/.info/`), menu "Restaurar (lixeira)" e "Esvaziar lixeira", item "Lixeira" na barra lateral; na lixeira ou fora do home apaga de vez (repetir Excluir). So userland (rx.c). Rode `make userland`.
- patch5 (VIS): pendrives sem os limites de FAT e de 32 GiB: FAT lida sob demanda em janelas de 16 setores (`fatfs::scan_with`/`chain_fn`, `discos::scan_vol`), extents de /mnt guardam o numero do cluster (26 bits) e `discos::map` converte em setor (ate 256 GiB com clusters de 4 KiB). kcore testado no PC; kernel NAO compilado.
- P01 (VIS): GBA tela cheia: `libc.c` memcpy/memset por dword, pacing em µs (`gba -f` grava fps em /tmp/gba.fps), `pit::micros` + PIT modo 2, syscall 88 (reboot/poweroff); menu Iniciar com Suspender/Reiniciar/Desligar/Sair. Rode `make userland`, `make gba-bin`, `make`. Kernel NAO testado no hardware.
- P02: `rx.elf` não é mais `include_bytes!`: mkimage o grava no pacote `FXDT` (LBA 1152, `kcore::datapack`) e `uland::load()` o lê por INT 13h no boot (~230 KiB livres no kernel). Relógio: `pit::micros()` interpola com TSC recalibrado a cada tick (`kcore::clock`); `task::sleep_us`/nanosleep sem arredondar para 10 ms (RTC periódico IRQ8, `pit::fine_arm`); `sched_yield` só troca se houver outro pronto. NAO compilado no kernel (sem rust-src): rode `make -s`.
- P03: só existe o wallpaper do lago. Desktop: `wall.jpg` embutido no rx (ou `/home/live/wallpaper.ppm`); login: `lago.565` (320x180 RGB565, `tools/mkwall.py`) no pacote FXDT, ampliado por `kcore::image::cover_row`. Configurações > Aparência só mostra o nome + dica. Rode `make userland`. NAO testado no kernel/QEMU.
- P04: fontes novas no rx (`userland/fonte-ui.bin` Inter 13 px proporcional; `fonte-mono.bin` DejaVu Sans Mono 8x16), geradas por `tools/mkfont.py`; `text()` s==1 e `gch()` blendam alfa; use `txw(str)` (nunca `8*len`) para larguras. Fora de ASCII 32..126 ou s>1 cai na fonte bitmap do kernel. FXDT agora no LBA 1152 (448 KiB). Rode `make userland`. NAO testado visualmente (sem QEMU aqui).
- P05 (VIS): troca de resolução (rx + kernel/fb.rs). Compila o rx e passa tests/modo_test.c; kernel NAO compilado. Rode `make userland` e `make -s`.
- P06 (VIS): xrandr (`make xrandr` -> out/xrandr -> /home/live). Testado no PC: libferrix, rx.c compila, kernel passa cargo check. NAO testado em QEMU/hardware.
- P09 (VIS): GBA na janela mais leve (rx + mgba). Testes no PC passam; NAO testado em QEMU/hardware.
- P07 (VIS): `pkg list|show|info|search|repo|install|remove` (`kernel/src/fpk.rs`, apelido `fpk`) sobre `kcore::pkgmgr` (dependências com versão, INDEX+sha256, rollback). Repo: `tools/mkindex.py DIR`; config `/etc/pkg/repo`. Testado no PC (12 testes); kernel só type-check com stubs, NAO compilado/QEMU. /usr segue na RAM.
- P08 (VIS): `pkg update|upgrade|autoremove|pin|unpin|updates|fontes` (fontes em `/etc/pkg/fontes`, cache `/var/lib/pkgidx/`), `sudo` lê `/etc/sudoers` (`kcore::sudoers`), Configurações ganhou a página Atualizações (rode `make userland`). Testado no PC (kcore); kernel só type-check com stubs; C só compilou. Substitui `/etc/pkg/repo` do P07.
- P10 (VIS): `kernel/src/power.rs` + `kcore::{acpi,thermal}`: desligar (S5) e reiniciar (RESET_REG) por ACPI antes das portas de emulador, `/proc/power`, comandos `acpi` e `ventoinha [status|auto|max|ec-dump]`, linhas Temperatura/Ventoinha/ACPI em Configurações > Sistema. Controle da ventoinha só com `/etc/ventoinha.conf` (EC do 2133 NAO mapeado). Sem S3, bateria nem tampa. kcore testado no PC; kernel só type-check; NADA testado no HP 2133.
- P11 (parcial, VIS): engine 2D da Chrome9 (`accel on`, desligado por padrão), só console. Testado em simulador no PC; kernel/QEMU/2133 NAO.
- ATENCAO: no a.zip de 2026-12-16 faltam arquivos do P08 (`kcore/src/sudoers.rs`, doc 08; `fpk.rs`/`pkgmgr.rs` sem update/upgrade).
- P12: `kcore::f3d` (3D por software, só memória; cor chapada). Testado no PC; nada no kernel usa ainda.
- P13: `kcore::f3d::r2` + comando `f3dbench`. Testado no PC e no QEMU; números do HP 2133 pendentes. Para compilar o kernel no ambiente do Claude: apt `rustc-1.97 cargo-1.97 rust-1.97-src` + `PATH=/usr/lib/rust-1.97/bin:$PATH RUSTC_BOOTSTRAP=1 make -s`.
- P14 (parcial): `pkg/f3d` (libf3d.a + `f3ddemo`, `make f3d`), `r2::{Frame,render_tris,Texture::update,Opts::load}`. QEMU ok (cubo/corredor); 2133 NAO medido; backend TinyGL pendente; `gba` dá page fault eip=080d8640 (anterior ao P14).
- P15: Ajustes com 12 páginas, `/home/live/.config/ferrix.conf` lido no boot do rx. Boot-apply testado no QEMU; gravação pela UI NAO testada. Som/ventoinha/apps padrão só salvam. Rode `make userland`.
- P16 (parcial): "Abrir com" (`pkg/arquivos/src/{assoc.h,abrircom.c}`), testado no PC (`tests/assoc_test.c`); rx compila; clique/menu NAO testado em QEMU/2133. Tema/Iniciar com busca/snap = P16b. Rode `make userland`.
- P17: rede por cabo (`tg3_eth::nic`, NAO testado no 2133) e e1000 (testado no QEMU: DHCP/ping/HTTP); `make` agora sempre recompila o rx (menu Iniciar antigo). Wi-Fi = P17b.
- P17b (parcial): `kwifi::sta` + caixa de senha; testados só no PC. Falta rádio (ID da placa) e adaptador no kernel.
- P17c: `tplink_wifi::ssb` (placa do 2133 = BCM4311 14e4:4312). Aguarda log do 2133 e firmware b43. O .exe da HP (sp42486) nao serve ao b43-fwcutter. Log do 2133 sem linha `eth:`.
- P17d: correções no tg3 e log de rede; aguarda FERRIX.LOG do 2133 com cabo.
- P18 (parcial): NTP; testado só no PC. Falta TLS e pkg online.
- P19: `kernel/src/usb.rs` (EHCI, polling) + `kcore::usbproto` + `kcore::fatw` (escrita FAT16/32, testada no PC); /mnt/<vol> gravável via `discos`; `rmdir /mnt/<vol>` ejeta. NAO compilado no kernel real nem testado no 2133: `make -s 2>&1 | tail -20`. Falta UHCI/OHCI/HID (P19b).
- P20: fechamento sem hardware — testes do PC (kcore 105, knet 3, kwifi 9, tplink_wifi 8, hda2133 31, tg3_eth 6, viachrome9 38, gba 14, libferrix 2) e `make userland` ok; README/ESTADO/MAPA/BUILD-TESTE/PLANO atualizados. Medições no 2133, `make test` e imagem de release ficaram para o usuário (ver `PLANO.md`, P20b).
- P21: `make test` passa no QEMU 8.2 / rustc 1.91 (warnings removidos; teste de RAM aceita 3070 MiB).
- P22: LOG.TXT substitui FERRIX.LOG (regravar pendrive); autosave do HOME; instalado (FXIN) persiste a árvore toda.
- P23: EHCI só liga com boot ATA/SATA (corrige "erro de gravacao do disco (BIOS)", causa provável); hotplug USB off no boot por pendrive. Kernel NÃO compilado.
- P24: Instalador copia a ROMS (antes era removida da MBR). Kernel NÃO compilado; reinstalar para testar.
- P25: partição única (substitui P24); log no setor 2048 fora da MBR. Kernel e mkimage NÃO compilados.
- P26: USB nativo ligado por padrao no Live; entrada "USB pela BIOS" (usbbios) como reserva; se o pendrive nao for reencontrado, reinicia. Compila; nao testado em hardware.
- P27: instalador copia 64 KiB por chamada (antes 16 KiB). Compila; tempo nao medido.
- P28: bug no 2133: "pendrive de boot nao encontrado" com USB nativo. Padrao voltou para BIOS; `usbnativo` insiste 5 s e mostra PORTSC. Causa ainda desconhecida.
- P29: instalador copia o /home aos pedacos (nao congela no fim) e 4 blocos de 64 KiB por quadro. Compila; nao testado.
- P30: sistema instalado reiniciava em loop no 2133. Suspeita: EHCI ligava no boot pelo HD. Agora so com `usbnativo`. Disco com marca FXIN inicia no QEMU; causa nao confirmada no hardware.
- P26: FAT32 só no PC (opt-in). Falta kernel (2/3) e Instalador (3/3).
- P27: instalador copia 64 KiB por chamada (antes 16 KiB). Compila; tempo nao medido.
- P28: bug no 2133: "pendrive de boot nao encontrado" com USB nativo. Padrao voltou para BIOS; `usbnativo` insiste 5 s e mostra PORTSC. Causa ainda desconhecida.
- P29: instalador copia o /home aos pedacos (nao congela no fim) e 4 blocos de 64 KiB por quadro. Compila; nao testado.
- P30: sistema instalado reiniciava em loop no 2133. Suspeita: EHCI ligava no boot pelo HD. Agora so com `usbnativo`. Disco com marca FXIN inicia no QEMU; causa nao confirmada no hardware.
- P27 (VIS): GBA janela sem teto de 30 fps, contador de quadro, gba.fps (desenho segue no Openbox). Compila; NAO testado em QEMU/2133.
- P28 (VIS): init ADI no hda2133, /dev/dsp, som no gba. Compila; NAO testado em QEMU/2133.
- P29 (VIS): bus master nas pontes + TCSEL no hda2133; linha "som: lpib" no log. NAO testado no 2133.
- P24a: RTL8188EUS (USB) so e detectado (usb.rs + usbproto; mensagem no comando wifi). kcore testado; kernel NAO compilado. Falta: USB com boot por pendrive, firmware, radio TX/RX, ligar no kwifi.
- P24b: boot por pendrive com `usbnativo` (menu avancado) passa o disco de boot para o EHCI. NAO compilado no kernel nem testado. Falta: firmware, radio TX/RX, ligar no kwifi.
- P24c: firmware do RTL8188EUS (firmware/rtlwifi, do driver GPL) + power-on em kcore::rtl8188e, disparado pelo comando wifi. Imagem compila (Rust 1.97); kcore 108 testes. Nao testado em hardware. Falta: MAC/EFUSE, init do MAC/BB/RF, TX/RX, varredura, ligar no kwifi.
- P25: USB: debounce + 3 tentativas na deteccao, trava unica para E/S, pendrives pelo EHCI em vez da BIOS desligada, firmware carregado uma vez. Compila; nao testado em hardware. Falta: UHCI/OHCI, HID, hub.
- P26: USB nativo ligado por padrao no Live; entrada "USB pela BIOS" (usbbios) como reserva; se o pendrive nao for reencontrado, reinicia. Compila; nao testado em hardware.
- P27: instalador copia 64 KiB por chamada (antes 16 KiB). Compila; tempo nao medido.
- P28: bug no 2133: "pendrive de boot nao encontrado" com USB nativo. Padrao voltou para BIOS; `usbnativo` insiste 5 s e mostra PORTSC. Causa ainda desconhecida.
- P29: instalador copia o /home aos pedacos (nao congela no fim) e 4 blocos de 64 KiB por quadro. Compila; nao testado.
- P30: sistema instalado reiniciava em loop no 2133. Suspeita: EHCI ligava no boot pelo HD. Agora so com `usbnativo`. Disco com marca FXIN inicia no QEMU; causa nao confirmada no hardware.
- fix instalador (VIS): sistema instalado nao bootava (tela preta + reinicio): o instalador zerava as entradas extras da MBR, apagando `ksect` (bytes 508..510, dentro da 4a entrada) e o boot carregava 0 setores do kernel. Agora `installer.rs` salva/restaura esses 2 bytes. Reparo de disco ja instalado: copiar os bytes 508..510 do MBR do pendrive live. NAO compilado (sem rust-src): rode `make -s`.
- P00 (VIS): fontes LCD (rx.c gal/abc, mkfont.py). rx testado no QEMU 1280x720; tearing/QEMU-DISPI pendentes (kernel nao compilado aqui).
- P01 (VIS): tearing/QEMU 1280x720 (fb.rs dispi_pages, flip; desenho.c blit). fb.rs so passou cargo check com stubs; kernel NAO compilado/testado.
- 0.3.14: app Arquivos: coluna Tamanho + barra de rolagem; ordenar (F3: nome/tamanho/tipo, pastas antes); busca incremental (digite o comeco do nome); historico Alt+Setas e botao voltar; Ctrl+H mostra ocultos (padrao: escondidos); Ctrl+A. Logica em `pkg/arquivos/src/fmlogic.h` (teste: `tests/fmlogic_test.c`). Sem data de modificacao: o stat do kernel nao devolve mtime. (VIS)
- 0.3.26: janela do QEMU encolhe e cresce de 800x600 a 1280x720 (`zoom-to-fit=on` no gtk: com `off` o gtk travava o minimo; `kcore::edid::fit_win`); mouse absoluto via vmmouse (`-machine vmport=on`, `input.rs` vm_enable/vm_drain -> EV_ABS, rx `abs_apply`): ponteiro do hospedeiro = ponteiro do Ferrix, sem Ctrl+Alt+G. Hardware real/sem vmport: PS/2 relativo como antes. NAO testado no QEMU. (VIS)

- P64 (universal): `kcore::hwdb` + `lshw [-s]` (perfil HP 2133 x genérico, lacunas de driver); instalador `.epe` (`epe install|list|remove`, duplo clique, `tools/mkepe.py`); `docs/SKILL.md`; `tools/patch.py` acumula em `patch-acumulativo-00.zip`. Plano P65–P74 em `docs/PLANO-UNIVERSAL.md`. Kernel NÃO compilado aqui.

- P65: build corrigido (kernel.ld relativo + guarda `target/.ferrix-root`); `syscall_ext.rs` (futex, getrandom, _llseek, time64...) para binários Rust/musl. Type-check no PC ok; NAO compilado i686 nem testado no hardware.

- P65b: `kcore::uhci` (testado) + `kernel/src/uhci.rs` (enumeração) + `discos::hotplug_idle`. Sem bulk/HID/OHCI ainda. NAO compilado i686.

- P65c: pendrive via UHCI (drives 0xC0+) em `uhci.rs`; `discos.rs` despacha por faixa. NAO compilado i686/testado.
- P76: rdesk com atalhos `.desktop` em /home/live/Desktop, Lixeira, selecao translucida e janelas de vidro. NAO compilado i686 (so check no host).
- P77: app Fotos (pkg/app-fotos) + decodificador libferrix::imagem (JPEG baseline/BMP/PPM). NAO compilado i686 (so check no host).
- P78: janelas do rdesk: vidro so nas faixas da moldura (mais leve), opacidade menor.
- P79: botoes minimizar/maximizar/fechar estilo Win7 (grupo colado, vermelho no fechar).
- P82: terminal do rdesk entende cores ANSI SGR e blocos/caixas Unicode; janela 840x420 (neofetch correto). Gráfico NAO compilado i686.
- P83: icones = Oxygen (userland/oxygen.dat, libferrix::icones, Tela::icone); arte() por retangulos e icons*.bin removidos. NAO compilado i686 (so check no host).
- P84: terminal sem mensagem inicial. P85: botao Iniciar = logo radioativo (tools/iniciar-ferrix.png).
- P86: cursor = userland/cursor.dat (capitaine, tools/mkcursor.py) em rdesk e login; login redesenhado; botao nao focado com vidro. NAO compilado i686.
- P101-103: sem "Instalar Ferrix" no sistema instalado e GBA sem textos (101); neofetch em pkg proprio (102, patch 5); binario/pkg `instalador` (103, patch 6). Nao compilado/testado em i686.
- P104: uptime/free/lscpu/whoami/hostname em pkgs (`make cmds`). Nao compilado em i686.
- P105: id/version/uname/lsmod/lspci em pkgs (`make cmds`). Nao compilado em i686.
- P106: Ajustes = Painel de Controle por categoria + resolucao (Efeito::Resolucao -> Fb::trocar + execve rdesk). Nao compilado em i686.
- P107: Ajustes > Personalizacao: temas (cor + papel) em `app_ajustes::TEMAS`; Efeito::Tema/Cor. Nao compilado em i686.
