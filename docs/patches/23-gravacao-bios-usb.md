# 23 — erro de gravacao do disco (BIOS)
**Data:** 2026-12-16 · **Zip:** patch-23.zip
## Problema
"erro de gravacao do disco (BIOS)" ao usar o sistema/startx.
## Causa (provavel, sem log do 2133)
`discos::init` sempre ligava o EHCI (`usb::init` faz reset do controlador); a BIOS perde o pendrive de boot e o INT 13h passa a falhar.
## Solucao
`bios::boot_fora_do_usb` (INT 13h AH=48h, `kcore::edd`): o EHCI so liga se a BIOS disser que o boot e ATA/SATA/SCSI/SAS.
## Arquivos
`kernel/src/{bios,discos}.rs`, `kcore/src/{edd,lib}.rs`.
## Como testar
`make -s`; no 2133 bootar do pendrive, `startx`, conferir que o log grava sem erro.
## Testado de fato
`cargo test -p kcore`. Kernel nao compilado nem testado no hardware.
## Riscos e limites
Boot por USB (ou BIOS sem EDD 3.0, ex.: QEMU): sem hotplug de pendrive; so os que a BIOS ve no boot.
## Como reverter
Voltar os 4 arquivos.
