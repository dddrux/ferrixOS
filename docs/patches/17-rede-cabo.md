# 17 — Rede pelo cabo + correção do menu Iniciar
**Data:** 2026-12-16 · **Zip:** patch-17.zip · **Plano:** P17 (parte Wi-Fi virou P17b)

## Problema
1. O menu Iniciar aparecia sem Suspender/Reiniciar/Desligar (só o antigo "Sair do X").
2. A pilha `knet` existia, mas nenhum driver enviava/recebia pacotes: sem rede.
## Causa
1. `Makefile` só compilava o `rx` se `userland/rx.elf` não existisse; o binário velho do projeto ia para a imagem.
2. `tg3_eth` só lia MAC/PHY; `net::attach` nunca era chamado.
## Solução — como funciona
- Menu: `ferrix.img` depende do alvo `userland`, que sempre recompila.
- `drivers/tg3_eth/src/nic.rs`: reset + init do BCM5788 (sequência conferida com o `bge` do FreeBSD, ramo 5705), polling com INTx mascarada. Anéis em `Rings`: RX padrão 512 (64 buffers), retorno 512, TX 512 (32 buffers), status block de 32 bytes (`status[4]` = rx_prod | tx_cons<<16). RCBs de TX/retorno na SRAM (BAR0+0x8100/0x8200). Registradores atrás do trait `Bus` (simulado nos testes).
- Cabo: `Nic::link()` é lido a cada 1 s; quando o enlace sobe, DHCP. No tg3 o PHY (reg 0x19) define porta MII/GMII e duplex.
- `kernel/src/e1000.rs`: placa do QEMU, para testar a pilha sem o 2133.
- `knet`: renovação de lease (T1 = metade, a cada 30 s até ACK), expiração, cache DNS (8 nomes, TTL máx. 1 h), TCP com recuo exponencial e desistência após 6 retransmissões.
- Shell: `get`/`curl <url>` (corpo cru, aceita sem `http://`, redirecionável) e `route`. Já existiam `ifconfig dhcp ping nslookup browse wifi`.
## Arquivos
`Makefile`, `drivers/tg3_eth/src/{lib,nic}.rs`, `kernel/src/{drv,e1000,main,net,shell}.rs`, `knet/src/stack.rs`, `knet/tests/net.rs`, `userland/rx.elf`, docs.
## Como testar
`cargo test -p tg3_eth -p knet`; `make -s`. No 2133 (cabo no roteador): boot "recovery mode" → `ifconfig` (IP do roteador, `dhcp Bound`), `ping <ip do roteador>`, `browse example.com`. QEMU: `-nic user,model=e1000`.
## Testado de fato
PC: testes de `tg3_eth` (chip simulado) e `knet`. QEMU com e1000: DHCP, ping ao gateway, `route`, `browse` e `curl` num servidor HTTP local; menu Iniciar com os 4 itens. **Não testado:** tg3 em hardware real (QEMU não emula), reconexão do cabo, DNS externo.
## Riscos e limites
O tg3 pode não funcionar de primeira (bootcode/PHY): ver linha `eth:` e o módulo `tg3_eth` no log. HTTP sem TLS e sem redirecionamento, até 8 KiB; uma conexão TCP por vez. Wi-Fi não funciona (P17b). O painel Ajustes > Rede é o que já existia.
## Como reverter
Restaurar os arquivos acima do projeto anterior e apagar `nic.rs` e `e1000.rs`.
