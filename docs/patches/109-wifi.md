# Patch 109 — Wi-Fi no FerrixOS

> Atualização do [patch 110](110-rede-boot.md) — os quatro problemas registrados abaixo receberam correções. O QEMU agora usa disco persistente. Os limites do Wi-Fi nativo continuam valendo.

Base conferida em 22/12/2026 com o [repositório de Drux](https://github.com/dddrux/ferrixOS/tree/2731805c6b3ecfa4e57be763b3eb5a2a00139ce9). O código local e o HEAD remoto coincidiam. A meta MP9 continua parcial. Nenhum dos três rádios conecta nativamente ao roteador nesta versão.

## Como usar a conexão do Linux

Instale QEMU, passt e iproute2 no Linux. Conecte o adaptador desejado a uma rede com IPv4 no Linux antes de iniciar. Na raiz do projeto, execute um dos dois comandos após o build.

```sh
make -s live-image
bash tools/wifi-qemu.sh wlp0s20f0u3
# Outra opção, quando a interna tiver IPv4
bash tools/wifi-qemu.sh wlo1
```

Sem argumentos, o script lista os nomes disponíveis. O passt vincula a saída IPv4 à interface escolhida e fornece DHCP para a e1000 virtual. No terminal do Ferrix, use `ifconfig` e, se necessário, `dhcp`. A conexão aparece como eth0. Troca de rede e senha continuam no Linux. O script usa o disco persistente out/ferrix-live.img desde o patch 110. Não habilita encaminhamento de portas de entrada.

## Alcance nativo

| Adaptador | O que o patch acrescenta | Limites |
|---|---|---|
| Realtek RTL8821CU USB 0bda:c811 | Valida interface ff/ff/ff e endpoints bulk, configura o dispositivo, consulta SYS_CFG e acompanha remoção no EHCI. Endereço separado dos discos. | Neste PC a porta pertence ao xHCI. O Ferrix não consegue enumerar a placa nessa porta. Para testar a sonda, use USB nativo com uma porta raiz EHCI de alta velocidade. |
| Realtek RTL8188EE PCIe 10ec:8179 | Usa BAR2, verifica alinhamento e alcance i686, lê SYS_CFG e restaura o comando PCI. | A placa local tem BAR0 de E/S. O caminho genérico que esperava MMIO no BAR0 não atendia a esta placa. |
| Broadcom BCM4311 14e4:4312, núcleo 802.11 rev. 13 | Após escuta bem-sucedida no boot, `wifi scan` repete a escuta passiva nos canais 1–13 e apresenta SSID, canal e proteção. | Modelo previsto pelo projeto para o HP 2133. Confirme o ID e a revisão no log do aparelho. Não se aplica à BCM4312 14e4:4315. A varredura ocupa alguns segundos e desliga o MAC ao terminar. |

Use `wifi status` para consultar as sondas. A BCM exige os arquivos ucode13.fw, b0g0initvals13.fw e b0g0bsinitvals13.fw em firmware/b43 antes do build. Não foram adicionados binários. A RTL8821CU não recebe firmware do RTL8188EUS. As duas Realtek ainda exigem inicialização própria de firmware, PHY, calibração e filas de dados. A Broadcom exige transmissão e recepção contínua. Falta ligar cada rádio à estação de kwifi, à interface Radio e ao DHCP. A GUI continua sem wlan0 operacional.

As referências para o ID USB e o BAR PCIe são os drivers Linux [rtw8821cu](https://github.com/torvalds/linux/blob/master/drivers/net/wireless/realtek/rtw88/rtw8821cu.c) e [rtl8188ee](https://github.com/torvalds/linux/blob/master/drivers/net/wireless/realtek/rtlwifi/rtl8188ee/sw.c).

## Histórico dos problemas encontrados no 109 e tratados no 110

- Em kernel/src/kmod.rs, load_builtin usa find_map para cada módulo. Só o primeiro dispositivo PCI correspondente é inicializado. Em kernel/src/net.rs, attach substitui a única interface em NET. Isso impede usar duas interfaces nativas simultaneamente.
- Em kernel/src/usb.rs, o RTL8188EUS recebe um endereço baseado no slot de disco sem ocupar o slot. Um pendrive posterior pode reutilizar esse endereço. O novo CU tem sua própria faixa. O comportamento legado foi preservado.
- Em drivers/tplink_wifi/src/rx.rs, o RSSI retornado é sempre zero. A função bars em kernel/src/net.rs interpretaria isso como sinal máximo. A escuta nova omite a intensidade.
- Em kernel/src/fb.rs, o compilador avisa que lo e hi não são usados. Os avisos também ocorreram na compilação anterior ao patch.

## Verificação

- `cargo test --offline -q -p kcore -p knet -p kwifi -p tplink_wifi` passou em 168 testes. Inclui BAR2, descritores inválidos e simulação de beacons com nova escuta vazia.
- Os descritores lidos do USB físico pelo sysfs passaram no parser. RX 84 e TX 05/06/08 em hexadecimal. O endpoint de interrupção 87 foi ignorado.
- Build i686 com rust-src instalado via rustup. Kernel e reserva de módulos ocuparam 550480 de 585728 bytes, aumento de 3008 bytes.
- Boot em QEMU com passt na interface USB. A captura mostrou DHCP Discover, Offer, Request e ACK. Isso valida a configuração da rede virtual. Acesso externo à internet não foi verificado. A interna estava sem IPv4 e o script recusou iniciar com ela.
- **NÃO testado em hardware com Ferrix nativo**. Nenhuma leitura MMIO ou transferência de controle nova foi executada nas placas físicas. O HP 2133 não estava disponível.

Para reverter, restaure os arquivos modificados a partir da revisão indicada e remova os arquivos novos do patch. Preserve eventuais alterações posteriores.
