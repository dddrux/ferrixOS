# 02 — Base do kernel: folga de tamanho + relógio de alta resolução
**Data:** 2026-12-16 · **Zip:** patch-02.zip · **Plano:** P02 (removido de PLANO.md)

## Problema
- `make -s` mostrava ~26 KiB livres (`619664 de 647168`): nada grande cabia no kernel.
- `nanosleep` arredondava para ticks de 10 ms; `micros()` lia 3 portas do PIT a cada chamada e podia recuar ≤ 10 ms; `sched_yield` sempre trocava de contexto.

## Causa
- O limite 647168 (= `KLIMIT` 0x9E000 no Makefile → `FERRIX_KLIMIT` no mkimage) é do **modo real**: o setor de boot (512 B) lê o kernel por INT 13h para 0x10000..0x9F000 (abaixo de 640 KiB). Subir isso exigiria um boot em dois estágios; não coube em 512 B.
- A maior parte do kernel era dado: `kernel/src/rx.elf` (233 860 B, `include_bytes!` em `uland.rs`) — 45 % do `kernel.bin`.
- `task::sleep_ms` = `ms/10` ticks.

## Solução — como funciona
**Folga (A):** `rx.elf` saiu do kernel.
- Pacote de dados `FXDT` (`kcore::datapack`): `"FXDT", n u32, total u32`, depois `n × [nome 24][tam u32][dados alinhados em 4]`. Fica no **LBA 1152** da imagem (depois do maior kernel possível, antes da partição 1 em LBA 2048; máx. 896 setores = 448 KiB).
- `mkimage` aceita `@nome=arquivo` (o Makefile passa `@rx=userland/rx.elf`; se faltar, roda `make userland` sozinho) e grava o pacote no LBA 1152. Módulos `.ko` continuam em `FXMP` colado ao kernel.
- `uland::load()` (chamado em `main.rs` depois de `discos::init`) lê o setor 0 pela BIOS (`bios::read(boot_drive, 1152)`), valida, lê o resto, `Box::leak` e guarda ponteiro/tamanho de `rx`. `uland::bins()` substitui a antiga `BINS`; `vfs::init` (em `tty::run`, depois do load) cria `/bin/rx, startx, rxserver, rbox, rxterm, rxclock`. Se o pacote faltar, o kernel loga `userland: ...` e os binários ficam vazios (o sistema sobe só em texto).
- `make userland` não copia mais para `kernel/src/rx.elf`.

**Relógio (B):**
- `kcore::clock::Tsc`: a cada IRQ0 guarda o TSC e recalibra `µs/ciclo` (32.32) pela diferença entre ticks consecutivos — acompanha SpeedStep do C7-M. `micros = ticks·10000 + min(fração, 9999)`: nunca recua e nunca passa do próximo tick. Sem TSC (cpuid), cai no método antigo do latch.
- `task::sleep_us(us)`: prazo = `micros()+us`; a cada despertar (tick de 10 ms) reavalia; quando faltam < 12 ms chama `pit::fine_arm(prazo)`, que liga a interrupção periódica do RTC (IRQ8, 1024 Hz, reg A=6, reg B bit 6). `fine_irq` lê o reg C, e ao atingir o prazo desliga o PIE e faz `wake_all`. Erro esperado < ~1 ms; se o IRQ8 não chegar, degrada para o comportamento antigo (acorda no tick).
- `nanosleep` (162) usa µs (arredonda nsec para cima); `0` vira `yield_cheap`. `sleep_ms` = `sleep_us(ms·1000)`.
- `sched_yield` (158) = `task::yield_cheap()`: só troca de contexto se outro processo estiver pronto.
- `rtc::rd` agora roda com IRQs desligadas (o IRQ8 usa as mesmas portas 0x70/0x71).

## Arquivos
| Arquivo | O que mudou |
|---|---|
| `kcore/src/datapack.rs`, `kcore/src/clock.rs`, `kcore/src/lib.rs` | novos módulos + 8 testes |
| `tools/mkimage/src/main.rs` | argumentos `@nome=arquivo`, grava FXDT no LBA 1152 |
| `Makefile` | `@rx=userland/rx.elf`; `userland` não copia mais p/ o kernel |
| `kernel/src/uland.rs`, `vfs.rs`, `main.rs` | `load()`/`bins()`; chamada no boot |
| `kernel/src/pit.rs`, `rtc.rs`, `task.rs`, `syscall.rs` | relógio TSC, timer fino, `sleep_us`, `yield_cheap`, 162/158 |
| `kernel/src/rx.elf` | **removido** (apague do projeto) |
| `PLANO.md`, `prompt.md`, `docs/*` | atualizados |

## Como testar
- PC: `cargo test -q -p kcore` (51 → 59 testes; `datapack`, `clock`).
- `make userland && make -s 2>&1 | tail -20` → deve mostrar ≥ 150 KiB livres (esperado ~250 KiB) e `mkimage: ... 1 item(ns) de dados com 228 KiB`.
- QEMU/hardware: no boot aparece `userland: rx 228 KiB (pacote FXDT)`; a GUI abre como antes. Teste do sleep: um programa que chame `nanosleep(2 ms)` 100× e meça por `clock_gettime` → ~200 ms (antes ~1 s).

## Testado de fato
- `cargo test -p kcore` passa (datapack ida/volta/corrompido/limites; clock: conversão, monotonicidade com clock variável, readaptação de frequência).
- `mkimage` rodado com kernel antigo: FXDT no LBA 1152, partição FAT em LBA 2048 intacta, erro claro se faltar arquivo.
- `uland.rs` e `pit.rs` passam em `cargo check` com stubs. **Kernel completo NÃO compilado aqui** (sem rust-src) nem testado em QEMU/hardware.

## Riscos e limites
- Se o BIOS do 2133 limitar INT 13h em pendrive para LBA alto: improvável (HOME/log usam LBA ≥ 2048).
- O RTC periódico depende de IRQ8 chegar; sem ele o sleep fino volta a ter erro de até 10 ms.
- `keyboard::sleep_ms` e `ticks()` continuam em 10 ms. O PIT segue a 100 Hz (decisão: 1 kHz custaria CPU/energia no C7).
- O teto de modo real (0x9F000) continua; a folga vem de tirar dados, não de subir o limite.

## Como reverter
Restaurar `uland.rs` com `include_bytes!("rx.elf")`, copiar `userland/rx.elf` para `kernel/src/`, voltar `pit.rs`/`task.rs`/`syscall.rs`/`rtc.rs`, e tirar `@rx=...` do Makefile.
