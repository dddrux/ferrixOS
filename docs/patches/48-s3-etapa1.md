# 48 — Suspender real, etapa 1: ler o FACS (g08a)
**Mudou:** kcore/src/acpi.rs: `fadt_facs` (endereço do FACS na FADT), `parse_facs` + 2 testes. kernel/src/power.rs: `acpi` (comando) mostra `FACS @…: hw_sig, wake_vec, x_wake, flags`. Só leitura de memória.
**Por que só isso:** S3 real exige trampolim de modo real, restaurar CPU e reiniciar dispositivos; sem QEMU/cargo aqui não dá para validar, e dormir sem retomada correta vira reinício a frio. Plano em `docs/PLANO-S3.md`.
**Arquivos:** kcore/src/acpi.rs · kernel/src/power.rs · docs/PLANO-S3.md
**Testar:** `cargo test -q -p kcore` (facs_basico, facs_invalido), `make`; no sistema rodar `acpi` e mandar a linha `FACS @…` (VIS, HP 2133).
