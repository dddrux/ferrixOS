# P65c — Pendrive USB 1.1 (Bulk-Only/SCSI) sobre UHCI

## Problema
O P65b só enumerava dispositivos UHCI. Pendrives USB 1.1 (ou em porta/hub full-speed) não viravam disco.

## Solução (`kernel/src/uhci.rs`, usa `kcore::uhci` + `kcore::usbproto`)
- Enumeração completa: descritores de dispositivo/configuração, `find_msc`, SET_CONFIGURATION, TEST UNIT READY (até 25x), READ CAPACITY, assinatura do MBR.
- Bulk em pedaços de até 64 pacotes (`kcore::uhci::bulk`, toggle guardado por dispositivo), CBW/dados/CSW com recuperação (BOT reset + clear halt) como no EHCI.
- Disco = drive `0xC0 + slot` (EHCI continua 0xA0..). `discos.rs`: `rd/wr/sync/eject` despacham por faixa; `rescan` inclui os discos UHCI e remove duplicados da BIOS (mesma assinatura).
- Removidos ficam `gone` e o slot é reutilizado; hotplug pelo laço ocioso (P65b).

## Limites
Só setor de 512 B; velocidade ≤ 12 Mbit/s; enumeração bloqueia (TUR com até 5 s). HID (teclado/mouse), hubs e OHCI: P65d. Só com `usbnativo`.

## Testado
kcore 133 testes ok; type-check do kernel no PC sem erros/avisos. **NÃO** compilado em i686 nem testado em QEMU/hardware (QEMU: `-device piix3-usb-uhci -device usb-storage,drive=...` com `usbnativo`).

## Reverter
Remover as ramificações `uhci::` de `discos.rs` e o código de disco no fim de `uhci.rs` (a enumeração do P65b continua).
