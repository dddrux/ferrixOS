# 42 — Programa com erro (g04a)
**Achado (revisão de código; sem QEMU/cargo aqui, não reproduzido):** em `exit_task`, crash fatal numa thread NÃO líder zumbificava o líder com `ppid = NOBODY` e `status` 0; `reap_orphans` o apagava. O pai (rx/shell) nunca via o fim do programa: `wait4` dava ECHILD e o rx achava que o GBA/f3d ainda rodava (`gpid>0` para sempre, janela presa, não abre outro). Além disso o rx fazia `wait4` bloqueante ao trocar de ROM: se o programa não saísse, a GUI inteira congelava.
**Mudou:** (1) kernel/task.rs: líder morto por outra thread mantém o pai e recebe o status; filhos do processo morto são reparentados; log `exit` também nesse caso. (2) `fatal` grava `crash: pid tid nome sinal causa eip` no klog (persistido no FERRIX.LOG). (3) rx: ECHILD (-10) também conta como programa encerrado. (4) rx: espera pelo programa no máx. ~2 s (kill -9 após 1 s) em vez de bloquear.
**Arquivos:** kernel/src/task.rs · pkg/openbox/src/entrada.c
**Testar:** `make` (Rust não compilado aqui); rodar GBA/f3d e fechar/crashar; conferir `crash:` no FERRIX.LOG. (VIS)
**Não coberto:** travamentos fora desse caminho (g04b): mande o FERRIX.LOG após o crash.
