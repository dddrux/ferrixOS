# Como testar o Ferrix no Google Chrome

Para páginas HTTPS na janela do Ferrix, use [make chrome e a demonstração interativa](patches/117-chrome.md).

Para navegar **dentro do Ferrix**, siga o [guia do navegador nativo](patches/115-navegador.md). Este documento trata do acesso remoto ao desktop.

O Chrome roda no Linux x86-64 e exibe o desktop Ferrix i686 por noVNC e QEMU. Teclado e mouse controlam a VM. Há dois acessos independentes à rede. A página do console é local. Os comandos dentro do Ferrix usam a placa Ethernet emulada e o NAT do QEMU.

O HP 2133 com VIA C7-M deve usar o boot BIOS i686. O alvo UEFI é um console de resgate experimental. O Chrome para Linux exige uma distribuição de 64 bits compatível, conforme os [requisitos do Google](https://support.google.com/chrome/answer/16737616?hl=pt-BR). Não instale o pacote Linux no Ferrix.

## 1. Preparar a imagem

Na raiz do repositório em Linux, com Rust e rust-src, binutils, make, Python 3, dosfstools, mtools, QEMU i386, Node.js 22 e npm disponíveis, execute os comandos abaixo. Feche outras VMs que estiverem gravando na mesma imagem antes de atualizá-la.

```bash
rustup component add rust-src
make -s live-image
make browser
```

O primeiro comando de build atualiza o sistema e os programas. Para repetir sem recompilar, basta `make browser`. O npm baixa as dependências do console. Não é necessário usar sudo, gravar um pendrive ou publicar nada. O endereço aparece após a palavra **Abra**. Mantenha esse terminal aberto. A porta e o trecho após # mudam a cada sessão. Não publique o endereço.

## 2. Entrar no Chrome

Copie o endereço inteiro e cole na barra de navegação do Chrome no Linux. Outra opção é usar um segundo terminal. O comando read aguarda que você cole o endereço e aperte Enter.

```bash
CHROME=$(command -v google-chrome-stable || command -v google-chrome || command -v chromium)
if [ -n "$CHROME" ]; then
    "$CHROME" --version
    read -r -p "Cole o endereço local completo > " URL
    "$CHROME" --app="$URL"
fi
```

Se nenhum executável aparecer, use a [instalação oficial](https://www.google.com/chrome/) em um host compatível ou abra a URL em um navegador já disponível. Para um teste temporário em Linux x86-64 com dpkg-deb e as bibliotecas do Chrome, o pacote oficial também pode ser extraído sem instalar no sistema. Em um novo terminal, execute os comandos abaixo.

```bash
pasta=$(mktemp -d)
curl -fL https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb -o "$pasta/chrome.deb" &&
dpkg-deb -x "$pasta/chrome.deb" "$pasta/app" &&
"$pasta/app/opt/google/chrome/chrome" --user-data-dir="$pasta/perfil"
```

Cole o endereço local na janela. A cópia temporária não recebe atualizações. Mantenha o sandbox do Chrome habilitado. Para uso contínuo, prefira o navegador atualizado da distribuição ou do Google.

## 3. Validar o convidado

Escolha Testar Ferrix, entre na conta live e clique no botão Terminal da página. Se a combinação de teclas for capturada pelo Linux, use o menu do desktop Ferrix. Digite no terminal do Ferrix:

```text
ifconfig
route
nslookup example.com
browse example.com
```

No NAT padrão, espere eth0, DHCP Bound e IP 10.0.2.15. Sem IP, tente `dhcp` e confira `ifconfig` novamente. Se houver IP mas DNS falhar, verifique a rede do anfitrião. HTTP 200 confirma a leitura de uma página externa. Redirecionamento para HTTPS indica que o servidor respondeu, mas o leitor de texto do convidado não tem TLS. O botão Tela cheia funciona na página do anfitrião.

## 4. Encerrar

Use Ctrl+C no primeiro terminal. Fechar apenas a aba deixa o servidor e a VM em execução. O modo browser trabalha com snapshot temporário. Use `make run` para manter arquivos. Se a imagem estiver em uso, encerre a outra VM antes de tentar novamente.

## Teste registrado

Google Chrome estável 159.0.8154.112, executado em modo headless com sandbox no Linux. O teste usou a mesma página e servidor do alvo browser com uma cópia da imagem. Conferimos a conexão, canvas 1024×600, login, botão Terminal, entrada de teclado e resultado DHCP Bound de ifconfig. A placa do convidado era e1000. A sessão não testou hardware físico nem o Chrome como processo do Ferrix.
