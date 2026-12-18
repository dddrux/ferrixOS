# 46 — Segurança: permissão no kill (g06)
**Achado (auditoria de código; não reproduzido, sem QEMU):** syscall 37 (`kill`) não checava o dono: qualquer usuário matava processos de outro (inclusive root). `kill(pid, 0)` (teste de existência) matava o processo com status 128. Ponteiros de usuário e `can_write` já estavam OK; não há setuid.
**Mudou:** kernel/task.rs `uid_of(tgid)`; kernel/syscall.rs `kill`: só dono ou root (senão -1 EPERM + log `seguranca:`), sinal 0 só testa; kcore/src/perm.rs `can_signal` (+2 testes), registrado em lib.rs.
**Arquivos:** kernel/src/{task,syscall}.rs · kcore/src/{perm,lib}.rs
**Testar:** `cargo test -q -p kcore` (perm), `make`, `make test`; (VIS) fechar GBA/Gerenciador → "Finalizar processo" ainda funciona (mesmo uid).
**Não coberto:** reboot/poweroff liberados a qualquer usuário (o rx precisa); modo recovery (`single`) sem senha por projeto.
