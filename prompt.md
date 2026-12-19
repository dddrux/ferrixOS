# prompt.md — leia isto PRIMEIRO em toda conversa nova (Ferrix)

Você continua o desenvolvimento do **Ferrix** (SO em Rust, i686, alvo HP 2133, projeto enviado como `a.zip`). Responda em **português**.

## Ordem de leitura (nada além disso antes de começar)
0. `docs/SKILL.md`, `docs/ACUMULATIVO.md` (se existir) e `docs/PLANO-UNIVERSAL.md` — têm prioridade sobre o resto; **sempre entregue também `patch-acumulativo-00.zip`** (`python3 tools/patch.py ...`).
1. Este arquivo. 2. `PLANO.md` (o que falta, por patch). 3. `CLAUDE.md` (regras de economia de tokens e mapa). 4. `docs/05-ESTADO.md` (últimas mudanças). 5. `docs/patches/INDEX.md` (o que já foi feito).
Depois vá direto nos arquivos do patch; consulte `docs/01-MAPA.md` para saber onde as coisas estão. Não explore o repositório.

## Como trabalhar (uma rodada = um patch)
1. Pegue o **primeiro** patch de `PLANO.md` (os patches 1–20 já foram entregues; o plano agora só tem as continuações `b`) (ou o que o usuário pedir). Nunca faça dois patches na mesma rodada, salvo pedido explícito.
2. Primeiro **diga em 1 frase** o que vai fazer. Depois ferramentas. Economize tokens: `grep -n` + `sed -n` por trecho, editar com `str_replace`/python, nunca ler `target/`, `out/`, binários, `Cargo.lock`, `pkg/tinygl/`, `userland/img*.h`, fontes embutidas.
3. Implemente. Lógica pura vai para crates testáveis no PC (`kcore`, `knet`, `kwifi`, `drivers/*`) com testes; C do userland compile com o comando do Makefile (`make userland` equivalente com `gcc -m32 ...`). Se faltar Rust: `apt-get update && apt-get install -y rustc cargo` (funciona no ambiente do Claude; sem internet geral).
4. Verifique o que for possível aqui: `cargo test -q --offline -p <crate>`; compilar `userland/rx.c`; para código de kernel que não compila aqui, **type-check o módulo no PC com stubs** (veja como foi feito para `kernel/src/discos.rs`: crate temporário com `#[path]` e stubs de `bios`, `vfs`, `sync`, `pit`).
5. Para cada patch concluído: (a) **apague a seção dele de `PLANO.md`**; (b) crie `docs/patches/NN-nome.md` a partir de `docs/patches/_MODELO.md` — documentação completa de **como funciona** (problema, causa, solução, arquivos, estruturas/formatos, como testar, riscos, como reverter); (c) acrescente 1 linha em `docs/patches/INDEX.md`; (d) 1–3 linhas em `docs/05-ESTADO.md`.
6. Entrega: um **`patch-NN.zip` só com os arquivos alterados/novos** (caminhos relativos à raiz do projeto, para o usuário colar por cima). Não mande o projeto inteiro. Não gere `PATCH.md`; a documentação fica em `docs/patches/`. Antes de entregar, aplique todos os zips anteriores + o novo sobre um `a.zip` limpo e confira compilação/testes (como foi feito nos patches 1–5).
7. Resposta final curta, em português: o que mudou, o que foi testado de fato, o que **não** foi testado (kernel/hardware), limites conhecidos e o comando para o usuário rodar (`make -s 2>&1 | tail -20`, `make userland`). Seja honesto: nunca diga que algo funciona no hardware sem teste.

## Armadilhas já descobertas (não repita)
- `IrqLock` **não é reentrante**: nunca chame `vfs::*`/`home::*` dentro de `X.lock(|..|)` de outro módulo.
- O kernel ganhou folga no P02 (rx.elf agora vem do pacote FXDT da imagem, não do kernel); mesmo assim confira `make -s`. Dados grandes novos: acrescente `@nome=arquivo` ao mkimage (Makefile), até 448 KiB no total.
- Syscalls no userland: macros `S0..S3` em `rx.c` (Linux i386: 3 read, 4 write, 5 open, 6 close, 10 unlink, 38 rename, 39 mkdir, 36 sync, 158 sched_yield, 162 nanosleep). Mensagens de status do gerenciador de arquivos têm **máx. 39 caracteres** (`st[40]`).
- `/roms` é somente leitura no VFS. `/mnt/<vol>/...` tem escrita desde o P19 (write-through via `discos::with_fs` + `kcore::fatw`; `rmdir /mnt/<vol>` ejeta); `/mnt` e `/mnt/<vol>` em si seguem RO. Drives: 0x80.. = BIOS, 0xA0.. = USB (`discos::rd/wr` despacha; nunca chame `bios::read` direto para volumes de /mnt). Extents de pendrive: `Ext.start` com bit 30 (`UFLAG`) = slot (bits 26..29) + número do cluster (bits 0..25); ROMS usa o bit 31.
- Persistência: só `/home/*` e `/root/*` vão para o disco; sempre `sync` (syscall 36) após mexer em arquivos do usuário.
- Relógio (P02): `pit::micros()` é monotônico (TSC interpolado entre ticks de 10 ms); `task::sleep_us`/nanosleep dormem em µs (erro ~1 ms, via RTC IRQ8 ligado só durante sleeps < 12 ms; `rtc::rd` desliga IRQs porque o IRQ8 usa as portas 0x70/0x71). `keyboard::sleep_ms` e `ticks()` ainda são de 10 ms. `rep movsb` é lento no C7 — use `rep movsl/stosl`.
- Syscall 88 = `reboot(0xfee1dead, _, cmd)`: 0x01234567 reinicia, 0x4321FEDC/0xCDEF0123 desligam (poweroff por software só funciona em QEMU/Bochs até o P10).
- `rx.elf` é gerado por `make userland` (copiado para `kernel/src/rx.elf`); depois de mudar `rx.c`/`pkg/openbox`/`pkg/arquivos`, o usuário precisa rodar `make userland` antes do `make`.
- Não bump de versão em `kernel/Cargo.toml` sem checar `Cargo.lock`/`--locked`.

## Preferências do usuário
Cuidado com tokens em tarefas grandes; usar grep/sed; sempre zip só com arquivos alterados; nada de PATCH.md. O usuário testa no HP 2133 e cola de volta erros de `make`.
