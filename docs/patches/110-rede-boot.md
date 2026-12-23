# Patch 110 — Rede, boot BIOS e armazenamento persistente

## Como usar

No computador, escolha o pendrive no menu de boot BIOS/Legacy ou CSM. A unidade tem uma partição FAT32 ativa chamada FERRIX. O sistema inicia diretamente pelo USB. O instalador do desktop serve para gravar outro disco e pode apagar dados do destino. Para experimentar, deixe o instalador fechado. É possível consultar os programas e arquivos em `/home/live`, os extras em `/home/live/extras` e os pacotes em `/home/live/pkg`.

O QEMU usa um disco local independente do pendrive. Para iniciá-lo com a conexão Wi-Fi do Linux, use o nome da interface conectada.

```sh
bash tools/wifi-qemu.sh wlp0s20f0u3
```

Para usar o QEMU padrão, execute `make run`. O alvo `make live-image` compila o sistema e prepara `out/ferrix-live.img` com 512 MiB na primeira criação. Atualizações preservam a FAT32 existente e renovam o boot e os programas distribuídos. Evite guardar arquivos pessoais com o nome dos programas fornecidos. Feche o emulador antes da atualização. O arquivo básico `out/ferrix.img` tem só o boot, o kernel e os dados embarcados. Ele termina onde começa a FAT32. Abrir somente esse arquivo deixa os programas adicionais de fora.

## Quatro correções do relatório 109

- A inicialização percorre as placas de rede PCI compatíveis sem repetir um dispositivo que case com dois filtros. Cada NIC possui uma pilha, fila de recepção no driver e DHCP independente. A cada ciclo, cada NIC entrega até 32 quadros. `ifconfig` lista as interfaces, `ifconfig eth1` seleciona a saída e `ifconfig auto` volta à escolha automática. A seleção não migra conexões abertas. A interface de controle de rádio em /proc/wifi ainda é única.
- O endereço USB no EHCI deriva da porta raiz. O RTL8188EUS deixa de disputar o endereço do próximo disco. O limite de slots de discos só é aplicado ao armazenamento.
- A recepção da BCM4311 usa JSSI, modulação e estado do receptor para estimar dBm no rádio 2050, conforme [Linux b43](https://github.com/torvalds/linux/blob/master/drivers/net/wireless/broadcom/b43/xmit.c). Se CCK exigir uma tabela NRSSI ainda ausente, o sinal fica desconhecido e não é mostrado como máximo.
- Removidas as declarações sem uso de lo e hi na configuração PAT do framebuffer.

## Correção do MBR

A contagem de setores do kernel ocupava os bytes 508 e 509, no campo de tamanho da quarta partição. O Linux via uma partição sobreposta. A contagem passou para 438 e 439, antes da assinatura do disco. O boot e o gerador de imagem devem ser atualizados juntos. O instalador mantém a tabela livre de entradas artificiais. A FAT32 permanece no setor 8192.

## Verificação e limites

- 170 testes passaram nos crates kcore, knet, kwifi e tplink_wifi. O build padrão e ALTO=1 compilaram. A bateria `make test` passou sem avisos, incluindo boot com 16, 128, 1024 e 3800 MiB.
- `python3 tests/live_net.py` verificou a tabela MBR, a FAT32 e os ACKs DHCP nas duas e1000 pelo QEMU. Um arquivo de teste persistiu durante a atualização da imagem e o log de boot registrou a segunda inicialização pelo script Wi-Fi.
- Na instalação do UGOVV, a imagem de 29,3 GiB iniciou em QEMU com 44 itens. A gravação foi verificada por leitura dos primeiros 64 MiB, que abrangem o sistema e os arquivos iniciais. Os 39 arquivos em /home/live foram conferidos individualmente no pendrive. A unidade foi desmontada.
- Não houve boot físico nem teste de rádio em hardware. O alvo é BIOS/CSM i686, sem inicialização UEFI nativa. A associação Wi-Fi nativa ainda requer xHCI neste PC, firmware e filas TX/RX nas Realtek, operação contínua na Broadcom e integração da estação com o kernel. DHCP emulado não valida essas etapas.
