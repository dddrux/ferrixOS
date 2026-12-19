# P65b — UHCI (enumeração) + hotplug no laço ocioso

## Problema
Só havia EHCI: dispositivos low/full-speed (teclado, mouse, pendrive USB 1.1) vão para o controlador companheiro UHCI/OHCI, sem driver. Pendrive só era notado ao abrir /mnt.

## Solução
- `kcore/src/uhci.rs` (6 testes): registradores, decodificação de PORTSC, TD/QH, montagem de transferências de controle e bulk (toggle, pacotes nulos, MaxLen), status da cadeia.
- `kernel/src/uhci.rs` (pendrive: ver P65c): PCI 0C0300 → posse (LEGSUP), HCRESET, lista de quadros + 1 QH, reset de porta, enumeração (GET_DESCRIPTOR 8 → SET_ADDRESS → GET_DESCRIPTOR 18) e log `usb: uhci ... porta N LS|FS vid:pid classe`. `poll()` detecta ligar/desligar. Só com a opção de boot `usbnativo` (como o EHCI).
- `discos::hotplug_idle()` (chamada em `task::idle`/`relax`): a cada ~2 s sonda EHCI+UHCI e faz `rescan()` se mudou — pendrive plugado aparece em /mnt sem abrir a pasta.

## Falta (P65c)
Bulk-Only sobre UHCI (reaproveitar `usb::Dev` com um trait de transporte), HID boot (teclado/mouse USB), OHCI, hub, xHCI. `kcore::uhci::bulk` já monta os TDs.

## Testado
`cargo test -p kcore` ok; type-check do kernel no PC ok. **NÃO** compilado em i686 nem testado em hardware/QEMU (`-device piix3-usb-uhci` + `usbnativo` para testar). Risco: `poll()` espera 100 ms ao plugar (bloqueia o ocioso); reset/enumeração podem falhar em controladoras reais.

## Reverter
Remover `mod uhci`, a linha em `discos::init`, `hotplug_idle` e as chamadas em `task.rs`.
