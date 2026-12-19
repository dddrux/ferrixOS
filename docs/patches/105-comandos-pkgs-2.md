# 105 - patch 5 (cont.): id, version, uname, lsmod, lspci em pkgs separados
**Mudou:** mais cinco comandos sairam do kernel (`shell.rs`, tambem `class_name` e imports `pci`/`kmod`) para `pkg/<cmd>`. Leem /proc/{version,modules,pci}; `uname` aceita -a -r -m -n; `lspci` leva a tabela de classes. `make cmds` builda todos (CMDS agora tem 10).
**Limite:** `id` mostra root/live pelo uid. Restam embutidos: ps/top, dmesg, date, ntp, tty, rede (ifconfig, ping...), etc.
**Testado:** tabela de classes do lspci no PC. **Nao testado:** build i686/execucao; `use` do shell.rs revisado a olho.
