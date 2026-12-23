# 113 — UEFI IA32 e X64 e acesso ao desktop pelo navegador

## Escolha do alvo

| Execução | Entrada e saída | O que funciona |
|---|---|---|
| BIOS i686 | VGA, teclado e mouse | Desktop, aplicativos e rede do Ferrix |
| EFI IA32 e X64 | GOP, teclado PS/2 e serial COM1 | Shell de diagnóstico experimental após ExitBootServices |
| Navegador no computador anfitrião | Chromium, noVNC e QEMU | Controle remoto do desktop BIOS i686 |

### Usar pelo navegador

No Linux, instale Node.js 22 com npm e os pré-requisitos do QEMU e do build do Ferrix, incluindo mtools e dosfstools. Feche outras VMs que estejam gravando na mesma imagem. Execute `make browser` e abra o endereço temporário indicado no terminal. O botão Terminal envia Ctrl+Alt+T. Para encerrar, pressione Ctrl+C no terminal do anfitrião.

O servidor escuta em 127.0.0.1 e conecta o navegador ao QEMU por um socket Unix privado. Mantenha o endereço da sessão em sigilo. A VM usa snapshot. As gravações da sessão são descartadas ao fechar. Para manter dados use `make run`.

O alvo browser cria out/ferrix-live.img quando o arquivo falta. Para atualizar uma imagem antiga, rode `make live-image` com a VM fechada. Dentro do Ferrix, `browse example.com` continua sendo um leitor HTTP de texto. Não há execução nativa de Chrome ou Firefox, TLS nem JavaScript no convidado.

### Compilar e testar UEFI

```sh
rustup target add i686-unknown-uefi x86_64-unknown-uefi
make uefi
python3 tests/uefi.py 64 /usr/share/edk2/ovmf/OVMF_CODE.fd /usr/share/edk2/ovmf/OVMF_VARS.fd
python3 tests/uefi.py 32 /usr/share/OVMF/OVMF32_CODE_4M.secboot.fd /usr/share/OVMF/OVMF32_VARS_4M.fd
```

Os caminhos variam conforme a distribuição. Use os arquivos CODE e VARS do mesmo pacote e da arquitetura correspondente. O teste usa uma cópia da NVRAM e uma unidade FAT virtual temporária. Os executáveis sem assinatura ficam em out/uefi/EFI/BOOT como BOOTIA32.EFI e BOOTX64.EFI. O alvo não modifica discos físicos. Secure Boot com validação obrigatória exige assinatura aceita pelo firmware.

O código comum em kcore recebe o framebuffer com endereço de 64 bits e stride validado, o endereço RSDP e até 64 regiões convencionais. A contagem de RAM inclui todas as regiões convencionais. O código EFI fecha os protocolos e sai dos serviços de boot. O shell usa o mapeamento de memória herdado, escreve diretamente no framebuffer e consulta teclado e COM1 por portas compartilhadas com o alvo BIOS. Comandos disponíveis são help, mem, lshw, clear e halt. O último para a CPU.

### Limites da HAL

Ambos os alvos EFI ainda precisam de paginação própria, IDT/APIC, temporizadores, escalonador, drivers de armazenamento e rede e ABI de aplicativos. O shell usa polling e pressupõe uma plataforma PC com portas legadas. Máquinas com apenas teclado USB podem precisar do console serial. O desktop, a instalação e o Wi-Fi nativo não foram portados para UEFI.

### Validação

QEMU com OVMF IA32 e X64 chegou ao prompt, respondeu a mem e lshw pela serial e detectou GOP 1280x800 e ACPI nos dois casos. No Chromium em modo headless, o teste abriu o console noVNC, entrou no desktop, acionou o Terminal e executou ifconfig. O convidado registrou DHCP Bound. A bateria make test passou no alvo BIOS. Não houve teste de firmware físico.
