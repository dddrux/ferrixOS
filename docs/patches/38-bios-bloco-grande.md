# 38 — Copia mais rápida: INT 13h com 64 setores + velocidade na barra
**Problema:** cada chamada da BIOS lia/gravava só 16 setores (8 KiB); em pendrive o custo por chamada domina.
**Solução:** `kernel/src/bios.rs` usa buffer em 0x8000..0x10000 (livre; o kernel começa em 0x10000) com até 64 setores por INT 13h. Se a BIOS recusar, cai para 32 e depois para o buffer antigo de 16 (sem perder dados). O Colar mostra "colando N%  X.Y MB/s" (mede o tamanho do destino a cada 0,5 s; só para arquivo único).
**Arquivos:** kernel/src/bios.rs · pkg/arquivos/src/arquivos.c · pkg/openbox/src/entrada.c
**Testar:** colar uma ROM grande e ler o MB/s na barra de status. **Não medido; kernel não compilado aqui (sem cargo); não testado no 2133.** A meta de 2 MB/s depende do pendrive/BIOS.
