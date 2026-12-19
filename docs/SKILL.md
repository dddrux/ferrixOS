# SKILL — Ferrix (leia ISTO primeiro; depois só o que o patch exigir)

> Objetivo: **gastar o mínimo de tokens** e **manter o foco no projeto**. Responda em **português**. Alvo histórico: HP 2133; meta atual: **PC universal** (drivers genéricos + específicos).
> Ao abrir uma conversa nova: (1) esta skill, (2) `docs/ACUMULATIVO.md` (log + estado da série), (3) `docs/PLANO-UNIVERSAL.md` (próximo item), (4) `PLANO.md` só se o item vier de lá. **Nada além disso antes de começar.**

## 0. Protocolo de continuação (conversa nova / tokens acabaram)
1. O usuário envia `a.zip` (projeto) e, se existir, `patch-acumulativo-00.zip`. Faça `unzip -o patch-acumulativo-00.zip` por cima do projeto → estado atual restaurado.
2. Leia `docs/ACUMULATIVO.md`: a última linha da tabela é o último patch feito. O próximo é o **primeiro item não feito** de `docs/PLANO-UNIVERSAL.md` (ou o que o usuário pedir).
3. Trabalhe **um patch por rodada**. Termine com a **Entrega** (seção 6) — sempre, mesmo se faltar pouco para acabar o limite: um patch parcial entregue vale mais que um completo perdido.
4. Se sentir que os tokens estão acabando (contexto grande, tarefa longa): pare, rode a Entrega com o que está **compilando e testado**, e escreva em `docs/ACUMULATIVO.md` a seção "Parado em" (arquivo, linha, o que falta). Nunca entregue código que não compila sem avisar.

## 1. Orçamento de tokens (regras duras)
- **Nunca ler**: `target/ out/ *.elf *.bin *.img *.ko *.o Cargo.lock pkg/tinygl/ userland/img.h userland/icons*.h drivers/viachrome9/src/font_data.rs firmware/ rons/`.
- **Nunca** `ls -R`, `find .`, `cat` de arquivo grande, nem ler pasta inteira. Use `docs/01-MAPA.md` (arquivo→função) e vá direto.
- Ler por trecho: `grep -n 'padrao' arq` → `sed -n 'A,Bp' arq | cut -c1-220`. O código tem **linhas longas e densas**: sempre `cut -c1-220` ao inspecionar.
- Editar com `python3` (replace) / `sed -i` / `str_replace`; **nunca reescrever arquivo inteiro** só para mudar trecho. Arquivo novo: só o necessário.
- Saídas de build/teste sempre filtradas: `2>&1 | tail -15`. `cargo test -q --offline -p kcore --lib -- NOME`.
- Cada comando de shell faz **várias coisas** (heredoc + teste + grep) — menos chamadas = menos contexto reenviado.
- Resposta final: ≤ 12 linhas. Sem repetir código/diff. Diga: o que mudou · o que foi testado de fato · o que **não** foi testado · comando para o usuário.
- Não reabra decisões já tomadas em `docs/patches/*.md`; leia o `.md` do patch só se for mexer na mesma área (e só o cabeçalho + "Riscos").

## 2. Mapa em 15 linhas (detalhe: `docs/01-MAPA.md`)
- `boot/` 512 B · `kernel/src/` no_std i686 · `kcore/` **lógica pura testável no PC** (ponha lógica nova AQUI) · `knet/` rede · `kwifi/` WPA2 · `drivers/{viachrome9,hda2133,tg3_eth,tplink_wifi}` específicos do HP 2133.
- Init: `main.rs kmain` console→gdt→idt→pic→mem→paging→task→pit→kbd→bios→fb→grub→pci→selftest→**kmod::load_builtin**→kelf→tty. Drivers internos = `kmodule!` (`kmod.rs`, modelo em `drv.rs`), ligados por ID/classe PCI, ordem por `prio` (menor primeiro).
- Hardware universal (P64): `kcore/src/hwdb.rs` (perfil, classe→genérico, suporte) + `kernel/src/hwprofile.rs` (módulo prio 1, comando `lshw [-s]`).
- Instalador `.epe` (P64): `kcore/src/epe.rs` (formato, SHA-256, instalar/remover via trait `pkgmgr::Fs`) + `kernel/src/epe.rs` (comando `epe install|list|remove`) + `tools/mkepe.py` + duplo clique em `pkg/arquivos/src/{assoc.h,abrircom.c}` (app `epe`, ext `.epe`).
- Build: carimbo `target/.ferrix-root` limpa o cache i686 se a pasta mudou (P65). Syscalls extras p/ Rust/musl: `syscall_ext.rs`.
- USB: `usb.rs` (EHCI + Bulk-Only/SCSI, polling) + `discos.rs` (/mnt/<vol>, drives 0xA0..) + `kcore/{usbproto,fatfs,fatw}.rs`. **Falta**: UHCI/OHCI/xHCI e hubs (P65).
- Discos: `bios.rs` (INT 13h via thunk modo real) → drives 0x80.. ; `home.rs` (partição HOME 0xDA, persistência de /home e /root); `vfs.rs` (tmpfs + /proc /dev /mnt).
- Vídeo: `fb.rs` (VBE 2.0 via BIOS, mmap em /dev/fb0), `bochs.rs`, `accel.rs`, `kcore/f3d*` (3D por software). Áudio: `drv.rs` (HDA por classe 0403) + `som.rs` + `drivers/hda2133`.
- Userland: `userland/rx.c` (WM/terminal) **inclui** `pkg/openbox`, `pkg/arquivos` (Rnemo), `pkg/terminal`…; ABI = Linux i386 `int 0x80`; syscall 503 = roda linha do shell do kernel; 36 = sync do HOME.
- Build: `make userland` (rx.elf) → `make -s 2>&1 | tail -20` (kernel+imagem) · `make run` (QEMU) · `bash teste.sh` · `make test` só no fim.
- Persistência: só `/home/*` e `/root/*` (partição HOME). `/usr`, `/etc`, `/var` = tmpfs (somem ao reiniciar).

## 3. Armadilhas (já custaram caro — não repita)
- `IrqLock` **não é reentrante**: nunca chame `vfs::*`/`home::*` dentro de `X.lock(|..|)` de outro módulo. Em `hwprofile::lshw` usamos `kmod::rows(|r| ...)` só para ler — não chame nada que também lock `ROWS` dentro.
- Kernel limitado: imagem ≤ `KLIMIT` (Makefile); dado grande novo → `@nome=arquivo` no mkimage (máx. 448 KiB). Heap ≤ 96 MiB, mapeamento direto 128 MiB. `.epe` lido inteiro na RAM (limite 24 MiB em `kernel/src/epe.rs`).
- Drives: 0x80.. = BIOS, 0xA0.. = USB; use `discos::rd/wr`, nunca `bios::read` para volumes de /mnt.
- `rep movsb` é lento no C7: use `rep movsl/stosl`. Relógio: `pit::micros()` monotônico; `keyboard::sleep_ms` = 10 ms.
- `rx.elf` só muda com `make userland`; depois de editar `rx.c`/`pkg/*` o usuário roda `make userland` **antes** de `make`.
- Mensagens de status do gerenciador de arquivos: ≤ 39 chars. Não suba versão em `kernel/Cargo.toml` sem checar `Cargo.lock`/`--locked`.
- Kernel **não compila no ambiente do Claude** (falta nightly/rust-src): valide a lógica em `kcore` (`cargo test`) e **revise o glue do kernel linha a linha** (tipos, `&&str`, locks). Diga ao usuário que o kernel é "não compilado aqui".
- Ambiente do Claude: `apt-get update && apt-get install -y rustc cargo` (funciona); GitHub acessível por `git clone --depth 1`.

## 4. Receita: suporte a hardware novo (universal)
1. `lshw -s` (ou `kcore::hwdb::support`) mostra o que está sem driver. Decida pela **classe PCI** (genérico) antes do ID (específico).
2. Protocolo/registradores como **lógica pura em `kcore/`** com simulador de registradores nos testes; no `kernel/` só MMIO/PIO/DMA + `kmodule!` (`prio` maior que os específicos: 10–20 específicos, 30+ genéricos; o genérico não pode roubar o dispositivo que o específico já iniciou).
3. Todo driver novo: flag/ comando para **desligar** (`accel off`-style) e `init` que **falha sem travar** (timeouts por `pit::micros()`, nunca loop infinito).
4. Marque em `hwdb::Generic::implemented()` quando pronto → `lshw` passa a mostrar "driver genérico".
5. Documente em `docs/patches/NN-*.md` (modelo `_MODELO.md`), linha em `INDEX.md`, 1–3 linhas em `05-ESTADO.md`, risco "NÃO testado em hardware" explícito.

## 5. Receita: app instalável `.epe`
`python3 tools/mkepe.py NOME VERSAO PASTA_OU_BINARIO [--exec bin/app] -o NOME.epe` → copie para o pendrive → no Ferrix abra o pendrive em Arquivos e **dê duplo clique** (ou `epe install /mnt/<vol>/NOME.epe`). Instala em `/home/live/apps/NOME/` (persistente), atalho `/home/live/apps/bin/NOME`. `epe list` · `epe remove NOME`. Formato/segurança (SHA-256, sem `..`, rollback se falhar) em `kcore/src/epe.rs`. Binário deve ser ELF32 i386 estático (ABI Linux i386).

## 6. Entrega (obrigatória em TODA resposta que mudou arquivos)
```
python3 tools/patch.py --base /mnt/user-data/uploads/a.zip NN "descrição curta" --acum patch-acumulativo-00.zip --out /mnt/user-data/outputs
```
- Se o usuário enviou `patch-acumulativo-00.zip`, copie-o para a pasta de trabalho **antes** (para acumular em cima dele) e use `--base` = o `a.zip` **como enviado** (antes das suas edições).
- Entregue **sempre os dois**: `patch-NN.zip` (só arquivos alterados, para colar) e `patch-acumulativo-00.zip` (tudo da série; é o que o usuário leva para outra conversa). Use `present_files` com os dois. **Sem `PATCH.md`.**
- Documentação do patch em `docs/patches/NN-nome.md` + `INDEX.md` + `05-ESTADO.md`; atualize `docs/PLANO-UNIVERSAL.md` (marque feito, ajuste o próximo). Tudo isso entra no zip porque `patch.py` pega o que mudou.
- Antes de entregar: `cargo test -q --offline -p kcore --lib 2>&1 | tail -4`, `gcc -m32 ... userland/rx.c` (comando do Makefile) e, se mexeu em `assoc.h`: `gcc -o /tmp/t tests/assoc_test.c && /tmp/t`.

## 7. Gabarito da resposta final
`**Patch NN — título.** O que mudou (3–5 linhas). Testado: … Não testado: … Rode: make userland && make -s 2>&1 | tail -20 (cole erros aqui). Próximo: item X de PLANO-UNIVERSAL.`
