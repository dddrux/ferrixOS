# 114 — Ferramentas de resgate UEFI, Ethernet opcional e custo da imagem

Base de comparação da branch de contribuição em 23/12/2026 — commit 219121c. Para testar o Chrome, consulte [o guia do console](../CHROME.md). O roteiro de entradas e saídas está em [rescue.tsv](../../tests/rescue.tsv).

## O que mudou e por quê

O console EFI tinha cinco comandos e deixava de ter acesso a arquivos após ExitBootServices. A entrada agora lê o arquivo opcional FERRIX.TXT da raiz do volume de boot, fecha os protocolos e mantém o texto em RAM como guia. A leitura é limitada a 513 bytes para detectar excesso. Acima de 512, o arquivo inteiro é recusado. O texto jamais é interpretado como instrução. A biblioteca Rust no_std usa heapless para trabalhar sem o alocador do firmware. O código de recuperação é independente dos aplicativos Linux i386 e do kernel BIOS.

O port de ferramentas foi feito por funcionalidade. São **52 comandos novos nos dois alvos EFI**, contados uma vez por nome, sem somar execuções repetidas ou comandos existentes. São implementações reduzidas para diagnóstico. Não são 52 drivers nem cópias completas dos programas GNU. A tabela informa a sintaxe implementada e o limite de cada grupo.

| Grupo | Comandos e uso |
|---|---|
| Plataforma (4) | `uname` identifica a arquitetura, `lscpu` exibe CPUID, `bootdate` lê a data capturada na entrada do firmware, `features` consulta as pendências da tabela de paridade. |
| PCI (4) | `lspci` enumera o segmento zero por portas CF8/CFC. `lsusb`, `lsblk` e `lsnet` filtram controladores por classe. Não enumeram periféricos USB, volumes ou interfaces ativas. |
| Memória e vídeo (3) | `mmap` lista regiões convencionais registradas, `fbinfo` apresenta geometria, endereço e stride do GOP, `acpi` informa o endereço RSDP. |
| Diretórios (6) | `pwd`, `cd tmp`, `mkdir tmp`, `rmdir tmp`, `ls`, `find trecho`. Raiz e um nível de subpastas. find procura nomes de arquivo em todo o volume em RAM. |
| Arquivos (10) | `touch a`, `write a texto`, `append a texto`, `cp a b`, `mv b c`, `rm c`, `stat a`, `cat a`, `df`, `du`. cp e mv recusam sobrescrita. df informa slots, du soma bytes de texto. |
| Seleção (6) | `wc a`, `head 2 a`, `tail 2 a`, `grep palavra a` com busca literal, `cut 2 a` para a segunda palavra, `nl a`. |
| Transformação (6) | `sort a` ordena até 128 linhas, `uniq a` trata repetições adjacentes, `tac a` inverte linhas, `rev a` inverte caracteres por linha, `tr a x arquivo` substitui um caractere, `fold 8 a` quebra linhas. |
| Comparação (4) | `hexdump a`, `cmp a b` mostra a primeira diferença, `paste a b` justapõe, `diff a b` compara por número de linha, sem realinhamento. |
| Shell (9) | `echo texto`, `basename /tmp/a`, `dirname /tmp/a`, `seq 2 5`, `expr 12 * 3`, `set chave valor`, `env chave`, `unset chave`, `history`. Variáveis são consultadas explicitamente, sem expansão. |

O limite é de 12 arquivos de 512 bytes, 8 pastas, nomes ASCII de 24 bytes sem espaços, 8 variáveis, histórico dos últimos 8 comandos de RAM e linha de 96 bytes. write e append acrescentam uma quebra de linha. O volume é temporário. Reiniciar perde os dados. As exclusões atuam somente na RAM. O teclado PS/2 reconhece Shift. A serial aceita Ctrl+U para apagar a linha. Linhas grandes demais são recusadas. O primeiro clear limpa a tela inteira e os seguintes limpam até a última linha desenhada.

## BIOS e HP 2133

O HP 2133 continua usando i686 BIOS e o driver tg3. O novo RTL8139 é selecionado com `RTL8139=1`. O driver clássico por portas usa RX de 8 KiB, 2 KiB extras para o fim do anel, quatro buffers TX de 1600 bytes e polling limitado pela pilha. Não cobre RTL8188EE, RTL8169 nem o modo C+. Referência para os [registradores do RTL8139](https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/realtek/8139too.c). O teste só cobre DHCP emulado. Não houve validação de tráfego sustentado em placa física.

Na inicialização, kmod reutiliza uma cópia do inventário PCI sem manter trava durante as chamadas aos drivers. Evita uma cópia por módulo de rede e vetores temporários por módulo. A HAL recusa mapeamentos vazios ou que ultrapassem 4 GiB, incluindo os que começam abaixo do limite e acabam acima dele.

O kernel BIOS padrão passou de 523136 para 523248 bytes (+112 bytes, cerca de 0,02%). O boot segue com 512 bytes. Com a reserva de módulos, a ocupação padrão é 556016 de 585728 bytes. A opção RTL8139 aumenta a ocupação para 557328 bytes. Os executáveis EFI ficaram em 76800 e 82944 bytes (IA32 e X64), fora da imagem BIOS. A VM web passou de 512 para 128 MiB de RAM configurada e de 1280×720 para 1024×600. Isso não mede a memória total usada por Chrome, Node e QEMU no Linux.

## Cópia da imagem

O caminho antigo duplicava todos os 512 MiB antes de atualizar boot e programas. tools/sparse-copy.rs percorre blocos de 16 KiB e pula os totalmente zerados no arquivo novo. Mantém o tamanho lógico mesmo se a cauda for vazia. A imagem original permanece bloqueada pelo processo pai durante a atualização. A ferramenta finaliza a gravação da cópia antes de substituí-la. Os blocos não nulos continuam sendo copiados.

No ensaio local a ferramenta escreveu 28147712 de 536870912 bytes lógicos, **94,76% menos bytes solicitados para escrita na etapa de cópia**. cmp confirmou igualdade. A leitura ainda cobre a imagem toda. O ganho depende da fração de zeros e do suporte do filesystem a arquivos esparsos. Não é um ganho de CPU, FPS ou de velocidade do sistema. Para reproduzir com a VM fechada, execute estes comandos.

```bash
make -s out/sparse-copy
d=$(mktemp -d)
out/sparse-copy out/ferrix-live.img "$d/copia.img"
cmp out/ferrix-live.img "$d/copia.img"
du -h "$d/copia.img"
rustc --edition 2021 --test tools/sparse-copy.rs -o "$d/test-copy" && "$d/test-copy"
```

## Roteiro para revisão

Use os pares de firmware da distribuição. O teste OVMF cria cópias descartáveis da NVRAM. Os alvos de teste podem rodar ao mesmo tempo. A entrada de cada linha é enviada pela serial. O teste espera o prompt, rejeita erros e confere a substring esperada quando especificada. Os testes unitários cobrem a saída exata de filtros, dados inválidos, limite de tamanho e conflitos de nomes.

```bash
rustup target add i686-unknown-uefi x86_64-unknown-uefi
cargo test --manifest-path boot-uefi/Cargo.toml --lib --locked
make uefi
python3 tests/uefi.py 32 /usr/share/OVMF/OVMF32_CODE_4M.secboot.fd /usr/share/OVMF/OVMF32_VARS_4M.fd & ia=$!
python3 tests/uefi.py 64 /usr/share/edk2/ovmf/OVMF_CODE.fd /usr/share/edk2/ovmf/OVMF_VARS.fd & x64=$!
wait "$ia" && wait "$x64"
make test
make -s RTL8139=1 live-image
FERRIX_SECOND=rtl8139 python3 tests/live_net.py & mixed=$!
python3 tests/live_net.py & dual=$!
wait "$mixed" && wait "$dual"
make -s live-image
```

Os dois firmwares passaram nos 52 comandos e nas verificações de mem e lshw. Em BIOS, make test passou em 16, 128, 1024 e 3800 MiB. As duas topologias Ethernet receberam ACK nas duas interfaces. Nenhum teste exigiu tocar em disco físico.

## Ainda pendente

A entrada EFI ainda depende do mapeamento inicial, de polling, de GOP linear e de teclado PS/2 ou serial. O próximo passo é instalar paginação, tratamento de exceções e temporizador antes de portar processos e o desktop. A leitura de um guia pelo firmware não substitui um driver de disco após o boot. A rede UEFI, o Wi-Fi nativo, IPv6, TLS e execução nativa do Chrome continuam pendentes. Não há medição de desempenho no HP 2133 físico.
