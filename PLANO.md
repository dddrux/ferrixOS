# PLANO — Ferrix em 20 patches

Esta lista só tem o que **falta**. Ao terminar um patch: apague a seção dele daqui, escreva `docs/patches/NN-nome.md`
(modelo em `docs/patches/_MODELO.md`) e acrescente uma linha em `docs/patches/INDEX.md`. Regras completas em `prompt.md`.
Um patch por rodada. Zip = `patch-NN.zip` (NN = número abaixo), só com os arquivos alterados.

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
- (Feito: `kwifi::sta` e senha no painel — ver `docs/patches/17b-wifi-estacao.md`.) Falta: `Phy` real (precisa do ID PCI/USB exato e, provavelmente, firmware) e o adaptador no kernel (`Radio`+`Nic` sobre `Sta`, PBKDF2 fora do IRQ0, snonce aleatório). Se o tg3 falhar no 2133, corrigir primeiro.
- Aceite: no 2133, conectar a uma rede WPA2 e abrir uma URL HTTP.

## P18 — Internet 2: TLS, hora e `pkg` online
- TLS 1.2/1.3 (cliente) com certificados raiz embutidos, HTTPS no `get`, NTP para a hora, `pkg update` por `http(s)` (P08), verificação de assinatura dos índices.
- Aceite: baixar um índice por HTTPS; testes de TLS com vetores conhecidos no PC.

## P19 — USB de verdade + pendrive com escrita
- Pilha USB própria (EHCI/UHCI/OHCI conforme o chipset do 2133) + armazenamento em massa (BOT/SCSI), hotplug ao plugar; mouse/teclado USB.
- FAT16/32 com escrita (criar, apagar, renomear, copiar), cache e `sync`; /mnt deixa de ser somente leitura; ejetar seguro.
- Aceite: plugar pendrive com o sistema ligado aparece em Arquivos; copiar arquivo para ele e ler no PC. Testes de FAT de escrita com imagens no PC.

## P20 — Fechamento
- Revisão geral: tamanho do kernel, desempenho (GBA, 2D, 3D), uso de RAM, testes completos (`make test`), documentação de todos os patches, limpeza do `docs/`, `prompt.md` e `PLANO.md` finais (lista vazia), imagem de release.
