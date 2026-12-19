# 104 - patch 5 (cont.): uptime, free, lscpu, whoami, hostname em pkgs separados
**Mudou:** cinco comandos sairam do kernel (`shell.rs`) e viraram crates `pkg/<cmd>` + `FPKINFO` (le /proc/{uptime,meminfo,cpuinfo}). `make cmds` gera `out/<cmd>` e `out/pkg/<cmd>.fpk`; `make run` coloca os binarios no HOME (PATH do shell).
**Limite:** `whoami` mostra root/live pelo uid; `hostname` e fixo "ferrix". Restam embutidos: id, lspci, lsmod, ps, dmesg, date, uname etc.
**Testado:** `campo()` no PC. **Nao testado:** build i686/execucao.
