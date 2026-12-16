# 01 — GBA em tela cheia fluido + energia no menu Iniciar
**Data:** 2026-12-16 · **Zip:** patch-01.zip · **Plano:** P01 (removido de PLANO.md)

## Problema
1. `gba ROM` (tela cheia, escreve direto em `/dev/fb0`) ficava lagado no HP 2133.
2. O menu Iniciar só tinha "Sair do X"; não havia Desligar, Reiniciar nem Suspender.

## Causa
- `clock_gettime` (syscall 265/78) devolvia o tempo em ticks do PIT = **10 ms de resolução**. O pacing do emulador (`ferrix.c`, quadro de 16 743 µs) decidia "atrasado/adiantado" com um relógio quantizado em 10 ms, então pulava quadros sem necessidade e dormia tempo demais.
- `msleep()` (nanosleep → `task::sleep_ms`) dorme em ticks de 10 ms: pedir 5 ms dormia até 10 ms e estourava o quadro.
- `memcpy`/`memset` do `pkg/mgba/src/libc.c` usavam `rep movsb/stosb`, que é lento no VIA C7 e pior ainda em memória de vídeo (as linhas escaladas vão para a VRAM com `memcpy`).
- Não havia syscall de reboot/poweroff para o userland (só o shell do kernel).

## Solução — como funciona
**Relógio (kernel/src/pit.rs, syscall.rs).** O PIT passou do modo 3 (`0x36`, onda quadrada: o contador cai de 2 em 2 e recarrega 2× por período) para o **modo 2** (`0x34`, gerador de taxa: cai de 1 em 1 e recarrega 1× por período; o IRQ0 continua a 100 Hz). `pit::micros()` = `ticks*10000 + (div - contador)*1e6/1193182`, onde o contador é lido por *latch* (`outb(0x43,0)`, 2 leituras de `0x40`); relê `ticks` para descartar leitura feita durante um IRQ. Resolução ≈ 1 µs. `clock_gettime`/`gettimeofday` usam `micros()`. Se o IRQ0 estiver pendente (interrupções mascaradas) o valor pode recuar até 10 ms; por isso quem usa compara por diferença com sinal e não depende de monotonia estrita.

**memcpy/memset (libc.c).** `rep movsl`/`rep stosl` para os `n/4` dwords e `rep movsb/stosb` só para a cauda (0–3 bytes). Testado em PC com todos os tamanhos 0..70 e 4 alinhamentos (iguais ao libc).

**Pacing (ferrix.c).** Novo `us()` (µs, 32 bits baixos). `tgt`, `behind` e o resto usam `us()`. Quando adiantado: se faltam ≥ 12 ms dorme `(falta-2 ms)` com `msleep` (com ms ≥ 10 o kernel nunca dorme mais que o pedido); o resto é espera com `sched_yield` (syscall 158) até o instante exato. Flag nova `-f`: grava `emu=N render=M` a cada segundo em `/tmp/gba.fps` (N = quadros emulados, M = quadros desenhados), para medir sem mexer na tela cheia. Uso: `gba [-w] [-f] ROM.gba`.

**Energia.** Syscall **88** (`reboot(0xfee1dead, _, cmd)`): `0x01234567` reinicia; `0x4321FEDC` e `0xCDEF0123` desligam; antes de agir faz `klog::flush_quiet()` e `home::save_quiet()`. No `rx`: itens Suspender/Reiniciar/Desligar/Sair no menu Iniciar (`janelas.c`, ações `A_SUSP/A_REBOOT/A_OFF`). `power()` (entrada.c) para o GBA se estiver aberto, mostra tela preta com "Desligando..."/"Reiniciando...", faz `sync` (syscall 36) e chama a 88. **Suspender** não é S3 real: coloca `pwr=3` (tela preta) e o loop principal só consome eventos de teclado/mouse até o primeiro, que acorda e redesenha tudo. "Sair" = antigo "Sair do X" (`quit_req`).

## Arquivos
| Arquivo | O que mudou |
|---|---|
| kernel/src/pit.rs | modo 2, `micros()` |
| kernel/src/syscall.rs | 265/78 em µs; novo 88 reboot/poweroff |
| pkg/mgba/src/libc.c | memcpy/memset por dword |
| pkg/mgba/src/ferrix.c | `us()`, pacing, flag `-f` |
| pkg/openbox/src/janelas.c, entrada.c, wallpaper.c | itens de energia, `power()`, estado `pwr`, tela preta no `render` |
| PLANO.md, prompt.md, docs/* | P01 removido; novas armadilhas |

## Como testar
`make userland && make gba-bin && make -s 2>&1 | tail -20`, gravar no pendrive. 1) Abrir `gba -f rom.gba` em tela cheia, jogar 1 min, sair com Esc, `cat /tmp/gba.fps` (meta: `emu=60 render=60`, ou `emu=60` com `render` ≥ 30 se o C7 não aguentar tudo). 2) Menu Iniciar → Suspender (tela preta; tecla/mouse volta), Reiniciar (reinicia), Desligar, Sair.

## Testado de fato
No PC: `userland/rx.c` compila; `ferrix.c`/`libc.c` passam `-fsyntax-only` com as flags do `build.sh`; memcpy/memset novos iguais ao libc em 284 combinações. **Não testado:** kernel (pit.rs/syscall.rs não compilam fora do alvo) e hardware.

## Riscos e limites
- Desligar por software só funciona onde o chipset aceita as portas de `arch::poweroff` (QEMU/Bochs/VirtualBox). No HP 2133 pode ficar na tela "Desligando..." até o P10 (ACPI); aí segure o botão de energia (o HOME já foi salvo).
- Suspender apenas apaga a tela (não economiza energia de verdade) até o P10.
- Mudar o PIT para o modo 2 é padrão (Linux usa), mas se algum hardware perder tempo, reverter `0x34`→`0x36` e `micros()` volta a ser impreciso.
- Se ainda lagar: o custo pode ser a própria emulação (mGBA no C7) ou a escrita na VRAM; use `gba -f` para separar (`emu` < 60 = emulação lenta; `render` < `emu` = pulo de quadros de vídeo).

## Como reverter
Restaurar os 7 arquivos de código a partir do `a.zip`/patches anteriores; nada muda em formato de disco.
