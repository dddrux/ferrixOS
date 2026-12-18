# PLANO-GERENCIADOR — patch-00 (só plano, nenhum código muda)
Pedidos: (1) Tarefas mostra MB de RAM e % de CPU; (2) botão direito na barra → "Gerenciador de tarefas"; (3) Ajustes "Sistema"/"Energia" travam tudo; (4) programa com erro trava o sistema inteiro.
Um patch por rodada, 2–4 itens, esperar aprovação. Zips: `patch-gNN.zip` (só o que mudou).

## g01 — ENTREGUE (patch 39, docs/patches/39-ram-cpu.md)

## g02 — ENTREGUE (patch 40, docs/patches/40-menu-barra.md)

## g03 — ENTREGUE (patch 41, docs/patches/41-ajustes-power.md; causa a confirmar no HP 2133 pelo log)

## g04 — Programa com erro derruba o sistema
Hoje: `idt.rs` → `task::fatal` → `exit_task(sig,true)` só para falhas em modo usuário; falha em modo kernel = panic.
- g04a — ENTREGUE (patch 42): revisão de código achou líder órfão no crash de thread + wait bloqueante no rx; sem QEMU não houve reprodução.
- (plano original de g04a): programas de teste que travam de propósito (null deref, #GP, div0, ud2, estouro de pilha, ponteiro inválido em syscall, crash com lock/heap em uso, crash do próprio rx) rodando no QEMU; registrar o que trava e onde. Sem correção ainda.
- g04b (correção, conforme g04a). Suspeitas: (1) tarefa morre segurando IrqLock/lock do VFS/heap → deadlock; (2) falha em syscall com ponteiro ruim cai em modo kernel → panic em vez de erro (-EFAULT); (3) rx/filho morto sem `reap` e janela/entrada ficam presos; (4) rx morre e ninguém reinicia a GUI (pkg/lightdm).
- Correções prováveis: syscall devolve -EFAULT; liberar locks do dono ao matar; rx fecha a janela do programa morto e mostra "O programa parou de funcionar"; lightdm reinicia o rx se ele cair.
- Testes: `cargo test -q -p kcore` para lógica pura + roteiro QEMU de g04a repetido.

## g05 — ENTREGUE (patch 43, docs/patches/43-fechamento-gerenciador.md)

## Ordem sugerida
g01 → g02 (simples, visíveis) → g03 → g04a → g04b → g05.
Tudo que só dá para ver na tela fica marcado (VIS); no HP 2133 (EC/ventoinha) só você valida.
