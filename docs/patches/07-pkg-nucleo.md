# 07 — `pkg` núcleo (gerenciador de pacotes)
**Data:** 2026-12-16 · **Zip:** patch-07.zip · **Plano:** P07 (removido de PLANO.md)

## Problema
Só existia `fpk install ARQ.fpk` (sem dependências, sem versões, sem repositório, sem hash, sem checar dono de diretórios).
## Causa
`kernel/src/fpk.rs` fazia tudo dentro do kernel, sem lógica testável no PC.
## Solução — como funciona
- **Lógica em `kcore/src/pkgmgr.rs`** (não em `pkg/pkgmgr`: kcore já é do kernel, evita mexer em workspace/`Cargo.lock`). Tudo passa pelo trait `Fs`; os testes usam um FS em memória.
- **Versões**: `vercmp` por segmentos (`.-+_`), número>texto (`2.0-rc1 < 2.0`). **Dep**: `nome`, `nome>=1.2` (`>= <= > < =`).
- **FPKINFO** (`name, version, desc, depends`) → `Meta`. Nome: `[A-Za-z0-9._-]`, ≤48, sem ponto inicial.
- **Repositório** = diretório com `INDEX`, `INDEX.sha256` e os `.fpk`. `INDEX`: blocos `chave: valor` separados por linha em branco (`name, version, desc, depends, file, size, sha256`). `check_index` compara o sha256 do INDEX com `INDEX.sha256` e, se houver, com o hash **fixado** em `/etc/pkg/repo` (`DIR [sha256]`). Sem o hash fixado isto só garante integridade, não autenticidade.
- **`resolve`**: escolhe a maior versão que satisfaz, dependências antes do pacote; já instalado que satisfaz é pulado; erros `Missing`, `Version`, `Cycle`. Dependências arrastadas ficam `auto: 1` (base para `autoremove` do P08).
- **`install_bytes`**: confere sha256 do .fpk contra o INDEX; valida **todas** as entradas antes de gravar (só `usr/...`, sem `..`, só arquivo/dir, não pisa em arquivo existente); grava; em falha desfaz arquivos e diretórios criados.
- **Banco** `/var/lib/pkg/<nome>`: campos do pacote + `auto:` + `files:` e depois uma linha por item (`/usr/x` arquivo, `/usr/x/` diretório reivindicado). Diretório criado por um pacote e reaproveitado por outro é reivindicado pelos dois e só some com o último.
- **`remove`**: recusa se outro instalado depende dele; apaga arquivos, depois diretórios vazios (mais fundos primeiro).
- **Comando** (`kernel/src/fpk.rs`, `pkg` ou `fpk`): `pkg list|show N|info N|search T|repo` (qualquer usuário) · `sudo pkg repo DIR [SHA256]` · `sudo pkg install NOME[>=V]… | ARQ.fpk…` · `sudo pkg remove NOME…`. `.fpk` avulso usa o repo só para as dependências dele.
- **Ferramenta**: `tools/mkindex.py DIR` gera `INDEX` + `INDEX.sha256` (use `tools/mkfpk.py pkg/x DIR/x-VER.fpk` antes). `FPKINFO` aceita `depends: a>=1.0,b`.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| `kcore/src/pkgmgr.rs` (novo), `kcore/src/lib.rs` | lógica + 12 testes |
| `kcore/testdata/repo/*` (novo) | repo de teste gerado por mkfpk/mkindex (base ← lib ← app) |
| `kernel/src/fpk.rs`, `kernel/src/shell.rs` | comando `pkg` (reescrito), registrado em `COMMANDS` |
| `tools/mkindex.py` (novo) | gera índice |
## Como testar
`cargo test -q -p kcore pkgmgr`. No sistema: `make -s 2>&1 | tail -20`; no console: `sudo pkg repo /mnt/PENDRIVE/repo` → `pkg search lib` → `sudo pkg install app` (instala base, lib, app) → `pkg list` → `sudo pkg remove lib` (recusa) → `sudo pkg remove app lib base`.
## Testado de fato
PC: 12 testes (versões, índice/hash, ordem, ciclo, falta, versão, rollback, colisão, caminhos perigosos, dir compartilhado, repo gerado pelas ferramentas Python). Kernel: `fpk.rs` só passou em `cargo check` com stubs de `vfs`; **não** compilado no kernel, nem rodado em QEMU/HP 2133.
## Riscos e limites
- `/usr` e `/var` são RAM: instalação e banco somem ao reiniciar (consistente entre si). Persistir fica para depois.
- Sem `update/upgrade/sudoers/autoremove/pin` (P08), sem rede (P18). Um único repositório configurado. O terminal gráfico do rx ainda não tem `pkg` (só o console do kernel).
- Pendrive só pelo que a BIOS lista (P19 traz USB real); `/mnt` é somente leitura, serve como fonte.
## Como reverter
Restaurar `kernel/src/{fpk,shell}.rs` e `kcore/src/lib.rs` dos zips anteriores; apagar `kcore/src/pkgmgr.rs`, `kcore/testdata`, `tools/mkindex.py`.
