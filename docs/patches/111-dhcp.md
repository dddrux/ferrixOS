# 111 — DHCP no terminal gráfico

## Sintoma e causa

O terminal do desktop chama o shell pela syscall 503. O portão de interrupção de int 0x80 limpa IF. Antes do patch, a espera de rede executava HLT com as interrupções mascaradas. Em uma VM com IP já atribuído, digitar `dhcp` deixou a CPU parada com HLT=1 e EFLAGS=0x46. Sem IRQ0, o relógio e o processamento dos pacotes paravam. O console de recuperação funcionava porque entrava na espera com as interrupções habilitadas.

## Mudança

Em kernel/src/net.rs, wait_irq deixa o timer rodar durante a espera e restaura o estado de interrupções do chamador. As esperas ficam fora dos bloqueios da pilha. Isso também atende DNS, ping, NTP e o recebimento HTTP. O terminal ainda é síncrono e esses comandos podem ocupar a janela até seus prazos normais.

O comando dhcp acompanha a mesma placa mesmo que a rota padrão mude. Após 500 ms do relógio da VM sem resposta, o terminal informa que a solicitação continua em andamento. O timer continua o processamento. Consulte `ifconfig`. Se já houver um IP e aparecer `dhcp Bound`, não é necessário solicitar outro endereço.

## Como reproduzir e verificar

1. Inicie a imagem atualizada com a placa virtual e1000. No desktop abra o terminal com Ctrl+Alt+T.
2. Execute `dhcp`, `nslookup example.com` e `browse example.com`. Em QEMU com NAT, a VM obteve 10.0.2.15, fez a consulta DNS, recebeu HTTP 200 e voltou ao prompt.
3. No monitor da VM de teste, desligue o enlace com `set_link e1000.0 off` se esse for o nome indicado em `info network`. Execute `dhcp` novamente. A mensagem de solicitação em andamento deve aparecer e o terminal deve aceitar `ifconfig`. Religue com `set_link e1000.0 on`.
4. Execute `python3 tests/live_net.py` para verificar o DHCP automático com duas placas. Esse teste isolado não cobre a syscall gráfica.

Testado no QEMU com 512 MiB. A alteração não adiciona suporte a rádio Wi-Fi nativo, IPv6 ou HTTPS.
