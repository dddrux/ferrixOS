# 117 — HTTPS na janela do Ferrix e piloto ELF64 no UEFI

## Testar na VM

Na raiz do clone em Linux x86-64, com os requisitos de build do Ferrix, QEMU com GTK e ivshmem, Node 22, npm e Google Chrome ou Chromium disponíveis, execute

```bash
make chrome
```

O launcher procura `CHROME_BIN`, os binários do sistema e a cópia de teste em `~/.cache/ferrix-chrome/opt/google/chrome/chrome`. Para usar outro binário, execute `CHROME_BIN=/caminho/para/chrome make chrome`. Uma cópia extraída manualmente precisa ser atualizada pelo usuário. Mantenha o sandbox habilitado.

1. Entre com usuário e senha `live`. Abra **Iniciar → Navegador** ou **Ctrl+Alt+B**.
2. Pressione **Ctrl+G**. O campo já contém `https://`. Digite `demo.ferrix.invalid` e pressione Enter. Este nome reservado mostra a demonstração **local** do repositório. Ela usa CSS Grid, SVG, Canvas e JavaScript. Clique em Calcular ou use Tab e Enter. O resultado muda de 32 para 64.
3. Para testar internet e TLS, use **Ctrl+G**, digite `example.com` e pressione Enter. O Chrome faz a conexão HTTPS e valida o certificado. Não há opção de ignorar erros de certificado.
4. Use PgUp/PgDn ou a roda para rolar, setas horizontais para histórico, F5 para recarregar e F6 para pedir o quadro atual sem recarregar. Ctrl+L limpa a barra. Endereços sem esquema e HTTP seguem pelo leitor nativo do Ferrix.

![Resultado após Tab e Enter na janela do Ferrix](117-demo.png)

![Página HTTPS pública exibida pelo Ferrix](117-https.png)

## O que roda em cada lado

- No convidado BIOS i686, o rdesk em Rust recebe teclado e mouse e desenha o conteúdo na janela. O caminho HTTP original usa a pilha TCP do Ferrix. O modo opcional atende HTTPS com o Chrome **no anfitrião Linux**. É uma forma de usar sites modernos dentro da janela do Ferrix enquanto faltam APIs compatíveis com o Chrome nativo.
- O auxiliar `tools/chrome/start.mjs` usa Playwright, um contexto temporário do Chrome, PNG e memória compartilhada da VM. O perfil pessoal fica fora da sessão. Não há servidor HTTP, VNC nem porta de depuração exposta pelo auxiliar. A página local é atendida pelo próprio auxiliar e não testa certificado. O teste externo é independente.
- A feature `chrome` habilita a syscall 505. O driver identifica o dispositivo PCI ivshmem-plain 1af4:1110, verifica BAR2 e a assinatura, publica uma ação por vez e consulta a conclusão sem aguardar rede na syscall. A área de 1 MiB tem contador do pedido em 4, confirmação em 8, tamanhos em 12 e 16, ação em 64, URL final em 1024 e pixels em 4096. A cópia ao processo só aceita o tamanho fixo. O convidado nunca recebe ponteiros do host.
- O quadro de 640 × 352 ocupa 880 KiB. A janela reserva o buffer ao iniciar a navegação assistida e libera ao fechar. A atualização é por ação para evitar fluxo contínuo de vídeo. Teclas ASCII podem ser agrupadas em lotes de até 64 durante digitação. Ao redimensionar a janela, o conteúdo é escalado.
- O build dedicado fica em `out/chrome`. O caminho leve `make navegador` continua disponível para equipamentos como o HP 2133. A integração assistida requer um computador com Linux e QEMU. O teste foi feito em VM de 128 MiB e 1024 × 600. A memória do Chrome no Linux é adicional.
- Limites atuais incluem uma janela assistida por vez, uma sessão por VM, endereços de até 512 bytes, entrada simplificada, sem áudio ou vídeo contínuo e sem persistência de downloads. Páginas assíncronas podem precisar de F6. Teclas durante navegação ou acima da fila podem ser descartadas. O auxiliar compartilha o acesso à rede do host. **Use só a imagem de teste confiável, sem credenciais ou dados sensíveis.** Feche a VM para encerrar a sessão do navegador.

## Repetir os testes

```bash
make imagem-chrome
npm ci --prefix tools/chrome --ignore-scripts --no-audit --no-fund
mkdir -p /tmp/ferrix-117
FERRIX_SHOTS=/tmp/ferrix-117 FERRIX_ONLINE=1 python3 tests/chrome.py
cargo test -p kcore -p libferrix -p app-web
rustc --edition 2021 --test kernel/src/webtext.rs -o /tmp/webtext && /tmp/webtext
make imagem-navegador
FERRIX_IMG=out/navegador/ferrix-live.img python3 tests/native_web.py
```

Sem FERRIX_ONLINE, o teste do Chrome usa apenas a demonstração. Ele envia teclas ao QEMU, verifica o resultado do DOM e compara o painel em dois quadros do convidado. A verificação visual da página pública é feita em external.ppm.

## ELF64

O leitor `kcore/src/elf64.rs` identifica ELF64 x86-64 ET_DYN, confere intervalos de segmentos, ponto de entrada e PT_INTERP. O binário real do Chrome foi reconhecido. Ele solicita `/lib64/ld-linux-x86-64.so.2`. Para reproduzir a inspeção sem executar o arquivo, use

```bash
rustc --edition 2021 tools/elf64-info.rs -o /tmp/ferrix-elf
/tmp/ferrix-elf "${CHROME_BIN:-$HOME/.cache/ferrix-chrome/opt/google/chrome/chrome}"
```

No UEFI X64, `make uefi` compila um programa Rust separado com System V, PIC e GNU ld usando também o alvo x86_64-unknown-linux-gnu. Ele é incorporado ao EFI. O carregador copia um único segmento RX de até uma página para LOADER_CODE antes de sair dos serviços de boot. No console, `elf64` chama a entrada após ExitBootServices. O resultado esperado é **168 primos até 1000**. No IA32 o comando informa que exige X64.

O piloto só executa o objeto confiável incorporado e usa o privilégio do próprio console. Não carregue arquivos externos por essa via. O desktop continua i386. Executar Chrome nativo exigiria processos x64 isolados, carregador dinâmico, bibliotecas, syscalls e serviços gráficos compatíveis. O código não marca ELF64 como executável pelo kernel i386.

## Resultados medidos

| Arquivo | Imagem leve | Imagem com Chrome auxiliar | Diferença |
|---|---:|---:|---:|
| kernel.bin | 526544 B | 527440 B | +896 B |
| rdesk | 322612 B | 326928 B | +4316 B |

Em QEMU, o teste do aplicativo nativo completou cinco GETs HTTP. O teste assistido mostrou 32 e depois 64 no DOM e nos quadros da VM. A página pública abriu em HTTPS. Os 185 testes Rust incluem 141 de kcore, 35 de libferrix, 4 de app-web e 5 de webtext. As duas VMs UEFI validaram simultaneamente 52 comandos cada, além de mem, lshw e elf64.

Para repetir a verificação UEFI com seus pares CODE/VARS locais em formato raw, defina os quatro caminhos nas variáveis abaixo antes de executar

```bash
make uefi
python3 tests/uefi.py 64 "$CODE64" "$VARS64" &
pid=$!
python3 tests/uefi.py 32 "$CODE32" "$VARS32"
wait "$pid"
```
