# Ferrix

Sistema operacional Unix-like escrito do zero em **Rust** (userland gráfico em C), para o HP 2133 (VIA C7-M, 32 bits) e PCs i686.
Boot por BIOS direto do pendrive, sem assets e sem assembly solto (só dentro de `global_asm!`). Código dos patches 1–20; a verdade sobre o
que existe está em `docs/05-ESTADO.md`, o que falta em `PLANO.md` e o histórico em `docs/patches/INDEX.md`.

## O que existe
- **Base:** boot BIOS + E820, GDT/IDT/PIC/PIT, paginação, processos (fork/exec), syscalls Linux i386, tmpfs/proc/dev, TTY/login/shell, módulos `.ko`.
- **Desktop (`rx`):** janelas, terminal, Arquivos (copiar/colar, "Abrir com"), Configurações, menu Iniciar, papel de parede.
- **Armazenamento:** `/home` e `/root` persistentes em disco; `/roms` (FAT16, leitura); **`/mnt/<rótulo>` com leitura e escrita** em FAT16/32 para discos da BIOS e **pendrives USB 2.0** com hotplug (`rmdir /mnt/<rótulo>` ejeta).
- **Rede:** ARP/IP/ICMP/UDP/DHCP/DNS/TCP, cabo (tg3/e1000), NTP, `get`/`browse` HTTP; WPA2 (lógica pronta, rádio pendente).
- **Gráficos/jogos:** Chrome9 2D (opcional), F3D (3D por software), emulador GBA, gerenciador de pacotes `pkg` (.fpk).
- **Energia/som:** ACPI (desligar, ventoinha), HDA.

## Como construir e testar
Ver `docs/04-BUILD-TESTE.md`. Resumo: `cargo test -q -p kcore` (e demais crates), `make userland`, `make -s 2>&1 | tail -20`, `make run` (QEMU), `make test` (bateria completa).
Gravar pendrive: `sudo tools/gravar-usb.sh /dev/sdX` (APAGA o disco). Para trabalhar com o Claude: `prompt.md` e `CLAUDE.md`.

## Documentação
`docs/00-TOKENS.md` hábitos · `01-MAPA.md` arquivo→função · `02-ARQUITETURA.md` · `03-RECEITAS.md` · `04-BUILD-TESTE.md` · `05-ESTADO.md` · `06-ARQUIVOS.md` · `patches/` (um documento por patch).
