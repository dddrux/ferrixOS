# 19 — USB + pendrive com escrita
**Data:** 2026-12-16 · **Zip:** patch-19.zip · **Plano:** P19 (parte; sobra P19b em PLANO.md)

## Problema
`/mnt` só mostrava pendrives que a BIOS já listava no boot e era somente leitura; sem hotplug, sem escrita, sem ejetar.
## Causa
Sem pilha USB (só INT 13h) e `vfs::ro()` bloqueava todo `/mnt`; `kcore::fatfs` só lê.
## Solução — como funciona
- **`kcore::usbproto`** (puro, 5 testes): pacotes SETUP, parse de descritor de dispositivo/configuração (`find_msc`: interface 08/06/50 + 2 endpoints bulk), CBW/CSW do Bulk-Only, CDBs SCSI (INQUIRY, TUR, REQUEST SENSE, READ CAPACITY(10), READ/WRITE(10), SYNC CACHE, START STOP/eject), `chunks`.
- **`kernel/src/usb.rs`**: EHCI por polling. `init`: acha PCI 0C0320, toma posse do BIOS (USBLEGSUP), reset, lista assíncrona com QH-cabeça circular, `CONFIGFLAG=1`. Uma QH de dispositivo é reescrita a cada transferência e ligada/desligada da lista (doorbell IAAD). qTDs: controle = SETUP+DATA+STATUS; bulk = até 16 KiB por qTD, toggle explícito (DTC=1). Buffers DMA: `cmd` (4 KiB: setup@0, CBW@64, CSW@128, dados de controle@1024) e `bounce` 64 KiB (128 setores por comando). `poll()` (chamado por `discos::maybe_rescan`, ao listar /mnt, no máx. a cada 2 s) detecta conectar/desconectar; reset de porta; se não for alta velocidade devolve a porta ao companheiro (`PORT_OWNER`). Enumeração: GET_DESCRIPTOR, SET_ADDRESS (slot+1), config, SET_CONFIG, INQUIRY, TEST UNIT READY (até 5 s), READ CAPACITY (só 512 B/setor). Drive id = `0xA0 + slot`.
- **`kcore::fatw`** (puro, 3 testes com imagens FAT16/FAT32 e conferência contra `fatfs::scan`): `Fs<Blk>` com cache de FAT (grava todas as cópias no `sync`), alocação contígua preferencial, LFN + alias 8.3 único (`~N`), criar/substituir (grava dados novos antes de liberar a cadeia antiga), mkdir (`.`/`..`), remover (arquivo/pasta vazia), renomear/mover (arquivo e pasta, corrige `..`), listar, stat, free_clusters. Diretório cresce por cluster (raiz FAT16 fixa = 512 entradas → ENOSPC).
- **`discos.rs`**: `rd/wr` despacham BIOS×USB; `rescan` junta discos BIOS + USB (USB cuja assinatura MBR já aparece na BIOS é ignorado, p/ não haver dois caminhos ao mesmo disco). Escrita = `with_fs`: abre `fatw::Fs` no volume, executa, `sync` (FAT + SYNCHRONIZE CACHE), desmonta/remonta o volume no VFS e marca `scanned=false` (a árvore é relida no próximo acesso). `write/mkdir/rename/remove/eject`.
- **`vfs.rs`**: `mnt_sub(p)` = caminho dentro de `/mnt/<vol>/`; `write_bytes/mkdir/rm/rename` desviam para `discos`. `rm /mnt/<vol>` (rmdir) = ejetar (sync, START STOP UNIT, desmonta; o disco volta ao replugar). Rename entre volumes: "Invalid cross-device link". **`home.rs`**: `read_ext` lê via `discos::rd`.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| kcore/src/fatw.rs, usbproto.rs, lib.rs | novos módulos + testes |
| kernel/src/usb.rs, main.rs | driver EHCI/BOT; `mod usb` |
| kernel/src/discos.rs, vfs.rs, home.rs | despacho BIOS/USB, escrita, ejetar |
## Como testar
`cargo test -q --offline -p kcore` (fatw/usbproto). No 2133: `make userland && make -s 2>&1 | tail -20`; plugar pendrive USB 2.0 com o sistema ligado, abrir Arquivos → /mnt (aparece em ≤2 s ao reabrir/atualizar; log: `usb: pendrive ...`); copiar um arquivo (Ctrl+C/V), `sync`, `rmdir /mnt/<vol>` ou remover, e ler no PC. Se travar: ver `usb:` no log serial/`dmesg`.
## Testado de fato
PC: 108 testes do kcore passam (inclui fatw FAT16/FAT32, LFN, pastas, diretório que cresce, vazamento de clusters, cópias da FAT iguais, releitura pelo leitor antigo; usbproto). `usb.rs` e `discos.rs` foram só type-checados no PC com stubs (compilam); **o kernel completo não foi compilado aqui e nada foi testado em hardware/QEMU** (QEMU precisa de `-device usb-ehci -drive if=none,id=u,file=x.img -device usb-storage,drive=u`).
## Riscos e limites
Só alta velocidade (EHCI): pendrive USB 1.1, mouse e teclado USB ficam no P19b (UHCI/OHCI/HID); sem hub; LUN 0; só 512 B/setor; polling com espera ativa (bloqueia até ~5 s num pendrive travado); hotplug só é percebido quando /mnt é listado; FSInfo do FAT32 não é atualizado; escrita é write-through (lenta, mas segura contra remoção); tirar o pendrive sem ejetar após o `sync` é seguro, durante a cópia não. Timings de reset de porta (60 ms) e doorbell podem precisar de ajuste no VIA VX800.
## Como reverter
Remover `mod usb;`, `usb::init/poll` em `discos.rs` e os desvios `mnt_sub` em `vfs.rs` (volta a ser RO) — ou aplicar o patch-18 por cima.
