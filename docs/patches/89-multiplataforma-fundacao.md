# 89 — MP1: fundacao multiplataforma
- `kernel/src/arch.rs` agora so escolhe o arquivo da arquitetura; o codigo x86 esta em `arch/x86.rs` (sem mudar chamadas).
- `kcore/src/plataforma.rs`: tabela plataforma x funcao; `lshw` mostra o que falta.
- `tools/arqcheck.py` (roda no `make test`) barra `asm!` novo fora de `arch/`. Depois de migrar, rode com `--grava`.
- Limites: ainda so existe o alvo BIOS i686; nada testado em hardware.
