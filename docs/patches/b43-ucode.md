# b43 etapa 1: microcodigo
`drivers/tplink_wifi/src/b43.rs` liga o nucleo 802.11 da BCM4311, carrega `ucode13.fw` (do pacote FXDT) e loga a versao; depois desliga o nucleo. Sem radio ainda.
Firmware em `firmware/b43/` (proprietario, fora do git). Testado: testes do driver com chip simulado e compilacao; nao testado no 2133.
