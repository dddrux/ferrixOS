# 102 - patch 5: programas de terminal em pkgs separados (neofetch primeiro)
**Mudou:** `neofetch` saiu do kernel (`shell.rs`) e virou o crate `pkg/neofetch` (le /proc/cpuinfo, meminfo, uptime) + `pkg/neofetch/FPKINFO`. `make neofetch` gera `out/neofetch` e `out/pkg/neofetch.fpk`; `make run` coloca o binario no HOME (/home/live, que esta no PATH do shell). Os demais comandos (free, lspci, uptime...) seguem embutidos: migrar um por vez com o mesmo molde.
**Testado:** logica pura (campo/kib/logo) compilada no PC. **Nao testado:** build i686 e execucao no Ferrix.
**Risco:** sem o binario no HOME/`/usr/bin`, `neofetch` responde "comando nao encontrado".
