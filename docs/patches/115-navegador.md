# 115 — Ferrix Web dentro do Ferrix

Atualização posterior no [patch 116](116-web.md) com suporte parcial a CSS, imagens e expressões.

O aplicativo Rust `pkg/app-web` roda no desktop rdesk de 32 bits. O próprio Ferrix resolve DNS, abre TCP, pede a página e apresenta texto e links na janela. O QEMU fornece uma Ethernet e1000 com NAT. O Linux pode estar conectado por Wi-Fi. O teste dispensa Chrome, Node.js e noVNC.

## Como abrir

Na raiz do clone com as dependências de build do Ferrix, QEMU, dosfstools e mtools, execute no Linux

```bash
make navegador
```

1. Entre com usuário `live` e senha `live`.
2. Use **Iniciar → Navegador** ou **Ctrl+Alt+B**.
3. Digite `example.com` e pressione Enter. A resposta esperada no teste é HTTP 200 e o texto Example Domain. Um site externo pode mudar ou exigir HTTPS.
4. Use **Ctrl+L** para limpar a barra e digitar outro endereço. Para abrir um destino, clique na lista azul ao final da página ou use **1 a 8** após o carregamento. **← / →** percorrem o histórico, **F5** recarrega e a roda ou **PgUp/PgDn** rolam a página.

O alvo prepara `out/navegador/ferrix-live.img` sem instalar pacotes extras e inicia uma sessão descartável. Feche essa sessão antes de repetir o comando. A imagem principal e o pendrive permanecem separados. Para incorporar o aplicativo à imagem principal, feche a VM que a usa e rode `make live-image`. O atalho também funciona nessa imagem. A sessão UEFI de resgate ainda não executa rdesk.

## Decisões e limites

- Reaproveitamos o leitor HTTP do kernel para economizar memória no HP 2133. O aplicativo usa buffers fixos por janela e guarda oito endereços. Voltar e avançar refazem o GET. Não há cache persistente.
- A syscall 504 recebe endereço terminado em zero, buffer e capacidade. Retorna o tamanho ou erro negativo. O primeiro campo é texto, seguido de até oito destinos separados por NUL. O kernel remove controles do HTML e entrega os links à parte. Nenhum endereço é executado no shell. Redirecionamentos exigem uma ação explícita.
- A resposta inteira, com cabeçalhos, cabe em 8 KiB. O leitor limita o texto a cerca de 6000 bytes. URLs usam ASCII, até 512 bytes com esquema. A fonte simplifica caracteres fora de ASCII. O HTML tem suporte parcial a blocos, entidades e links relativos. Não há CSS, JavaScript, imagens, formulários, cookies ou TLS. **HTTP é aberto. Evite credenciais e informações privadas.**
- A busca síncrona pode pausar o desktop durante a espera de DNS, TCP e leitura. Próximo passo recomendado para o rdesk é dividir a busca em etapas canceláveis. A execução de Google Chrome ou Firefox e o Wi-Fi físico continuam pendentes.

## Reproduzir os testes

```bash
cargo test -p app-web -p libferrix
rustc --edition 2021 --test kernel/src/webtext.rs -o /tmp/ferrix-web-test
/tmp/ferrix-web-test
make imagem-navegador
FERRIX_IMG=out/navegador/ferrix-live.img python3 tests/native_web.py
```

O teste inicia um servidor na interface local do Linux em porta dinâmica, entra no desktop por teclado emulado e exige cinco GETs em ordem. Valida a raiz, um link relativo com dois parâmetros, voltar, avançar e F5. Para gravar telas PPM, defina `FERRIX_SHOTS` com um diretório existente sem espaços. O teste usa tempos de espera para login e pode precisar de ajuste em hosts lentos. A verificação da renderização é visual.

Teste público em QEMU com 128 MiB e 1024 × 600, sem validação no HP físico.

![Example Domain carregado no Ferrix Web](115-example.png)
