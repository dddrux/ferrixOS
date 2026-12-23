# Ferrix

Sistema operacional Unix-like escrito do zero em **Rust** (userland gráfico também em Rust), para o HP 2133 (VIA C7-M, 32 bits) e PCs i686.
Boot por BIOS direto do pendrive, sem assets e sem assembly solto (só dentro de `global_asm!`). Código dos patches 1–20; a verdade sobre o
que existe está em `docs/05-ESTADO.md`, o que falta em `PLANO.md` e o histórico em `docs/patches/INDEX.md`.

## O que existe
- **Base:** boot BIOS + E820, GDT/IDT/PIC/PIT, paginação, processos (fork/exec), syscalls Linux i386, tmpfs/proc/dev, TTY/login/shell, módulos `.ko`.
- **Kernel:** teto de ~636 KiB no modo padrão; `make ALTO=1` carrega o kernel acima de 1 MiB (~1,6 MiB, ver docs/patches/70). `make tamanho` mostra o que mais pesa.
- **Desktop (`rdesk`, Rust):** janelas, 4 áreas de trabalho, painel, menu Iniciar, papel de parede. Os apps ficam em crates próprios (`pkg/app-arquivos`, `app-terminal`, `app-notas`, `app-calculadora`, `app-ajustes`) e o desktop só os hospeda via a trait `Aplicativo` (`libferrix::app`). Atalhos: Ctrl+Alt+T/F/N/C/A abrem Terminal/Arquivos/Notas/Calculadora/Ajustes.
- **Armazenamento:** `/home` e `/root` persistentes em disco; `/roms` (FAT16, leitura); **`/mnt/<rótulo>` com leitura e escrita** em FAT16/32 para discos da BIOS e **pendrives USB 2.0** com hotplug (`rmdir /mnt/<rótulo>` ejeta).
- **Rede:** ARP/IP/ICMP/UDP/DHCP/DNS/TCP, cabo (tg3/e1000), NTP, `get`/`browse` HTTP; WPA2 (lógica pronta, rádio pendente).
- **Gráficos/jogos:** Chrome9 2D (opcional), F3D (3D por software), emulador GBA, gerenciador de pacotes `pkg` (.fpk).
- **Energia/som:** ACPI (desligar, ventoinha), HDA.

## Como construir e testar
Ver `docs/04-BUILD-TESTE.md`. Resumo: `cargo test -q -p kcore` (e demais crates), `make -s 2>&1 | tail -20`, `make run` (QEMU), `make test` (bateria completa).
Gravar pendrive: `sudo tools/gravar-usb.sh /dev/sdX` (APAGA o disco). Para trabalhar com o Claude: `prompt.md` e `CLAUDE.md`.

## Documentação
`docs/00-TOKENS.md` hábitos · `01-MAPA.md` arquivo→função · `02-ARQUITETURA.md` · `03-RECEITAS.md` · `04-BUILD-TESTE.md` · `05-ESTADO.md` · `06-ARQUIVOS.md` · `patches/` (um documento por patch).

## Console web e UEFI experimental

- `make chrome` habilita [HTTPS, JS e CSS no Ferrix Web](docs/patches/117-chrome.md) com o motor do Chrome no Linux. Na VM, entre com `live` e senha `live`, abra Ctrl+Alt+B, pressione Ctrl+G e digite `example.com`.
- `make navegador` inicia uma VM isolada. Entre com `live` e senha `live`, pressione **Ctrl+Alt+B** e digite `example.com`. [Ferrix Web, navegador HTTP nativo](docs/patches/115-navegador.md).
- `make browser` abre um servidor local para usar o desktop i686 em uma aba. Requer QEMU, Node.js 22 e npm. A sessão é temporária.
- `make uefi` gera os executáveis de diagnóstico IA32 e X64 após instalar os alvos Rust. O desktop completo continua no boot BIOS.

Consulte [como testar no Google Chrome](docs/CHROME.md) e [as 52 ferramentas UEFI, medições e limites da HAL](docs/patches/114-resgate.md). Para testar a Ethernet RTL8139 emulada, use `make RTL8139=1 live-image` e `FERRIX_SECOND=rtl8139 python3 tests/live_net.py`.
