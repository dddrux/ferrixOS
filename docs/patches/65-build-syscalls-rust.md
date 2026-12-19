# P65 — Correção do build (linker script) + syscalls para Rust/musl

## Problema
`./install.sh` falhava: `cannot open linker script file /home/.../sistemas/ferrixOS/kernel/kernel.ld`. O projeto foi movido de `Projects/sistemas/ferrixOS` para `Projects/ferrixOS` junto com o `target/`; o cache do build script (`kernel/build.rs`) guardava o caminho ABSOLUTO antigo e o cargo não o reexecutava.

## Solução
- `kernel/build.rs`: `-Tkernel/kernel.ld` (relativo à raiz do workspace; o cargo roda rustc/ld com cwd = raiz — testado de dentro e de fora do membro e após copiar a pasta). `rerun-if-changed=build.rs`.
- `Makefile`: carimbo `target/.ferrix-root`; se a pasta do projeto mudou, apaga só `target/i686-ferrix` (1x, o rebuild é lento) e avisa.
- `main.rs`: `boot_report(_st)` (warning de variável não usada; a bateria exige zero warnings).
- **Se ainda falhar**: `rm -rf target/i686-ferrix` e rode `./install.sh` de novo.

## Syscalls novas (`kernel/src/syscall_ext.rs`, chamado quando `dispatch` não conhece o número)
Base para rodar binários Rust `i686-unknown-linux-musl` (Rustcraft): futex 240/422 (sonda a cada 1 ms, acorda espúrio após 5 ms; sem fila de espera), getrandom 355 (xorshift+relógio, NÃO criptográfico), _llseek 140, readv/writev 145/146, clock_gettime64 403, clock_getres 266/406, clock_nanosleep 267/407, madvise/fsync/tgkill/set_robust_list (no-op), mremap (ENOMEM → musl copia), sched_getaffinity (1 CPU), getrlimit 191/prlimit64 340 (stack 8 MiB), umask, fstatat64 300 (inclui AT_EMPTY_PATH), access 33/307, readlink (EINVAL). 400..440 e rseq 386 → ENOSYS silencioso (musl cai no número antigo). `191` saiu da lista "aceita e ignora".

## Testado / não testado
Type-check do kernel numa cópia no x86_64 (com `core::arch::x86`→`x86_64`): sem erros nem warnings novos. **NÃO** compilado para i686 nem executado; `make -s 2>&1 | tail -20` e cole erros. Risco: futex por sondagem gasta CPU em threads ociosas (≤200 despertares/s por thread).

## Reverter
Apagar `syscall_ext.rs`, a linha `mod syscall_ext;` e o braço `n => match crate::syscall_ext::dispatch` em `syscall.rs`.
