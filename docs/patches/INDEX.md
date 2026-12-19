# Patches concluídos (um por linha: número · nome · resumo · doc)
Patches 1–5 (antes do plano; sem doc individual, ver `docs/05-ESTADO.md`): GBA na janela mais liso · driver viachrome9 2D · pendrives FAT16/32 em /mnt · lixeira · pendrive sem limite de FAT/32 GiB.
01 · GBA tela cheia + energia · relógio µs, memcpy dword, pacing; Suspender/Reiniciar/Desligar/Sair no Iniciar · docs/patches/01-gba-tela-cheia-energia.md
02 · Base do kernel: folga + relógio · rx.elf fora do kernel (pacote FXDT no LBA 1152), micros() por TSC, nanosleep/sleep_ms em µs (RTC 1024 Hz), sched_yield barato · docs/patches/02-base-kernel-folga-relogio.md
03 · Wallpaper único (lago) · só o lago no desktop e no login (kernel desenha `lago.565` do pacote FXDT); cenas/lista removidas; `wall.bin` apagado · docs/patches/03-wallpaper-unico-lago.md
04 · Fonte do sistema · atlas antialias: UI proporcional (Inter 13 px) e terminal monoespaçado (DejaVu Sans Mono), `tools/mkfont.py`, `txw()` p/ larguras; pacote FXDT passa para LBA 1152 (448 KiB) · docs/patches/04-fonte-do-sistema.md
05 · Troca de resolução · mode_set() único no rx, confirmação de 15 s, passo de linha real (VBE 4F06), rollback no kernel · docs/patches/05-resolucao.md
06 · Modos de vídeo + xrandr · EDID (VBE 4F15), 1024x600, libferrix, pkg/xrandr, comando no terminal do rx · docs/patches/06-xrandr.md
07 · pkg núcleo · `kcore::pkgmgr` (versões, dependências, INDEX com sha256, instalar/remover limpo), comando `pkg` no terminal do kernel, `tools/mkindex.py` · docs/patches/07-pkg-nucleo.md
08 · pkg update/upgrade + sudoers · fontes em /etc/pkg/fontes, cache de índice, upgrade com rollback, autoremove, pin, /etc/sudoers, Configurações > Atualizações · docs/patches/08-pkg-update-sudo.md
10 · Energia ACPI + ventoinha (leitura) · desligar S5/reiniciar por ACPI, temperatura do C7, `ventoinha`/`acpi`, /proc/power, controle do EC só por config · docs/patches/10-energia-acpi-ventoinha.md
09 · Jogo sem lag na janela · só linhas que mudaram, desenho direto sem recompor/vsync, 30 fps · docs/patches/09-jogo-sem-lag.md
11 · Chrome9 engine 2D (parcial) · fill/cópia por MMIO com autoteste, `accel on|off`, console/rolagem; não testado no hardware · docs/patches/11-chrome9-engine-2d.md
12 · F3D-1 · API 3D em ponto fixo no kcore (matrizes, clipping, raster exato), cubo em memória · docs/patches/12-f3d-nucleo.md
13 · F3D-2 · texturas com perspectiva, mipmaps, Z 16 bit, Gouraud, fog, blocos 64x64, comando `f3dbench` (MMX/SSE) · docs/patches/13-f3d-texturas-z.md
14 · F3D-3 (parcial) · libf3d.a (API C), f3ddemo (cubo, corredor, gba em textura), menu Demos 3D no rx; backend TinyGL e /dev/f3d pendentes · docs/patches/14-f3d-integracao.md
15 · Configurações ampliadas · páginas Som/Energia/Mouse/Data e hora/Apps padrão, gravação em ~/.config/ferrix.conf e reaplicação no boot · docs/patches/15-configuracoes.md
16 · Abrir com · submenu Abrir com ▸, associações por extensão (/etc/abrir-com, ~/.config/abrir-com), "Sempre", .gba→GBA, .ppm→papel de parede; tema/Iniciar ficaram no P16b · docs/patches/16-abrir-com.md
17 · Rede pelo cabo + menu Iniciar · TX/RX do tg3 (não testado no 2133), e1000 p/ QEMU, DHCP renova, cache DNS, get/curl/route; rx.elf sempre recompilado · docs/patches/17-rede-cabo.md
17b · Wi-Fi (parcial) · estação WPA2/CCMP `kwifi::sta` (AP simulado), senha no painel; rádio pendente · docs/patches/17b-wifi-estacao.md
17c · Wi-Fi (parcial) · enumeração SSB da BCM4311 e nomes do firmware no log; rádio pendente · docs/patches/17c-wifi-ssb.md
17d · Cabo (não testado no 2133) · D3→D0, PHY religado, MAC da SRAM, diagnóstico no log · docs/patches/17d-cabo-tg3.md
18 · Internet 2 (parcial) · NTP (`sudo ntp`) e gravação do relógio; TLS/pkg online pendentes · docs/patches/18-ntp.md
19 · USB + pendrive com escrita (parcial) · EHCI + BOT/SCSI (`usb.rs`, `kcore::usbproto`), hotplug por poll, FAT16/32 com escrita (`kcore::fatw`), /mnt gravável, ejetar; UHCI/HID no P19b · docs/patches/19-usb-pendrive-escrita.md
20 · Fechamento (sem hardware) · testes do PC e `make userland` conferidos; README/ESTADO/MAPA/BUILD-TESTE/PLANO atualizados; medições, `make test` e release pendentes (P20b) · docs/patches/20-fechamento.md
21 · Testes do QEMU · 3 warnings removidos e RAM esperada corrigida; `make test` OK · docs/patches/21-testes-qemu.md
22 · Log e persistência · LOG.TXT completo, autosave, sistema instalado persiste a árvore toda · docs/patches/22-log-persistencia.md
23 · Gravação pela BIOS · EHCI não é ligado se o boot pode ser USB (`kcore::edd`) · docs/patches/23-gravacao-bios-usb.md
24 · Instalador e ROMS · copia a ROMS para o disco alvo · docs/patches/24-instalador-roms.md
25 · Partição única · MBR só com / e /home; sem ROMS; log fora da MBR · docs/patches/25-particao-unica.md
26 · FAT32 (1/3) · script e opção FERRIX_FAT32=1 no install.sh · docs/patches/26-fat32-formato.md
27 · GBA janela 60 fps · sem teto de 30, contador de quadro, desenho pelo Openbox, gba.fps · docs/patches/27-gba-60fps.md
28 · Som no GBA · init ADI, /dev/dsp, áudio do mGBA · docs/patches/28-som-adi-gba.md
29 · Som: DMA · pontes PCI, TCSEL, diagnóstico lpib/pico · docs/patches/29-som-dma.md
q01 · LightDM nítido · JPEG 1280x720 decodificado no kernel (`kcore::image`), fundo montado na RAM, framebuffer do kernel em WC, lago.565 fora do pacote · testado no QEMU, não no 2133
q02 · Console rápido · rolagem redesenha só as células que mudaram, sem ler o framebuffer · testado no QEMU, não no 2133
q03 · Velocidade · rx copia/preenche memória por palavras e usa -O2; kcore com opt-level=2 · testado no QEMU, ganho não medido no 2133
q04 · GBA em janela · quadro em memória compartilhada, rx acorda por quadro (socketpair), ampliação 2x direta · compilado (rx, gba), kernel não compilado aqui · não medido no 2133
q05 · GBA núcleo e ritmo · gba compilado com -mtune=c3-2, pulo de quadro em degraus (1/2, 2/3, 3/4) em janela e tela cheia · compilado, não medido no 2133
q06 · QEMU em 1280x720 · kernel prefere 1280x720 quando o BIOS de vídeo é o do QEMU (SeaBIOS), tools/qemu-720.sh · não compilado (sem Rust aqui)
volume · menu de volume na barra (ícone, /proc/volume, mudo, roda do mouse) · rx compilado, kernel não compilado aqui · não testado no QEMU
b43 · Wi-Fi etapa 1: carrega o microcodigo e loga a resposta · compilado, testado so com chip simulado · docs/patches/b43-ucode.md
- 32 — resolução: redesenho pós-xrandr, janelas dentro da tela, Voltar restaura geometria
- 33 — estabilidade: Notas sem perda de dados, teclas soltas ao acordar
- 39 — Tarefas: RAM em MB e CPU % (/proc/stat)
- 40 — botão direito na barra: Gerenciador de Tarefas
- 41 — Ajustes: /proc/power só cache, sensores via refresh fora do lock
- 42 — crash de programa: líder órfão, wait do rx limitado, log crash
- 43 — fechamento do pacote Gerenciador (checklist de testes)
- 44 — GBA como app (tela preta + Abrir ROM), sem atalhos Sonic
- 45 — crash de app: janela de erro + log urgente no pendrive
- 46 — segurança: kill só do dono/root, kill(pid,0) não mata
- 47 — energia: 'Suspender' vira 'Apagar a tela'; desligar espera GBA/cópia e trata recusa
- 48 — S3 real etapa 1: ler FACS (plano em docs/PLANO-S3.md)
- 49 — correção: #PF ao ler tabelas ACPI com RAM > 128 MiB
- 50 — terminal gráfico executa os comandos do tty (syscall 503)
- 51 — fonte Source Serif 4 (Caption 13) na UI; desligar/reiniciar sem texto
- 52 — som de abertura ao iniciar o desktop (/home/live/abertura.raw → /dev/dsp)
- 53 — logo 'Ferrix' (azul) em Configurações > Sobre
- 54 — UI: barra de tarefas sem sobreposição, título por pixels, nova moldura/paleta, tema claro corrigido
- 55 — Interface 2.0: janelas arredondadas, cartões/abas, tema claro corrigido (box/lf)
- 56 — menu de contexto da barra não acende o botão Menu
- 00 — fontes com suavização de subpixel LCD (estilo ClearType); atlas 3 bytes/pixel
- 01 — tearing: 2 páginas (Bochs DISPI, ioctl 0x4621) + vsync por TSC; QEMU sempre 1280x720
- 57 — Rnemo: gerenciador de arquivos com layout do Nemo (menus, migalhas, sidebar, grade/lista)
- 58 — area de trabalho: Lixeira e Instalador na grade de icones
- 59 — correcao: rx.elf menor (pacote de dados passava do limite)
- 61 — HP 2133: vsync so em area suja grande (menos CPU no mouse/hover)
- 62 — visual: sem sublinhados azuis, Personalizar, cantos suaves, arrasto rapido, icones BeOS
- 63 — teste.sh: QEMU 1280x720 redimensionavel, desktop acompanha a janela
- 64 — base universal: hwdb/lshw, instalador .epe (duplo clique), docs/SKILL.md, tools/patch.py + patch-acumulativo-00
| 65 | Build: linker script relativo + guarda de cache; syscalls Rust/musl (futex, getrandom, time64...) | `docs/patches/65-build-syscalls-rust.md` |
| 66 (65b) | UHCI: enumeração LS/FS + hotplug no laço ocioso | `docs/patches/66-uhci-hotplug.md` |
| 67 (65c) | Pendrive USB 1.1 sobre UHCI (Bulk-Only/SCSI), drives 0xC0+ | `docs/patches/67-uhci-pendrive.md` |
| 68 | OpenGL 1.1 no Ferrix: libGL (TinyGL + fxgl + GLU), `make gl`, gldemo | `docs/patches/68-opengl-libgl.md` |
- 69 apps-separados.md: apps em crates proprios, sem C
- 70 kernel-alto.md: kernel acima de 1 MiB (make ALTO=1)
| 76 | rdesk: atalhos .desktop, Lixeira, selecao translucida, janelas de vidro | `docs/patches/76-rdesk-desktop-vidro.md` |
| 77 | rdesk: visualizador de fotos (JPEG baseline, BMP, PPM) | `docs/patches/77-rdesk-fotos.md` |
| 78 | rdesk: moldura de vidro mais transparente e leve | `docs/patches/78-rdesk-vidro-leve.md` |
| 79 | rdesk: botoes de legenda estilo Win7 (vidro, icones novos) | `docs/patches/79-rdesk-botoes-win7.md` |
| 80 | rdesk: wallpaper e fotos bem mais rapidos (leitura unica + cache; JPEG rapido + decodificacao reduzida de fotos grandes) | `docs/patches/80-rapido-wallpaper-fotos.md` |
| 81 | rdesk: terminal com editor de linha (setas, historico, Tab, Ctrl+*), rolagem, prompt/cd reais | `docs/patches/81-terminal-editor-linha.md` |
| 82 | rdesk terminal: cores ANSI, blocos Unicode e janela larga (neofetch) | `docs/patches/82-terminal-cores-neofetch.md` |
| 83 | rdesk/login: todos os icones trocados pelo tema Oxygen (KDE), embutidos via tools/mkoxygen.py | `docs/patches/83-icones-oxygen.md` |
| 86 | cursor capitaine-cursors (seta sem bandeira), login novo, botoes nao focados com vidro | `docs/patches/86-cursor-capitaine-login.md` |
| 87 | login.dat comprimido no kernel (estourava o KLIMIT: 634656 > 585728) | `docs/patches/87-login-comprimido-klimit.md` |
| 89 | login no estilo do rdesk: janela de vidro, barra inferior, sem avatar/relogio grande | `docs/patches/89-login-estilo-rdesk.md` |
| 90 | login: papel de parede (wall.jpg no pacote de dados), moldura/botoes iguais aos do rdesk, sem barra inferior | `docs/patches/90-login-papel-de-parede-moldura.md` |
| 91 | rdesk: botoes de apps nao focados na barra de tarefas sem degrade/borda (so o icone) | `docs/patches/91-barra-sem-degrade-nao-focado.md` |
| 92 | login: mouse absoluto (vmmouse) no modo teste | `docs/patches/92-login-mouse-absoluto.md` |
| 93 | boot padrao verbose: banner e unidades "Starting/Started" na tela | `docs/patches/93-boot-verbose-padrao.md` |
| 94 | GBA: icone recortado do PNG no .desktop, menu Iniciar e Desktop | `docs/patches/94-gba-icone.md` |
| 95 | rdesk: menu Iniciar translucido como a barra e as janelas | `docs/patches/95-menu-iniciar-vidro.md` |
| 96 | instalador: mouse nao some durante a copia (entrega de entrada a cada 64 KiB) | `docs/patches/96-instalador-mouse.md` |
| 97 | Fotos: abre vazio, barra de ferramentas estilo IrfanView (Oxygen) | `docs/patches/97-fotos-vazio-barra.md` |
| 98 | Iniciar: brilho amarelo no hover no lugar do quadrado translucido | `docs/patches/98-iniciar-brilho-amarelo.md` |
| 99 | GBA: janela no rdesk (Abrir ROM...) e duplo clique numa .gba roda o emulador | `docs/patches/99-gba-janela-rom.md` |
| 100 | Desktop so com a Lixeira por padrao; Iniciar > botao direito > Enviar para a area de trabalho | `docs/patches/100-desktop-so-lixeira-enviar.md` |
| 101 | sem "Instalar Ferrix" no sistema instalado; GBA sem textos | `docs/patches/101-sem-instalar-gba-limpo.md` |
| 102 | patch 5: programas de terminal em pkgs separados (neofetch primeiro) | `docs/patches/102-neofetch-pkg.md` |
| 103 | patch 6: instalador como pkg separado | `docs/patches/103-instalador-pkg.md` |
| 104 | patch 5 (cont.): uptime, free, lscpu, whoami, hostname em pkgs separados | `docs/patches/104-comandos-pkgs.md` |
| 105 | patch 5 (cont.): id, version, uname, lsmod, lspci em pkgs separados | `docs/patches/105-comandos-pkgs-2.md` |
| 106 | Ajustes no layout do Painel de Controle (Win7) + troca de resolucao | `docs/patches/106-ajustes-painel-resolucao.md` |
| 107 | Ajustes: Personalizacao (temas) no layout do Windows 7 | `docs/patches/107-ajustes-personalizacao-temas.md` |
