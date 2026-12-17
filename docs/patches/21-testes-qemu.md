# 21 — testes do QEMU
**Data:** 2026-12-16 · **Zip:** patch-21.zip · **Plano:** fora do PLANO.md

## Problema
`make test` terminava com falhas: 3 warnings no build e o caso "E820 com buraco de PCI".
## Causa
Código morto (`usb.rs: Hc.nports`, `installer.rs: IMPLEMENTADO`, `task.rs: sleep_ms`). O teste esperava `ram 3071 MiB`, mas o QEMU 8.2 reserva 128 KiB no topo dos 3 GiB: o kernel informa 3070 (correto).
## Solução — como funciona
Código morto removido (sem mudança de comportamento). O teste aceita 3070 ou 3071 MiB.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| kernel/src/usb.rs, installer.rs, task.rs | remove item sem uso |
| tests/qemu_boot.py | valor de RAM esperado |
| docs/ | estado e notas |
## Como testar
`make test 2>&1 | tail -15` → `TUDO OK`.
## Testado de fato
`make test` completo no PC (rustc 1.91.1, QEMU 8.2.2): TUDO OK. Nada testado no HP 2133.
## Riscos e limites
Com rustc 1.75 o `targets/i686-ferrix.json` atual não carrega (`target-pointer-width` numérico); não alterado.
## Como reverter
Restaurar os arquivos acima do zip anterior.
