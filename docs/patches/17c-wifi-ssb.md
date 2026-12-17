# 17c — Wi-Fi: enumeração SSB da BCM4311
**Data:** 2026-12-16 · **Zip:** patch-17c.zip (aplicar depois do 17b) · **Plano:** P17b (parcial)

## Problema
O boot só dizia "BCM4311, firmware necessário"; faltava a revisão do chip para saber qual firmware usar.
## Causa
Os núcleos do chip (barramento SSB) não eram lidos.
## Solução — como funciona
`tplink_wifi::ssb::scan`: move a janela do BAR0 (config PCI 0x80) para `0x18000000 + i*0x1000`, lê `IDHIGH` (0xFFC) de cada núcleo (quantidade em ChipCommon offset 0, bits 24..27) e restaura a janela. `fw_g(rev)` lista os arquivos do b43 para o núcleo 802.11 (0x812). `drv.rs` liga a memória no comando PCI, mapeia o BAR0 e registra o resultado.
## Arquivos
`drivers/tplink_wifi/src/{ssb,lib}.rs`, `kernel/src/drv.rs`, docs.
## Como testar
`cargo test -q -p tplink_wifi`; no 2133, linhas `wifi:` do FERRIX.LOG.
## Testado de fato
PC: chip simulado; kernel compila (157 KiB livres). **Não testado** no 2133 (QEMU não tem a placa).
## Riscos e limites
Rádio continua desativado. Se o chip estiver sem energia, sai "SSB nao respondeu". Falta firmware, carga do microcódigo e PHY G.
## Como reverter
Restaurar `lib.rs` e `drv.rs`; apagar `ssb.rs`.
