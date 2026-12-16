# Receitas (siga o passo a passo, sem explorar)

## A. Nova syscall Linux i386
1. `Grep -n "=> " kernel/src/syscall.rs` e veja se o nº já existe (tabela Linux i386: nº em `unistd_32.h`).
2. Em `dispatch()` (`kernel/src/syscall.rs`, ~linha 63) adicione `NN => crate::fd::minha(a, b, c),` (args já vêm como `a..e`; `f` = frame). Retorno `i32`, erro = `-errno` (ex. `EFAULT`, `ENOMEM` já definidos no arquivo).
3. Ponteiros de usuário: `user_str(p)` (string) e `put(p, &bytes)` (escrita). Nunca desreferencie direto.
4. Lógica de arquivo/dispositivo → implemente em `fd.rs`/`vfs.rs`; lógica pura → `kcore/` + teste.
5. Verifique: `make -s 2>&1 | tail -20`.

## B. Novo driver interno (PCI)
1. Crate `drivers/<nome>/` (copie `tg3_eth`: `Cargo.toml` + `src/lib.rs`). Use trait `Hal` para acesso ao hardware; lógica pura testável.
2. Adicione em `Cargo.toml` raiz (`members`) e `kernel/Cargo.toml` (`dependencies`).
3. Em `kernel/src/drv.rs` adicione `kmodule!(NOME, Module { name, kind: Kind::Misc|Video|Audio, prio, pci: &[PciMatch{vendor,device,class}], init: fn, test: None })`. `init(Option<PciDev>) -> Result<String,String>`; a string vai ao log. `0xFFFF` = qualquer.
4. Teste no PC: `cargo test -q -p <nome>`; kernel: `make -s 2>&1 | tail`.

## C. Novo módulo externo `.ko`
1. Copie `modules/hello/` → `modules/<nome>/` (crate chamada `mod-<nome>`), edite `Cargo.toml` e `src/lib.rs` (`module!(init)`; `init() -> Result<(), &'static str>`).
2. Adicione `"modules/<nome>"` em `members` do `Cargo.toml` raiz. O `make` compila/linka/embute sozinho.
3. API disponível: só o que está em `abi/kapi.rs`. Precisa de algo novo? **Adicione campo no FIM da struct `KApi`**, suba `KAPI_VERSION`, implemente no `kernel/src/kelf.rs`, e espelhe em `modules/sdk.rs`.

## D. Lógica nova + teste (o caminho barato)
1. Arquivo em `kcore/src/<x>.rs`, `pub mod x;` em `kcore/src/lib.rs` (no_std; `#[cfg(test)] mod t {…}` no próprio arquivo).
2. `cargo test -q -p kcore` (segundos). Só depois ligue no `kernel/`.

## E. Mexer no userland gráfico (`rx.c`)
1. `Grep -n "nome_da_funcao\|palavra_chave" userland/rx.c` → `Read` ±40 linhas. **Nunca ler o arquivo inteiro** (50 KB).
2. Sem libc: só syscalls via `S0..S3`/`sc()`; `memcpy` etc. já definidos no topo. Sem SSE (`-mgeneral-regs-only`), sem float de hardware sem cuidado.
3. `make userland` (gera `rx.elf` e copia p/ kernel) e `make run`.
4. Ícones/papel de parede: `tools/mkicons.py`, `tools/mkwall.py` (geram `icons*.bin/h`, `wall.jpg` e `lago.565`). Não abrir os gerados.

## F. Item de menu do live boot / comando do shell
- Menu `diag.rs` (teclas v/s/m/r/l/i) · shell interno `shell.rs` (comandos, aspas, `>`/`>>`) · seletor `grub.rs`. `Grep -n "'v' =>"`-style no arquivo certo.

## G. Depurar sem gastar tokens
1. `make run` e leia a **serial** (stdout). Ou `make test-image` + QEMU com `-display none`.
2. No hardware real: `FERRIX.LOG` (`tools/ler-log.sh`). Cole só as linhas relevantes (`grep -E "FAIL|PANIC|eth:|erro"`).
3. Erro de build: cole só as primeiras 10–20 linhas.
