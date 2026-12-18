# 43 — Fechamento do pacote Gerenciador (g05)
Patches 39–42 (g01–g04a). Conferido aqui: rx compila (gcc -m32), chaves/parênteses balanceados nos .rs alterados. **Não feito aqui (sem cargo/QEMU):** `cargo test -q -p kcore`, `make`, `make test | tail -15`, QEMU.
## Rodar no PC de desenvolvimento
1. `cargo test -q -p kcore` (novo teste: kcore/src/cpu.rs)  2. `make userland && make` (compila kernel: task.rs, power.rs, vfs.rs, fd.rs, pit.rs)  3. `make test 2>&1 | tail -15`
## (VIS) no HP 2133
- Tarefas > Desempenho: CPU % e RAM MB; barra de status sem corte.
- Botão direito na barra → Gerenciador de Tarefas.
- Ajustes > Sistema/Energia abrem sem travar (1ª leitura pode mostrar "-" por até 3 s).
- GBA/f3d: fechar e crashar; janela some e outro abre.
## Pendente
- g04b: só se ainda travar. Enviar: programa, sintoma, últimas linhas `power:`/`crash:`/`exit:` do FERRIX.LOG.
- g01b (opcional): CPU % por processo.
