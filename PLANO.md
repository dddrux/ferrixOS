# PLANO — Ferrix: o que falta depois do P20

**Plano universal (P64–P74, hardware genérico, USB, Rustcraft, 3D, estabilidade): `docs/PLANO-UNIVERSAL.md`.** **Próximos:** qualidade/velocidade/GBA em `docs/PLANO-QUALIDADE.md` (patches q01–q05).

Esta lista só tem o que **falta**. Ao terminar um patch: apague a seção dele daqui, escreva `docs/patches/NN-nome.md`
(modelo em `docs/patches/_MODELO.md`) e acrescente uma linha em `docs/patches/INDEX.md`. Regras completas em `prompt.md`.
Um patch por rodada. Zip = `patch-NN.zip` (NN = número abaixo; `b` = continuação), só com os arquivos alterados. Os patches 1–20 foram entregues; esta lista não está vazia porque vários itens dependem de teste no HP 2133.

Hardware alvo: HP 2133 (VIA C7-M ~1,2 GHz, VIA Chrome9 sem 3D útil, 1-2 GB RAM, Wi-Fi TP-Link). Sem internet no PC de desenvolvimento do Claude:
tudo é testado no PC por `cargo test` (kcore/knet/kwifi/drivers) e `gcc` (userland); kernel e hardware só pelo usuário.

## Problemas conhecidos que entram nos patches (do uso real)
- (P01 feito: GBA em tela cheia — ver `docs/patches/01-gba-tela-cheia-energia.md`; se ainda lagar no hardware, medir com `gba -f` e abrir novo patch de correção.)
- (P02 feito: rx.elf saiu do kernel → ~250 KiB livres; ver `docs/patches/02-base-kernel-folga-relogio.md`. Conferir o número real com `make -s`.)

---

## P11b — Chrome9: o que sobrou do P11
- Só depois de `accel on` passar no 2133. Cursor por hardware, page flip (quadro sem tearing), stretch por hardware, gerência de VRAM fora da tela, ioctl para o `rx` usar o engine (hoje só o console).
- Aceite: cada item com simulador de registradores no PC e flag para desligar.

## P14 — F3D-3: integração
- Carregável como módulo do kernel/userland, `/dev/f3d` ou biblioteca estática; backend do `pkg/tinygl` sobre o F3D (para portar jogos GL simples); modo jogo do `rx` (P09) como saída; demos (cubo, corredor, GBA com filtro).
- Aceite: demo 3D em tela cheia ≥ 30 fps no 2133 em 800×480.

## P16b — Interface melhor (o que sobrou do P16)
- (P16 feito: "Abrir com" — ver `docs/patches/16-abrir-com.md`.) Falta: tema coeso (cantos, sombras leves, ícones novos), barra de tarefas e menu Iniciar com busca e categorias, animações curtas sem custar CPU, janelas com redimensionar/snap, visualizador de imagens (hoje só `.ppm` vira papel de parede).
- Aceite: capturas do QEMU antes/depois; sem queda de fps no GBA; `make -s` e `make userland` ok.

## P17b — Wi-Fi: o que sobrou
- (Feito: `kwifi::sta`, senha no painel (17b) e enumeração SSB (17c).) Falta: `Phy` real (precisa do ID PCI/USB exato e, provavelmente, firmware) e o adaptador no kernel (`Radio`+`Nic` sobre `Sta`, PBKDF2 fora do IRQ0, snonce aleatório). Se o tg3 falhar no 2133, corrigir primeiro.
- Aceite: no 2133, conectar a uma rede WPA2 e abrir uma URL HTTP.

## P18 — Internet 2: o que sobrou
- (Feito: NTP — ver `docs/patches/18-ntp.md`.) Falta: TLS 1.2/1.3 com raízes embutidas, HTTPS no `get`, `pkg update` por http(s) (o `update` do P08 não está no `fpk.rs`; limite HTTP atual de 8 KiB) e assinatura dos índices.
- Aceite: baixar um índice por HTTPS; testes de TLS com vetores conhecidos no PC.

## P19b — USB: o que sobrou
- (P19 feito: EHCI + pendrive + FAT com escrita — ver `docs/patches/19-usb-pendrive-escrita.md`.) Falta: UHCI/OHCI (companheiros do EHCI no 2133) para teclado/mouse USB e pendrives USB 1.1, HID boot protocol, hub USB, FSInfo do FAT32, ejetar pela GUI (hoje: `rmdir /mnt/<vol>`), IRQ/hotplug sem depender de abrir /mnt.
- Aceite: no 2133, plugar pendrive com o sistema ligado, copiar arquivo para ele e ler no PC; teclado/mouse USB funcionando.

## P20b — Fechamento que só o hardware/CI faz
- (P20 feito sem hardware: ver `docs/patches/20-fechamento.md`.) Falta: `make -s` e conferir o espaço livre do kernel (limite `KLIMIT`), `make test` completo (QEMU 16/128/1024/3800 MiB), medir fps no 2133 (GBA em tela cheia, 2D, F3D ≥ 30 fps a 800×480) e uso de RAM, gerar a imagem de release (`out/ferrix.img` + `tools/gravar-usb.sh`).
- Aceite: `make test` sem warnings e sem falhas; números medidos anotados em `docs/05-ESTADO.md`; lista deste arquivo reduzida ao que o hardware reprovar.

## Gerenciador de tarefas / travamentos
Patches 39–50 entregues (45 = aviso de crash + log urgente; 46 = permissão no kill; 47 = correções de energia; 48 = S3 etapa 1, ver docs/PLANO-S3.md; 49 = #PF ACPI acima de 128 MiB; 50 = comandos do tty no rxterm) (docs/PLANO-GERENCIADOR.md). Falta rodar cargo/make/QEMU e (VIS) no 2133 (lista em docs/patches/43-fechamento-gerenciador.md). Pendentes: g04b (só se ainda travar; precisa do FERRIX.LOG) · g01b CPU % por processo (opcional).
