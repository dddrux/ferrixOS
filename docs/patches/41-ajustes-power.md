# 41 — Ajustes Sistema/Energia travando (g03)
**Causa (provável, não confirmada no HP 2133):** ler `/proc/power` rodava rdmsr + parse de tabelas ACPI + EC **dentro do lock do VFS, com IRQs desligadas**, a cada leitura. Qualquer demora/falha ali congela tudo.
**Mudou:** `/proc/power` agora só devolve o último resultado guardado (nunca toca hardware). Os sensores são lidos em `power::refresh()`, disparado ao **escrever** em `/proc/power` (fora do lock, IRQs ligadas), no máx. 1×/3 s. ACPI é lido uma vez por boot. Ajustes escreve "r" antes de ler. `ventoinha status` continua lendo direto.
**Diagnóstico:** na 1ª leitura do boot o kernel grava no log, antes de cada etapa, `power: lendo temperatura (rdmsr)` / `lendo tabelas ACPI` e depois `... ok`. Se ainda travar, a última linha `power:` do FERRIX.LOG mostra a etapa culpada (mande o log).
**Arquivos:** kernel/src/power.rs, vfs.rs, fd.rs · pkg/configuracoes/src/config.c
**Testar:** `make` (Rust não compilado aqui); abrir Ajustes > Sistema e Energia várias vezes. (VIS) no HP 2133.
