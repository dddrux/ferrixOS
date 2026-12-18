# 49 — Correção: #PF ao ler ACPI com RAM > 128 MiB (g09)
**Achado (log do usuário, QEMU `-m 256`):** `EXCECAO 14` logo após `hello: VGA`, `cr2=0ffe232c`, `esi/ebp` = "PTR "/"RSD " → leitura de tabela ACPI. `power.rs::phys()` lia o endereço físico direto, mas o kernel só mapeia direto até 128 MiB (`KDIRECT`); o QEMU põe as tabelas no topo da RAM (0x0FFE….), fora disso. Existia antes do patch 48 (testes eram com 16/128 MiB; 1024/3800 também têm tabelas altas).
**Mudou:** kernel/src/power.rs `phys()`: abaixo de `KDIRECT` lê direto; acima copia página a página pela janela `paging::fp(…, slot 1000)` e guarda a cópia em cache (sem vazar a cada chamada).
**Arquivos:** kernel/src/power.rs
**Testar:** `make` e `make run` com `-m 256`, `-m 1024`, `-m 3800`: boot sem #PF; no sistema `acpi` mostra PM1a/_S5_/FACS. (Rust não compilado aqui.)
