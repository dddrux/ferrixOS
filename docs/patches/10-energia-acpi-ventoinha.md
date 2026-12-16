# 10 — Energia real (ACPI) e ventoinha
**Data:** 2026-12-16 · **Zip:** patch-10.zip (sobre os patches 07 e 08) · **Plano:** P10 (removido de PLANO.md)

## Problema
`arch::poweroff` só escrevia portas de QEMU/Bochs: no HP 2133 o "Desligar" parava na tela. `reboot` só usava o 8042. Sem temperatura nem ventoinha.
## Solução — como funciona
- **`kcore/src/acpi.rs`** (puro, testado): `parse_rsdp` (checksum), `table`/`rsdt_entries`, `parse_fadt` (DSDT, SMI_CMD, ACPI_ENABLE, PM1a/b_CNT, FLAGS, RESET_REG se bit 10), `sleep_types(aml,"_S5_")` (acha `Name(_S5_, Package(){a,b})` nos bytes AML, sem interpretador), `slp_cnt(typ)` = `typ<<10 | SLP_EN`.
- **`kernel/src/power.rs`**: lê as tabelas na memória física (como `diag.rs`). `acpi_off()`: `cli`, habilita ACPI (escreve ACPI_ENABLE em SMI_CMD se SCI_EN=0, espera), escreve SLP_TYP|SLP_EN em PM1a (e PM1b), espera. Se a BIOS não desligar, volta e `arch::poweroff` segue com as portas de emulador. `acpi_reset()`: escreve RESET_VALUE no RESET_REG (E/S ou memória); se não houver/funcionar, `arch::reboot` usa o 8042. Os botões do menu Iniciar (syscall 88) passam a usar isso.
- **Temperatura**: `kcore::thermal::temp_msr` aceita só VIA C7 (Centaur, família 6, modelo 0xA/0xD) → MSR 0x1169, graus nos 24 bits baixos (faixa 1..150 senão "indisponível"). Outros CPUs não executam `rdmsr` (evita #GP).
- **Ventoinha**: só leitura por padrão. Controle apenas se existir `/etc/ventoinha.conf` (ou `/home/live/.config/ventoinha.conf`) com `reg:`, `auto:`, `max:` (e `limite:` 50..100, padrão 80): `sudo ventoinha max|auto` escreve esse registrador do EC (portas 0x62/0x66, esperas limitadas). **Trava térmica** (`thermal::Guard`): pedido de máximo é recusado se a CPU já está ≥ limite; se depois passar do limite ou o sensor falhar, volta a `auto` e o pedido é cancelado (avaliada em `ventoinha status` e ao ler /proc/power; não há tarefa em segundo plano).
- **`sudo ventoinha ec-dump`**: despeja os 256 bytes do EC (só leitura). Serve para descobrir o registrador: compare o quadro com a ventoinha em automático e depois forçada por outro meio/BIOS e mande o resultado para mapearmos.
- **`/proc/power`** (`cpu_temp:`, `fan:`, `acpi:`) alimenta 3 linhas novas em Configurações > Sistema. `/proc/*` roda dentro do lock do VFS, por isso `proc_power` não lê arquivos (usa a config em cache, carregada pelo comando `ventoinha`).
- Comando `acpi`: mostra PM1a/PM1b/SMI_CMD/RESET_REG e se `_S5_`/`_S3_` foram achados.
## Arquivos
`kcore/src/{acpi,thermal,lib}.rs` · `kernel/src/{power,arch,main,vfs,shell}.rs` · `pkg/configuracoes/src/config.c` · docs/PLANO.
## Como testar
`cargo test -q -p kcore` (87). `make userland && make -s 2>&1 | tail -20`. No HP 2133: `acpi` (deve achar `_S5_`), `cat /proc/power`, depois Desligar no menu Iniciar. Se travar sem desligar, mande a saída de `acpi`. Ventoinha: `sudo ventoinha ec-dump` quente e frio.
## Testado de fato
PC: parsing ACPI com tabelas sintéticas (checksum, FADT, RESET_REG, `_S5_`/`_S3_` com bytes/constantes), trava térmica, sensor, config. Kernel: só `cargo check` de `power.rs` com stubs. **Nada rodou em QEMU nem no HP 2133**; ler a memória das tabelas depende de elas estarem mapeadas (como no `diag acpi`).
## Riscos e limites (não feito)
- **Suspender (S3) não foi implementado**: exige vetor de retomada em modo real e restaurar GDT/IDT/paginação/dispositivos; sem isso a máquina travaria. O botão Suspender continua como antes. Bateria e tampa precisam de interpretador AML (_BST/_LID via EC): ficam para depois.
- **Registradores da ventoinha do 2133 não pesquisados/mapeados**: "máximo" só funciona depois de você preencher o `.conf`; um valor errado no EC pode afetar outra coisa (por isso só root). O aceite "ventoinha em máximo audível" **não foi atingido**.
- `rdmsr 0x1169` e a ordem das portas ACPI são de memória/convenção, sem hardware para validar; `/etc` é RAM (refazer o `.conf` a cada boot ou usar `/home/live/.config`).
## Como reverter
Restaurar `kernel/src/{arch,main,vfs,shell}.rs`, `kcore/src/lib.rs` e `config.c` dos patches anteriores; apagar `power.rs`, `acpi.rs`, `thermal.rs`.
