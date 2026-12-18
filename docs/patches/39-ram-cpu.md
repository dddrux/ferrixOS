# 39 — Tarefas: RAM em MB e CPU % (g01)
**O que mudou:** `/proc/stat` novo (ticks, idle, hz); o timer (IRQ0) conta tick ocioso se interrompeu um `hlt` de espera. Tarefas mostra CPU % (gráfico + status) e RAM física usada/total em MB (Desempenho e barra de status). Gráfico de memória agora é RAM física (antes, heap).
**Arquivos:** kcore/src/cpu.rs (+lib.rs) · kernel/src/task.rs, pit.rs, vfs.rs · pkg/tarefas/src/tarefas.c
**Testar:** `cargo test -q -p kcore`; `make userland && make run`; abrir Gerenciador de Tarefas > Desempenho. **Rust não compilado aqui (sem cargo). (VIS) no app.**
