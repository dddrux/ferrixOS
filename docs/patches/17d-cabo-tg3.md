# 17d — Cabo no HP 2133 (BCM5788): tentativa de correção e diagnóstico
**Data:** 2026-12-16 · **Zip:** patch-17d.zip (depois de 17b e 17c) · **Plano:** P17b

## Problema
No 2133 o cabo não funciona e o FERRIX.LOG não dizia nada sobre a placa.
## Causa
Não confirmada. Falhas antes da linha `eth:` eram silenciosas; o driver também não tratava placa em D3, PHY desligado nem MAC ausente no registrador.
## Solução — como funciona
`nic::power_up` (PMCSR -> D0, antes do MMIO) · `Tg3::phy_wake` (BMCR isolado/desligado/sem autonegociação -> 0x1200) · `Nic::sram_mac` (SRAM 0x0C14, assinatura "HK") · `kmod` registra módulo que falhou e lista placas de rede PCI (classe 02).
## Arquivos
`drivers/tg3_eth/src/{nic,lib}.rs`, `kernel/src/{drv,kmod}.rs`, docs.
## Como testar
`cargo test -q -p tg3_eth`; no 2133 com cabo: `ifconfig` e as linhas `eth:`, `pci rede:`, `modulo` do FERRIX.LOG.
## Testado de fato
PC: chip simulado (D3, MAC da SRAM, TX/RX); kernel compila. **Não testado** no 2133 (`phy_wake` sem teste).
## Riscos e limites
Pode continuar sem rede; o log novo serve para achar o ponto.
## Como reverter
Restaurar os quatro arquivos.
